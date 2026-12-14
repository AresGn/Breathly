//! Commandes `preview_purge_trash` et `purge_trash` (US-037, ADR 0013).
//!
//! Elles ne portent aucune règle : le cœur décide. L'interface envoie des identifiants et un jeton, jamais un chemin.

mod dto;

use std::path::Path;
use std::sync::Arc;
use std::time::SystemTime;

use breathly_disk::{
    CleanError, PreviewPurge, PurgeHistory, PurgeItemId, PurgeRequest, PurgeStore, PurgeToken,
    preview_purge, purge_listed,
};
use breathly_platform::{
    PlatformError, StandardPaths, SystemStandardPaths, SystemTrash, TrashItemId, TrashProvider,
};
use tauri::State;

use crate::error::{AppError, ErrorCode};

pub(crate) use dto::{PurgeListItem, PurgePreviewDto, PurgeResultDto};

/// Corbeille, jeton et fichier d'historique branchés sur les commandes.
pub struct PurgeRuntime {
    trash: Arc<dyn TrashProvider>,
    store: PurgeStore,
    history: Option<std::path::PathBuf>,
}

impl PurgeRuntime {
    /// `history` est le fichier JSON Lines (ADR 0003). Les tests passent un dossier temporaire.
    #[must_use]
    pub fn new(trash: Arc<dyn TrashProvider>, history: std::path::PathBuf) -> Self {
        Self {
            trash,
            store: PurgeStore::with_default_ttl(),
            history: Some(history),
        }
    }

    /// Corbeille vide en mémoire : les tests d'inventaire n'ouvrent pas la vraie corbeille.
    #[must_use]
    pub fn closed() -> Self {
        Self::new(
            Arc::new(ClosedTrash),
            std::env::temp_dir().join("breathly-closed-history.jsonl"),
        )
    }

    /// Corbeille du système et historique dans le dossier d'état.
    #[must_use]
    pub fn system() -> Self {
        let history = SystemStandardPaths::new()
            .state_dir()
            .ok()
            .map(|dir| dir.join("history.jsonl"));
        Self {
            trash: Arc::new(SystemTrash),
            store: PurgeStore::with_default_ttl(),
            history,
        }
    }

    fn history(&self) -> Result<PurgeHistory, CleanError> {
        self.history
            .as_ref()
            .map(|path| PurgeHistory::new(path.clone()))
            .ok_or(CleanError::HistoryUnwritable)
    }
}

struct ClosedTrash;

impl TrashProvider for ClosedTrash {
    fn send(&self, _path: &Path) -> Result<TrashItemId, PlatformError> {
        Err(PlatformError::TrashUnavailable)
    }

    fn list(&self) -> Result<Vec<breathly_platform::TrashItem>, PlatformError> {
        Ok(Vec::new())
    }

    fn restore(&self, _items: &[TrashItemId]) -> Result<(), PlatformError> {
        Err(PlatformError::TrashUnavailable)
    }

    fn purge(&self, items: &[TrashItemId]) -> Result<(), PlatformError> {
        match items.first() {
            Some(item) => Err(PlatformError::TrashItemNotFound { item: item.clone() }),
            None => Ok(()),
        }
    }
}

/// Liste la corbeille sans rien modifier et rend le jeton de confirmation.
///
/// # Errors
/// Erreur typée si la corbeille ne se lit pas ou si le jeton ne peut pas être émis.
#[tauri::command(async)]
#[allow(
    clippy::needless_pass_by_value,
    reason = "la macro #[tauri::command] extrait State par valeur"
)]
pub(crate) fn preview_purge_trash(
    state: State<'_, PurgeRuntime>,
) -> Result<PurgePreviewDto, AppError> {
    let preview = preview_purge(&PreviewPurge {
        trash: state.trash.as_ref(),
        store: &state.store,
        now: SystemTime::now(),
    })
    .map_err(to_app)?;
    Ok(preview_dto(preview))
}

/// Purge les éléments listés si le jeton est celui de l'aperçu. Sinon, rien n'est détruit.
///
/// # Errors
/// Erreur typée si le jeton est invalide, si la sélection s'écarte de l'aperçu, si l'historique
/// n'est pas inscriptible, ou si la corbeille refuse.
#[tauri::command(async)]
#[allow(
    clippy::needless_pass_by_value,
    reason = "la macro #[tauri::command] extrait State par valeur"
)]
pub(crate) fn purge_trash(
    state: State<'_, PurgeRuntime>,
    items: Vec<String>,
    token: String,
) -> Result<PurgeResultDto, AppError> {
    let token = PurgeToken::parse(&token).map_err(to_app)?;
    let item_ids = parse_ids(&items)?;
    let history = state.history().map_err(to_app)?;
    let outcome = purge_listed(&PurgeRequest {
        trash: state.trash.as_ref(),
        store: &state.store,
        history: &history,
        token: &token,
        item_ids: &item_ids,
        now: SystemTime::now(),
    })
    .map_err(to_app)?;
    if !outcome.history_settled {
        tracing::warn!(code = "history.outcome_unwritten");
    }
    Ok(PurgeResultDto {
        freed_bytes: outcome.freed.bytes(),
        count: outcome.count,
    })
}

fn parse_ids(items: &[String]) -> Result<Vec<PurgeItemId>, AppError> {
    items
        .iter()
        .map(|item| PurgeItemId::parse(item).map_err(to_app))
        .collect()
}

fn preview_dto(preview: breathly_disk::PurgePreview) -> PurgePreviewDto {
    let issued = preview.token.as_str().to_owned();
    PurgePreviewDto {
        count: preview.count,
        size_bytes: preview.size.bytes(),
        token: issued,
        items: preview
            .items
            .into_iter()
            .map(|item| PurgeListItem {
                id: item.id.as_str().to_owned(),
                name: item.name,
                size_bytes: item.size.map(breathly_platform::ByteSize::bytes),
            })
            .collect(),
    }
}

fn to_app(error: CleanError) -> AppError {
    AppError::from_code(code_of(error), std::collections::BTreeMap::new())
}

fn code_of(error: CleanError) -> ErrorCode {
    match error {
        CleanError::TokenInvalid => ErrorCode::CleanTokenInvalid,
        CleanError::TokenExpired => ErrorCode::CleanTokenExpired,
        CleanError::TokenUsed => ErrorCode::CleanTokenUsed,
        CleanError::EmptySelection => ErrorCode::CleanEmptySelection,
        CleanError::EntropyUnavailable => ErrorCode::CleanEntropyUnavailable,
        CleanError::ClockRange => ErrorCode::CleanClockRange,
        CleanError::PurgeMismatch => ErrorCode::CleanPurgeMismatch,
        CleanError::TrashUnavailable => ErrorCode::CleanTrashUnavailable,
        CleanError::TrashItemMissing => ErrorCode::CleanTrashItemMissing,
        CleanError::HistoryUnwritable => ErrorCode::CleanHistoryUnwritable,
    }
}
