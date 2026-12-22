//! Dates de l'historique : UTC, RFC 3339 (ADR 0003).

use std::time::{SystemTime, UNIX_EPOCH};

use super::error::CleanError;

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
