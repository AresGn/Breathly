//! Taille d'un élément relative au descripteur du parent (ADR 0018). Les liens ne sont jamais suivis, et un autre
//! volume est refusé.

use std::ffi::OsStr;
use std::os::fd::OwnedFd;

use super::entry::{entry_names, is_folder, stat_at};
use super::{Held, open_folder_at};
use crate::safe_path::MeasureError;

pub(super) fn byte_size(held: &Held) -> Result<u64, MeasureError> {
    measure(&held.parent, &held.name, held.volume)
}

fn measure(parent: &OwnedFd, name: &OsStr, device: u64) -> Result<u64, MeasureError> {
    let info = stat_at(parent, name).map_err(|_| MeasureError::Failed)?;
    if info.st_dev != device {
        return Err(MeasureError::CrossVolume);
    }
    if !is_folder(&info) {
        return u64::try_from(info.st_size).map_err(|_| MeasureError::Failed);
    }
    let child = open_folder_at(parent, name).map_err(|_| MeasureError::Failed)?;
    let mut total = 0_u64;
    for entry in entry_names(&child).map_err(|_| MeasureError::Failed)? {
        total = total.saturating_add(measure(&child, &entry, device)?);
    }
    Ok(total)
}
