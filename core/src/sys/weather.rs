//! Clima de Open-Meteo, consultado con `curl`.

use std::collections::HashMap;
use std::io::{self, ErrorKind};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::proto::Event;
use crate::sys::cmd;

/// Cuánto vale una respuesta guardada.
pub const TTL: Duration = Duration::from_secs(15 * 60);

/// Margen sobre el `--max-time` de `curl` antes de matarlo.
const TIMEOUT: Duration = Duration::from_secs(12);

/// Respuesta a un pedido sin ciudad: con eso no se sale a la red.
const NO_CITY: &str = "no hay una ciudad escrita";

/// `s` codificado para una URL (porcentaje sobre UTF-8).
pub fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                char::from(b).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// La URL que busca las coordenadas de `city`.
pub fn geo_url(city: &str) -> String {
    format!(
        "https://geocoding-api.open-meteo.com/v1/search?name={}&count=1&language=es&format=json",
        encode(city)
    )
}

/// La URL del clima de ahora y la máxima y la mínima de hoy en esas coordenadas.
pub fn forecast_url(lat: f64, lon: f64) -> String {
    format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}\
         &current=temperature_2m,weather_code,is_day&daily=temperature_2m_max,temperature_2m_min\
         &timezone=auto&forecast_days=1"
    )
}

/// Latitud y longitud del primer resultado de la búsqueda, si hubo alguno.
pub fn parse_geo(v: &Value) -> Option<(f64, f64)> {
    let first = v.get("results")?.get(0)?;
    Some((
        first.get("latitude")?.as_f64()?,
        first.get("longitude")?.as_f64()?,
    ))
}

/// Ícono y texto del código de tiempo WMO; `day` elige el ícono de día o de noche.
pub fn wmo(code: u32, day: bool) -> (&'static str, &'static str) {
    let by_day = |sun, moon| if day { sun } else { moon };
    match code {
        0 => (by_day("clear_day", "clear_night"), "Despejado"),
        1 | 2 => (
            by_day("partly_cloudy_day", "partly_cloudy_night"),
            "Algo nublado",
        ),
        45 | 48 => ("foggy", "Niebla"),
        51..=57 => ("rainy", "Llovizna"),
        61..=67 => ("rainy", "Lluvia"),
        71..=77 | 85 | 86 => ("weather_snowy", "Nieve"),
        80..=82 => ("rainy", "Chaparrones"),
        95..=99 => ("thunderstorm", "Tormenta"),
        _ => ("cloud", "Nublado"),
    }
}

/// El evento de clima de `city` a partir de la respuesta del pronóstico.
pub fn parse_forecast(v: &Value, city: &str) -> Option<Event> {
    let current = v.get("current")?;
    let temp = current.get("temperature_2m")?.as_f64()?;
    let code = u32::try_from(current.get("weather_code")?.as_u64()?).ok()?;
    let day = current.get("is_day")?.as_u64()? != 0;
    let daily = v.get("daily")?;
    let max = daily.get("temperature_2m_max")?.get(0)?.as_f64()?;
    let min = daily.get("temperature_2m_min")?.get(0)?.as_f64()?;
    let (icon, desc) = wmo(code, day);
    Some(Event::Weather {
        city: city.to_string(),
        temp: temp.round() as i32,
        max: max.round() as i32,
        min: min.round() as i32,
        icon: icon.to_string(),
        desc: desc.to_string(),
    })
}

fn failed(e: impl std::fmt::Display) -> String {
    format!("no se pudo consultar el clima: {e}")
}

/// Baja `url` con `get` y la lee como JSON.
fn get_json(url: &str, get: &dyn Fn(&str) -> io::Result<String>) -> Result<Value, String> {
    let body = get(url).map_err(|e| match e.kind() {
        ErrorKind::NotFound => "no está instalado curl".to_string(),
        _ => failed(e),
    })?;
    serde_json::from_str(&body).map_err(failed)
}

