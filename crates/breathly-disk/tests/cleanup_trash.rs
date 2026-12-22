//! US-033 : un élément 🟡 va à la corbeille, l'historique garde sa référence, et un refus ne supprime rien. Dossier
//! temporaire et fausse corbeille qui déplace vraiment les fichiers.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::SystemTime;

use breathly_disk::{
    Cleanup, CleanupHistory, CleanupJournal, CleanupPorts, CleanupReport, Destination,
    EntryOutcome, Guardrails, ItemState, PendingEntry,
};
use breathly_platform::fake::{FakeItemActions, FixedClock, FolderTrash, TrashMood};
use breathly_platform::{ByteSize, SystemItemTrasher, TrashProvider};

mod common;
use common::cleanup::plan;
use common::{Fixture, TestResult, rule};

struct Bench {
    fixture: Fixture,
    trash: Arc<FolderTrash>,
}

impl Bench {
    fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let fixture = Fixture::new()?;
        let folder = fixture.sandbox.path().join("trash");
        fs::create_dir(&folder)?;
        Ok(Self {
            fixture,
            trash: Arc::new(FolderTrash::new(folder)),
        })
    }

    fn state(&self) -> PathBuf {
        self.fixture.sandbox.path().join("state")
    }

    fn history(&self) -> CleanupHistory {
        CleanupHistory::new(self.state().join("history.jsonl"), clock())
    }

    fn lines(&self) -> Result<Vec<String>, std::io::Error> {
        let text = fs::read_to_string(self.state().join("history.jsonl"))?;
        Ok(text.lines().map(str::to_owned).collect())
    }

    fn clean(&self, items: &[(&str, &Path)]) -> Result<CleanupReport, Box<dyn std::error::Error>> {
        let cleanup = Cleanup::new(plan(&self.fixture, items)?);
        Ok(cleanup.run(
            &CleanupPorts {
                guardrails: &Guardrails::new(&self.fixture.paths, &self.fixture.open_files),
                journal: &self.history(),
                trasher: &SystemItemTrasher::new(self.trash.clone(), &self.state()),
                deleter: &FakeItemActions::new(),
                should_stop: &|| false,
            },
            &mut |_| {},
        ))
    }
}

fn clock() -> Arc<FixedClock> {
    Arc::new(FixedClock::new(SystemTime::UNIX_EPOCH))
}

fn json(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "\\\\")
}

#[test]
fn a_trashed_item_keeps_its_origin_and_its_reference_in_the_history() -> TestResult {
    let bench = Bench::new()?;
    let item = bench.fixture.file(".cache/demo/rapport.odt")?;
    let origin = fs::canonicalize(&item)?;
    let report = bench.clean(&[("review", &item)])?;
    assert!(matches!(
        report.items()[0].state,
        ItemState::Done {
            destination: Destination::Trash,
            ..
        }
    ));
    assert!(!item.exists());
    let id = bench.trash.list()?.remove(0).id;
    assert_eq!(fs::read_to_string(bench.trash.content(&id))?, "contenu");
    let lines = bench.lines()?;
    assert_eq!(lines.len(), 1);
    let ending = format!(
        "\"action\":\"clean\",\"rule_id\":\"demo-cache\",\"path\":\"{}\",\"size_bytes\":7,\"destination\":\"trash\",\"trash_ref\":\"{}\",\"outcome\":\"ok\"}}",
        json(&origin).trim_start_matches(r"\\\\?\\"),
        id.as_str()
    );
    assert!(lines[0].ends_with(&ending), "{} / {ending}", lines[0]);
    Ok(())
}

#[test]
fn a_folder_goes_to_the_trash_in_one_piece() -> TestResult {
    let bench = Bench::new()?;
    bench.fixture.file(".cache/demo/projet/a.txt")?;
    bench.fixture.file(".cache/demo/projet/src/b.txt")?;
    let folder = bench.fixture.home().join(".cache/demo/projet");
    bench.clean(&[("review", &folder)])?;
    assert!(!folder.exists());
    let id = bench.trash.list()?.remove(0).id;
    assert!(bench.trash.content(&id).join("src/b.txt").exists());
    Ok(())
}

