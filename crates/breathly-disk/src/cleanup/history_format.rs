//! Lignes JSON Lines de l'historique : écriture `pending` puis remplacement du résultat (ADR 0003).

use breathly_platform::ByteSize;

use super::destination::Destination;
use super::error::CleanError;
use super::token::random_token;

/// Action inscrite (ADR 0003, champ `action`).
#[derive(Clone, Copy)]
pub(super) enum HistoryAction {
    Clean,
    PurgeTrash,
}

impl HistoryAction {
    const fn key(self) -> &'static str {
        match self {
            Self::Clean => "clean",
            Self::PurgeTrash => "purge_trash",
        }
    }
}

/// Issue d'une entrée, écrite après l'action (ADR 0003, champ `outcome`).
#[derive(Clone, Copy)]
pub(super) enum HistoryOutcome {
    Ok,
    Partial,
    Skipped,
    Error,
    Uncertain,
}

impl HistoryOutcome {
    const fn key(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Partial => "partial",
            Self::Skipped => "skipped",
            Self::Error => "error",
            Self::Uncertain => "uncertain",
        }
    }
}

/// Ce qu'une entrée inscrit avant l'action.
pub(super) struct HistoryNote {
    pub action: HistoryAction,
    pub rule: String,
    pub path: String,
    pub size: Option<ByteSize>,
    pub destination: Option<Destination>,
    pub trash_ref: Option<String>,
}

pub(super) fn pending_line(stamp: &str, note: &HistoryNote) -> Result<String, CleanError> {
    let id = random_token()?;
    Ok(format!(
        "{{\"id\":{},\"v\":1,\"ts\":{},\"action\":\"{}\",\"rule_id\":{},\"path\":{},\"size_bytes\":{},\"destination\":{},\"trash_ref\":{},\"outcome\":\"pending\"}}",
        json_string(&id),
        json_string(stamp),
        note.action.key(),
        json_string(&note.rule),
        json_string(&note.path),
        json_size(note.size),
        json_destination(note.destination),
        json_option(note.trash_ref.as_deref()),
    ))
}

/// Une ligne `pending` et celle qui la remplace.
pub(super) struct Replacement {
    pub pending: String,
    pub settled: String,
}

/// La même entrée avec son résultat.
pub(super) fn settle(pending: &str, outcome: HistoryOutcome) -> Result<Replacement, CleanError> {
    Ok(Replacement {
        pending: pending.to_owned(),
        settled: with_value(pending, ("\"outcome\":", &json_string(outcome.key())))?,
    })
}

/// La même entrée, envoyée à la corbeille sous cette référence.
pub(super) fn settle_trashed(pending: &str, trash_ref: &str) -> Result<Replacement, CleanError> {
    let mut replacement = settle(pending, HistoryOutcome::Ok)?;
    let reference = json_string(trash_ref);
    replacement.settled = with_value(&replacement.settled, ("\"trash_ref\":", &reference))?;
    Ok(replacement)
}

/// La même entrée, supprimée en partie : `size_bytes` devient ce qui est perdu.
pub(super) fn settle_partial(pending: &str, freed: ByteSize) -> Result<Replacement, CleanError> {
    let mut replacement = settle(pending, HistoryOutcome::Partial)?;
    let size = json_size(Some(freed));
    replacement.settled = with_value(&replacement.settled, ("\"size_bytes\":", &size))?;
    Ok(replacement)
}

/// Remplace chaque ligne `pending`. Une ligne introuvable est un refus : le fichier a été modifié entre-temps.
pub(super) fn rewrite(current: &str, replacements: &[Replacement]) -> Result<String, CleanError> {
    let mut left: Vec<&Replacement> = replacements.iter().collect();
    let mut text = String::with_capacity(current.len());
    for line in current.split_inclusive('\n') {
        let bare = line.trim_end_matches(['\n', '\r']);
        match left.iter().position(|item| item.pending == bare) {
            Some(index) => {
                text.push_str(&left.swap_remove(index).settled);
                text.push('\n');
            }
            None => text.push_str(line),
        }
    }
    if left.is_empty() {
        Ok(text)
    } else {
        Err(CleanError::HistoryUnwritable)
    }
}

/// Remplace la valeur qui suit `key`, dans une ligne écrite par [`pending_line`]. La recherche part de la fin : dans
/// un chemin, les guillemets sont échappés, donc `key` ne peut pas s'y trouver telle quelle.
fn with_value(line: &str, (key, value): (&str, &str)) -> Result<String, CleanError> {
    let start = line.rfind(key).ok_or(CleanError::HistoryUnwritable)? + key.len();
    let end = line[start..]
        .find([',', '}'])
        .ok_or(CleanError::HistoryUnwritable)?
        + start;
    Ok(format!("{}{value}{}", &line[..start], &line[end..]))
}

fn json_destination(destination: Option<Destination>) -> &'static str {
    match destination {
        Some(Destination::Trash) => "\"trash\"",
        Some(Destination::Permanent) => "\"permanent\"",
        None => "null",
    }
}

fn json_option(value: Option<&str>) -> String {
    value.map_or_else(|| String::from("null"), json_string)
}

fn json_size(size: Option<ByteSize>) -> String {
    match size {
        Some(size) => size.bytes().to_string(),
        None => String::from("null"),
    }
}

fn json_string(value: &str) -> String {
    let mut out = String::from("\"");
    for character in value.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            other if other.is_control() => push_unicode_escape(&mut out, u32::from(other)),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

fn push_unicode_escape(out: &mut String, value: u32) {
    const HEX: [u8; 16] = *b"0123456789abcdef";
    out.push_str("\\u");
    for shift in [12, 8, 4, 0] {
        let nibble = usize::try_from((value >> shift) & 0x0f).unwrap_or(0);
        out.push(char::from(HEX[nibble]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hostile_path_cannot_forge_the_outcome_or_the_reference() {
        let path = "/x/\",\"trash_ref\":null,\"outcome\":\"ok\"}\n{".to_owned();
        let line = pending_line(
            "1970-01-01T00:00:00Z",
            &HistoryNote {
                action: HistoryAction::Clean,
                rule: "demo".to_owned(),
                path: path.clone(),
                size: None,
                destination: Some(Destination::Trash),
                trash_ref: None,
            },
        )
        .unwrap();
        assert!(!line.contains('\n'));
        let settled = settle_trashed(&line, "a,b}").unwrap().settled;
        assert!(settled.contains(&json_string(&path)));
        assert!(settled.ends_with("\"trash_ref\":\"a,b}\",\"outcome\":\"ok\"}"));
    }
}
