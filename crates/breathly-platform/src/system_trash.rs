//! Adapter réel de [`crate::TrashProvider`] (crate `trash` 5.4.2, ADR 0005).
//!
//! Linux : corbeille Freedesktop. Windows : corbeille du système. Les erreurs de la crate portent
//! des chemins : elles ne sont ni affichées ni journalisées (SEC9).

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::error::PlatformError;
use crate::safe_path::unfollowed_byte_size;
use crate::trash::{TrashItem, TrashItemId, TrashProvider};
use crate::units::ByteSize;

/// Corbeille du système. Les tests ne l'utilisent que dans un processus dont `XDG_DATA_HOME` (Linux)
/// pointe vers un dossier temporaire.
#[derive(Debug, Default)]
pub struct SystemTrash;

impl TrashProvider for SystemTrash {
    fn send(&self, path: &Path) -> Result<TrashItemId, PlatformError> {
        if path.symlink_metadata().is_err() {
            return Err(PlatformError::TrashSourceMissing);
        }
        let before = identifiers()?;
        trash::delete(path).map_err(|error| map_error(TrashCall::Send, error))?;
        added_item(&before, path)
    }

    fn list(&self) -> Result<Vec<TrashItem>, PlatformError> {
        trash::os_limited::list()
            .map_err(|error| map_error(TrashCall::Read, error))?
            .iter()
            .map(to_item)
            .collect()
    }

    fn restore(&self, items: &[TrashItemId]) -> Result<(), PlatformError> {
        let selected = resolve(items)?;
        trash::os_limited::restore_all(selected).map_err(|error| map_error(TrashCall::Read, error))
    }

    fn purge(&self, items: &[TrashItemId]) -> Result<(), PlatformError> {
        let selected = resolve(items)?;
        trash::os_limited::purge_all(selected).map_err(|error| map_error(TrashCall::Read, error))
    }
}

enum TrashCall {
    Send,
    Read,
}

/// L'élément apparu depuis `before`. Si un autre programme a rempli la corbeille au même moment, le chemin d'origine
/// départage ; un doute reste une erreur, jamais la référence d'un autre élément.
fn added_item(before: &BTreeSet<String>, path: &Path) -> Result<TrashItemId, PlatformError> {
    let added: Vec<_> = trash::os_limited::list()
        .map_err(|error| map_error(TrashCall::Read, error))?
        .into_iter()
        .filter(|item| !before.contains(os_text(&item.id).as_str()))
        .collect();
    if let [only] = added.as_slice() {
        return Ok(item_id(only));
    }
    let mut same_origin = added.iter().filter(|item| item.original_path() == path);
    match (same_origin.next(), same_origin.next()) {
        (Some(only), None) => Ok(item_id(only)),
        (None | Some(_), _) => Err(PlatformError::TrashUnavailable),
    }
}

fn identifiers() -> Result<BTreeSet<String>, PlatformError> {
    let listed = trash::os_limited::list().map_err(|error| map_error(TrashCall::Read, error))?;
    Ok(listed.into_iter().map(|item| os_text(&item.id)).collect())
}

fn resolve(items: &[TrashItemId]) -> Result<Vec<trash::TrashItem>, PlatformError> {
    let listed = trash::os_limited::list().map_err(|error| map_error(TrashCall::Read, error))?;
    let wanted: BTreeSet<&str> = items.iter().map(TrashItemId::as_str).collect();
    let selected: Vec<_> = listed
        .into_iter()
        .filter(|item| wanted.contains(os_text(&item.id).as_str()))
        .collect();
    if selected.len() == wanted.len() {
        Ok(selected)
    } else {
        Err(PlatformError::TrashItemNotFound {
            item: missing_id(items),
        })
    }
}

fn to_item(item: &trash::TrashItem) -> Result<TrashItem, PlatformError> {
    let meta =
        trash::os_limited::metadata(item).map_err(|error| map_error(TrashCall::Read, error))?;
    Ok(TrashItem {
        id: item_id(item),
        original_path: item.original_path(),
        size: item_size(item, meta.size),
        deleted_at: deleted_at(item.time_deleted),
    })
}

fn item_size(item: &trash::TrashItem, size: trash::TrashItemSize) -> Option<ByteSize> {
    match size {
        trash::TrashItemSize::Bytes(bytes) => Some(ByteSize::from_bytes(bytes)),
        trash::TrashItemSize::Entries(_) => {
            content_path(item).and_then(|path| unfollowed_byte_size(&path).ok())
        }
    }
}

/// Linux : `$trash/files/<nom>` dérivé du `.trashinfo`. Windows : l'identifiant est déjà un chemin.
fn content_path(item: &trash::TrashItem) -> Option<PathBuf> {
    let info = Path::new(&item.id);
    let name = info.file_stem()?;
    match info.extension() {
        Some(ext) if ext == "trashinfo" => Some(info.parent()?.parent()?.join("files").join(name)),
        Some(_) | None => Some(info.to_path_buf()),
    }
}

fn deleted_at(seconds: i64) -> SystemTime {
    match u64::try_from(seconds) {
        Ok(seconds) => UNIX_EPOCH + Duration::from_secs(seconds),
        Err(_) => UNIX_EPOCH
            .checked_sub(Duration::from_secs(seconds.unsigned_abs()))
            .unwrap_or(UNIX_EPOCH),
    }
}

fn item_id(item: &trash::TrashItem) -> TrashItemId {
    TrashItemId::new(os_text(&item.id))
}

fn missing_id(items: &[TrashItemId]) -> TrashItemId {
    items
        .first()
        .cloned()
        .unwrap_or_else(|| TrashItemId::new("trash-item".to_owned()))
}

fn os_text(value: &OsStr) -> String {
    value.to_string_lossy().into_owned()
}

enum TrashFailure {
    Missing,
    Collision(TrashItemId),
    Unavailable,
}

fn map_error(call: TrashCall, error: trash::Error) -> PlatformError {
    match (call, classify(error)) {
        (TrashCall::Send, TrashFailure::Missing) => PlatformError::TrashSourceMissing,
        (_, TrashFailure::Collision(item)) => PlatformError::RestoreCollision { item },
        (_, TrashFailure::Missing | TrashFailure::Unavailable) => PlatformError::TrashUnavailable,
    }
}

fn classify(error: trash::Error) -> TrashFailure {
    match error {
        trash::Error::RestoreCollision {
            remaining_items, ..
        } => TrashFailure::Collision(collision_id(remaining_items)),
        trash::Error::RestoreTwins { items, .. } => TrashFailure::Collision(collision_id(items)),
        trash::Error::CouldNotAccess { .. } => TrashFailure::Missing,
        trash::Error::Unknown { .. }
        | trash::Error::Os { .. }
        | trash::Error::TargetedRoot
        | trash::Error::CanonicalizePath { .. }
        | trash::Error::ConvertOsString { .. } => TrashFailure::Unavailable,
        #[cfg(all(
            unix,
            not(target_os = "macos"),
            not(target_os = "ios"),
            not(target_os = "android")
        ))]
        trash::Error::FileSystem { .. } => TrashFailure::Unavailable,
    }
}

fn collision_id(items: Vec<trash::TrashItem>) -> TrashItemId {
    match items.into_iter().next() {
        Some(item) => item_id(&item),
        None => TrashItemId::new("trash-item".to_owned()),
    }
}
