//! Le nettoyage sur son fil : progression par élément, arrêt demandé, issue de la tâche (ADR 0013).

use std::sync::mpsc::Receiver;

use breathly_disk::{CleanError, CleanupPorts, CleanupReport, CleanupState, Guardrails};

use super::runtime::{CleanupTools, ConfirmedCleanup};
use crate::error::{AppError, ErrorCode};
use crate::tasks::{
    CLEANUP_STEP, CancellationToken, ProgressTx, StepUpdate, TaskOutcome, TaskWork,
};

/// `plan` reste vide si le jeton est refusé : la tâche s'arrête alors sans rien toucher.
pub(super) fn cleanup_work(tools: CleanupTools, plan: Receiver<ConfirmedCleanup>) -> TaskWork {
    Box::new(move |stop, progress| match plan.recv() {
        Ok(confirmed) => run(&tools, confirmed, (stop, progress)),
        Err(_token_refused) => TaskOutcome::Cancelled,
    })
}

fn run(
    tools: &CleanupTools,
    ConfirmedCleanup { cleanup, report }: ConfirmedCleanup,
    (stop, progress): (&CancellationToken, &mut ProgressTx),
) -> TaskOutcome {
    let last = cleanup.run(
        &CleanupPorts {
            guardrails: &Guardrails::new(tools.paths.as_ref(), tools.open_files.as_ref()),
            journal: tools.history.as_ref(),
            trasher: tools.trasher.as_ref(),
            deleter: tools.deleter.as_ref(),
            should_stop: &|| stop.is_cancelled(),
        },
        &mut |current| {
            report.publish(current);
            progress.step(step_of(current));
        },
    );
    report.publish(&last);
    outcome_of(last.state())
}

fn step_of(report: &CleanupReport) -> StepUpdate {
    StepUpdate {
        done: count(report.processed()),
        total: Some(count(report.items().len())),
        step: CLEANUP_STEP,
    }
}

/// `usize` tient dans `u64` sur les machines visées ; ailleurs, la valeur est bornée.
pub(super) fn count(value: usize) -> u64 {
    u64::try_from(value).unwrap_or(u64::MAX)
}

fn outcome_of(state: CleanupState) -> TaskOutcome {
    match state {
        CleanupState::Completed | CleanupState::CompletedWithErrors => TaskOutcome::Done,
        CleanupState::Stopped => TaskOutcome::Cancelled,
        CleanupState::Aborted => TaskOutcome::Failed(CleanError::HistoryUnwritable.into()),
        CleanupState::Running => TaskOutcome::Failed(AppError::from_code(
            ErrorCode::TasksEndedWithoutTerminal,
            std::collections::BTreeMap::new(),
        )),
    }
}
