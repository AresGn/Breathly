//! US-037 et TS-06 : seuls les éléments listés et confirmés sont purgés, un jeton invalide ne détruit
//! rien, l'espace rendu est celui réellement détruit, l'historique `pending` précède l'action.
//! Faux `TrashProvider` et dossier temporaire seulement.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use breathly_disk::{
    CleanError, ListedTrashItem, PreviewPurge, PurgeHistory, PurgeItemId, PurgeOutcome,
    PurgePreview, PurgeRequest, PurgeStore, PurgeToken, preview_purge, purge_listed,
};
use breathly_platform::fake::MemoryTrash;
use breathly_platform::{ByteSize, PlatformError, TrashItemId, TrashProvider};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const NOW: SystemTime = SystemTime::UNIX_EPOCH;
const REPORT: &str = "/fake/home/rapport.odt";
const PHOTO: &str = "/fake/home/photo.jpg";
const FOREIGN: &str = "/fake/home/etranger.txt";

fn trash_with(files: &[(&str, u64)]) -> Result<MemoryTrash, PlatformError> {
    let trash = MemoryTrash::new();
    for (path, size) in files {
        trash.add_file(*path, ByteSize::from_bytes(*size));
        trash.send(Path::new(path))?;
    }
    Ok(trash)
}

fn preview(trash: &MemoryTrash, store: &PurgeStore) -> Result<PurgePreview, CleanError> {
    preview_purge(&PreviewPurge {
        trash,
        store,
        now: NOW,
    })
}

struct Trial<'a> {
    trash: &'a MemoryTrash,
    store: &'a PurgeStore,
    history: &'a PurgeHistory,
    preview: &'a PurgePreview,
}

impl Trial<'_> {
    fn purge(&self, ids: &[PurgeItemId]) -> Result<PurgeOutcome, CleanError> {
        purge_listed(&PurgeRequest {
            trash: self.trash,
            store: self.store,
            history: self.history,
            token: &self.preview.token,
            item_ids: ids,
            now: NOW,
        })
    }
}

fn history_in(dir: &Path) -> PurgeHistory {
    PurgeHistory::new(dir.join("history.jsonl"))
}

fn ids_of(preview: &PurgePreview) -> Vec<PurgeItemId> {
    preview.items.iter().map(|item| item.id.clone()).collect()
}

fn by_name<'a>(preview: &'a PurgePreview, name: &str) -> Option<&'a ListedTrashItem> {
    preview.items.iter().find(|item| item.name == name)
}

