//! US-036 et design 0001 §2 : un élément à la fois, garde-fous revérifiés, une erreur n'arrête pas les autres, et
//! jamais d'action sans entrée `pending`. Dossier temporaire et faux seulement.

use std::fs;

use breathly_disk::{
    Cleanup, CleanupPorts, CleanupReport, CleanupState, Destination, EntryOutcome, Guardrails,
    ItemState, PlannedItem,
};
use breathly_platform::fake::{FakeAction, FakeItemActions};
use breathly_platform::{ActionError, ByteSize, ItemDeleter, ItemTrasher, PathAnchor, TrashItemId};

mod common;
use common::cleanup::{MemoryJournal, plan};
use common::{Fixture, TestResult};

const SIZE: ByteSize = ByteSize::from_bytes(7);

struct Bench {
    fixture: Fixture,
    journal: MemoryJournal,
    actions: FakeItemActions,
}

impl Bench {
    fn new() -> Result<Self, Box<dyn std::error::Error>> {
        Ok(Self {
            fixture: Fixture::new()?,
            journal: MemoryJournal::new(),
            actions: FakeItemActions::new(),
        })
    }

    fn run(&self, plan: Vec<PlannedItem>) -> CleanupReport {
        let mut cleanup = Cleanup::new(plan);
        cleanup.run(&self.ports(&self.guardrails()), &mut |_| {});
        cleanup.report().clone()
    }

    fn guardrails(&self) -> Guardrails<'_> {
        Guardrails::new(&self.fixture.paths, &self.fixture.open_files)
    }

    fn ports<'a>(&'a self, guardrails: &'a Guardrails<'a>) -> CleanupPorts<'a> {
        CleanupPorts {
            guardrails,
            journal: &self.journal,
            trasher: &self.actions,
            deleter: &self.actions,
            should_stop: &|| false,
        }
    }
}

fn states(report: &CleanupReport) -> Vec<ItemState> {
    report.items().iter().map(|item| item.state).collect()
}

fn done(destination: Destination) -> ItemState {
    ItemState::Done {
        destination,
        size: SIZE,
    }
}

fn code(state: ItemState) -> Option<&'static str> {
    match state {
        ItemState::Skipped(reason) | ItemState::Failed(reason) => Some(reason.code),
        ItemState::Waiting | ItemState::Acting | ItemState::Done { .. } => None,
    }
}

#[test]
fn each_item_goes_to_the_destination_of_its_risk() -> TestResult {
    let bench = Bench::new()?;
    let cache = bench.fixture.file(".cache/demo/cache.bin")?;
    let review = bench.fixture.file(".cache/demo/review.bin")?;
    let report = bench.run(plan(
        &bench.fixture,
        &[("safe", &cache), ("review", &review)],
    )?);
    assert_eq!(report.state(), CleanupState::Completed);
    assert_eq!(
        states(&report),
        [done(Destination::Permanent), done(Destination::Trash)]
    );
    assert_eq!((report.freed_now(), report.trashed()), (SIZE, SIZE));
    assert_eq!(
        bench.actions.actions(),
        [
            FakeAction::Deleted("cache.bin".to_owned()),
            FakeAction::Trashed("review.bin".to_owned())
        ]
    );
    Ok(())
}

#[test]
fn an_error_on_one_item_does_not_stop_the_others() -> TestResult {
    let bench = Bench::new()?;
    let first = bench.fixture.file(".cache/demo/first.bin")?;
    let second = bench.fixture.file(".cache/demo/second.bin")?;
    bench
        .actions
        .fail_on("first.bin", ActionError::TrashRefused);
    let report = bench.run(plan(
        &bench.fixture,
        &[("review", &first), ("safe", &second)],
    )?);
    assert_eq!(report.state(), CleanupState::CompletedWithErrors);
    let ItemState::Failed(reason) = report.items()[0].state else {
        return Err("le premier élément aurait dû être en erreur".into());
    };
    assert_eq!(reason.code, "platform.action_trash_refused");
    assert_eq!(
        reason.translation_key,
        "errors.platform.action_trash_refused"
    );
    assert_eq!(report.items()[1].state, done(Destination::Permanent));
    assert_eq!(report.trashed(), ByteSize::from_bytes(0));
    assert_eq!(report.processed(), 2);
    Ok(())
}

#[test]
fn an_item_that_became_forbidden_is_skipped_with_an_explanation() -> TestResult {
    let bench = Bench::new()?;
    let opened = bench.fixture.file(".cache/demo/opened.bin")?;
    let other = bench.fixture.file(".cache/demo/other.bin")?;
    let gone = bench.fixture.file(".cache/demo/gone.bin")?;
    let plan = plan(
        &bench.fixture,
        &[("safe", &opened), ("safe", &other), ("safe", &gone)],
    )?;
    bench.fixture.open_files.hold(&opened, &["lecteur"]);
    fs::remove_file(&gone)?;
    let report = bench.run(plan);
    let seen = states(&report);
    assert!(matches!(seen[0], ItemState::Skipped(_)));
    assert_eq!(code(seen[0]), Some("guard.in_use"));
    assert_eq!(seen[1], done(Destination::Permanent));
    assert_eq!(code(seen[2]), Some("guard.path_unresolvable"));
    assert_eq!(report.state(), CleanupState::CompletedWithErrors);
    assert_eq!(
        bench.actions.actions(),
        [FakeAction::Deleted("other.bin".to_owned())]
    );
    Ok(())
}

