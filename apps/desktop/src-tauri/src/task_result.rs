//! Commande `get_task_result` : le résultat d'une tâche terminée, que le canal de progression ne porte pas
//! (ADR 0015). Les analyses y ajoutent leur variante (ticket #61).

use serde::Serialize;
use tauri::State;

use crate::cleanup::{CleanupRuntime, CleanupSummary};
use crate::error::AppError;
use crate::tasks::{TaskId, TaskRegistry};

/// Résultat d'une tâche, selon sa sorte.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, export_to = "./"))]
pub(crate) enum TaskResult {
    Cleanup(CleanupSummary),
}

/// # Errors
/// `tasks.unknown_id` si l'identifiant est inconnu. `tasks.still_running` si la tâche n'est pas terminée.
#[tauri::command]
#[allow(
    clippy::needless_pass_by_value,
    reason = "la macro #[tauri::command] extrait State par valeur"
)]
pub(crate) fn get_task_result(
    registry: State<'_, TaskRegistry>,
    runtime: State<'_, CleanupRuntime>,
    task_id: TaskId,
) -> Result<TaskResult, AppError> {
    registry.ensure_ended(task_id)?;
    runtime.summary(task_id).map(TaskResult::Cleanup)
}
