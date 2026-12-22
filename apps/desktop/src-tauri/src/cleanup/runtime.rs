//! Ce que les commandes de nettoyage partagent : les jetons, les adapters et le résumé de chaque nettoyage.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use breathly_disk::{
    CONFIRMATION_TTL, CleanError, Cleanup, CleanupHistory, ConfirmationStore, ConfirmationToken,
};
use breathly_platform::{
    Clock, ItemDeleter, ItemTrasher, OpenFileInspector, StandardPaths, SystemClock,
    SystemItemDeleter, SystemItemTrasher, SystemOpenFiles, SystemStandardPaths, SystemTrash,
    TrashProvider,
};

use super::dto::CleanupSummary;
use crate::error::AppError;
use crate::tasks::{TaskId, unknown_id};

/// Un nettoyage que son fil et la lecture du résultat partagent. Le fil garde le verrou pendant tout le nettoyage ;
/// après une panique, le résumé reste lisible et dit ce qui a été fait.
pub(super) type SharedCleanup = Arc<Mutex<Cleanup>>;

pub(super) fn lock(cleanup: &Mutex<Cleanup>) -> MutexGuard<'_, Cleanup> {
    cleanup.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Où le nettoyage travaille. Les tests fournissent un dossier temporaire et une fausse corbeille.
pub struct CleanupPlaces {
    pub paths: Arc<dyn StandardPaths>,
    pub open_files: Arc<dyn OpenFileInspector>,
    pub trash: Arc<dyn TrashProvider>,
    /// Dossier d'état : historique et quarantaine.
    pub state_dir: PathBuf,
}

/// Les adapters d'un nettoyage, prêts à passer sur son fil.
#[derive(Clone)]
pub(super) struct CleanupTools {
    pub paths: Arc<dyn StandardPaths>,
    pub open_files: Arc<dyn OpenFileInspector>,
    pub history: Arc<CleanupHistory>,
    pub trasher: Arc<dyn ItemTrasher>,
    pub deleter: Arc<dyn ItemDeleter>,
}

/// État des commandes de nettoyage, unique pour l'application.
pub struct CleanupRuntime {
    confirmations: ConfirmationStore,
    clock: Arc<dyn Clock>,
    /// Absent si l'OS ne donne pas de dossier d'état : sans historique, aucun nettoyage n'est possible.
    tools: Option<CleanupTools>,
    cleanups: Mutex<HashMap<TaskId, SharedCleanup>>,
}

impl CleanupRuntime {
    #[must_use]
    pub fn new(places: CleanupPlaces) -> Self {
        let clock: Arc<dyn Clock> = Arc::new(SystemClock);
        let history = CleanupHistory::new(places.state_dir.join("history.jsonl"), clock.clone());
        Self {
            tools: Some(CleanupTools {
                paths: places.paths,
                open_files: places.open_files,
                history: Arc::new(history),
                trasher: Arc::new(SystemItemTrasher::new(places.trash, &places.state_dir)),
                deleter: Arc::new(SystemItemDeleter),
            }),
            clock,
            ..Self::closed()
        }
    }

    /// Aucun nettoyage possible : les tests d'inventaire n'agissent sur rien.
    #[must_use]
    pub fn closed() -> Self {
        Self {
            confirmations: ConfirmationStore::new(CONFIRMATION_TTL),
            clock: Arc::new(SystemClock),
            tools: None,
            cleanups: Mutex::new(HashMap::new()),
        }
    }

    /// Dossiers, corbeille et historique du système.
    #[must_use]
    pub fn system() -> Self {
        let paths = SystemStandardPaths::new();
        match paths.state_dir() {
            Ok(state_dir) => Self::new(CleanupPlaces {
                paths: Arc::new(paths),
                open_files: Arc::new(SystemOpenFiles::new()),
                trash: Arc::new(SystemTrash),
                state_dir,
            }),
            Err(_no_path_in_logs) => {
                tracing::error!(code = "clean.state_dir_unavailable");
                Self::closed()
            }
        }
    }

    /// Les jetons émis par la simulation (SEC3). `simulate_cleanup` (ticket #87) écrit ici.
    #[must_use]
    pub const fn confirmations(&self) -> &ConfirmationStore {
        &self.confirmations
    }

    pub(super) fn tools(&self) -> Result<CleanupTools, AppError> {
        self.tools
            .clone()
            .ok_or_else(|| CleanError::HistoryUnwritable.into())
    }

    /// Consomme le jeton et range le nettoyage sous l'identifiant de sa tâche.
    pub(super) fn confirm(
        &self,
        id: TaskId,
        token: &ConfirmationToken,
    ) -> Result<SharedCleanup, AppError> {
        let plan = self.confirmations.consume(token, self.clock.now())?;
        let cleanup = Arc::new(Mutex::new(Cleanup::new(plan)));
        self.cleanups().insert(id, Arc::clone(&cleanup));
        Ok(cleanup)
    }

    /// # Errors
    /// `tasks.unknown_id` si cette tâche n'est pas un nettoyage.
    pub(super) fn find(&self, id: TaskId) -> Result<SharedCleanup, AppError> {
        self.cleanups()
            .get(&id)
            .cloned()
            .ok_or_else(|| unknown_id(id))
    }

    /// # Errors
    /// `tasks.unknown_id` si cette tâche n'est pas un nettoyage.
    pub(crate) fn summary(&self, id: TaskId) -> Result<CleanupSummary, AppError> {
        let cleanup = self.find(id)?;
        let summary = CleanupSummary::from(lock(&cleanup).report());
        Ok(summary)
    }

    fn cleanups(&self) -> MutexGuard<'_, HashMap<TaskId, SharedCleanup>> {
        self.cleanups.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