/// Como `fetch`, bajando las direcciones con `get`.
fn fetch_with(city: &str, get: &dyn Fn(&str) -> io::Result<String>) -> Result<Event, String> {
    let name = city.trim();
    if name.is_empty() {
        return Err(NO_CITY.to_string());
    }
    let geo = get_json(&geo_url(name), get)?;
    let (lat, lon) = parse_geo(&geo).ok_or_else(|| format!("no encontré la ciudad {name}"))?;
    let forecast = get_json(&forecast_url(lat, lon), get)?;
    parse_forecast(&forecast, city).ok_or_else(|| failed("respuesta inesperada"))
}

/// Consulta el clima de `city`.
pub fn fetch(city: &str) -> Result<Event, String> {
    fetch_with(city, &|url| {
        cmd::run("curl", &["-fsS", "--max-time", "10", url], TIMEOUT)
    })
}

/// Últimas respuestas, por ciudad.
pub struct Cache {
    /// Cuándo se pidió cada una y qué se contestó.
    answers: HashMap<String, (Instant, Event)>,
}

impl Cache {
    pub fn new() -> Cache {
        Cache {
            answers: HashMap::new(),
        }
    }

    /// El clima de `city` en el momento `now`; lo pide con `fetch` si hace falta.
    pub fn get(
        &mut self,
        city: &str,
        now: Instant,
        fetch: &dyn Fn(&str) -> Result<Event, String>,
    ) -> Result<Event, String> {
        let key = city.trim().to_lowercase();
        if key.is_empty() {
            return Err(NO_CITY.to_string());
        }
        if let Some((at, event)) = self.answers.get(&key)
            && now.saturating_duration_since(*at) < TTL
        {
            let mut event = event.clone();
            // El evento lleva el texto que pidió la shell, tal cual.
            if let Event::Weather { city: asked, .. } = &mut event {
                *asked = city.to_string();
            }
            return Ok(event);
        }
        let event = fetch(city)?;
        self.answers.insert(key, (now, event.clone()));
        Ok(event)
    }
}

