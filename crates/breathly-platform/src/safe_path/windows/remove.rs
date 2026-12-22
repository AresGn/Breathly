//! Suppression pendant que les dossiers sont tenus ouverts (ADR 0018, note Windows) : un point d'analyse est retiré,
//! jamais suivi. Aucun `unsafe`.

use std::fs;
use std::io;
use std::os::windows::fs::MetadataExt;
use std::path::Path;

use super::{FILE_ATTRIBUTE_REPARSE_POINT, Held, lock_folder};
use crate::item_action::ActionError;
use crate::safe_path::removed::Removed;

impl Held {
    /// Les dossiers de la chaîne restent verrouillés jusqu'à la fin : `self` les tient.
    ///
    /// # Errors
    /// `Partial` dès qu'une entrée a disparu. `Failed` : rien n'a été supprimé.
    pub(crate) fn delete(&self) -> Result<(), ActionError> {
        let mut removed = Removed::default();
        remove(&self.item, &mut removed).map_err(|error| removed.interrupted_by(&error))
    }
}

fn remove(path: &Path, removed: &mut Removed) -> io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    let attributes = meta.file_attributes();
    if !meta.is_dir() && attributes & FILE_ATTRIBUTE_DIRECTORY == 0 {
        fs::remove_file(path)?;
        removed.count(meta.len());
        return Ok(());
    }
    if attributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        // Jonction ou lien de dossier : `remove_dir` retire le lien, jamais sa cible.
        fs::remove_dir(path)?;
        removed.count(meta.len());
        return Ok(());
    }
    remove_content(path, removed)?;
    // Le verrou est relâché. Si le dossier est remplacé par une jonction ici, `remove_dir` ne retire qu'elle.
    fs::remove_dir(path)?;
    removed.count(0);
    Ok(())
}

/// Vide le dossier pendant qu'il est verrouillé : il ne peut pas être remplacé par une jonction.
fn remove_content(folder: &Path, removed: &mut Removed) -> io::Result<()> {
    let _lock = lock_folder(folder).map_err(io::Error::other)?;
    for entry in fs::read_dir(folder)? {
        remove(&entry?.path(), removed)?;
    }
    Ok(())
}

const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
