//! Taille d'un chemin sans suivre de lien ni de point d'analyse (SEC2).

use std::fs;
use std::path::Path;

use super::MeasureError;
use crate::units::ByteSize;

/// Somme des octets, liens non suivis : un dossier est la somme de ses entrées.
///
/// # Errors
/// [`MeasureError::Failed`] si l'élément a disparu ou ne se lit pas.
pub(crate) fn unfollowed_byte_size(path: &Path) -> Result<ByteSize, MeasureError> {
    measure(path).map(ByteSize::from_bytes)
}

fn measure(path: &Path) -> Result<u64, MeasureError> {
    let meta = fs::symlink_metadata(path).map_err(|_| MeasureError::Failed)?;
    if is_reparse(&meta) || !meta.is_dir() {
        return Ok(meta.len());
    }
    let mut total = 0_u64;
    for entry in fs::read_dir(path).map_err(|_| MeasureError::Failed)? {
        let entry = entry.map_err(|_| MeasureError::Failed)?;
        total = total.saturating_add(measure(&entry.path())?);
    }
    Ok(total)
}

#[cfg(unix)]
fn is_reparse(meta: &fs::Metadata) -> bool {
    meta.file_type().is_symlink()
}

#[cfg(windows)]
fn is_reparse(meta: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn a_directory_size_is_the_sum_of_its_entries() {
        let root = tempfile::tempdir().expect("dossier");
        fs::write(root.path().join("a.bin"), vec![b'x'; 10]).expect("a");
        fs::write(root.path().join("b.bin"), vec![b'y'; 5]).expect("b");
        let size = unfollowed_byte_size(root.path()).expect("mesure");
        assert_eq!(size, ByteSize::from_bytes(15));
    }

    #[cfg(unix)]
    #[test]
    fn a_symlink_inside_a_directory_is_not_followed() {
        let root = tempfile::tempdir().expect("dossier");
        fs::write(root.path().join("gros.bin"), vec![b'z'; 200]).expect("gros");
        let nested = root.path().join("dossier");
        fs::create_dir(&nested).expect("sous-dossier");
        fs::write(nested.join("a.bin"), vec![b'a'; 4]).expect("a");
        std::os::unix::fs::symlink(root.path().join("gros.bin"), nested.join("lien"))
            .expect("lien");
        let link_len = fs::symlink_metadata(nested.join("lien"))
            .expect("meta")
            .len();
        let size = unfollowed_byte_size(&nested).expect("mesure");
        assert_eq!(size, ByteSize::from_bytes(4 + link_len));
    }
}
