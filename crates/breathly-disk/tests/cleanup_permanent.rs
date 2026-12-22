//! US-033.2, US-030.4 et US-041.3 : un cache 🟢 est vraiment supprimé, les deux chiffres sont distincts et
//! l'historique dit « suppression définitive ». Vrai adapter de suppression, dossier temporaire, fausse corbeille.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::SystemTime;

use breathly_disk::{
    Cleanup, CleanupHistory, CleanupPorts, CleanupReport, CleanupState, Guardrails, PlannedItem,
};
use breathly_platform::fake::{FakeItemActions, FixedClock, link_directory};
use breathly_platform::{ByteSize, SystemItemDeleter};

mod common;
use common::cleanup::plan;
use common::{Fixture, TestResult};

struct Bench {
    fixture: Fixture,
    trash: FakeItemActions,
}

impl Bench {
    fn new() -> Result<Self, Box<dyn std::error::Error>> {
        Ok(Self {
            fixture: Fixture::new()?,
            trash: FakeItemActions::new(),
        })
    }

    fn history(&self) -> PathBuf {
        self.fixture.sandbox.path().join("state/history.jsonl")
    }

    fn clean(&self, plan: Vec<PlannedItem>) -> CleanupReport {
        let clock = Arc::new(FixedClock::new(SystemTime::UNIX_EPOCH));
        let mut cleanup = Cleanup::new(plan);
        cleanup.run(
            &CleanupPorts {
                guardrails: &Guardrails::new(&self.fixture.paths, &self.fixture.open_files),
                journal: &CleanupHistory::new(self.history(), clock),
                trasher: &self.trash,
                deleter: &SystemItemDeleter,
                should_stop: &|| false,
            },
            &mut |_| {},
        );
        cleanup.report().clone()
    }
}

#[test]
fn the_two_figures_are_distinct_and_the_history_says_permanent() -> TestResult {
    let bench = Bench::new()?;
    let cache = bench.fixture.file(".cache/demo/cache.bin")?;
    fs::write(&cache, vec![0; 100])?;
    let review = bench.fixture.file(".cache/demo/review.odt")?;
    let report = bench.clean(plan(
        &bench.fixture,
        &[("safe", &cache), ("review", &review)],
    )?);
    assert_eq!(report.state(), CleanupState::Completed);
    assert_eq!(report.freed_now(), ByteSize::from_bytes(100));
    assert_eq!(report.trashed(), ByteSize::from_bytes(7));
    assert!(!cache.exists());
    assert!(review.exists(), "la fausse corbeille ne déplace rien");
    let text = fs::read_to_string(bench.history())?;
    let first = text.lines().next().ok_or("historique vide")?;
    assert!(first.ends_with(
        "\"size_bytes\":100,\"destination\":\"permanent\",\"trash_ref\":null,\"outcome\":\"ok\"}"
    ));
    Ok(())
}

#[test]
fn a_cache_folder_is_removed_without_following_its_links() -> TestResult {
    let bench = Bench::new()?;
    bench.fixture.file(".cache/demo/pack/deep/a.bin")?;
    let photo = bench.fixture.file("Images/photo.jpg")?;
    let pack = bench.fixture.home().join(".cache/demo/pack");
    let plan = plan(&bench.fixture, &[("safe", &pack)])?;
    link_directory(
        &pack.join("deep/lien"),
        &bench.fixture.home().join("Images"),
    )?;
    let report = bench.clean(plan);
    assert_eq!(report.state(), CleanupState::Completed);
    assert!(!pack.exists());
    assert_eq!(fs::read_to_string(photo)?, "contenu");
    Ok(())
}