impl Default for Cache {
    fn default() -> Cache {
        Cache::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    const GEO: &str = include_str!("../../tests/fixtures/weather/geo.json");
    const FORECAST: &str = include_str!("../../tests/fixtures/weather/forecast.json");

    fn json(text: &str) -> Value {
        serde_json::from_str(text).unwrap()
    }

    fn weather(city: &str) -> Event {
        Event::Weather {
            city: city.into(),
            temp: 26,
            max: 31,
            min: 19,
            icon: "partly_cloudy_day".into(),
            desc: "Algo nublado".into(),
        }
    }

    #[test]
    fn encode_utf8() {
        assert_eq!(
            encode("San Miguel de Tucumán"),
            "San%20Miguel%20de%20Tucum%C3%A1n"
        );
        assert_eq!(encode("aZ09-_.~"), "aZ09-_.~");
        assert_eq!(encode("a&b=c#{1}"), "a%26b%3Dc%23%7B1%7D");
    }

    #[test]
    fn parse_geo_fixture() {
        assert_eq!(parse_geo(&json(GEO)), Some((-26.82, -65.22)));
        assert_eq!(parse_geo(&json(r#"{"generationtime_ms":0.5}"#)), None);
        assert_eq!(parse_geo(&json(r#"{"results":[]}"#)), None);
    }

    #[test]
    fn parse_forecast_fixture() {
        assert_eq!(
            parse_forecast(&json(FORECAST), "Tucumán"),
            Some(weather("Tucumán"))
        );
        assert_eq!(parse_forecast(&json(r#"{"error":true}"#), "x"), None);
    }

    #[test]
    fn wmo_table() {
        let both = |code| (wmo(code, true), wmo(code, false));
        let same = |icon, desc| ((icon, desc), (icon, desc));
        assert_eq!(
            both(0),
            (("clear_day", "Despejado"), ("clear_night", "Despejado"))
        );
        for code in [1, 2] {
            assert_eq!(
                both(code),
                (
                    ("partly_cloudy_day", "Algo nublado"),
                    ("partly_cloudy_night", "Algo nublado")
                )
            );
        }
        for (codes, icon, desc) in [
            (&[3][..], "cloud", "Nublado"),
            (&[45, 48], "foggy", "Niebla"),
            (&[51, 57], "rainy", "Llovizna"),
            (&[61, 67], "rainy", "Lluvia"),
            (&[71, 77, 85, 86], "weather_snowy", "Nieve"),
            (&[80, 82], "rainy", "Chaparrones"),
            (&[95, 99], "thunderstorm", "Tormenta"),
            (&[4, 50, 100], "cloud", "Nublado"),
        ] {
            for &code in codes {
                assert_eq!(both(code), same(icon, desc), "código {code}");
            }
        }
    }

    #[test]
    fn cache_ttl() {
        let calls = Cell::new(0);
        let fake = |city: &str| {
            calls.set(calls.get() + 1);
            Ok(weather(city))
        };
        let mut cache = Cache::new();
        let now = Instant::now();
        assert_eq!(cache.get("Tucumán", now, &fake), Ok(weather("Tucumán")));
        // Misma clave: la respuesta guardada, con el texto que se pidió ahora.
        assert_eq!(
            cache.get("  TUCUMÁN ", now + TTL / 2, &fake),
            Ok(weather("  TUCUMÁN "))
        );
        assert_eq!(calls.get(), 1);
        let later = now + TTL + Duration::from_secs(1);
        assert_eq!(cache.get("Tucumán", later, &fake), Ok(weather("Tucumán")));
        assert_eq!(calls.get(), 2);

        let fails = |_: &str| {
            calls.set(calls.get() + 1);
            Err("sin red".to_string())
        };
        assert!(cache.get("Salta", now, &fails).is_err());
        assert!(cache.get("Salta", now, &fails).is_err());
        assert_eq!(calls.get(), 4);
    }

    #[test]
    fn blank_city_never_calls_network() {
        let never = |_: &str| -> io::Result<String> { panic!("no tiene que salir a la red") };
        let no_fetch = |_: &str| -> Result<Event, String> { panic!("no tiene que consultar") };
        for city in ["", "   ", "\t\n"] {
            assert!(fetch_with(city, &never).is_err());
            assert!(Cache::new().get(city, Instant::now(), &no_fetch).is_err());
        }
    }

    #[test]
    fn fetch_asks_geocoding_then_forecast() {
        let urls = RefCell::new(Vec::new());
        let curl = |url: &str| {
            urls.borrow_mut().push(url.to_string());
            Ok(if url.contains("geocoding") {
                GEO
            } else {
                FORECAST
            }
            .to_string())
        };
        assert_eq!(fetch_with(" Tucumán ", &curl), Ok(weather(" Tucumán ")));
        assert_eq!(
            *urls.borrow(),
            [
                "https://geocoding-api.open-meteo.com/v1/search?name=Tucum%C3%A1n&count=1&language=es&format=json",
                "https://api.open-meteo.com/v1/forecast?latitude=-26.82&longitude=-65.22&current=temperature_2m,weather_code,is_day&daily=temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=1",
            ]
        );
    }

    #[test]
    fn fetch_reports_errors_in_spanish() {
        let no_results = |_: &str| Ok("{}".to_string());
        assert_eq!(
            fetch_with("Nada", &no_results),
            Err("no encontré la ciudad Nada".to_string())
        );
        let no_curl = |_: &str| Err(io::Error::from(ErrorKind::NotFound));
        assert_eq!(
            fetch_with("Salta", &no_curl),
            Err("no está instalado curl".to_string())
        );
        let down = |_: &str| Err(io::Error::other("sin red"));
        assert_eq!(
            fetch_with("Salta", &down),
            Err("no se pudo consultar el clima: sin red".to_string())
        );
        let garbage = |_: &str| Ok("<html>".to_string());
        let err = fetch_with("Salta", &garbage).unwrap_err();
        assert!(err.starts_with("no se pudo consultar el clima: "), "{err}");
    }
}
