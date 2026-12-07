//! Historique du vidage : une entrée `pending` avant l'action, puis son résultat (ADR 0003, US-040.5).
//!
//! Le fichier reste local. Un chemin n'est jamais mis dans une erreur ni dans un journal (SEC9).

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use breathly_platform::ByteSize;

use super::error::CleanError;
use super::token::random_token;

const MAX_HISTORY_BYTES: u64 = 1_048_576;

/// Issue d'une entrée de vidage, écrite après l'action.
#[derive(Clone, Copy)]
pub(super) enum HistoryOutcome {
    Ok,
    Error,
}

impl HistoryOutcome {
    const fn key(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Error => "error",
        }
    }
}

pub(super) struct PurgeNote {
    pub path: String,
    pub trash_ref: String,
    pub size: ByteSize,
}

/// Lignes `pending` à faire passer à leur résultat.
pub(super) struct PendingPurge {
    lines: Vec<String>,
}

/// Fichier JSON Lines du vidage (ADR 0003).
pub struct PurgeHistory {
    path: PathBuf,
    gate: Mutex<()>,
}

impl PurgeHistory {
    #[must_use]
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            gate: Mutex::new(()),
        }
    }

    /// Écrit une entrée `pending` par élément. L'échec interdit le vidage (TS-06).
    ///
    /// # Errors
    /// `HistoryUnwritable` si le fichier ne peut pas recevoir les lignes, `ClockRange` si l'heure
    /// n'est pas convertible, `EntropyUnavailable` si l'identifiant ne peut pas être tiré.
    pub(super) fn record_pending(
        &self,
        notes: &[PurgeNote],
        now: SystemTime,
    ) -> Result<PendingPurge, CleanError> {
        let _guard = self.lock();
        let stamp = rfc3339_utc(now)?;
        let mut lines = Vec::with_capacity(notes.len());
        let mut text = String::new();
        for note in notes {
            let line = pending_line(&stamp, note)?;
            text.push_str(&line);
            text.push('\n');
            lines.push(line);
        }
        self.append(&text)?;
        Ok(PendingPurge { lines })
    }

    /// Remplace les entrées `pending` par leur résultat. L'échec les laisse `pending` (ADR 0003).
    ///
    /// # Errors
    /// `HistoryUnwritable` si le fichier ne peut pas être réécrit.
    pub(super) fn record_outcome(
        &self,
        pending: &PendingPurge,
        outcome: HistoryOutcome,
    ) -> Result<(), CleanError> {
        let _guard = self.lock();
        let current = fs::read_to_string(&self.path).map_err(|_| CleanError::HistoryUnwritable)?;
        let updated = rewrite(&current, pending, outcome)?;
        let temp = self.temp_path();
        fs::write(&temp, updated).map_err(|_| CleanError::HistoryUnwritable)?;
        persist(&temp, &self.path)
    }

    fn append(&self, text: &str) -> Result<(), CleanError> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|_| CleanError::HistoryUnwritable)?;
        }
        let extra = u64::try_from(text.len()).map_err(|_| CleanError::HistoryUnwritable)?;
        if file_len(&self.path)?.saturating_add(extra) > MAX_HISTORY_BYTES {
            return Err(CleanError::HistoryUnwritable);
        }
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .map_err(|_| CleanError::HistoryUnwritable)?;
        file.write_all(text.as_bytes())
            .map_err(|_| CleanError::HistoryUnwritable)?;
        file.sync_all().map_err(|_| CleanError::HistoryUnwritable)
    }

    fn temp_path(&self) -> PathBuf {
        let name = self.path.file_name().map_or("history.jsonl", |name| {
            // file_name() ne contient pas de séparateur : le temporaire reste à côté du fichier.
            name.to_str().unwrap_or("history.jsonl")
        });
        let mut temp_name = String::from(name);
        temp_name.push_str(".tmp");
        self.path.with_file_name(temp_name)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, ()> {
        self.gate
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

fn pending_line(stamp: &str, note: &PurgeNote) -> Result<String, CleanError> {
    let id = random_token()?;
    Ok(format!(
        "{{\"id\":{},\"v\":1,\"ts\":{},\"action\":\"purge_trash\",\"rule_id\":\"system-trash\",\"path\":{},\"size_bytes\":{},\"destination\":\"permanent\",\"trash_ref\":{},\"outcome\":\"pending\"}}",
        json_string(&id),
        json_string(stamp),
        json_string(&note.path),
        note.size.bytes(),
        json_string(&note.trash_ref),
    ))
}

fn rewrite(
    current: &str,
    pending: &PendingPurge,
    outcome: HistoryOutcome,
) -> Result<String, CleanError> {
    let mut left: Vec<&str> = pending.lines.iter().map(String::as_str).collect();
    let mut text = String::with_capacity(current.len());
    for line in current.split_inclusive('\n') {
        text.push_str(&rewritten_line(line, &mut left, outcome)?);
    }
    if left.is_empty() {
        Ok(text)
    } else {
        Err(CleanError::HistoryUnwritable)
    }
}

fn rewritten_line(
    line: &str,
    left: &mut Vec<&str>,
    outcome: HistoryOutcome,
) -> Result<String, CleanError> {
    let bare = line.trim_end_matches(['\n', '\r']);
    let Some(index) = left.iter().position(|item| *item == bare) else {
        return Ok(line.to_owned());
    };
    left.swap_remove(index);
    Ok(format!("{}\n", with_outcome(bare, outcome.key())?))
}

fn with_outcome(line: &str, outcome: &str) -> Result<String, CleanError> {
    let marker = "\"outcome\":\"";
    let start = line.rfind(marker).ok_or(CleanError::HistoryUnwritable)? + marker.len();
    let end = line[start..]
        .find('"')
        .ok_or(CleanError::HistoryUnwritable)?
        + start;
    let mut updated = String::with_capacity(line.len() + outcome.len());
    updated.push_str(&line[..start]);
    updated.push_str(outcome);
    updated.push_str(&line[end..]);
    Ok(updated)
}

fn file_len(path: &Path) -> Result<u64, CleanError> {
    match fs::metadata(path) {
        Ok(meta) => Ok(meta.len()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(0),
        Err(_) => Err(CleanError::HistoryUnwritable),
    }
}

fn persist(temp: &Path, dest: &Path) -> Result<(), CleanError> {
    if fs::rename(temp, dest).is_ok() {
        return Ok(());
    }
    if fs::remove_file(dest).is_err() {
        let _ = fs::remove_file(temp);
        return Err(CleanError::HistoryUnwritable);
    }
    if fs::rename(temp, dest).is_ok() {
        return Ok(());
    }
    let bytes = fs::read(temp).map_err(|_| CleanError::HistoryUnwritable)?;
    let wrote = fs::write(dest, bytes);
    let _ = fs::remove_file(temp);
    wrote.map_err(|_| CleanError::HistoryUnwritable)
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

fn rfc3339_utc(time: SystemTime) -> Result<String, CleanError> {
    let seconds = time
        .duration_since(UNIX_EPOCH)
        .map_err(|_| CleanError::ClockRange)?
        .as_secs();
    let (year, month, day) = civil_date(seconds / 86_400)?;
    let clock = seconds % 86_400;
    Ok(format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        clock / 3_600,
        (clock % 3_600) / 60,
        clock % 60
    ))
}

/// Jour civil grégorien depuis l'époque Unix (algorithme de Howard Hinnant).
fn civil_date(days: u64) -> Result<(i64, u32, u32), CleanError> {
    let shifted = i64::try_from(days)
        .map_err(|_| CleanError::ClockRange)?
        .checked_add(719_468)
        .ok_or(CleanError::ClockRange)?;
    let era = shifted.div_euclid(146_097);
    let day_of_era = u64::try_from(shifted - era * 146_097).map_err(|_| CleanError::ClockRange)?;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_part = (5 * day_of_year + 2) / 153;
    let day = u32::try_from(day_of_year - (153 * month_part + 2) / 5 + 1)
        .map_err(|_| CleanError::ClockRange)?;
    let month = u32::try_from(if month_part < 10 {
        month_part + 3
    } else {
        month_part - 9
    })
    .map_err(|_| CleanError::ClockRange)?;
    let year = i64::try_from(year_of_era).map_err(|_| CleanError::ClockRange)? + era * 400;
    let year = if month <= 2 { year + 1 } else { year };
    Ok((year, month, day))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_epoch_and_a_known_instant_are_utc() {
        let epoch = rfc3339_utc(UNIX_EPOCH).unwrap();
        assert_eq!(epoch, "1970-01-01T00:00:00Z");
        let known = UNIX_EPOCH + std::time::Duration::from_secs(1_792_337_401);
        assert_eq!(rfc3339_utc(known).unwrap(), "2026-10-18T15:30:01Z");
    }
}
