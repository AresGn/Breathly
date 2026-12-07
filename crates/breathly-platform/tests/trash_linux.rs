//! Taille lue par l'adapter réel, corbeille redirigée (ticket #89, méthode P1).
//!
//! `trash_element` (analyse du disque) additionne ces tailles. Le processus des tests ne touche pas
//! à la vraie corbeille : l'essai tourne dans un enfant dont `XDG_DATA_HOME` est un dossier temporaire.
#![cfg(target_os = "linux")]

use std::fs;
use std::path::{Path, PathBuf};

use breathly_platform::{ByteSize, SystemTrash, TrashProvider};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const SANDBOX: &str = "BREATHLY_TRASH_SANDBOX";
const CHILD: &str = "the_real_adapter_reports_the_size_of_a_redirected_trash";

#[test]
fn the_real_adapter_reports_the_size_of_a_redirected_trash() -> TestResult {
    let Some(root) = std::env::var_os(SANDBOX).map(PathBuf::from) else {
        return Ok(());
    };
    let work = root.join("work");
    fs::create_dir_all(&work)?;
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
    assert_eq!(found.size, ByteSize::from_bytes(1000));
    assert_eq!(
        found.original_path.file_name(),
        Some(Path::new("note.txt").as_os_str())
    );
    let other_id = trash.send(&other)?;
    trash.purge(std::slice::from_ref(&note_id))?;
    let left = trash.list()?;
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].id, other_id);
    assert_eq!(left[0].size, ByteSize::from_bytes(3));
    assert!(!note.exists());
    assert!(!other.exists());
    Ok(())
}

#[test]
fn the_redirected_trash_is_checked_in_a_child_process() -> TestResult {
    let sandbox = tempfile::tempdir()?;
    #[allow(
        clippy::disallowed_methods,
        clippy::disallowed_types,
        reason = "relance du binaire de test lui-même, pour isoler la corbeille redirigée"
    )]
    let status = std::process::Command::new(std::env::current_exe()?)
        .args(["--exact", CHILD, "--quiet"])
        .env_clear()
        .env(SANDBOX, sandbox.path())
        .env("XDG_DATA_HOME", sandbox.path().join("data"))
        .env("HOME", sandbox.path().join("home"))
        .status()?;
    assert!(status.success(), "le processus enfant a échoué : {status}");
    Ok(())
}
