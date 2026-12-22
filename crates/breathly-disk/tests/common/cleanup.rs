//! Banc du nettoyage : un historique en mémoire et des actions contrôlées, sans toucher à la vraie corbeille.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use breathly_disk::{
    CONFIRMATION_TTL, CleanError, CleanupJournal, ConfirmationStore, Destination, EntryOutcome,
    EntryRef, Guardrails, PendingEntry, PlannedItem, SelectedItem, SimulationRequest, simulate,
};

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
