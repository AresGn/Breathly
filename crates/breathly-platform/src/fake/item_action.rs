use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use crate::item_action::{ActionError, ItemDeleter, ItemTrasher};
use crate::safe_path::PathAnchor;
use crate::trash::TrashItemId;

/// Une action reçue par le faux, avec le nom de l'élément.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FakeAction {
    Trashed(String),
    Deleted(String),
}

#[derive(Default)]
struct State {
    actions: Vec<FakeAction>,
    failures: HashMap<String, ActionError>,
}

/// Retient les actions demandées sans toucher au disque, et échoue sur les éléments choisis par le test.
#[derive(Default)]
pub struct FakeItemActions {
    state: Mutex<State>,
}

impl FakeItemActions {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Toute action sur l'élément nommé `name` échoue avec `error`.
    pub fn fail_on(&self, name: &str, error: ActionError) {
        self.lock().failures.insert(name.to_owned(), error);
    }

    /// Les actions réussies, dans l'ordre.
    #[must_use]
    pub fn actions(&self) -> Vec<FakeAction> {
        self.lock().actions.clone()
    }

    fn record(
        &self,
        item: &PathAnchor,
        action: fn(String) -> FakeAction,
    ) -> Result<usize, ActionError> {
        let name = item.file_name().to_string_lossy().into_owned();
        let mut state = self.lock();
        if let Some(error) = state.failures.get(&name) {
            return Err(*error);
        }
        state.actions.push(action(name));
        Ok(state.actions.len())
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl ItemTrasher for FakeItemActions {
    fn trash(&self, item: &PathAnchor) -> Result<TrashItemId, ActionError> {
        self.record(item, FakeAction::Trashed)
            .map(|number| TrashItemId::new(format!("fake-trash/{number}")))
    }
}

impl ItemDeleter for FakeItemActions {
    fn delete(&self, item: &PathAnchor) -> Result<(), ActionError> {
        self.record(item, FakeAction::Deleted).map(drop)
    }
}
