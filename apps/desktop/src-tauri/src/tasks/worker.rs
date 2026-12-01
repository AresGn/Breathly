//! Exécution d'une tâche sur son fil : l'état final dans le registre, puis un message terminal.

use std::panic::AssertUnwindSafe;
use std::sync::{Arc, Mutex};

use super::event::ProgressEvent;
use super::failure::panicked;
use super::model::{CancellationToken, TaskId, TaskKind, TaskOutcome, TaskStatus};
use super::progress::ProgressTx;
use super::registry::{Inner, TaskWork, finish_shared};

#[allow(
    dead_code,
    reason = "start est branché par les commandes de lancement (#61, #86, #113)"
)]
pub(super) struct Job {
    pub shared: Arc<Mutex<Inner>>,
    pub id: TaskId,
    pub kind: TaskKind,
    pub token: CancellationToken, // secret-scan: allow
    pub sender: std::sync::mpsc::Sender<ProgressEvent>,
    pub work: TaskWork,
}

#[allow(
    dead_code,
    reason = "start est branché par les commandes de lancement (#61, #86, #113)"
)]
pub(super) fn run_job(job: Job) {
    let Job {
        shared,
        id,
        kind,
        token,
        sender,
        work,
    } = job;
    let mut progress = ProgressTx::new(sender);
    progress.send(ProgressEvent::Started);
    let outcome = std::panic::catch_unwind(AssertUnwindSafe(|| work(&token, &mut progress)));
    let (status, terminal) = classify(outcome, kind);
    // Mettre à jour le registre avant l'événement terminal pour éviter une course au relancement.
    finish_shared(&shared, id, status);
    progress.send(terminal);
}

#[allow(
    dead_code,
    reason = "start est branché par les commandes de lancement (#61, #86, #113)"
)]
fn classify(
    outcome: Result<TaskOutcome, Box<dyn std::any::Any + Send>>,
    kind: TaskKind,
) -> (TaskStatus, ProgressEvent) {
    match outcome {
        Ok(TaskOutcome::Done) => (TaskStatus::Done, ProgressEvent::Finished),
        Ok(TaskOutcome::Cancelled) => (TaskStatus::Cancelled, ProgressEvent::Cancelled),
        Ok(TaskOutcome::Failed(error)) => (TaskStatus::Failed, ProgressEvent::Failed { error }),
        Err(_payload) => failed_panic(kind),
    }
}

#[allow(
    dead_code,
    reason = "start est branché par les commandes de lancement (#61, #86, #113)"
)]
fn failed_panic(kind: TaskKind) -> (TaskStatus, ProgressEvent) {
    // Décision SEC9 : la charge utile d'une panique peut contenir un chemin complet ; on ne
    // journalise que le code stable et la sorte de tâche.
    tracing::error!(code = "tasks.panicked", kind = kind.as_code());
    let error = panicked(kind);
    (TaskStatus::Failed, ProgressEvent::Failed { error })
}