#[test]
fn an_unavailable_trash_deletes_nothing_and_the_others_continue() -> TestResult {
    let bench = Bench::new()?;
    bench.trash.set_mood(TrashMood::Refuses);
    let kept = bench.fixture.file(".cache/demo/kept.odt")?;
    let cache = bench.fixture.file(".cache/demo/cache.bin")?;
    let report = bench.clean(&[("review", &kept), ("safe", &cache)])?;
    let ItemState::Failed(reason) = report.items()[0].state else {
        return Err("l'élément refusé aurait dû être en erreur".into());
    };
    assert_eq!(reason.code, "platform.action_trash_refused");
    assert_eq!(fs::read_to_string(kept)?, "contenu");
    assert!(matches!(report.items()[1].state, ItemState::Done { .. }));
    let lines = bench.lines()?;
    assert!(lines[0].ends_with("\"trash_ref\":null,\"outcome\":\"error\"}"));
    assert!(
        lines[1].ends_with("\"destination\":\"permanent\",\"trash_ref\":null,\"outcome\":\"ok\"}")
    );
    Ok(())
}

#[test]
fn an_unconfirmed_item_is_uncertain_in_the_history() -> TestResult {
    let bench = Bench::new()?;
    bench.trash.set_mood(TrashMood::TakesWithoutConfirming);
    let item = bench.fixture.file(".cache/demo/a.odt")?;
    let report = bench.clean(&[("review", &item)])?;
    assert!(matches!(report.items()[0].state, ItemState::Failed(_)));
    assert!(bench.lines()?[0].ends_with("\"outcome\":\"uncertain\"}"));
    Ok(())
}

#[test]
fn a_partial_deletion_keeps_what_was_lost_in_the_history() -> TestResult {
    let bench = Bench::new()?;
    let demo = rule("safe")?;
    let history = bench.history();
    let entry = history.open_entry(&PendingEntry {
        rule: demo.id(),
        path: Path::new("/fake/\"size_bytes\":1"),
        size: Some(ByteSize::from_bytes(100)),
        destination: Some(Destination::Permanent),
    })?;
    let freed = ByteSize::from_bytes(40);
    history.close_entry(&entry, &EntryOutcome::Partial { freed })?;
    let ending = "\"size_bytes\":40,\"destination\":\"permanent\",\"trash_ref\":null,\"outcome\":\"partial\"}";
    assert!(bench.lines()?[0].ends_with(ending));
    Ok(())
}

#[test]
fn an_unwritable_history_leaves_every_item_in_place() -> TestResult {
    let bench = Bench::new()?;
    fs::write(bench.state(), b"pas un dossier")?;
    let item = bench.fixture.file(".cache/demo/a.odt")?;
    let report = bench.clean(&[("review", &item)])?;
    assert_eq!(report.state(), breathly_disk::CleanupState::Aborted);
    assert!(item.exists());
    assert!(bench.trash.list()?.is_empty());
    Ok(())
}

fn write_ten_entries(history: &CleanupHistory, writer: usize) -> Result<(), String> {
    let demo = rule("review").map_err(|error| error.to_string())?;
    for number in 0..10 {
        let path = PathBuf::from(format!("/fake/{writer}/{number}"));
        let pending = PendingEntry {
            rule: demo.id(),
            path: &path,
            size: None,
            destination: Some(Destination::Trash),
        };
        history
            .open_entry(&pending)
            .and_then(|entry| history.close_entry(&entry, &EntryOutcome::Skipped))
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

#[test]
fn two_writers_do_not_lose_an_entry() -> TestResult {
    let bench = Bench::new()?;
    thread::scope(|scope| {
        let writers: Vec<_> = (0..4)
            .map(|writer| {
                let history = bench.history();
                scope.spawn(move || write_ten_entries(&history, writer))
            })
            .collect();
        for writer in writers {
            writer.join().unwrap().unwrap();
        }
    });
    let lines = bench.lines()?;
    assert_eq!(lines.len(), 40);
    assert!(
        lines
            .iter()
            .all(|line| line.ends_with("\"outcome\":\"skipped\"}"))
    );
    Ok(())
}
