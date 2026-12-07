//! Jeton du vidage, lié à la liste de l'aperçu, à usage unique (SEC3, US-037).

use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use breathly_platform::{ByteSize, TrashItemId};

use super::error::CleanError;
use super::token::{CONFIRMATION_TTL, random_token};

const USED_LIMIT: usize = 64;

/// Identifiant opaque d'un élément listé. Ce n'est pas un chemin (SEC3).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PurgeItemId(String);

impl PurgeItemId {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Reprend un identifiant émis par l'aperçu.
    ///
    /// # Errors
    /// `PurgeMismatch` si la forme n'est pas celle d'un identifiant émis ici (un chemin, par exemple).
    pub fn parse(raw: &str) -> Result<Self, CleanError> {
        let Some(number) = raw.strip_prefix("p-") else {
            return Err(CleanError::PurgeMismatch);
        };
        let digits = !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit());
        if digits && !number.starts_with('0') {
            Ok(Self(raw.to_owned()))
        } else {
            Err(CleanError::PurgeMismatch)
        }
    }
}

impl fmt::Debug for PurgeItemId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("PurgeItemId(..)")
    }
}

/// Jeton opaque du vidage. Son `Debug` ne montre pas la valeur.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct PurgeToken(String);

impl PurgeToken {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Reprend un jeton reçu de l'interface.
    ///
    /// # Errors
    /// `TokenInvalid` si la forme n'est pas celle d'un jeton émis ici.
    pub fn parse(raw: &str) -> Result<Self, CleanError> {
        let hex = raw.len() == 32 && raw.bytes().all(|byte| byte.is_ascii_hexdigit());
        if hex {
            Ok(Self(raw.to_owned()))
        } else {
            Err(CleanError::TokenInvalid)
        }
    }
}

impl fmt::Debug for PurgeToken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("PurgeToken(..)")
    }
}

/// Élément de la corbeille, avant qu'on lui donne un identifiant d'aperçu.
pub(super) struct SnapshotDraft {
    pub trash_id: TrashItemId,
    pub original_path: PathBuf,
    pub size: ByteSize,
    pub name: String,
}

#[derive(Clone)]
pub(super) struct SnapshotItem {
    pub id: PurgeItemId,
    pub trash_id: TrashItemId,
    pub original_path: PathBuf,
    pub size: ByteSize,
    pub name: String,
}

impl fmt::Debug for SnapshotItem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SnapshotItem")
            .field("id", &self.id)
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

struct Grant {
    items: Vec<SnapshotItem>,
    expires_at: SystemTime,
}

struct State {
    next_item: u64,
    live: HashMap<PurgeToken, Grant>,
    used: VecDeque<PurgeToken>,
}

/// Conserve les listes confirmables du vidage. Distinct du jeton de nettoyage (TS-04).
pub struct PurgeStore {
    ttl: Duration,
    state: Mutex<State>,
}

impl PurgeStore {
    #[must_use]
    pub fn new(ttl: Duration) -> Self {
        Self {
            ttl,
            state: Mutex::new(State {
                next_item: 1,
                live: HashMap::new(),
                used: VecDeque::new(),
            }),
        }
    }

    /// Même durée que la confirmation du nettoyage.
    #[must_use]
    pub fn with_default_ttl() -> Self {
        Self::new(CONFIRMATION_TTL)
    }

    /// Fige `items`, y compris une corbeille vide, et rend un jeton à usage unique.
    ///
    /// # Errors
    /// `EntropyUnavailable` si l'aléa manque, `ClockRange` si l'échéance ne peut pas être calculée.
    pub(super) fn issue(
        &self,
        items: Vec<SnapshotDraft>,
        now: SystemTime,
    ) -> Result<(PurgeToken, Vec<SnapshotItem>), CleanError> {
        let token = PurgeToken(random_token()?);
        let expires_at = now.checked_add(self.ttl).ok_or(CleanError::ClockRange)?;
        let mut state = self.lock();
        let listed = assign_ids(&mut state, items);
        state.live.insert(
            token.clone(),
            Grant {
                items: listed.clone(),
                expires_at,
            },
        );
        Ok((token, listed))
    }

    /// Consomme le jeton et rend sa liste. Un second appel est refusé.
    ///
    /// # Errors
    /// `TokenInvalid`, `TokenExpired` ou `TokenUsed`. Rien n'est modifié sur le disque.
    pub(super) fn consume(
        &self,
        token: &PurgeToken,
        now: SystemTime,
    ) -> Result<Vec<SnapshotItem>, CleanError> {
        let mut state = self.lock();
        if state.used.contains(token) {
            return Err(CleanError::TokenUsed);
        }
        let Some(grant) = state.live.remove(token) else {
            return Err(CleanError::TokenInvalid);
        };
        remember_used(&mut state, token.clone());
        if now >= grant.expires_at {
            return Err(CleanError::TokenExpired);
        }
        Ok(grant.items)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

fn assign_ids(state: &mut State, items: Vec<SnapshotDraft>) -> Vec<SnapshotItem> {
    items
        .into_iter()
        .map(|item| {
            let id = PurgeItemId(format!("p-{}", state.next_item));
            state.next_item += 1;
            SnapshotItem {
                id,
                trash_id: item.trash_id,
                original_path: item.original_path,
                size: item.size,
                name: item.name,
            }
        })
        .collect()
}

fn remember_used(state: &mut State, spent: PurgeToken) {
    if state.used.len() == USED_LIMIT {
        state.used.pop_front();
    }
    state.used.push_back(spent);
}
