//! Pourquoi un élément n'est pas traité (US-036.2, US-036.4).

use breathly_platform::{ActionError, MeasureError};

use super::error::CleanError;
use crate::Refusal;

/// Un code stable et une clé de traduction, sans chemin (SEC9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reason {
    pub code: &'static str,
    pub translation_key: &'static str,
}

impl From<&Refusal> for Reason {
    fn from(refusal: &Refusal) -> Self {
        Self {
            code: refusal.code(),
            translation_key: refusal.translation_key(),
        }
    }
}

impl From<MeasureError> for Reason {
    fn from(error: MeasureError) -> Self {
        Self {
            code: error.code(),
            translation_key: error.translation_key(),
        }
    }
}

impl From<ActionError> for Reason {
    fn from(error: ActionError) -> Self {
        Self {
            code: error.code(),
            translation_key: error.translation_key(),
        }
    }
}

impl From<CleanError> for Reason {
    fn from(error: CleanError) -> Self {
        Self {
            code: error.code(),
            translation_key: error.translation_key(),
        }
    }
}
