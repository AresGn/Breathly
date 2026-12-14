//! Banc du vidage : faux `TrashProvider` et historique dans un dossier temporaire.

use std::path::Path;
use std::time::SystemTime;

use breathly_disk::{
    CleanError, ListedTrashItem, PreviewPurge, PurgeHistory, PurgeItemId, PurgeOutcome,
    PurgePreview, PurgeRequest, PurgeStore, preview_purge, purge_listed,
};
use breathly_platform::fake::MemoryTrash;
use breathly_platform::{ByteSize, PlatformError, TrashProvider};

pub const NOW: SystemTime = SystemTime::UNIX_EPOCH;
pub const REPORT: &str = "/fake/home/rapport.odt";
pub const PHOTO: &str = "/fake/home/photo.jpg";
pub const FOREIGN: &str = "/fake/home/etranger.txt";

pub fn trash_with(files: &[(&str, u64)]) -> Result<MemoryTrash, PlatformError> {
    let trash = MemoryTrash::new();
    for (path, size) in files {
        trash.add_file(*path, ByteSize::from_bytes(*size));
        trash.send(Path::new(path))?;
    }
    Ok(trash)
}

pub fn preview(trash: &MemoryTrash, store: &PurgeStore) -> Result<PurgePreview, CleanError> {
    preview_purge(&PreviewPurge {
        trash,
        store,
        now: NOW,
    })
}

pub struct Trial<'a> {
    pub trash: &'a MemoryTrash,
    pub store: &'a PurgeStore,
    pub history: &'a PurgeHistory,
    pub preview: &'a PurgePreview,
}

impl Trial<'_> {
    pub fn purge(&self, ids: &[PurgeItemId]) -> Result<PurgeOutcome, CleanError> {
        purge_listed(&PurgeRequest {
            trash: self.trash,
            store: self.store,
            history: self.history,
            token: &self.preview.token,
            item_ids: ids,
            now: NOW,
        })
    }
}

pub fn history_in(dir: &Path) -> PurgeHistory {
    PurgeHistory::new(dir.join("history.jsonl"))
}

pub fn ids_of(preview: &PurgePreview) -> Vec<PurgeItemId> {
    preview.items.iter().map(|item| item.id.clone()).collect()
}

pub fn by_name<'a>(preview: &'a PurgePreview, name: &str) -> Option<&'a ListedTrashItem> {
    preview.items.iter().find(|item| item.name == name)
}
