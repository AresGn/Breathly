//! Traduction des erreurs du nettoyage et du vidage vers le contrat de l'interface.

use std::collections::BTreeMap;

use breathly_disk::CleanError;

use crate::error::{AppError, ErrorCode};

impl From<CleanError> for AppError {
    fn from(error: CleanError) -> Self {
        Self::from_code(code_of(error), BTreeMap::new())
    }
}

fn code_of(error: CleanError) -> ErrorCode {
    match error {
        CleanError::TokenInvalid => ErrorCode::CleanTokenInvalid,
        CleanError::TokenExpired => ErrorCode::CleanTokenExpired,
        CleanError::TokenUsed => ErrorCode::CleanTokenUsed,
        CleanError::EmptySelection => ErrorCode::CleanEmptySelection,
        CleanError::EntropyUnavailable => ErrorCode::CleanEntropyUnavailable,
        CleanError::ClockRange => ErrorCode::CleanClockRange,
        CleanError::PurgeMismatch => ErrorCode::CleanPurgeMismatch,
        CleanError::TrashUnavailable => ErrorCode::CleanTrashUnavailable,
        CleanError::TrashItemMissing => ErrorCode::CleanTrashItemMissing,
        CleanError::HistoryUnwritable => ErrorCode::CleanHistoryUnwritable,
    }
}
