//! Salida y puesta del sol, para la luz cálida "Del atardecer al amanecer".

use std::collections::HashMap;
use std::f64::consts::TAU;
use std::io;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::sys::weather::{geo_url, parse_geo};
use crate::sys::{cmd, date};

/// Cuánto se espera para volver a buscar una ciudad que no se pudo ubicar.
const RETRY: Duration = Duration::from_secs(10 * 60);

/// Margen sobre el `--max-time` de `curl` antes de matarlo.
const TIMEOUT: Duration = Duration::from_secs(12);

/// El ángulo cenital del sol al salir y al ponerse, con la refracción y su radio.
const ZENITH: f64 = 90.833;

/// Cómo es el sol de un día en un lugar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sun {
    /// Salida y puesta, en minutos UTC (0 a 1440).
    Times(f64, f64),
    AlwaysDay,
    AlwaysNight,
}

/// El sol del día `day` del año en esas coordenadas, con las fórmulas de la NOAA.
pub fn times(lat: f64, lon: f64, day: u32) -> Sun {
    // Cuánto va del año, en radianes.
    let year = TAU / 365.0 * (f64::from(day) - 1.0);
    let (s1, c1) = year.sin_cos();
    let (s2, c2) = (2.0 * year).sin_cos();
    let (s3, c3) = (3.0 * year).sin_cos();
    // Ecuación del tiempo, en minutos, y declinación, en radianes.
    let equation =
        229.18 * (0.000075 + 0.001868 * c1 - 0.032077 * s1 - 0.014615 * c2 - 0.040849 * s2);
    let declination = 0.006918 - 0.399912 * c1 + 0.070257 * s1 - 0.006758 * c2 + 0.000907 * s2
        - 0.002697 * c3
        + 0.00148 * s3;
    let lat = lat.to_radians();
    let cos_h =
        ZENITH.to_radians().cos() / (lat.cos() * declination.cos()) - lat.tan() * declination.tan();
    if cos_h > 1.0 {
        return Sun::AlwaysNight;
    }
    if cos_h < -1.0 {
        return Sun::AlwaysDay;
    }
    let half_day = cos_h.acos().to_degrees();
    // El sol recorre un grado cada 4 minutos.
    let at = |angle: f64| (720.0 - 4.0 * (lon + angle) - equation).rem_euclid(1440.0);
    Sun::Times(at(half_day), at(-half_day))
}

/// Si en el minuto UTC `now_min` es de noche.
pub fn is_night(now_min: f64, s: &Sun) -> bool {
    match *s {
        Sun::Times(rise, set) if rise < set => now_min < rise || now_min >= set,
        // El día cruza la medianoche UTC.
        Sun::Times(rise, set) => now_min >= set && now_min < rise,
        Sun::AlwaysDay => false,
        Sun::AlwaysNight => true,
    }
}

/// Ubica ciudades y dice si allá es de noche.
#[derive(Debug, Default)]
pub struct Locator {
    /// Latitud y longitud de cada ciudad, o cuándo falló la búsqueda.
    places: HashMap<String, Result<(f64, f64), Instant>>,
}

impl Locator {
    pub fn new() -> Locator {
        Locator::default()
    }

    /// Si es de noche en `city` en el momento `now`; `None` si no se pudo ubicar.
    pub fn is_night(&mut self, city: &str, now: SystemTime) -> Option<bool> {
        self.is_night_with(city, now, Instant::now(), &|url| {
            cmd::run("curl", &["-fsS", "--max-time", "10", url], TIMEOUT)
        })
    }

    /// Como `is_night`, bajando las direcciones con `get`; `at` cuenta los reintentos.
    fn is_night_with(
        &mut self,
        city: &str,
        now: SystemTime,
        at: Instant,
        get: &dyn Fn(&str) -> io::Result<String>,
    ) -> Option<bool> {
        let (lat, lon) = self.locate(city, at, get)?;
        let secs = now.duration_since(UNIX_EPOCH).ok()?.as_secs();
        let minute = (secs % 86_400) as f64 / 60.0;
        Some(is_night(minute, &times(lat, lon, date::day_of_year(secs))))
    }

