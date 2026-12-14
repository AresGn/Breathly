//! Fichiers locaux aux droits du compte courant seulement (SEC5).
//!
//! Le dossier parent manquant est créé de la même façon. Un dossier déjà présent n'est pas modifié.

#[cfg(unix)]
mod unix;
#[cfg(unix)]
use unix as os;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as os;

use std::io::{self, Write};
use std::path::Path;

use crate::error::PlatformError;

/// Ajoute `bytes` en fin de fichier, en créant le fichier s'il n'existe pas.
///
/// # Errors
/// [`PlatformError::PrivateFileUnwritable`] si un dossier ou le fichier ne peut pas être créé aux
/// droits du compte, ou si l'écriture échoue.
pub fn append_private(path: &Path, bytes: &[u8]) -> Result<(), PlatformError> {
    prepare_parent(path)?;
    let mut file = os::open_append(path).map_err(|_| PlatformError::PrivateFileUnwritable)?;
    file.write_all(bytes)
        .map_err(|_| PlatformError::PrivateFileUnwritable)?;
    file.sync_all()
        .map_err(|_| PlatformError::PrivateFileUnwritable)?;
    os::restrict_file(path).map_err(|_| PlatformError::PrivateFileUnwritable)
}

/// Écrit `bytes` en remplaçant le fichier, aux droits du compte courant.
///
/// # Errors
/// [`PlatformError::PrivateFileUnwritable`] si un dossier ou le fichier ne peut pas être créé aux
/// droits du compte, ou si l'écriture échoue.
pub fn write_private(path: &Path, bytes: &[u8]) -> Result<(), PlatformError> {
    prepare_parent(path)?;
    let mut file = os::open_replace(path).map_err(|_| PlatformError::PrivateFileUnwritable)?;
    file.write_all(bytes)
        .map_err(|_| PlatformError::PrivateFileUnwritable)?;
    file.sync_all()
        .map_err(|_| PlatformError::PrivateFileUnwritable)?;
    os::restrict_file(path).map_err(|_| PlatformError::PrivateFileUnwritable)
}

fn prepare_parent(path: &Path) -> Result<(), PlatformError> {
    match path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        Some(parent) => ensure_private_dir(parent),
        None => Ok(()),
    }
}

fn ensure_private_dir(path: &Path) -> Result<(), PlatformError> {
    if path.is_dir() {
        return Ok(());
    }
    if path.exists() {
        return Err(PlatformError::PrivateFileUnwritable);
    }
    prepare_parent(path)?;
    match os::create_dir(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists && path.is_dir() => Ok(()),
        Err(_) => Err(PlatformError::PrivateFileUnwritable),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn nested_files_are_created_with_owner_only_rights() {
        let root = tempfile::tempdir().expect("dossier");
        let file = root
            .path()
            .join("state")
            .join("breathly")
            .join("history.jsonl");
        append_private(&file, b"{\"v\":1}\n").expect("écriture");
        assert_eq!(fs::read(&file).expect("lecture"), b"{\"v\":1}\n");
        let temp = file.with_extension("jsonl.tmp");
        write_private(&temp, b"tmp").expect("temporaire");
        assert_eq!(fs::read(&temp).expect("lecture tmp"), b"tmp");
        assert_owner_only(&file, file.parent().expect("parent"));
    }

    #[cfg(unix)]
    fn assert_owner_only(file: &Path, dir: &Path) {
        use std::os::unix::fs::PermissionsExt;
        let file_mode = fs::metadata(file)
            .expect("meta fichier")
            .permissions()
            .mode()
            & 0o777;
        let dir_mode = fs::metadata(dir)
            .expect("meta dossier")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(file_mode, 0o600);
        assert_eq!(dir_mode, 0o700);
    }

    #[cfg(windows)]
    fn assert_owner_only(_file: &Path, _dir: &Path) {}
}
