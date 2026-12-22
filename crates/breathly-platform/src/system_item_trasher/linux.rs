//! Linux : l'élément est déplacé par descripteurs dans une quarantaine privée, et la corbeille ne reçoit que le
//! chemin de la quarantaine (ADR 0018).

use std::fs::{self, DirBuilder, File, OpenOptions, Permissions};
use std::io;
use std::os::fd::AsFd;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use crate::item_action::ActionError;
use crate::random::fill_random;
use crate::safe_path::PathAnchor;
use crate::trash::{TrashItemId, TrashProvider};

const OWNER_ONLY: u32 = 0o700;

pub(super) fn send(
    item: &PathAnchor,
    trash: &dyn TrashProvider,
    quarantine: &Path,
) -> Result<TrashItemId, ActionError> {
    let slot = Slot::create(quarantine).map_err(|_| ActionError::Failed)?;
    if let Err(error) = item.held().move_to_fresh(slot.folder.as_fd()) {
        slot.discard();
        return Err(move_refusal(&error));
    }
    match trash.send(&slot.path.join(item.file_name())) {
        Ok(id) => {
            slot.discard();
            Ok(id)
        }
        // La cause peut nommer un chemin : elle s'arrête ici (SEC9). L'élément, lui, revient à sa place.
        Err(_) => Err(put_back(item, slot)),
    }
}

/// `EXDEV` : la quarantaine est sur un autre volume, l'élément est laissé en place.
fn move_refusal(error: &io::Error) -> ActionError {
    if error.kind() == io::ErrorKind::CrossesDevices {
        ActionError::CrossVolume
    } else {
        ActionError::Failed
    }
}

fn put_back(item: &PathAnchor, slot: Slot) -> ActionError {
    match item.held().take_back(slot.folder.as_fd()) {
        Ok(()) => {
            slot.discard();
            ActionError::TrashRefused
        }
        // L'élément a quitté la quarantaine : la corbeille l'a pris sans le confirmer.
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            slot.discard();
            ActionError::TrashUnconfirmed
        }
        Err(_) => ActionError::LeftInQuarantine,
    }
}

/// Un dossier neuf de la quarantaine par élément : il garde son nom, et rien ne peut y être écrasé.
struct Slot {
    path: PathBuf,
    folder: File,
}

impl Slot {
    fn create(quarantine: &Path) -> io::Result<Self> {
        ensure_owner_only(quarantine)?;
        let path = quarantine.join(random_name()?);
        DirBuilder::new().mode(OWNER_ONLY).create(&path)?;
        let folder = open_folder(&path)?;
        Ok(Self { path, folder })
    }

    fn discard(self) {
        // `remove_dir` ne retire qu'un dossier vide : un échec laisse un dossier vide sans conséquence.
        let _ = fs::remove_dir(&self.path);
    }
}

/// Crée la quarantaine, ou remet ses droits au seul propriétaire. Un lien à sa place est refusé.
fn ensure_owner_only(quarantine: &Path) -> io::Result<()> {
    DirBuilder::new()
        .recursive(true)
        .mode(OWNER_ONLY)
        .create(quarantine)?;
    open_folder(quarantine)?.set_permissions(Permissions::from_mode(OWNER_ONLY))
}

fn open_folder(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_DIRECTORY | libc::O_CLOEXEC)
        .open(path)
}

fn random_name() -> io::Result<String> {
    let mut bytes = [0_u8; 16];
    fill_random(&mut bytes).map_err(io::Error::other)?;
    Ok(format!("{:032x}", u128::from_be_bytes(bytes)))
}
