//! Design 0001 §2 : un élément ouvert pendant sa mesure est ignoré, et une suppression interrompue dit ce qui est
//! perdu. Dossier temporaire et faux seulement.

use std::path::Path;

use breathly_disk::{
    CleanError, Cleanup, CleanupJournal, CleanupPorts, CleanupState, EntryOutcome, EntryRef,
    ItemState, PendingEntry,
};
use breathly_platform::{ActionError, ByteSize};

mod common;
use common::TestResult;
use common::cleanup::{Bench, SIZE, code, plan, states};

/// Un logiciel ouvre l'élément après sa mesure : à cet instant, son entrée `pending` s'écrit.
struct OpenedAfterMeasure<'a> {
    bench: &'a Bench,
    item: &'a Path,
}

impl CleanupJournal for OpenedAfterMeasure<'_> {
    fn open_entry(&self, entry: &PendingEntry<'_>) -> Result<EntryRef, CleanError> {
        assert_eq!(entry.size, Some(SIZE), "l'élément est déjà mesuré");
        self.bench.fixture.open_files.hold(self.item, &["lecteur"]);
        self.bench.journal.open_entry(entry)
    }

    fn close_entry(&self, entry: &EntryRef, outcome: &EntryOutcome) -> Result<(), CleanError> {
        self.bench.journal.close_entry(entry, outcome)
    }
}

#[test]
fn an_item_opened_while_it_was_measured_is_skipped() -> TestResult {
    for risk in ["safe", "review"] {
        let bench = Bench::new()?;
        let item = bench.fixture.file(".cache/demo/item.bin")?;
        let report = Cleanup::new(plan(&bench.fixture, &[(risk, &item)])?).run(
            &CleanupPorts {
                journal: &OpenedAfterMeasure {
                    bench: &bench,
                    item: &item,
                },
                ..bench.ports(&bench.guardrails())
            },
            &mut |_| {},
        );
        assert!(matches!(report.items()[0].state, ItemState::Skipped(_)));
        assert_eq!(code(report.items()[0].state), Some("guard.in_use"));
        assert!(bench.actions.actions().is_empty());
        let entry = &bench.journal.entries()[0];
        assert_eq!(entry.outcome, Some(EntryOutcome::Skipped));
    }
    Ok(())
}

#[test]
fn a_partial_deletion_counts_what_is_lost() -> TestResult {
    let bench = Bench::new()?;
    let cut = bench.fixture.file(".cache/demo/cut.bin")?;
    let whole = bench.fixture.file(".cache/demo/whole.bin")?;
    let freed = ByteSize::from_bytes(3);
    bench
        .actions
        .fail_on("cut.bin", ActionError::Partial { freed });
    let report = bench.run(plan(&bench.fixture, &[("safe", &cut), ("safe", &whole)])?);
    let seen = states(&report);
    assert!(matches!(seen[0], ItemState::Partial { .. }));
    assert_eq!(code(seen[0]), Some("platform.action_partial"));
    assert_eq!(report.state(), CleanupState::CompletedWithErrors);
    assert_eq!(report.processed(), 2);
    assert_eq!(report.freed_now(), freed.saturating_add(SIZE));
    assert_eq!(report.trashed(), ByteSize::from_bytes(0));
    assert_eq!(
        bench.journal.entries()[0].outcome,
        Some(EntryOutcome::Partial { freed })
    );
    Ok(())
}
