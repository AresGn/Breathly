//! Erreurs typées du registre : code stable, clé de traduction, paramètres (SEC9).

use std::collections::BTreeMap;

use crate::error::{AppError, ErrorCode};

use super::model::{TaskId, TaskKind};

#[must_use]
#[allow(
    dead_code,
    reason = "start est branché par les commandes de lancement (#61, #86, #113)"
)]
pub(super) fn already_running(kind: TaskKind) -> AppError {
    with_param(ErrorCode::TasksAlreadyRunning, "kind", kind.as_code())
}

#[must_use]
pub(super) fn unknown_id(id: TaskId) -> AppError {
    with_param(ErrorCode::TasksUnknownId, "id", &id.get().to_string())
}

#[must_use]
pub(super) fn not_running(id: TaskId) -> AppError {
    with_param(ErrorCode::TasksNotRunning, "id", &id.get().to_string())
}

#[must_use]
#[allow(
    dead_code,
    reason = "start est branché par les commandes de lancement (#61, #86, #113)"
)]
pub(super) fn panicked(kind: TaskKind) -> AppError {
    with_param(ErrorCode::TasksPanicked, "kind", kind.as_code())
}

#[must_use]
#[allow(
    dead_code,
    reason = "start est branché par les commandes de lancement (#61, #86, #113)"
)]
pub(super) fn spawn_failed(kind: TaskKind) -> AppError {
    with_param(ErrorCode::TasksSpawnFailed, "kind", kind.as_code())
}

#[must_use]
#[allow(
    dead_code,
    reason = "start est branché par les commandes de lancement (#61, #86, #113)"
)]
pub(super) fn id_exhausted() -> AppError {
    AppError::from_code(ErrorCode::TasksIdExhausted, BTreeMap::new())
}

#[must_use]
#[allow(
    dead_code,
    reason = "start est branché par les commandes de lancement (#61, #86, #113)"
)]
pub(super) fn ended_without_terminal(kind: TaskKind) -> AppError {
    with_param(ErrorCode::TasksEndedWithoutTerminal, "kind", kind.as_code())
}

fn with_param(code: ErrorCode, key: &str, value: &str) -> AppError {
    let mut params = BTreeMap::new();
    params.insert(key.to_owned(), value.to_owned());
    AppError::from_code(code, params)
}
