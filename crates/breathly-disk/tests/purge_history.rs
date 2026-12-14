//! TS-06 : l'historique `pending` précède l'action ; un fichier illisible n'interdit pas un nouvel essai.

use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use breathly_disk::{
    CleanError, PreviewPurge, PurgeHistory, PurgeRequest, PurgeStore, preview_purge, purge_listed,
};
use breathly_platform::fake::MemoryTrash;
use breathly_platform::{PlatformError, TrashItemId, TrashProvider};

mod common;
use common::TestResult;
use common::purge::{NOW, REPORT, Trial, history_in, ids_of, preview, trash_with};

#[test]
fn an_unwritable_history_purges_nothing_and_keeps_the_token() -> TestResult {
    let root = tempfile::tempdir()?;
    let blocker = root.path().join("pas-un-dossier");
    fs::write(&blocker, b"x")?;
    let trash = trash_with(&[(REPORT, 10)])?;
    let store = PurgeStore::new(Duration::from_mins(1));
    let seen = preview(&trash, &store)?;
    let unwritable = PurgeHistory::new(blocker.join("history.jsonl"));
    let refusal = Trial {
        trash: &trash,
        store: &store,
        history: &unwritable,
        preview: &seen,
    }
    .purge(&ids_of(&seen));
    assert_eq!(refusal, Err(CleanError::HistoryUnwritable));
    assert_eq!(trash.list()?.len(), 1);
    let history = history_in(root.path());
    let retry = Trial {
        trash: &trash,
        store: &store,
        history: &history,
        preview: &seen,
    }
    .purge(&ids_of(&seen))?;
    assert_eq!(retry.count, 1);
    assert!(trash.list()?.is_empty());
    Ok(())
}

struct RefusePurge {
    inner: MemoryTrash,
    history: PathBuf,
    saw_pending: Mutex<bool>,
}

impl TrashProvider for RefusePurge {
    fn send(&self, path: &std::path::Path) -> Result<TrashItemId, PlatformError> {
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
