//! Aperçu et vidage confirmé de la corbeille (US-037, ADR 0005).
//!
//! L'aperçu ne modifie rien. Le vidage ne détruit que les éléments listés et renvoyés avec le jeton,
//! après une entrée d'historique `pending`. L'espace libéré est la somme des tailles détruites.

use std::collections::BTreeSet;
use std::path::Path;
use std::time::SystemTime;

use breathly_platform::{ByteSize, TrashItem, TrashProvider};

use super::destination::Destination;
use super::error::CleanError;
use super::history_format::{HistoryAction, HistoryNote, HistoryOutcome};
use super::purge_history::{PendingPurge, PurgeHistory};
use super::purge_store::{PurgeItemId, PurgeStore, PurgeToken, SnapshotDraft, SnapshotItem};

/// Ce que l'interface peut montrer : un identifiant opaque, le nom du fichier, sa taille. Jamais le chemin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedTrashItem {
    pub id: PurgeItemId,
    pub name: String,
    pub size: Option<ByteSize>,
}

/// Nombre, taille, liste consultable et jeton lié à cette liste (US-037.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PurgePreview {
    pub token: PurgeToken, // secret-scan: allow — jeton de confirmation, pas un secret
    pub count: u64,
    pub size: ByteSize,
    pub items: Vec<ListedTrashItem>,
}

/// Espace réellement libéré : la somme des tailles détruites, pas l'écart d'espace libre (ADR 0005).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PurgeOutcome {
    pub freed: ByteSize,
    pub count: u64,
    /// `false` si le résultat n'a pas pu remplacer `pending` : l'entrée reste à vérifier.
    pub history_settled: bool,
}

/// Lecture de la corbeille pour l'aperçu.
pub struct PreviewPurge<'a> {
    pub trash: &'a dyn TrashProvider,
    pub store: &'a PurgeStore,
    pub now: SystemTime,
}

/// Vidage des éléments confirmés.
pub struct PurgeRequest<'a> {
    pub trash: &'a dyn TrashProvider,
    pub store: &'a PurgeStore,
    pub history: &'a PurgeHistory,
    pub token: &'a PurgeToken,
    pub item_ids: &'a [PurgeItemId],
    pub now: SystemTime,
}

/// Liste la corbeille et fige cette liste derrière un jeton. Ne modifie rien.
///
/// # Errors
/// [`CleanError`] si la corbeille ne se lit pas, si l'aléa ou l'horloge manquent.
pub fn preview_purge(request: &PreviewPurge<'_>) -> Result<PurgePreview, CleanError> {
    let listed = request
        .trash
        .list()
        .map_err(|error| CleanError::from_trash(&error))?;
    let drafts = listed.into_iter().map(draft_of).collect();
    let (token, items) = request.store.issue(drafts, request.now)?;
    Ok(preview_of(token, &items))
}

/// Purge les éléments à la fois listés par le jeton et confirmés. Sans jeton valide, rien n'est détruit.
///
/// # Errors
/// [`CleanError`] si le jeton est invalide, expiré ou déjà utilisé, si la sélection s'écarte de
/// l'aperçu, si l'historique n'est pas inscriptible, ou si la corbeille refuse. Dans tous ces cas
/// la corbeille reste en l'état (le fournisseur ne détruit rien quand il échoue).
pub fn purge_listed(request: &PurgeRequest<'_>) -> Result<PurgeOutcome, CleanError> {
    let snapshot = request.store.inspect(request.token, request.now)?;
    let selected = select(&snapshot, request.item_ids)?;
    if selected.is_empty() {
        request.store.consume(request.token, request.now)?;
        return Ok(empty_outcome());
    }
    let pending = request
        .history
        .record_pending(&notes_of(&selected), request.now)?;
    consume_then_destroy(request, &pending, &selected)
}

