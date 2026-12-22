//! Registre des tâches longues (diagnostic, analyse du disque, nettoyage).
//!
//! La logique (lancement, états, annulation, refus d'un second lancement, coalescence)
//! ne connaît aucun type de Tauri (ADR 0013). L'adaptateur [`channel`] est la seule
//! frontière vers `Channel<ProgressEvent>` (ADR 0015).

mod channel;
mod coalesce;
mod event;
mod failure;
mod model;
mod progress;
mod registry;
mod relay;
mod sink;
mod worker;

#[cfg(test)]
mod guard_tests;
#[cfg(test)]
mod registry_tests;
#[cfg(test)]
mod scenario_tests;

pub(crate) use channel::sink_for_channel;
pub(crate) use event::ProgressEvent;
pub(crate) use failure::unknown_id;
pub(crate) use model::{CLEANUP_STEP, CancellationToken, TaskId, TaskKind, TaskOutcome};
pub(crate) use progress::{ProgressTx, StepUpdate};
pub(crate) use registry::{StartTask, TaskRegistry, TaskWork};
