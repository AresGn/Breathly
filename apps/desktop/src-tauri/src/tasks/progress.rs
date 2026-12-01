//! Émission du cœur vers le canal `std::sync::mpsc` (ADR 0013).
//!
//! Seuls des `step` sont exposés au travail : le registre envoie `started` et le message terminal.

use std::sync::mpsc::Sender;

use super::event::ProgressEvent;
use super::model::StepKey;

/// Mesure d'avancement envoyée par le cœur. `step` est une clé de traduction.
#[derive(Clone, Copy)]
#[allow(dead_code, reason = "utilisé par ProgressTx::step (#61, #86, #113)")]
pub(crate) struct StepUpdate {
    pub done: u64,
    pub total: Option<u64>,
    pub step: StepKey,
}

pub(crate) struct ProgressTx {
    sender: Sender<ProgressEvent>,
    #[allow(dead_code, reason = "utilisé par ProgressTx::step (#61, #86, #113)")]
    last_done: Option<u64>,
    closed_logged: bool,
}

impl ProgressTx {
    pub(super) fn new(sender: Sender<ProgressEvent>) -> Self {
        Self {
            sender,
            last_done: None,
            closed_logged: false,
        }
    }

    /// Publie une étape. Un `done` en baisse est ignoré : la progression reste croissante.
    #[allow(dead_code, reason = "utilisé par les tâches longues (#61, #86, #113)")]
    pub(crate) fn step(&mut self, update: StepUpdate) {
        if self
            .last_done
            .is_some_and(|previous| update.done < previous)
        {
            tracing::warn!(code = "tasks.progress_regressed");
            return;
        }
        self.last_done = Some(update.done);
        self.send(ProgressEvent::Step {
            done: update.done,
            total: update.total,
            step: update.step.as_str().to_owned(),
        });
    }

    pub(super) fn send(&mut self, event: ProgressEvent) {
        if self.sender.send(event).is_err() && !self.closed_logged {
            tracing::warn!(code = "tasks.relay_closed");
            self.closed_logged = true;
        }
    }
}
