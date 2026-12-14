//! Nettoyage : simulation et jeton de confirmation à usage unique (ticket #76), aperçu et vidage de la
//! corbeille (ticket #89). L'exécuteur, les destinations et l'arrêt demandé arrivent avec leurs tickets.

mod destination;
mod error;
mod history_format;
mod plan;
mod purge;
mod purge_history;
mod purge_store;
mod simulate;
mod token;
mod token_store;

pub use destination::Destination;
pub use error::CleanError;
pub use plan::{ItemId, PlannedItem, SelectedItem};
pub use purge::{
    ListedTrashItem, PreviewPurge, PurgeOutcome, PurgePreview, PurgeRequest, preview_purge,
    purge_listed,
};
pub use purge_history::PurgeHistory;
pub use purge_store::{PurgeItemId, PurgeStore, PurgeToken};
pub use simulate::{
    Foreseen, Reason, SimulatedItem, Simulation, SimulationReport, SimulationRequest, foresee,
    simulate,
};
pub use token::{CONFIRMATION_TTL, ConfirmationStore, ConfirmationToken, Issued};
