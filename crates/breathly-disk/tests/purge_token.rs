//! Sans jeton valide, rien n'est détruit. Un identifiant hors liste ne brûle pas le jeton.

use std::time::Duration;

use breathly_disk::{CleanError, PurgeItemId, PurgeStore, PurgeToken};
use breathly_platform::{ByteSize, TrashProvider};

mod common;
use common::TestResult;
use common::purge::{PHOTO, REPORT, Trial, history_in, ids_of, preview, trash_with};

#[test]
fn an_unknown_token_purges_nothing() -> TestResult {
    let root = tempfile::tempdir()?;
    let trash = trash_with(&[(REPORT, 10)])?;
    let store = PurgeStore::new(Duration::from_mins(1));
    let seen = preview(&trash, &store)?;
    let bogus = PurgeToken::parse("0123456789abcdef0123456789abcdef")?;
    let refused = breathly_disk::purge_listed(&breathly_disk::PurgeRequest {
        trash: &trash,
        store: &store,
        history: &history_in(root.path()),
        token: &bogus,
        item_ids: &ids_of(&seen),
        now: common::purge::NOW,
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
fn a_path_or_an_unknown_id_purges_nothing_and_keeps_the_token() -> TestResult {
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
    let trial = Trial {
        trash: &trash,
        store: &store,
        history: &history,
        preview: &seen,
    };
    let refusal = trial.purge(&ids);
    assert_eq!(refusal, Err(CleanError::PurgeMismatch));
    assert_eq!(trash.list()?.len(), 2);
    assert!(!root.path().join("history.jsonl").exists());
    let retry = trial.purge(&ids_of(&seen))?;
    assert_eq!(retry.count, 2);
    assert!(trash.list()?.is_empty());
    Ok(())
}
