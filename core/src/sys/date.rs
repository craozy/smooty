//! Fechas sin dependencias: la del día, para las copias, y el día del año, para el sol.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::sys::cmd;

/// Segundos de un día.
const DAY: u64 = 86_400;

/// Días de un ciclo del calendario gregoriano (400 años).
const ERA: i64 = 146_097;

/// Días entre el 1 de marzo del año 0 y el 1 de enero de 1970.
const EPOCH: i64 = 719_468;

/// La fecha (año, mes, día) que está `days` días después del 1 de enero de 1970.
/// Cuenta los años desde marzo, así el día bisiesto queda al final.
pub fn civil(days: i64) -> (i32, u32, u32) {
    let z = days + EPOCH;
    let era = z.div_euclid(ERA);
    let day_of_era = z.rem_euclid(ERA);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    // Mes contado desde marzo (0) hasta febrero (11).
    let month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year as i32, month as u32, day as u32)
}

/// Los días desde el 1 de enero de 1970 hasta la fecha: lo inverso de [`civil`].
fn days_from_civil(year: i32, month: u32, day: u32) -> i64 {
    let year = i64::from(year) - i64::from(month <= 2);
    let era = year.div_euclid(400);
    let year_of_era = year.rem_euclid(400);
    let month = i64::from(month);
    let from_march = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * from_march + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * ERA + day_of_era - EPOCH
}

/// El día del año (1 a 366), en UTC, del momento `secs` (segundos desde 1970).
pub fn day_of_year(secs: u64) -> u32 {
    let days = (secs / DAY) as i64;
    let (year, _, _) = civil(days);
    (days - days_from_civil(year, 1, 1) + 1) as u32
}

/// La fecha de hoy (`AAAA-MM-DD`) en la hora local, con `date +%F`; si no anda en
/// 1 s, la de UTC.
pub fn today() -> String {
    local_today().unwrap_or_else(utc_today)
}

/// La fecha de hoy (`AAAA-MM-DD`) en la hora local, con `date +%F`, si anda en 1 s.
pub fn local_today() -> Option<String> {
    cmd::run("date", &["+%F"], Duration::from_secs(1))
        .ok()
        .map(|out| out.trim().to_string())
        .filter(|date| is_date(date))
}

/// La fecha de hoy (`AAAA-MM-DD`) en UTC.
pub fn utc_today() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let (year, month, day) = civil((secs / DAY) as i64);
    format!("{year:04}-{month:02}-{day:02}")
}

/// Si `s` tiene la forma `AAAA-MM-DD`.
fn is_date(s: &str) -> bool {
    s.len() == 10
        && s.char_indices().all(|(i, c)| match i {
            4 | 7 => c == '-',
            _ => c.is_ascii_digit(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_known_days() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(20810), (2026, 12, 23));
        assert_eq!(civil(-1), (1969, 12, 31));
        assert_eq!(civil(11016), (2000, 2, 29));
    }

    #[test]
    fn day_of_year_known() {
        assert_eq!(day_of_year(1797984000), 357);
        assert_eq!(day_of_year(0), 1);
        // 2024 es bisiesto: el 31 de diciembre es el 366.
        assert_eq!(day_of_year(1735603200), 366);
    }

    #[test]
    fn days_from_civil_inverts_civil() {
        for days in [-800_000, -1, 0, 59, 11016, 20810, 2_000_000] {
            let (y, m, d) = civil(days);
            assert_eq!(days_from_civil(y, m, d), days);
        }
        assert_eq!(utc_today().len(), 10);
        assert!(is_date("2026-12-23"));
        assert!(!is_date("23/12/2026"));
    }

    #[test]
    fn today_is_a_date() {
        let today = today();
        let parts: Vec<&str> = today.split('-').collect();
        assert_eq!(parts.iter().map(|p| p.len()).collect::<Vec<_>>(), [4, 2, 2]);
        assert!(
            today.chars().all(|c| c.is_ascii_digit() || c == '-'),
            "{today}"
        );
    }
}
