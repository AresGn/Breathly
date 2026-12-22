//! Déplacement relatif aux descripteurs (ADR 0018) : aucun chemin revérifié n'est suivi, rien n'est écrasé.

use std::ffi::{CString, OsStr};
use std::io;
use std::os::fd::{AsFd, AsRawFd, BorrowedFd};
use std::os::unix::ffi::OsStrExt;

use super::Held;

/// Que faire si la destination existe déjà.
#[derive(Clone, Copy)]
enum Destination {
    /// Dossier que Breathly vient de créer, vide et privé : rien ne peut y être écrasé.
    Fresh,
    /// Le noyau refuse si le nom est pris (`RENAME_NOREPLACE`).
    MustBeFree,
}

impl Held {
    /// Déplace l'élément dans `folder`, un dossier vide que l'appelant vient de créer, sous le même nom.
    ///
    /// # Errors
    /// L'erreur du système, dont `EXDEV` si `folder` est sur un autre volume. L'élément n'a alors pas bougé.
    pub(crate) fn move_to_fresh(&self, folder: BorrowedFd<'_>) -> io::Result<()> {
        rename_between(
            self.parent.as_fd(),
            folder,
            (&self.name, Destination::Fresh),
        )
    }

    /// Remet l'élément de `folder` à sa place d'origine, sans jamais écraser ce qui s'y trouve.
    ///
    /// # Errors
    /// L'erreur du système : l'élément est encore dans `folder`, ou n'y était plus (`NotFound`).
    pub(crate) fn take_back(&self, folder: BorrowedFd<'_>) -> io::Result<()> {
        rename_between(
            folder,
            self.parent.as_fd(),
            (&self.name, Destination::MustBeFree),
        )
    }
}

#[allow(
    unsafe_code,
    reason = "renameat2 n'a pas d'équivalent relatif aux descripteurs dans la bibliothèque standard (ADR 0018)"
)]
fn rename_between(
    from: BorrowedFd<'_>,
    to: BorrowedFd<'_>,
    (name, destination): (&OsStr, Destination),
) -> io::Result<()> {
    let c_name = CString::new(name.as_bytes())?;
    let flags = match destination {
        Destination::Fresh => 0,
        Destination::MustBeFree => libc::RENAME_NOREPLACE,
    };
    // SAFETY: les deux descripteurs sont empruntés, donc ouverts pendant l'appel ; `c_name` est une chaîne C terminée
    // par un octet nul, vivante jusqu'à la fin de l'appel, et lue seulement.
    let status = unsafe {
        libc::renameat2(
            from.as_raw_fd(),
            c_name.as_ptr(),
            to.as_raw_fd(),
            c_name.as_ptr(),
            flags,
        )
    };
    if status < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
