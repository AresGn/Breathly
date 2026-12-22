//! Taille lue par l'adapter réel, corbeille redirigée (ticket #89, méthode P1).
//!
//! `trash_element` (analyse du disque) additionne ces tailles. Le processus des tests ne touche pas
//! à la vraie corbeille : l'essai tourne dans un enfant dont `XDG_DATA_HOME` est un dossier temporaire.
#![cfg(target_os = "linux")]

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use std::sync::Arc;

use breathly_platform::{
    ByteSize, CanonicalPath, ItemTrasher, PathAnchor, PlatformError, SystemItemTrasher,
    SystemTrash, TrashProvider,
};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

const SANDBOX: &str = "BREATHLY_TRASH_SANDBOX";
const FILES_CHILD: &str = "the_real_adapter_reports_the_size_of_a_redirected_trash";
const RESTORE_CHILD: &str = "the_real_adapter_restores_without_overwriting";
const QUARANTINE_CHILD: &str = "the_real_trash_takes_a_folder_from_the_quarantine";
const FOLDER_CHILD: &str = "the_real_adapter_reports_the_size_of_a_trashed_folder";

#[test]
fn the_real_adapter_reports_the_size_of_a_redirected_trash() -> TestResult {
    let Some(work) = sandbox_work()? else {
        return Ok(());
    };
    let note = work.join("note.txt");
    let other = work.join("autre.txt");
    fs::write(&note, vec![b'x'; 1000])?;
    fs::write(&other, b"abc")?;
    let trash = SystemTrash;
    let note_id = trash.send(&note)?;
    let listed = trash.list()?;
    let found = listed
        .iter()
        .find(|item| item.id == note_id)
        .ok_or("note absente")?;
    assert_eq!(found.size, Some(ByteSize::from_bytes(1000)));
    assert_eq!(
        found.original_path.file_name(),
        Some(Path::new("note.txt").as_os_str())
    );
    let other_id = trash.send(&other)?;
    trash.purge(std::slice::from_ref(&note_id))?;
    let left = trash.list()?;
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].id, other_id);
    assert_eq!(left[0].size, Some(ByteSize::from_bytes(3)));
    assert!(!note.exists());
    assert!(!other.exists());
    Ok(())
}

#[test]
fn the_real_adapter_reports_the_size_of_a_trashed_folder() -> TestResult {
    let Some(work) = sandbox_work()? else {
        return Ok(());
    };
    let folder = work.join("dossier");
    fs::create_dir(&folder)?;
    fs::write(folder.join("a.bin"), vec![b'x'; 40])?;
    fs::write(folder.join("b.bin"), vec![b'y'; 10])?;
    let outside = work.join("gros.bin");
    fs::write(&outside, vec![b'z'; 1000])?;
    let link = folder.join("lien");
    symlink(&outside, &link)?;
    let link_len = fs::symlink_metadata(&link)?.len();
    let trash = SystemTrash;
    let folder_id = trash.send(&folder)?;
    let listed = trash.list()?;
    let found = listed
        .iter()
        .find(|item| item.id == folder_id)
        .ok_or("dossier absent")?;
    assert_eq!(found.size, Some(ByteSize::from_bytes(50 + link_len)));
    assert!(outside.exists());
    Ok(())
}

#[test]
fn the_real_adapter_restores_without_overwriting() -> TestResult {
    let Some(work) = sandbox_work()? else {
        return Ok(());
    };
    let note = work.join("note.txt");
    fs::write(&note, "ancien")?;
    let trash = SystemTrash;
    let id = trash.send(&note)?;
    fs::write(&note, "nouveau")?;
    assert!(matches!(
        trash.restore(std::slice::from_ref(&id)),
        Err(PlatformError::RestoreCollision { .. })
    ));
    assert_eq!(fs::read_to_string(&note)?, "nouveau");
    fs::remove_file(&note)?;
    trash.restore(std::slice::from_ref(&id))?;
    assert_eq!(fs::read_to_string(&note)?, "ancien");
    assert!(trash.list()?.is_empty());
    Ok(())
}

#[test]
fn the_real_trash_takes_a_folder_from_the_quarantine() -> TestResult {
    let Some(work) = sandbox_work()? else {
        return Ok(());
    };
    let folder = work.join("cache/projet");
    fs::create_dir_all(&folder)?;
    fs::write(folder.join("a.bin"), vec![b'x'; 40])?;
    let root = CanonicalPath::resolve(&work.join("cache"))?;
    let anchor = PathAnchor::open(&root, &CanonicalPath::resolve(&folder)?)?;
    let id = SystemItemTrasher::new(Arc::new(SystemTrash), &work.join("state")).trash(&anchor)?;
    assert!(!folder.exists());
    let listed = SystemTrash.list()?;
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, id);
    assert_eq!(listed[0].size, Some(ByteSize::from_bytes(40)));
    assert_eq!(listed[0].original_path.file_name(), folder.file_name());
    Ok(())
}

#[test]
fn the_redirected_trash_is_checked_in_a_child_process() -> TestResult {
    spawn_child(FILES_CHILD)?;
    spawn_child(FOLDER_CHILD)?;
    spawn_child(RESTORE_CHILD)?;
    spawn_child(QUARANTINE_CHILD)?;
    Ok(())
}

fn sandbox_work() -> TestResult<Option<PathBuf>> {
    let Some(root) = std::env::var_os(SANDBOX) else {
        return Ok(None);
    };
    let work = PathBuf::from(root).join("work");
    fs::create_dir_all(&work)?;
    Ok(Some(work))
}

fn spawn_child(name: &str) -> TestResult {
    let sandbox = tempfile::tempdir()?;
    #[allow(
        clippy::disallowed_methods,
        clippy::disallowed_types,
        reason = "relance du binaire de test lui-même, pour isoler la corbeille redirigée"
    )]
    let status = std::process::Command::new(std::env::current_exe()?)
        .args(["--exact", name, "--quiet"])
        .env_clear()
        .env(SANDBOX, sandbox.path())
        .env("XDG_DATA_HOME", sandbox.path().join("data"))
        .env("HOME", sandbox.path().join("home"))
        .status()?;
    assert!(status.success(), "le processus enfant a échoué : {status}");
    Ok(())
}