#[test]
fn preview_lists_the_trash_and_changes_nothing() -> TestResult {
    let root = tempfile::tempdir()?;
    let trash = trash_with(&[(REPORT, 10), (PHOTO, 20)])?;
    let store = PurgeStore::new(Duration::from_mins(1));
    let seen = preview(&trash, &store)?;
    assert_eq!(seen.count, 2);
    assert_eq!(seen.size, ByteSize::from_bytes(30));
    let report = by_name(&seen, "rapport.odt").ok_or("rapport")?;
    assert_eq!(report.size, ByteSize::from_bytes(10));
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

#[test]
fn an_unknown_token_purges_nothing() -> TestResult {
    let root = tempfile::tempdir()?;
    let trash = trash_with(&[(REPORT, 10)])?;
    let store = PurgeStore::new(Duration::from_mins(1));
    let seen = preview(&trash, &store)?;
    let bogus = PurgeToken::parse("0123456789abcdef0123456789abcdef")?;
    let refused = purge_listed(&PurgeRequest {
        trash: &trash,
        store: &store,
        history: &history_in(root.path()),
        token: &bogus,
        item_ids: &ids_of(&seen),
        now: NOW,
    });
    assert_eq!(refused, Err(CleanError::TokenInvalid));
    assert_eq!(trash.list()?.len(), 1);
    Ok(())
}

#[test]
fn an_expired_token_purges_nothing() -> TestResult {
    let root = tempfile::tempdir()?;
    let trash = trash_with(&[(REPORT, 10)])?;
    let store = PurgeStore::new(Duration::ZERO);
    let seen = preview(&trash, &store)?;
    let history = history_in(root.path());
    let refusal = Trial {
        trash: &trash,
        store: &store,
        history: &history,
        preview: &seen,
    }
    .purge(&ids_of(&seen));
    assert_eq!(refusal, Err(CleanError::TokenExpired));
    assert_eq!(trash.list()?.len(), 1);
    Ok(())
}

#[test]
fn a_reused_token_purges_nothing_the_second_time() -> TestResult {
    let root = tempfile::tempdir()?;
    let trash = trash_with(&[(REPORT, 10)])?;
    let store = PurgeStore::new(Duration::from_mins(1));
    let seen = preview(&trash, &store)?;
    let history = history_in(root.path());
    let trial = Trial {
        trash: &trash,
        store: &store,
        history: &history,
        preview: &seen,
    };
    let first = trial.purge(&ids_of(&seen))?;
    assert_eq!(first.freed, ByteSize::from_bytes(10));
    assert_eq!(trial.purge(&ids_of(&seen)), Err(CleanError::TokenUsed));
    assert!(trash.list()?.is_empty());
    Ok(())
}

#[test]
fn a_path_or_an_unknown_id_purges_nothing() -> TestResult {
    let root = tempfile::tempdir()?;
    let trash = trash_with(&[(REPORT, 10), (PHOTO, 20)])?;
    let store = PurgeStore::new(Duration::from_mins(1));
    let seen = preview(&trash, &store)?;
    assert_eq!(
        PurgeItemId::parse("/fake/home/secret"),
        Err(CleanError::PurgeMismatch)
    );
    let unknown = PurgeItemId::parse("p-99")?;
    let mut ids = ids_of(&seen);
    ids.push(unknown);
    let history = history_in(root.path());
    let refusal = Trial {
        trash: &trash,
        store: &store,
        history: &history,
        preview: &seen,
    }
    .purge(&ids);
    assert_eq!(refusal, Err(CleanError::PurgeMismatch));
    assert_eq!(trash.list()?.len(), 2);
    assert!(!root.path().join("history.jsonl").exists());
    Ok(())
}

#[test]
fn an_unwritable_history_purges_nothing() -> TestResult {
    let root = tempfile::tempdir()?;
    let blocker = root.path().join("pas-un-dossier");
    fs::write(&blocker, b"x")?;
    let trash = trash_with(&[(REPORT, 10)])?;
    let store = PurgeStore::new(Duration::from_mins(1));
    let seen = preview(&trash, &store)?;
    let history = PurgeHistory::new(blocker.join("history.jsonl"));
    let refusal = Trial {
        trash: &trash,
        store: &store,
        history: &history,
        preview: &seen,
    }
    .purge(&ids_of(&seen));
    assert_eq!(refusal, Err(CleanError::HistoryUnwritable));
    assert_eq!(trash.list()?.len(), 1);
    Ok(())
}

struct RefusePurge {
    inner: MemoryTrash,
    history: PathBuf,
    saw_pending: Mutex<bool>,
}

impl TrashProvider for RefusePurge {
    fn send(&self, path: &Path) -> Result<TrashItemId, PlatformError> {
        self.inner.send(path)
    }

    fn list(&self) -> Result<Vec<breathly_platform::TrashItem>, PlatformError> {
        self.inner.list()
    }

    fn restore(&self, items: &[TrashItemId]) -> Result<(), PlatformError> {
        self.inner.restore(items)
    }

    fn purge(&self, _items: &[TrashItemId]) -> Result<(), PlatformError> {
        let pending = fs::read_to_string(&self.history)
            .is_ok_and(|text| text.contains("\"outcome\":\"pending\""));
        *self
            .saw_pending
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = pending;
        Err(PlatformError::TrashUnavailable)
    }
}

#[test]
fn history_is_pending_before_the_purge_and_error_when_it_fails() -> TestResult {
    let root = tempfile::tempdir()?;
    let path = root.path().join("history.jsonl");
    let inner = trash_with(&[(REPORT, 4)])?;
    let trash = RefusePurge {
        inner,
        history: path.clone(),
        saw_pending: Mutex::new(false),
    };
    let store = PurgeStore::new(Duration::from_mins(1));
    let seen = preview_purge(&PreviewPurge {
        trash: &trash,
        store: &store,
        now: NOW,
    })?;
    let history = PurgeHistory::new(path.clone());
    let refusal = purge_listed(&PurgeRequest {
        trash: &trash,
        store: &store,
        history: &history,
        token: &seen.token,
        item_ids: &ids_of(&seen),
        now: NOW,
    });
    assert_eq!(refusal, Err(CleanError::TrashUnavailable));
    assert!(
        *trash
            .saw_pending
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    );
    assert_eq!(trash.list()?.len(), 1);
    let text = fs::read_to_string(path)?;
    assert!(text.contains("\"outcome\":\"error\""));
    assert!(!text.contains("\"outcome\":\"pending\""));
    Ok(())
}
