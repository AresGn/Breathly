//! Nettoyage : simulation et jeton de confirmation à usage unique (ticket #76), aperçu et vidage de la
//! corbeille (ticket #89), exécuteur (ticket #80), son historique (ticket #81) et la suppression définitive des
//! seuls caches 🟢 (ticket #82). L'utilisateur peut l'arrêter entre deux éléments (ticket #83).

mod actionable;
mod cleanup_history;
mod destination;
mod error;
mod execute;
mod history_file;
mod history_format;
mod history_time;
mod inspect;
mod journal;
mod plan;
mod purge;
mod purge_history;
mod purge_store;
mod reason;
mod report;
mod simulate;
mod token;
mod token_store;

pub use actionable::{CacheItem, ReviewItem};
pub use cleanup_history::CleanupHistory;
pub use destination::Destination;
pub use error::CleanError;
pub use execute::{Cleanup, CleanupPorts};
pub use journal::{CleanupJournal, EntryOutcome, EntryRef, PendingEntry};
pub use plan::{ItemId, PlannedItem, SelectedItem};
pub use purge::{
    ListedTrashItem, PreviewPurge, PurgeOutcome, PurgePreview, PurgeRequest, preview_purge,
    purge_listed,
};
pub use purge_history::PurgeHistory;
pub use purge_store::{PurgeItemId, PurgeStore, PurgeToken};
pub use reason::Reason;
pub use report::{CleanupReport, CleanupState, ItemReport, ItemState};
pub use simulate::{
    Foreseen, SimulatedItem, Simulation, SimulationReport, SimulationRequest, foresee, simulate,
};
pub use token::{CONFIRMATION_TTL, ConfirmationStore, ConfirmationToken, Issued};
