//! Commandes `start_cleanup` et `stop_cleanup` (US-030, US-036, design 0001 §2).
//!
//! Elles ne portent aucune règle : le cœur décide. L'interface envoie le jeton de la simulation, jamais un chemin.

mod dto;
#[cfg(test)]
mod progress_tests;
mod runtime;
mod work;

use std::sync::mpsc;

use breathly_disk::ConfirmationToken;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, Runtime, State};

use crate::error::AppError;
use crate::tasks::{ProgressEvent, StartTask, TaskId, TaskKind, TaskRegistry, sink_for_channel};

pub(crate) use dto::CleanupSummary;
pub use runtime::{CleanupPlaces, CleanupRuntime};

/// Lance le nettoyage que la simulation a figé derrière `token`, et rend la main tout de suite.
///
/// Le fil démarre avant que le jeton soit consommé, et attend le plan : si le lancement échoue, le jeton reste
/// utilisable. Si le jeton est refusé, le fil s'arrête sans avoir reçu de plan.
///
/// # Errors
/// Erreur typée si le jeton est invalide, expiré ou déjà utilisé, si l'historique n'a pas d'emplacement, ou si un
/// nettoyage est déjà en cours. Dans tous ces cas, rien n'est modifié.
#[tauri::command]
#[allow(
    clippy::needless_pass_by_value,
    reason = "la macro #[tauri::command] fournit chaque argument par valeur"
)]
pub(crate) fn start_cleanup<R: Runtime>(
    app: AppHandle<R>,
    token: String,
    on_progress: Channel<ProgressEvent>,
) -> Result<TaskId, AppError> {
    let token = ConfirmationToken::parse(&token)?;
    let runtime = app.state::<CleanupRuntime>();
    let tools = runtime.tools()?;
    let (confirmed, plan) = mpsc::channel();
    let id = app.state::<TaskRegistry>().start(StartTask {
        kind: TaskKind::Cleanup,
        work: work::cleanup_work(tools, plan),
        sink: Box::new(sink_for_channel(on_progress)),
    })?;
    let cleanup = runtime.confirm(id, &token)?;
    if confirmed.send(cleanup).is_err() {
        tracing::error!(code = "clean.worker_gone");
    }
    Ok(id)
}

/// Demande l'arrêt : l'élément en cours se termine, les suivants ne sont pas touchés (US-036.3).
///
/// # Errors
/// `tasks.unknown_id` si l'identifiant n'est pas celui d'un nettoyage. `tasks.not_running` s'il est terminé.
#[tauri::command]
#[allow(
    clippy::needless_pass_by_value,
    reason = "la macro #[tauri::command] extrait State par valeur"
)]
pub(crate) fn stop_cleanup(
    registry: State<'_, TaskRegistry>,
    runtime: State<'_, CleanupRuntime>,
    task_id: TaskId,
) -> Result<(), AppError> {
    runtime.find(task_id)?;
    registry.cancel(task_id)
}