    /// Las coordenadas de `city`: las guardadas o, si hace falta, las busca con `get`.
    fn locate(
        &mut self,
        city: &str,
        at: Instant,
        get: &dyn Fn(&str) -> io::Result<String>,
    ) -> Option<(f64, f64)> {
        let name = city.trim();
        if name.is_empty() {
            return None;
        }
        let key = name.to_lowercase();
        match self.places.get(&key) {
            Some(Ok(place)) => return Some(*place),
            Some(Err(failed)) if at.saturating_duration_since(*failed) < RETRY => return None,
            _ => {}
        }
        let found = get(&geo_url(name))
            .ok()
            .and_then(|body| serde_json::from_str(&body).ok())
            .and_then(|json| parse_geo(&json));
        self.places.insert(key, found.ok_or(at));
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    const GEO: &str = include_str!("../../tests/fixtures/weather/geo.json");

    /// El 23 de diciembre de 2026 (día 357) a las 00:00 UTC.
    const DAY_357: u64 = 1_797_984_000;

    fn utc(hour: u64, min: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(DAY_357 + hour * 3600 + min * 60)
    }

    fn assert_close(got: f64, want: f64) {
        assert!((got - want).abs() <= 10.0, "{got} no está cerca de {want}");
    }

    #[test]
    fn buenos_aires_solstice() {
        let Sun::Times(rise, set) = times(-34.6, -58.38, 357) else {
            panic!("en Buenos Aires sale y se pone");
        };
        assert_close(rise, 8.0 * 60.0 + 37.0);
        assert_close(set, 23.0 * 60.0 + 7.0);
    }

    #[test]
    fn times_stay_within_the_utc_day() {
        // Tokio amanece antes de la medianoche UTC del día anterior.
        let Sun::Times(rise, set) = times(35.7, 139.7, 357) else {
            panic!("en Tokio sale y se pone");
        };
        assert_close(rise, 21.0 * 60.0 + 47.0);
        assert_close(set, 7.0 * 60.0 + 32.0);
    }

    #[test]
    fn polar_cases() {
        assert_eq!(times(78.0, 15.0, 357), Sun::AlwaysNight);
        assert_eq!(times(78.0, 15.0, 172), Sun::AlwaysDay);
    }

    #[test]
    fn is_night_wraps() {
        let day = Sun::Times(500.0, 1300.0);
        for (now, night) in [(0.0, true), (499.0, true), (500.0, false)] {
            assert_eq!(is_night(now, &day), night, "{now}");
        }
        for (now, night) in [(1299.0, false), (1300.0, true), (1439.0, true)] {
            assert_eq!(is_night(now, &day), night, "{now}");
        }
        // El día cruza la medianoche UTC: es de noche entre la puesta y la salida.
        let wraps = Sun::Times(1300.0, 450.0);
        for (now, night) in [(0.0, false), (449.0, false), (450.0, true)] {
            assert_eq!(is_night(now, &wraps), night, "{now}");
        }
        for (now, night) in [(1299.0, true), (1300.0, false), (1439.0, false)] {
            assert_eq!(is_night(now, &wraps), night, "{now}");
        }
        assert!(is_night(720.0, &Sun::AlwaysNight));
        assert!(!is_night(0.0, &Sun::AlwaysDay));
    }

    #[test]
    fn locator_asks_once_per_city() {
        let urls = RefCell::new(Vec::new());
        let get = |url: &str| {
            urls.borrow_mut().push(url.to_string());
            Ok(GEO.to_string())
        };
        let mut locator = Locator::new();
        let start = Instant::now();
        // Tucumán: a las 15 UTC es de día y a las 3 UTC, de noche.
        assert_eq!(
            locator.is_night_with(" Tucumán ", utc(15, 0), start, &get),
            Some(false)
        );
        assert_eq!(
            locator.is_night_with("TUCUMÁN", utc(3, 0), start + RETRY * 100, &get),
            Some(true)
        );
        assert_eq!(*urls.borrow(), [geo_url("Tucumán")]);
    }

    #[test]
    fn locator_retries_errors_after_ten_minutes() {
        assert_eq!(RETRY, Duration::from_secs(600));
        let calls = Cell::new(0);
        let down = |_: &str| {
            calls.set(calls.get() + 1);
            Err(io::Error::other("sin red"))
        };
        let up = |_: &str| {
            calls.set(calls.get() + 1);
            Ok(GEO.to_string())
        };
        let mut locator = Locator::new();
        let start = Instant::now();
        let now = utc(15, 0);
        assert_eq!(locator.is_night_with("Salta", now, start, &down), None);
        let soon = start + RETRY - Duration::from_secs(1);
        assert_eq!(locator.is_night_with("Salta", now, soon, &up), None);
        assert_eq!(calls.get(), 1);
        assert_eq!(
            locator.is_night_with("Salta", now, start + RETRY, &up),
            Some(false)
        );
        assert_eq!(calls.get(), 2);
    }

    #[test]
    fn locator_gives_none_without_a_place() {
        let never = |_: &str| -> io::Result<String> { panic!("no tiene que salir a la red") };
        let mut locator = Locator::new();
        let (now, at) = (utc(15, 0), Instant::now());
        assert_eq!(locator.is_night_with("  ", now, at, &never), None);
        for (city, body) in [("Nada", "{}"), ("Rota", "<html>")] {
            let get = |_: &str| Ok(body.to_string());
            assert_eq!(locator.is_night_with(city, now, at, &get), None);
            // La falta queda guardada: no vuelve a salir a la red enseguida.
            assert_eq!(locator.is_night_with(city, now, at, &never), None);
        }
    }
}
