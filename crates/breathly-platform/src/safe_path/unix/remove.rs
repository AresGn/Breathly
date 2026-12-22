//! Suppression récursive relative aux descripteurs (ADR 0018) : un lien est retiré, jamais traversé, et la récursion
//! ne quitte pas le volume de la racine de la règle.

use std::ffi::OsStr;
use std::io;
use std::os::fd::{AsRawFd, OwnedFd};

use super::entry::{c_string, entry_names, is_folder, stat_at};
use super::{Held, open_folder_at};
use crate::item_action::ActionError;
use crate::safe_path::removed::Removed;

impl Held {
    /// L'élément n'est pas mesuré ici : l'appelant l'a fait, et le parcourir de nouveau laisserait le temps à un
    /// logiciel d'ouvrir un fichier après le dernier contrôle.
    ///
    /// # Errors
    /// `Partial` dès qu'une entrée a disparu. `CrossVolume` et `Failed` : rien n'a été supprimé.
    pub(crate) fn delete(&self) -> Result<(), ActionError> {
        let mut removal = Removal {
            volume: self.volume,
            removed: Removed::default(),
        };
        removal
            .remove(&self.parent, &self.name)
            .map_err(|error| removal.removed.interrupted_by(&error))
    }
}

struct Removal {
    volume: u64,
    removed: Removed,
}

impl Removal {
    fn remove(&mut self, parent: &OwnedFd, name: &OsStr) -> io::Result<()> {
        let info = stat_at(parent, name)?;
        // Un volume monté depuis la mesure arrête tout.
        if info.st_dev != self.volume {
            return Err(io::ErrorKind::CrossesDevices.into());
        }
        if !is_folder(&info) {
            unlink_at(parent, name, 0)?;
            self.removed.count(u64::try_from(info.st_size).unwrap_or(0));
            return Ok(());
        }
        let folder = open_folder_at(parent, name).map_err(io::Error::other)?;
        for entry in entry_names(&folder)? {
            self.remove(&folder, &entry)?;
        }
        unlink_at(parent, name, libc::AT_REMOVEDIR)?;
        self.removed.count(0);
        Ok(())
    }
}

#[allow(
    unsafe_code,
    reason = "unlinkat n'a pas d'équivalent relatif à un descripteur dans la bibliothèque standard (ADR 0018)"
)]
fn unlink_at(parent: &OwnedFd, name: &OsStr, flags: libc::c_int) -> io::Result<()> {
    let c_name = c_string(name)?;
    // SAFETY: `parent` est un descripteur ouvert gardé par `OwnedFd` pendant l'appel, et `c_name` est une chaîne C
    // terminée par un octet nul, vivante jusqu'à la fin de l'appel. `unlinkat` ne suit pas un lien en dernier nom.
    let status = unsafe { libc::unlinkat(parent.as_raw_fd(), c_name.as_ptr(), flags) };
    if status < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
