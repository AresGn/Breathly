//! US-037 : seuls les éléments listés et confirmés sont purgés ; l'espace rendu est celui réellement détruit.
//! Faux `TrashProvider` et dossier temporaire seulement.

use std::fs;
use std::path::Path;
use std::time::Duration;

use breathly_disk::PurgeStore;
use breathly_platform::{ByteSize, TrashItemId, TrashProvider};

mod common;
use common::TestResult;
use common::purge::{FOREIGN, PHOTO, REPORT, Trial, by_name, history_in, preview, trash_with};

#[test]
fn preview_lists_the_trash_and_changes_nothing() -> TestResult {
    let root = tempfile::tempdir()?;
    let trash = trash_with(&[(REPORT, 10), (PHOTO, 20)])?;
    let store = PurgeStore::new(Duration::from_mins(1));
    let seen = preview(&trash, &store)?;
    assert_eq!(seen.count, 2);
    assert_eq!(seen.size, ByteSize::from_bytes(30));
    let report = by_name(&seen, "rapport.odt").ok_or("rapport")?;
    assert_eq!(report.size, Some(ByteSize::from_bytes(10)));
    assert!(
        !seen
            .items
            .iter()
            .any(|item| item.id.as_str().contains("fake"))
    );
    assert_eq!(trash.list()?.len(), 2);
    assert!(!root.path().join("history.jsonl").exists());
    Ok(())
}

#[test]
fn only_listed_and_confirmed_items_are_purged() -> TestResult {
    let root = tempfile::tempdir()?;
    let trash = trash_with(&[(REPORT, 10), (PHOTO, 25)])?;
    let store = PurgeStore::new(Duration::from_mins(1));
    let seen = preview(&trash, &store)?;
    trash.add_file(FOREIGN, ByteSize::from_bytes(7));
    let foreign = trash.send(Path::new(FOREIGN))?;
    let report = by_name(&seen, "rapport.odt").ok_or("rapport")?;
    let history = history_in(root.path());
    let outcome = Trial {
        trash: &trash,
        store: &store,
        history: &history,
        preview: &seen,
    }
    .purge(std::slice::from_ref(&report.id))?;
    assert_eq!(outcome.freed, ByteSize::from_bytes(10));
    assert_eq!(outcome.count, 1);
    assert!(outcome.history_settled);
    let left: Vec<TrashItemId> = trash.list()?.into_iter().map(|item| item.id).collect();
    assert!(left.contains(&foreign));
    assert_eq!(left.len(), 2);
    assert_purge_recorded(&fs::read_to_string(root.path().join("history.jsonl"))?);
    Ok(())
}

fn assert_purge_recorded(text: &str) {
    assert!(text.contains("\"action\":\"purge_trash\""));
    assert!(text.contains("\"outcome\":\"ok\""));
    assert!(text.contains("\"destination\":\"permanent\""));
    assert!(text.contains("\"size_bytes\":10"));
    assert!(!text.contains("\"outcome\":\"pending\""));
}
