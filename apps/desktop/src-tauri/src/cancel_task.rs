//! Commande `cancel_task` : arrêt coopératif, sans chemin (SEC3, ADR 0013).

use tauri::State;

use crate::error::AppError;
use crate::tasks::{TaskId, TaskRegistry};

/// Demande l'arrêt d'une tâche en cours. L'identifiant inconnu est une erreur typée.
///
/// # Errors
///
/// `tasks.unknown_id` si l'identifiant n'existe pas. `tasks.not_running` s'il n'est plus en cours.
#[tauri::command]
#[allow(
    clippy::needless_pass_by_value,
    reason = "la macro #[tauri::command] extrait State par valeur"
)]
pub(crate) fn cancel_task(
    registry: State<'_, TaskRegistry>,
    task_id: TaskId,
) -> Result<(), AppError> {
    registry.cancel(task_id)
}
