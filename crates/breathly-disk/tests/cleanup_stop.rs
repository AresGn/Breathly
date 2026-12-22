//! US-036.3 et design 0001 §2 : l'arrêt demandé attend la fin de l'élément en cours, et un historique qui cesse
//! d'être inscriptible interrompt tout avant la suppression suivante.

use std::cell::Cell;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::SystemTime;

use breathly_disk::{
    Cleanup, CleanupHistory, CleanupJournal, CleanupPorts, CleanupReport, CleanupState,
    EntryOutcome, Guardrails, ItemState,
};
use breathly_platform::fake::{FakeItemActions, FixedClock, FolderTrash};
use breathly_platform::{ByteSize, SystemItemDeleter, SystemItemTrasher, TrashProvider};

mod common;
use common::cleanup::{MemoryJournal, plan};
use common::{Fixture, TestResult};

struct Bench {
    fixture: Fixture,
    items: Vec<PathBuf>,
}

impl Bench {
    fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let fixture = Fixture::new()?;
        let items = ["a", "b", "c"]
            .iter()
            .map(|name| fixture.file(&format!(".cache/demo/{name}.bin")))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self { fixture, items })
    }

    fn left(&self) -> Vec<bool> {
        self.items.iter().map(|item| item.exists()).collect()
    }

    /// Nettoie les trois caches. L'arrêt est demandé dès que `stop_after` éléments ont commencé.
    fn clean(
        &self,
        journal: &dyn CleanupJournal,
        stop_after: Option<usize>,
    ) -> Result<CleanupReport, Box<dyn std::error::Error>> {
        let items: Vec<_> = self.items.iter().map(|item| ("safe", &**item)).collect();
        let mut cleanup = Cleanup::new(plan(&self.fixture, &items)?);
        let started = Cell::new(0);
        cleanup.run(
            &CleanupPorts {
                guardrails: &Guardrails::new(&self.fixture.paths, &self.fixture.open_files),
                journal,
                trasher: &FakeItemActions::new(),
                deleter: &SystemItemDeleter,
                should_stop: &|| stop_after.is_some_and(|limit| started.get() >= limit),
            },
            &mut |report| {
                let begun = |state| state != ItemState::Waiting;
                started.set(
                    report
                        .items()
                        .iter()
                        .filter(|item| begun(item.state))
                        .count(),
                );
            },
        );
        Ok(cleanup.report().clone())
    }
}

#[test]
fn the_current_item_ends_and_the_next_ones_stay() -> TestResult {
    let bench = Bench::new()?;
    let journal = MemoryJournal::new();
    let report = bench.clean(&journal, Some(1))?;
    assert_eq!(report.state(), CleanupState::Stopped);
    assert_eq!((report.processed(), report.untouched()), (1, 2));
    assert_eq!(report.items()[1].state, ItemState::Waiting);
    assert_eq!(report.freed_now(), ByteSize::from_bytes(7));
    assert_eq!(bench.left(), [false, true, true]);
    let outcomes: Vec<_> = journal
        .entries()
        .into_iter()
        .map(|entry| entry.outcome)
        .collect();
    assert_eq!(outcomes, [Some(EntryOutcome::Permanent)]);
    Ok(())
}

#[test]
fn a_stop_before_the_first_item_touches_nothing() -> TestResult {
    let bench = Bench::new()?;
    let journal = MemoryJournal::new();
    let report = bench.clean(&journal, Some(0))?;
    assert_eq!(report.state(), CleanupState::Stopped);
    assert_eq!((report.processed(), report.untouched()), (0, 3));
    assert_eq!(bench.left(), [true, true, true]);
    assert!(journal.entries().is_empty());
    Ok(())
}

#[test]
fn a_stop_during_the_last_item_is_still_a_stop() -> TestResult {
    let bench = Bench::new()?;
    let report = bench.clean(&MemoryJournal::new(), Some(3))?;
    assert_eq!(report.state(), CleanupState::Stopped);
    assert_eq!((report.processed(), report.untouched()), (3, 0));
    Ok(())
}

/// Chaque élément écrit deux fois : son entrée, puis son résultat.
#[test]
fn an_unwritable_history_stops_before_the_next_deletion() -> TestResult {
    for (writes, left, processed) in [(2, [false, true, true], 2), (3, [false, false, true], 2)] {
        let bench = Bench::new()?;
        let journal = MemoryJournal::new();
        journal.fail_after(writes);
        let report = bench.clean(&journal, None)?;
        assert_eq!(report.state(), CleanupState::Aborted);
        assert_eq!(bench.left(), left);
        assert_eq!(report.processed(), processed);
    }
    Ok(())
}

#[test]
fn an_unwritable_history_wins_over_a_requested_stop() -> TestResult {
    let bench = Bench::new()?;
    let journal = MemoryJournal::new();
    journal.fail_after(1);
    let report = bench.clean(&journal, Some(1))?;
    assert_eq!(report.state(), CleanupState::Aborted);
    Ok(())
}

#[test]
fn what_was_done_before_the_stop_can_still_be_restored() -> TestResult {
    let bench = Bench::new()?;
    let sandbox = bench.fixture.sandbox.path();
    fs::create_dir(sandbox.join("trash"))?;
    let trash = Arc::new(FolderTrash::new(sandbox.join("trash")));
    let clock = Arc::new(FixedClock::new(SystemTime::UNIX_EPOCH));
    let history = sandbox.join("state/history.jsonl");
    let is_first_over = Cell::new(false);
    let items = [("review", &*bench.items[0]), ("review", &*bench.items[1])];
    let mut cleanup = Cleanup::new(plan(&bench.fixture, &items)?);
    cleanup.run(
        &CleanupPorts {
            guardrails: &Guardrails::new(&bench.fixture.paths, &bench.fixture.open_files),
            journal: &CleanupHistory::new(history.clone(), clock),
            trasher: &SystemItemTrasher::new(trash.clone(), &sandbox.join("state")),
            deleter: &SystemItemDeleter,
            should_stop: &|| is_first_over.get(),
        },
        &mut |_| is_first_over.set(true),
    );
    assert_eq!(cleanup.report().state(), CleanupState::Stopped);
    assert_eq!(bench.left(), [false, true, true]);
    let id = trash.list()?.remove(0).id;
    assert_eq!(fs::read_to_string(trash.content(&id))?, "contenu");
    let text = fs::read_to_string(history)?;
    assert_eq!(text.lines().count(), 1);
    assert!(text.contains(&format!(
        "\"trash_ref\":\"{}\",\"outcome\":\"ok\"",
        id.as_str()
    )));
    Ok(())
}
