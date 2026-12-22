//! Résumé d'un nettoyage : l'état de l'opération et celui de chaque élément (design 0001 §2, US-036).
//!
//! Les chiffres se calculent à partir des éléments : ils ne peuvent pas s'en écarter, même après un arrêt brutal.

use breathly_platform::ByteSize;

use super::destination::Destination;
use super::plan::{ItemId, PlannedItem};
use super::reason::Reason;

/// État de l'opération. Tous sont terminaux, sauf `Running`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CleanupState {
    Running,
    Completed,
    /// Tout est traité, avec au moins une erreur ou un élément ignoré.
    CompletedWithErrors,
    /// L'utilisateur a demandé l'arrêt : l'élément en cours s'est terminé, les suivants n'ont pas été touchés.
    Stopped,
    /// L'historique a cessé d'être inscriptible : plus rien n'est supprimé.
    Aborted,
}

/// Déroulement d'un élément : `Waiting`, puis `Acting`, puis l'un des quatre autres.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemState {
    Waiting,
    Acting,
    Done {
        destination: Destination,
        size: ByteSize,
    },
    /// Suppression définitive interrompue : `freed` octets sont perdus, le reste est en place.
    Partial {
        freed: ByteSize,
        reason: Reason,
    },
    Skipped(Reason),
    Failed(Reason),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemReport {
    pub id: ItemId,
    pub state: ItemState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanupReport {
    state: CleanupState,
    items: Vec<ItemReport>,
}

impl CleanupReport {
    pub(super) fn waiting(plan: &[PlannedItem]) -> Self {
        let items = plan
            .iter()
            .map(|item| ItemReport {
                id: item.id().clone(),
                state: ItemState::Waiting,
            })
            .collect();
        Self {
            state: CleanupState::Running,
            items,
        }
    }

    #[must_use]
    pub const fn state(&self) -> CleanupState {
        self.state
    }

    /// Les éléments, dans l'ordre du plan.
    #[must_use]
    pub fn items(&self) -> &[ItemReport] {
        &self.items
    }

    /// Nombre d'éléments traités : supprimés, en partie ou non, ignorés ou en erreur.
    #[must_use]
    pub fn processed(&self) -> usize {
        self.items
            .iter()
            .filter(|item| is_settled(item.state))
            .count()
    }

    /// Nombre d'éléments que l'arrêt a laissés à leur place, sans les examiner.
    #[must_use]
    pub fn untouched(&self) -> usize {
        self.items.len() - self.processed()
    }

    /// Octets envoyés à la corbeille : ils ne sont pas encore libérés (ADR 0005).
    #[must_use]
    pub fn trashed(&self) -> ByteSize {
        self.total(Destination::Trash)
    }

    /// Octets réellement libérés maintenant (ADR 0005), y compris par une suppression interrompue.
    #[must_use]
    pub fn freed_now(&self) -> ByteSize {
        self.total(Destination::Permanent)
    }

    pub(super) fn set(&mut self, index: usize, state: ItemState) {
        if let Some(item) = self.items.get_mut(index) {
            item.state = state;
        }
    }

    pub(super) const fn abort(&mut self) {
        self.state = CleanupState::Aborted;
    }

    pub(super) const fn stop(&mut self) {
        self.state = CleanupState::Stopped;
    }

    pub(super) fn complete(&mut self) {
        let all_done = self
            .items
            .iter()
            .all(|item| matches!(item.state, ItemState::Done { .. }));
        self.state = if all_done {
            CleanupState::Completed
        } else {
            CleanupState::CompletedWithErrors
        };
    }

    fn total(&self, wanted: Destination) -> ByteSize {
        self.items
            .iter()
            .filter_map(|item| moved(item.state))
            .filter(|(destination, _)| *destination == wanted)
            .map(|(_, size)| size)
            .fold(ByteSize::from_bytes(0), ByteSize::saturating_add)
    }
}

/// Les octets qu'un élément a perdus, et où ils sont allés.
const fn moved(state: ItemState) -> Option<(Destination, ByteSize)> {
    match state {
        ItemState::Done { destination, size } => Some((destination, size)),
        ItemState::Partial { freed, .. } => Some((Destination::Permanent, freed)),
        ItemState::Waiting | ItemState::Acting | ItemState::Skipped(_) | ItemState::Failed(_) => {
            None
        }
    }
}

const fn is_settled(state: ItemState) -> bool {
    match state {
        ItemState::Waiting | ItemState::Acting => false,
        ItemState::Done { .. }
        | ItemState::Partial { .. }
        | ItemState::Skipped(_)
        | ItemState::Failed(_) => true,
    }
}