fn consume_then_destroy(
    request: &PurgeRequest<'_>,
    pending: &PendingPurge,
    selected: &[SnapshotItem],
) -> Result<PurgeOutcome, CleanError> {
    if let Err(error) = request.store.consume(request.token, request.now) {
        // L'entrée reste « pending » si cette écriture échoue : le vidage n'a pas commencé.
        let _ = request
            .history
            .record_outcome(pending, HistoryOutcome::Error);
        return Err(error);
    }
    destroy(&Destruction {
        trash: request.trash,
        history: request.history,
        pending,
        selected,
    })
}

fn draft_of(item: TrashItem) -> SnapshotDraft {
    SnapshotDraft {
        trash_id: item.id,
        original_path: item.original_path.clone(),
        size: item.size,
        name: file_name(&item.original_path),
    }
}

fn preview_of(issued: PurgeToken, items: &[SnapshotItem]) -> PurgePreview {
    let listed = items
        .iter()
        .map(|item| ListedTrashItem {
            id: item.id.clone(),
            name: item.name.clone(),
            size: item.size,
        })
        .collect();
    PurgePreview {
        token: issued, // secret-scan: allow — jeton de confirmation, pas un secret
        count: count_of(items.len()),
        size: sum_sizes(items.iter().filter_map(|item| item.size)),
        items: listed,
    }
}

fn select(
    snapshot: &[SnapshotItem],
    wanted: &[PurgeItemId],
) -> Result<Vec<SnapshotItem>, CleanError> {
    let known: BTreeSet<&PurgeItemId> = snapshot.iter().map(|item| &item.id).collect();
    if wanted.iter().any(|id| !known.contains(id)) {
        return Err(CleanError::PurgeMismatch);
    }
    let chosen: BTreeSet<&PurgeItemId> = wanted.iter().collect();
    Ok(snapshot
        .iter()
        .filter(|item| chosen.contains(&item.id))
        .cloned()
        .collect())
}

struct Destruction<'a> {
    trash: &'a dyn TrashProvider,
    history: &'a PurgeHistory,
    pending: &'a PendingPurge,
    selected: &'a [SnapshotItem],
}

fn destroy(job: &Destruction<'_>) -> Result<PurgeOutcome, CleanError> {
    let ids: Vec<_> = job
        .selected
        .iter()
        .map(|item| item.trash_id.clone())
        .collect();
    if let Err(error) = job.trash.purge(&ids) {
        // L'entrée reste « pending » si cette écriture échoue : le vidage n'a pas eu lieu.
        let _ = job
            .history
            .record_outcome(job.pending, HistoryOutcome::Error);
        return Err(CleanError::from_trash(&error));
    }
    let history_settled = job
        .history
        .record_outcome(job.pending, HistoryOutcome::Ok)
        .is_ok();
    Ok(PurgeOutcome {
        freed: sum_sizes(job.selected.iter().filter_map(|item| item.size)),
        count: count_of(job.selected.len()),
        history_settled,
    })
}

fn notes_of(items: &[SnapshotItem]) -> Vec<HistoryNote> {
    items
        .iter()
        .map(|item| HistoryNote {
            action: HistoryAction::PurgeTrash,
            rule: "system-trash".to_owned(),
            path: item.original_path.to_string_lossy().into_owned(),
            size: item.size,
            destination: Some(Destination::Permanent),
            trash_ref: Some(item.trash_id.as_str().to_owned()),
        })
        .collect()
}

fn empty_outcome() -> PurgeOutcome {
    PurgeOutcome {
        freed: ByteSize::from_bytes(0),
        count: 0,
        history_settled: true,
    }
}

fn sum_sizes(sizes: impl IntoIterator<Item = ByteSize>) -> ByteSize {
    sizes
        .into_iter()
        .fold(ByteSize::from_bytes(0), ByteSize::saturating_add)
}

fn count_of(len: usize) -> u64 {
    u64::try_from(len).unwrap_or(u64::MAX)
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .unwrap_or("item")
        .to_owned()
}
