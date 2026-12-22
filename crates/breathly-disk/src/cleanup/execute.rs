//! Exécuteur : un élément à la fois, garde-fous revérifiés au moment d'agir, une erreur n'arrête pas les autres
//! (design 0001 §2, US-036.1).

use breathly_platform::{ActionError, ItemDeleter, ItemTrasher};

use super::actionable::Actionable;
use super::destination::Destination;
use super::error::CleanError;
use super::inspect::{Inspected, Ready, inspect};
use super::journal::{CleanupJournal, EntryOutcome, PendingEntry};
use super::plan::PlannedItem;
use super::reason::Reason;
use super::report::{CleanupReport, ItemState};
use crate::Guardrails;

/// Ce dont le nettoyage a besoin pour agir.
pub struct CleanupPorts<'a> {
    pub guardrails: &'a Guardrails<'a>,
    pub journal: &'a dyn CleanupJournal,
    pub trasher: &'a dyn ItemTrasher,
    pub deleter: &'a dyn ItemDeleter,
    /// Demande d'arrêt de l'utilisateur, lue entre deux éléments : aucun élément n'est à moitié traité.
    pub should_stop: &'a dyn Fn() -> bool,
}

/// Un nettoyage prêt à partir : le plan figé par la simulation et son résumé.
///
/// Il ne sert qu'une fois (design 0001 §2) : [`Self::run`] le consomme.
///
/// ```compile_fail,E0382
/// use breathly_disk::{Cleanup, CleanupPorts};
///
/// fn twice(cleanup: Cleanup, ports: &CleanupPorts<'_>) {
///     let _first = cleanup.run(ports, &mut |_| {});
///     let _second = cleanup.run(ports, &mut |_| {});
/// }
/// ```
pub struct Cleanup {
    plan: Vec<PlannedItem>,
    report: CleanupReport,
}

impl Cleanup {
    #[must_use]
    pub fn new(plan: Vec<PlannedItem>) -> Self {
        let report = CleanupReport::waiting(&plan);
        Self { plan, report }
    }

    /// Le résumé avant le départ : tous les éléments attendent.
    #[must_use]
    pub const fn report(&self) -> &CleanupReport {
        &self.report
    }

    /// Traite chaque élément du plan et renvoie le résumé final. `on_change` reçoit le résumé à chaque changement
    /// d'état d'un élément.
    ///
    /// Si l'historique ne peut plus être écrit, plus rien n'est supprimé et l'état devient `Aborted`. Si l'arrêt est
    /// demandé, l'élément en cours se termine et l'état devient `Stopped`, même si c'était le dernier.
    #[must_use]
    pub fn run(
        mut self,
        ports: &CleanupPorts<'_>,
        on_change: &mut dyn FnMut(&CleanupReport),
    ) -> CleanupReport {
        for (index, item) in self.plan.iter().enumerate() {
            if (ports.should_stop)() {
                self.report.stop();
                return self.report;
            }
            self.report.set(index, ItemState::Acting);
            on_change(&self.report);
            let treated = treat(item, ports);
            self.report.set(index, treated.state);
            on_change(&self.report);
            if treated.journal.is_err() {
                self.report.abort();
                return self.report;
            }
        }
        if (ports.should_stop)() {
            self.report.stop();
        } else {
            self.report.complete();
        }
        self.report
    }
}

/// L'état final d'un élément, et ce que l'historique en a gardé.
struct Treated {
    state: ItemState,
    journal: Result<(), CleanError>,
}

fn treat(item: &PlannedItem, ports: &CleanupPorts<'_>) -> Treated {
    let inspected = inspect(ports.guardrails, item.selected());
    let entry = match ports.journal.open_entry(&pending(item, &inspected)) {
        Ok(entry) => entry,
        // Sans entrée « pending », l'élément n'est pas touché (invariant 2 du design 0001).
        Err(error) => {
            return Treated {
                state: ItemState::Failed(Reason::from(error)),
                journal: Err(error),
            };
        }
    };
    let (state, outcome) = settle(&inspected, ports);
    Treated {
        state,
        journal: ports.journal.close_entry(&entry, &outcome),
    }
}

fn pending<'a>(item: &'a PlannedItem, inspected: &'a Inspected) -> PendingEntry<'a> {
    match inspected {
        Inspected::Ready(ready) => PendingEntry {
            rule: item.rule().id(),
            path: ready.item.origin(),
            size: Some(ready.size),
            destination: Some(ready.item.destination()),
        },
        Inspected::Skip(_) | Inspected::Fail(_) => PendingEntry {
            rule: item.rule().id(),
            path: item.path(),
            size: None,
            destination: Destination::of(item.rule().risk()),
        },
    }
}

fn settle(inspected: &Inspected, ports: &CleanupPorts<'_>) -> (ItemState, EntryOutcome) {
    match inspected {
        Inspected::Ready(ready) => finish(ready, ports),
        Inspected::Skip(reason) => (ItemState::Skipped(*reason), EntryOutcome::Skipped),
        Inspected::Fail(reason) => (ItemState::Failed(*reason), EntryOutcome::Failed),
    }
}

/// Mesurer l'élément a pu durer : un fichier ouvert entre-temps est revérifié juste avant l'action. L'écart qui reste
/// est celui de l'action elle-même.
fn finish(ready: &Ready, ports: &CleanupPorts<'_>) -> (ItemState, EntryOutcome) {
    if let Err(refusal) = ports.guardrails.recheck_open_files(ready.item.verified()) {
        return (
            ItemState::Skipped(Reason::from(&refusal)),
            EntryOutcome::Skipped,
        );
    }
    match act(ready, ports) {
        Ok(outcome) => (done(ready), outcome),
        Err(error) => refused(error),
    }
}

fn act(ready: &Ready, ports: &CleanupPorts<'_>) -> Result<EntryOutcome, ActionError> {
    match &ready.item {
        Actionable::Cache(item) => item.delete(ports.deleter).map(|()| EntryOutcome::Permanent),
        Actionable::Review(item) => item.trash(ports.trasher).map(EntryOutcome::Trashed),
    }
}

const fn done(ready: &Ready) -> ItemState {
    ItemState::Done {
        destination: ready.item.destination(),
        size: ready.size,
    }
}

fn refused(error: ActionError) -> (ItemState, EntryOutcome) {
    let reason = Reason::from(error);
    match error {
        ActionError::CrossVolume => (ItemState::Skipped(reason), EntryOutcome::Skipped),
        ActionError::Partial { freed } => (
            ItemState::Partial { freed, reason },
            EntryOutcome::Partial { freed },
        ),
        ActionError::TrashRefused | ActionError::Failed => {
            (ItemState::Failed(reason), EntryOutcome::Failed)
        }
        ActionError::TrashUnconfirmed | ActionError::LeftInQuarantine => {
            (ItemState::Failed(reason), EntryOutcome::Uncertain)
        }
    }
}
