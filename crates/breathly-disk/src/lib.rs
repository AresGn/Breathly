//! Modules `disk-scan` et `disk-clean` : analyse du disque, simulation, nettoyage, garde-fous et historique (design 0001 et 0002).
//!
//! Crate créé pour la V0.1 (ADR 0010). Pour l'instant : les garde-fous (`guardrails`, ticket #72), la simulation avec
//! son jeton (`cleanup`, ticket #76), l'exécuteur du nettoyage (ticket #80) et le vidage confirmé de la corbeille (ticket #89).

mod cleanup;
mod guardrails;
mod scan;

pub use cleanup::{
    CONFIRMATION_TTL, CacheItem, CleanError, Cleanup, CleanupHistory, CleanupJournal, CleanupPorts,
    CleanupReport, CleanupState, ConfirmationStore, ConfirmationToken, Destination, EntryOutcome,
    EntryRef, Foreseen, Issued, ItemId, ItemReport, ItemState, ListedTrashItem, PendingEntry,
    PlannedItem, PreviewPurge, PurgeHistory, PurgeItemId, PurgeOutcome, PurgePreview, PurgeRequest,
    PurgeStore, PurgeToken, Reason, ReviewItem, SelectedItem, SimulatedItem, Simulation,
    SimulationReport, SimulationRequest, foresee, preview_purge, purge_listed, simulate,
};
pub use guardrails::{Candidate, Guardrails, Refusal, VerifiedItem};
pub use scan::{TrashElement, trash_element};
