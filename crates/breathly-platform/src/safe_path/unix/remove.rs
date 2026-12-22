//! Suppression récursive relative aux descripteurs (ADR 0018) : un lien est retiré, jamais traversé, et la récursion
//! ne quitte pas le volume de la racine de la règle.

use std::ffi::OsStr;
use std::io;
use std::os::fd::{AsRawFd, OwnedFd};

use super::entry::{c_string, entry_names, is_folder, stat_at};
use super::{Held, open_folder_at};
use crate::item_action::ActionError;
use crate::safe_path::MeasureError;

impl Held {
    /// # Errors
    /// `CrossVolume` : un autre volume a été trouvé avant toute suppression. `Failed` : un dossier peut avoir perdu
    /// une partie de son contenu.
    pub(crate) fn delete(&self) -> Result<(), ActionError> {
        match self.byte_size() {
            Ok(_) => {}
            Err(MeasureError::CrossVolume) => return Err(ActionError::CrossVolume),
            Err(MeasureError::Failed) => return Err(ActionError::Failed),
        }
        remove(&self.parent, &self.name, self.volume).map_err(|_| ActionError::Failed)
    }
}

fn remove(parent: &OwnedFd, name: &OsStr, volume: u64) -> io::Result<()> {
    let info = stat_at(parent, name)?;
    // Un volume monté depuis la mesure arrête tout.
    if info.st_dev != volume {
        return Err(io::ErrorKind::CrossesDevices.into());
    }
    if !is_folder(&info) {
        return unlink_at(parent, name, 0);
    }
    let folder = open_folder_at(parent, name).map_err(io::Error::other)?;
    for entry in entry_names(&folder)? {
        remove(&folder, &entry, volume)?;
    }
    unlink_at(parent, name, libc::AT_REMOVEDIR)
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
