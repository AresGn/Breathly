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

#[allow(
    unused_imports,
    reason = "réexport de l'adaptateur Channel pour les commandes de lancement (#61, #86, #113)"
)]
pub(crate) use channel::sink_for_channel;
#[allow(
    unused_imports,
    reason = "réexport de l'intervalle pour les commandes de lancement (#61, #86, #113)"
)]
pub(crate) use coalesce::PROGRESS_COALESCE_INTERVAL;
#[allow(
    unused_imports,
    reason = "réexport de l'événement pour les commandes de lancement (#61, #86, #113)"
)]
pub(crate) use event::ProgressEvent;
#[allow(
    unused_imports,
    reason = "réexports de l'API du registre pour les commandes de lancement (#61, #86, #113)"
)]
pub(crate) use model::{CancellationToken, StepKey, TaskId, TaskKind, TaskOutcome, TaskStatus};
#[allow(
    unused_imports,
    reason = "réexport de StartTask pour les commandes de lancement (#61, #86, #113)"
)]
pub(crate) use registry::{StartTask, TaskRegistry};
#[allow(
    unused_imports,
    reason = "réexport de ProgressSink pour les commandes de lancement (#61, #86, #113)"
)]
pub(crate) use sink::ProgressSink;
