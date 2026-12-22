//! Suppression pendant que les dossiers sont tenus ouverts (ADR 0018, note Windows) : un point d'analyse est retiré,
//! jamais suivi. Aucun `unsafe`.

use std::fs;
use std::io;
use std::os::windows::fs::MetadataExt;
use std::path::Path;

use super::{FILE_ATTRIBUTE_REPARSE_POINT, Held, lock_folder};
use crate::item_action::ActionError;

impl Held {
    /// Les dossiers de la chaîne restent verrouillés jusqu'à la fin : `self` les tient.
    ///
    /// # Errors
    /// `Failed` : un dossier peut avoir perdu une partie de son contenu.
    pub(crate) fn delete(&self) -> Result<(), ActionError> {
        remove(&self.item).map_err(|_| ActionError::Failed)
    }
}

fn remove(path: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    let attributes = meta.file_attributes();
    if !meta.is_dir() && attributes & FILE_ATTRIBUTE_DIRECTORY == 0 {
        return fs::remove_file(path);
    }
    if attributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        // Jonction ou lien de dossier : `remove_dir` retire le lien, jamais sa cible.
        return fs::remove_dir(path);
    }
    remove_content(path)?;
    // Le verrou est relâché. Si le dossier est remplacé par une jonction ici, `remove_dir` ne retire qu'elle.
    fs::remove_dir(path)
}

/// Vide le dossier pendant qu'il est verrouillé : il ne peut pas être remplacé par une jonction.
fn remove_content(folder: &Path) -> io::Result<()> {
    let _lock = lock_folder(folder).map_err(io::Error::other)?;
    for entry in fs::read_dir(folder)? {
        remove(&entry?.path())?;
    }
    Ok(())
}

const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
