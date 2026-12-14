//! Lignes JSON Lines du vidage : écriture `pending` puis remplacement du résultat (ADR 0003).

use std::time::{SystemTime, UNIX_EPOCH};

use breathly_platform::ByteSize;

use super::error::CleanError;
use super::token::random_token;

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
    pub size: Option<ByteSize>,
}

/// Lignes `pending` à faire passer à leur résultat.
pub(super) struct PendingPurge {
    pub lines: Vec<String>,
}

pub(super) fn pending_line(stamp: &str, note: &PurgeNote) -> Result<String, CleanError> {
    let id = random_token()?;
    Ok(format!(
        "{{\"id\":{},\"v\":1,\"ts\":{},\"action\":\"purge_trash\",\"rule_id\":\"system-trash\",\"path\":{},\"size_bytes\":{},\"destination\":\"permanent\",\"trash_ref\":{},\"outcome\":\"pending\"}}",
        json_string(&id),
        json_string(stamp),
        json_string(&note.path),
        json_size(note.size),
        json_string(&note.trash_ref),
    ))
}

pub(super) fn rewrite(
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

pub(super) fn rfc3339_utc(time: SystemTime) -> Result<String, CleanError> {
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