#[test]
fn an_item_on_another_volume_is_skipped_not_failed() -> TestResult {
    let bench = Bench::new()?;
    let far = bench.fixture.file(".cache/demo/far.bin")?;
    bench.actions.fail_on("far.bin", ActionError::CrossVolume);
    let report = bench.run(plan(&bench.fixture, &[("review", &far)])?);
    assert!(matches!(report.items()[0].state, ItemState::Skipped(_)));
    assert_eq!(
        bench.journal.entries()[0].outcome,
        Some(EntryOutcome::Skipped)
    );
    Ok(())
}

#[test]
fn a_personal_item_is_never_acted_on() -> TestResult {
    let bench = Bench::new()?;
    let personal = bench.fixture.file(".cache/demo/personal.bin")?;
    let report = bench.run(plan(&bench.fixture, &[("personal", &personal)])?);
    assert_eq!(code(report.items()[0].state), Some("guard.not_selectable"));
    assert!(bench.actions.actions().is_empty());
    assert_eq!(bench.journal.entries()[0].destination, None);
    Ok(())
}

#[test]
fn the_history_gets_the_outcome_of_every_item() -> TestResult {
    let bench = Bench::new()?;
    let cache = bench.fixture.file(".cache/demo/cache.bin")?;
    let review = bench.fixture.file(".cache/demo/review.bin")?;
    let broken = bench.fixture.file(".cache/demo/broken.bin")?;
    bench.actions.fail_on("broken.bin", ActionError::Failed);
    bench.run(plan(
        &bench.fixture,
        &[("safe", &cache), ("review", &review), ("safe", &broken)],
    )?);
    let entries = bench.journal.entries();
    let outcomes: Vec<_> = entries.iter().map(|entry| entry.outcome.clone()).collect();
    assert_eq!(
        outcomes,
        [
            Some(EntryOutcome::Permanent),
            Some(EntryOutcome::Trashed(TrashItemId::new(
                "fake-trash/2".to_owned()
            ))),
            Some(EntryOutcome::Failed),
        ]
    );
    assert_eq!(entries[1].path.file_name(), review.file_name());
    Ok(())
}

/// Refuse d'agir si aucune entrée n'est restée `pending` : c'est la machine couplée du design 0001 §5.
struct NeedsPending<'a>(&'a MemoryJournal);

impl NeedsPending<'_> {
    fn check(&self, item: &PathAnchor) -> Result<(), ActionError> {
        let entries = self.0.entries();
        let is_pending = entries.last().is_some_and(|entry| {
            entry.outcome.is_none() && entry.path.file_name() == Some(item.file_name())
        });
        if is_pending {
            Ok(())
        } else {
            Err(ActionError::Failed)
        }
    }
}

impl ItemTrasher for NeedsPending<'_> {
    fn trash(&self, item: &PathAnchor) -> Result<TrashItemId, ActionError> {
        self.check(item)
            .map(|()| TrashItemId::new("fake-trash/1".to_owned()))
    }
}

impl ItemDeleter for NeedsPending<'_> {
    fn delete(&self, item: &PathAnchor) -> Result<(), ActionError> {
        self.check(item)
    }
}

#[test]
fn every_action_finds_its_own_pending_entry() -> TestResult {
    let bench = Bench::new()?;
    let cache = bench.fixture.file(".cache/demo/cache.bin")?;
    let review = bench.fixture.file(".cache/demo/review.bin")?;
    let coupled = NeedsPending(&bench.journal);
    let mut cleanup = Cleanup::new(plan(
        &bench.fixture,
        &[("safe", &cache), ("review", &review)],
    )?);
    cleanup.run(
        &CleanupPorts {
            trasher: &coupled,
            deleter: &coupled,
            ..bench.ports(&bench.guardrails())
        },
        &mut |_| {},
    );
    assert_eq!(cleanup.report().state(), CleanupState::Completed);
    Ok(())
}

#[test]
fn no_item_is_acted_on_without_a_pending_entry() -> TestResult {
    let bench = Bench::new()?;
    let cache = bench.fixture.file(".cache/demo/cache.bin")?;
    let plan = plan(&bench.fixture, &[("safe", &cache)])?;
    bench.journal.fail_after(0);
    let report = bench.run(plan);
    assert_eq!(report.state(), CleanupState::Aborted);
    assert_eq!(
        code(report.items()[0].state),
        Some("clean.history_unwritable")
    );
    assert!(bench.actions.actions().is_empty());
    Ok(())
}

#[test]
fn every_state_change_is_reported_in_order() -> TestResult {
    let bench = Bench::new()?;
    let cache = bench.fixture.file(".cache/demo/cache.bin")?;
    let mut cleanup = Cleanup::new(plan(&bench.fixture, &[("safe", &cache)])?);
    assert_eq!(states(cleanup.report()), [ItemState::Waiting]);
    let mut seen = Vec::new();
    cleanup.run(&bench.ports(&bench.guardrails()), &mut |report| {
        seen.extend(states(report));
    });
    assert_eq!(seen, [ItemState::Acting, done(Destination::Permanent)]);
    Ok(())
}
