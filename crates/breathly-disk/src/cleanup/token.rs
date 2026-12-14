//! Jeton de confirmation lié à un plan, à usage unique et expirant (SEC3, TS-04).

use std::fmt;
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use breathly_platform::fill_random;

use super::error::CleanError;
use super::plan::{ItemId, PlannedItem, SelectedItem};
use super::token_store::{NewGrant, TokenMap};

/// Durée de validité d'une confirmation. Valeur de départ : le temps d'un écran de confirmation.
pub const CONFIRMATION_TTL: Duration = Duration::from_mins(15);

/// Jeton opaque. Son `Debug` ne montre pas la valeur.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct ConfirmationToken(String);

impl ConfirmationToken {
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

impl fmt::Debug for ConfirmationToken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ConfirmationToken(..)")
    }
}

/// Ce que `issue` rend : le jeton et les identifiants des éléments figés.
#[derive(Debug)]
pub struct Issued {
    pub confirmation: ConfirmationToken,
    pub ids: Vec<ItemId>,
}

struct State {
    next_item: u64,
    grants: TokenMap<ConfirmationToken, Vec<PlannedItem>>,
}

/// Conserve les plans confirmables. `issue` est le point que la simulation appellera.
pub struct ConfirmationStore {
    ttl: Duration,
    state: Mutex<State>,
}

impl ConfirmationStore {
    #[must_use]
    pub fn new(ttl: Duration) -> Self {
        Self {
            ttl,
            state: Mutex::new(State {
                next_item: 1,
                grants: TokenMap::new(),
            }),
        }
    }

    /// Fige `items` et rend un jeton à usage unique, avec l'identifiant donné à chaque élément (dans l'ordre).
    ///
    /// # Errors
    /// `EmptySelection` si la liste est vide, `EntropyUnavailable` si l'aléa manque, `ClockRange` si
    /// l'échéance ne peut pas être calculée.
    pub fn issue(&self, items: Vec<SelectedItem>, now: SystemTime) -> Result<Issued, CleanError> {
        if items.is_empty() {
            return Err(CleanError::EmptySelection);
        }
        let token = ConfirmationToken(random_token()?);
        let expires_at = now.checked_add(self.ttl).ok_or(CleanError::ClockRange)?;
        let mut state = self.lock();
        let plan = plan_of(&mut state, items);
        let ids = plan.iter().map(|item| item.id().clone()).collect();
        state.grants.insert(NewGrant {
            key: token.clone(),
            value: plan,
            expires_at,
        });
        Ok(Issued {
            confirmation: token,
            ids,
        })
    }

    /// Consomme le jeton et rend son plan. Un second appel est refusé.
    ///
    /// # Errors
    /// `TokenInvalid`, `TokenExpired` ou `TokenUsed`. Rien n'est modifié sur le disque.
    pub fn consume(
        &self,
        token: &ConfirmationToken,
        now: SystemTime,
    ) -> Result<Vec<PlannedItem>, CleanError> {
        self.lock().grants.consume(token, now)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

fn plan_of(state: &mut State, items: Vec<SelectedItem>) -> Vec<PlannedItem> {
    items
        .into_iter()
        .map(|item| {
            let id = ItemId::issued(state.next_item);
            state.next_item += 1;
            PlannedItem::new(id, item)
        })
        .collect()
}

pub(super) fn random_token() -> Result<String, CleanError> {
    let mut bytes = [0_u8; 16];
    fill_random(&mut bytes).map_err(|_| CleanError::EntropyUnavailable)?;
    let mut token = String::with_capacity(32);
    for byte in bytes {
        token.push(hex_digit(byte >> 4));
        token.push(hex_digit(byte & 0x0f));
    }
    Ok(token)
}

fn hex_digit(value: u8) -> char {
    char::from(b"0123456789abcdef"[usize::from(value)])
}
