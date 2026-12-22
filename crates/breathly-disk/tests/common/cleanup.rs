//! Banc du nettoyage : un historique en mémoire et des actions contrôlées, sans toucher à la vraie corbeille.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use breathly_disk::{
    CONFIRMATION_TTL, CleanError, Cleanup, CleanupJournal, CleanupPorts, CleanupReport,
    ConfirmationStore, Destination, EntryOutcome, EntryRef, Guardrails, ItemState, PendingEntry,
    PlannedItem, SelectedItem, SimulationRequest, simulate,
};
use breathly_platform::ByteSize;
use breathly_platform::fake::FakeItemActions;

use super::{Fixture, rule};

/// Une entrée retenue par [`MemoryJournal`] : ce qui était écrit avant l'action, puis son résultat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recorded {
    pub path: PathBuf,
    pub destination: Option<Destination>,
    pub outcome: Option<EntryOutcome>,
}

/// Historique en mémoire, qui peut cesser d'être inscriptible après un nombre d'écritures.
#[derive(Default)]
pub struct MemoryJournal {
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    entries: Vec<Recorded>,
    writes_left: Option<usize>,
}

impl State {
    fn write(&mut self) -> Result<(), CleanError> {
        match self.writes_left {
            Some(0) => Err(CleanError::HistoryUnwritable),
            Some(left) => {
                self.writes_left = Some(left - 1);
                Ok(())
            }
            None => Ok(()),
        }
    }
}

impl MemoryJournal {
    pub fn new() -> Self {
        Self::default()
    }

    /// Les écritures échouent après les `writes` prochaines.
    pub fn fail_after(&self, writes: usize) {
        self.lock().writes_left = Some(writes);
    }

    pub fn entries(&self) -> Vec<Recorded> {
        self.lock().entries.clone()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl CleanupJournal for MemoryJournal {
    fn open_entry(&self, entry: &PendingEntry<'_>) -> Result<EntryRef, CleanError> {
        let mut state = self.lock();
        state.write()?;
        state.entries.push(Recorded {
            path: entry.path.to_path_buf(),
            destination: entry.destination,
            outcome: None,
        });
        Ok(EntryRef::new((state.entries.len() - 1).to_string()))
    }

    fn close_entry(&self, entry: &EntryRef, outcome: &EntryOutcome) -> Result<(), CleanError> {
        let mut state = self.lock();
        state.write()?;
        let index: usize = entry
            .as_str()
            .parse()
            .map_err(|_| CleanError::HistoryUnwritable)?;
        state.entries[index].outcome = Some(outcome.clone());
        Ok(())
    }
}

/// Le plan que la simulation fige pour ces éléments du dossier de cache de démonstration.
pub fn plan(
    fixture: &Fixture,
    items: &[(&str, &Path)],
) -> Result<Vec<PlannedItem>, Box<dyn Error>> {
    let mut selection = Vec::new();
    for (risk, path) in items {
        selection.push(SelectedItem {
            rule: rule(risk)?,
            roots: vec![fixture.home().join(".cache/demo")],
            path: path.to_path_buf(),
        });
    }
    let store = ConfirmationStore::new(CONFIRMATION_TTL);
    let simulation = simulate(SimulationRequest {
        items: selection,
        guardrails: &Guardrails::new(&fixture.paths, &fixture.open_files),
        store: &store,
        now: SystemTime::UNIX_EPOCH,
    })?;
    Ok(store.consume(&simulation.confirmation, SystemTime::UNIX_EPOCH)?)
}

pub const SIZE: ByteSize = ByteSize::from_bytes(7);

pub struct Bench {
    pub fixture: Fixture,
    pub journal: MemoryJournal,
    pub actions: FakeItemActions,
}

impl Bench {
    pub fn new() -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            fixture: Fixture::new()?,
            journal: MemoryJournal::new(),
            actions: FakeItemActions::new(),
        })
    }

    pub fn run(&self, plan: Vec<PlannedItem>) -> CleanupReport {
        Cleanup::new(plan).run(&self.ports(&self.guardrails()), &mut |_| {})
    }

    pub fn guardrails(&self) -> Guardrails<'_> {
        Guardrails::new(&self.fixture.paths, &self.fixture.open_files)
    }

    pub fn ports<'a>(&'a self, guardrails: &'a Guardrails<'a>) -> CleanupPorts<'a> {
        CleanupPorts {
            guardrails,
            journal: &self.journal,
            trasher: &self.actions,
            deleter: &self.actions,
            should_stop: &|| false,
        }
    }
}

pub fn states(report: &CleanupReport) -> Vec<ItemState> {
    report.items().iter().map(|item| item.state).collect()
}

pub fn done(destination: Destination) -> ItemState {
    ItemState::Done {
        destination,
        size: SIZE,
    }
}

pub fn code(state: ItemState) -> Option<&'static str> {
    match state {
        ItemState::Partial { reason, .. }
        | ItemState::Skipped(reason)
        | ItemState::Failed(reason) => Some(reason.code),
        ItemState::Waiting | ItemState::Acting | ItemState::Done { .. } => None,
    }
}
