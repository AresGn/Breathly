//! Message de progression relayé vers l'interface (ADR 0015).
//!
//! Le canal ne porte aucun résultat : celui-ci se lit par `get_task_result`.

use serde::Serialize;

use crate::error::AppError;

/// Union fermée. La balise `kind` est le contrat généré vers l'interface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, export_to = "./"))]
pub(crate) enum ProgressEvent {
    Started,
    Step {
        done: u64,
        #[serde(skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        total: Option<u64>,
        step: String,
    },
    Finished,
    Cancelled,
    Failed {
        error: AppError,
    },
}

pub(super) enum EventRole {
    Step,
    Signal,
    Terminal,
}

impl ProgressEvent {
    #[must_use]
    pub(super) fn role(&self) -> EventRole {
        match self {
            Self::Step { .. } => EventRole::Step,
            Self::Started => EventRole::Signal,
            Self::Finished | Self::Cancelled | Self::Failed { .. } => EventRole::Terminal,
        }
    }

    #[must_use]
    pub(super) fn is_terminal(&self) -> bool {
        match self.role() {
            EventRole::Terminal => true,
            EventRole::Step | EventRole::Signal => false,
        }
    }
}
