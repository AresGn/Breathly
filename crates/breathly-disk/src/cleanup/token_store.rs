//! Magasin de jetons à usage unique : le mécanisme, pas les types métier (TS-04).

use std::collections::{HashMap, VecDeque};
use std::hash::Hash;
use std::time::SystemTime;

use super::error::CleanError;

const USED_LIMIT: usize = 64;

struct Grant<V> {
    value: V,
    expires_at: SystemTime,
}

pub(super) struct NewGrant<K, V> {
    pub key: K,
    pub value: V,
    pub expires_at: SystemTime,
}

pub(super) struct TokenMap<K, V> {
    live: HashMap<K, Grant<V>>,
    used: VecDeque<K>,
}

impl<K, V> TokenMap<K, V>
where
    K: Clone + Eq + Hash,
{
    pub(super) fn new() -> Self {
        Self {
            live: HashMap::new(),
            used: VecDeque::new(),
        }
    }

    pub(super) fn insert(&mut self, grant: NewGrant<K, V>) {
        self.live.insert(
            grant.key,
            Grant {
                value: grant.value,
                expires_at: grant.expires_at,
            },
        );
    }

    /// Lit le jeton sans le consommer. Un jeton expiré reste utilisable jusqu'à [`Self::consume`].
    pub(super) fn inspect(&self, key: &K, now: SystemTime) -> Result<&V, CleanError> {
        if self.used.contains(key) {
            return Err(CleanError::TokenUsed);
        }
        let Some(grant) = self.live.get(key) else {
            return Err(CleanError::TokenInvalid);
        };
        if now >= grant.expires_at {
            return Err(CleanError::TokenExpired);
        }
        Ok(&grant.value)
    }

    pub(super) fn consume(&mut self, key: &K, now: SystemTime) -> Result<V, CleanError> {
        if self.used.contains(key) {
            return Err(CleanError::TokenUsed);
        }
        let Some(grant) = self.live.remove(key) else {
            return Err(CleanError::TokenInvalid);
        };
        remember_used(&mut self.used, key.clone());
        if now >= grant.expires_at {
            return Err(CleanError::TokenExpired);
        }
        Ok(grant.value)
    }
}

fn remember_used<K>(used: &mut VecDeque<K>, spent: K) {
    if used.len() == USED_LIMIT {
        used.pop_front();
    }
    used.push_back(spent);
}
