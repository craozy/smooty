//! Velocidad de internet: mientras la shell la pide (`net_watch`), una vez por segundo lee
//! de `/proc/net/dev` los bytes de la interfaz por la que sale la ruta por defecto
//! (`/proc/net/route`, o la de IPv6) y manda cuánto bajó y subió por segundo y en el día.
//! Lo del día se cuenta desde la medianoche (hora local) y se guarda en
//! `~/.config/smooty/trafico.json`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::compositor::Env;
use crate::proto::Event;
use crate::sys::{date, files};

/// Dónde queda lo del día, dentro de la carpeta de la persona.
const SAVED: &str = ".config/smooty/trafico.json";

/// Una muestra por segundo.
const TICK: Duration = Duration::from_secs(1);

/// Cada cuánto se guarda lo del día mientras se mide.
const SAVE_EVERY: Duration = Duration::from_secs(60);

/// Cada cuánto se vuelve a preguntar la fecha (la medianoche llega con un minuto de margen).
const DATE_EVERY: Duration = Duration::from_secs(60);

/// Ruta activa (`RTF_UP`).
const RTF_UP: u32 = 0x1;

/// Los bytes recibidos y enviados de cada interfaz, de `/proc/net/dev`.
pub fn parse_dev(text: &str) -> BTreeMap<String, (u64, u64)> {
    text.lines()
        .filter_map(|line| {
            let (iface, rest) = line.split_once(':')?;
            let fields: Vec<u64> = rest
                .split_whitespace()
                .map(|f| f.parse().ok())
                .collect::<Option<_>>()?;
            Some((
                iface.trim().to_string(),
                (*fields.first()?, *fields.get(8)?),
            ))
        })
        .collect()
}

/// La interfaz de la ruta por defecto activa de menor métrica: la de IPv4
/// (`/proc/net/route`) o, si no hay, la de IPv6 (`/proc/net/ipv6_route`, sin `lo`).
pub fn default_iface(route: &str, ipv6_route: &str) -> Option<String> {
    let v4 = route.lines().skip(1).filter_map(|line| {
        let f: Vec<&str> = line.split_whitespace().collect();
        let (iface, dest, flags, metric, mask) =
            (f.first()?, f.get(1)?, f.get(3)?, f.get(6)?, f.get(7)?);
        let flags = u32::from_str_radix(flags, 16).ok()?;
        (*dest == "00000000" && *mask == "00000000" && flags & RTF_UP != 0)
            .then(|| (metric.parse::<u32>().unwrap_or(u32::MAX), iface.to_string()))
    });
    let v6 = ipv6_route.lines().filter_map(|line| {
        let f: Vec<&str> = line.split_whitespace().collect();
        let (dest, len, metric, flags, iface) =
            (f.first()?, f.get(1)?, f.get(5)?, f.get(8)?, f.get(9)?);
        let flags = u32::from_str_radix(flags, 16).ok()?;
        let any = dest.bytes().all(|b| b == b'0') && *len == "00";
        (any && *iface != "lo" && flags & RTF_UP != 0).then(|| {
            (
                u32::from_str_radix(metric, 16).unwrap_or(u32::MAX),
                iface.to_string(),
            )
        })
    });
    let best = |routes: &mut dyn Iterator<Item = (u32, String)>| routes.min().map(|(_, i)| i);
    best(&mut { v4 }).or_else(|| best(&mut { v6 }))
}

/// Lo del día, como se guarda: la fecha, lo bajado y subido, el arranque de la PC y los
/// últimos contadores vistos de cada interfaz (de ese arranque).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Today {
    pub date: String,
    pub rx: u64,
    pub tx: u64,
    pub boot: String,
    pub last: BTreeMap<String, (u64, u64)>,
}

impl Today {
    /// Lo guardado en `path`; sin archivo o roto, nada.
    pub fn load(path: &Path) -> Today {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    /// Lo guarda en `path`. Si no se puede, sigue contando igual.
    pub fn save(&self, path: &Path) {
        if let Ok(text) = serde_json::to_string(self) {
            let _ = files::write_atomic(path, text.as_bytes());
        }
    }
}

/// Lo que crece entre dos lecturas de un contador; si volvió a empezar (la interfaz se
/// reconectó), todo lo que tiene.
fn grew(now: u64, before: u64) -> u64 {
    now.checked_sub(before).unwrap_or(now)
}

/// Mide: lo del día y la muestra anterior (interfaz, contadores y cuándo), para la velocidad.
pub struct Meter {
    pub today: Today,
    prev: Option<(String, u64, u64, Instant)>,
}

impl Meter {
    pub fn new(today: Today) -> Meter {
        Meter { today, prev: None }
    }

    /// Anota una muestra: la fecha local `date`, el arranque `boot`, la interfaz de la ruta
    /// por defecto (si hay) y los contadores de cada interfaz, en `now`. A la medianoche lo
    /// del día empieza de nuevo; con otro arranque, los contadores también. Una interfaz que
    /// no se había visto toma su base (no suma ni tiene velocidad todavía).
    pub fn sample(
        &mut self,
        date: &str,
        boot: &str,
        iface: Option<&str>,
        counters: &BTreeMap<String, (u64, u64)>,
        now: Instant,
    ) -> Event {
        let today = &mut self.today;
        if today.date != date {
            *today = Today {
                date: date.into(),
                boot: today.boot.clone(),
                ..Today::default()
            };
        }
        if today.boot != boot {
            today.boot = boot.into();
            today.last.clear();
            self.prev = None;
        }
        let current = iface.and_then(|i| Some((i, *counters.get(i)?)));
        let Some((iface, (rx, tx))) = current else {
            self.prev = None;
            return self.event("", 0, 0);
        };
        if let Some((last_rx, last_tx)) = today.last.get(iface) {
            today.rx += grew(rx, *last_rx);
            today.tx += grew(tx, *last_tx);
        }
        today.last.insert(iface.into(), (rx, tx));
        let rate = match &self.prev {
            Some((i, prx, ptx, at)) if i == iface && now > *at => {
                let secs = now.duration_since(*at).as_secs_f64();
                let per = |n: u64| (n as f64 / secs).round() as u64;
                (per(grew(rx, *prx)), per(grew(tx, *ptx)))
            }
            _ => (0, 0),
        };
        self.prev = Some((iface.into(), rx, tx, now));
        self.event(iface, rate.0, rate.1)
    }

    fn event(&self, iface: &str, rx: u64, tx: u64) -> Event {
        Event::NetSpeed {
            iface: iface.into(),
            rx,
            tx,
            today_rx: self.today.rx,
            today_tx: self.today.tx,
        }
    }

    /// Se dejó de medir: la próxima muestra no tiene velocidad.
    fn pause(&mut self) {
        self.prev = None;
    }
}

/// Lee de `proc` (`/proc`) una muestra.
fn read_sample(proc: &Path) -> (String, Option<String>, BTreeMap<String, (u64, u64)>) {
    let read = |rel: &str| std::fs::read_to_string(proc.join(rel)).unwrap_or_default();
    let boot = read("sys/kernel/random/boot_id").trim().to_string();
    let iface = default_iface(&read("net/route"), &read("net/ipv6_route"));
    (boot, iface, parse_dev(&read("net/dev")))
}

/// La fecha local, preguntada como mucho una vez por minuto. Si preguntarla falla, queda la
/// última que se supo (la de UTC cambiaría el día a otra hora que la medianoche local); sin
/// ninguna todavía, la de UTC.
#[derive(Default)]
struct LocalDate {
    known: Option<(String, Instant)>,
}

impl LocalDate {
    /// La fecha en `now`; `ask` la pregunta (con `None` si no se pudo).
    fn get(&mut self, now: Instant, ask: &dyn Fn() -> Option<String>) -> &str {
        let due = self
            .known
            .as_ref()
            .is_none_or(|(_, at)| now.duration_since(*at) >= DATE_EVERY);
        if due {
            let day = ask()
                .or_else(|| self.known.take().map(|(day, _)| day))
                .unwrap_or_else(date::utc_today);
            self.known = Some((day, now));
        }
        self.known.as_ref().map_or("", |(day, _)| day.as_str())
    }
}

/// Mide mientras está prendido (`true` por `rx`), una muestra cada `tick`, hasta que se
/// suelta el `Sender`. Lo del día se guarda en `saved` cada minuto, al apagarse y al
/// terminar. `today` pregunta la fecha local (ver [`LocalDate`]).
pub fn run(
    proc: &Path,
    saved: Option<&Path>,
    rx: &Receiver<bool>,
    emit: &dyn Fn(Event),
    today: &dyn Fn() -> Option<String>,
    tick: Duration,
) {
    let mut meter = Meter::new(saved.map(Today::load).unwrap_or_default());
    let save = |meter: &Meter| {
        if let Some(path) = saved {
            meter.today.save(path);
        }
    };
    let mut on = false;
    let mut saved_at = Instant::now();
    let mut date = LocalDate::default();
    loop {
        if !on {
            match rx.recv() {
                Ok(next) => on = next,
                Err(_) => break,
            }
            continue;
        }
        let now = Instant::now();
        let day = date.get(now, today);
        let (boot, iface, counters) = read_sample(proc);
        emit(meter.sample(day, &boot, iface.as_deref(), &counters, now));
        if now.duration_since(saved_at) >= SAVE_EVERY {
            save(&meter);
            saved_at = now;
        }
        // Lo último que se pidió, sin esperar más que hasta la próxima muestra.
        match rx.recv_timeout(tick.saturating_sub(now.elapsed())) {
            Ok(asked) => on = rx.try_iter().last().unwrap_or(asked),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        if !on {
            meter.pause();
            save(&meter);
        }
    }
    save(&meter);
}

/// El trabajador de verdad: `/proc`, lo del día en `~/.config/smooty` y la fecha local.
pub fn worker(env: Env, rx: Receiver<bool>, emit: &dyn Fn(Event)) {
    let saved = env
        .get("HOME")
        .filter(|home| !home.is_empty())
        .map(|home| PathBuf::from(home).join(SAVED));
    run(
        Path::new("/proc"),
        saved.as_deref(),
        &rx,
        emit,
        &date::local_today,
        TICK,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::mpsc;
    use std::sync::{Arc, Mutex};
    use std::thread;

    const DEV: &str = "Inter-|   Receive                                                |  Transmit
 face |bytes    packets errs drop fifo frame compressed multicast|bytes    packets errs drop fifo colls carrier compressed
    lo:  123456     100    0    0    0     0          0         0   123456     100    0    0    0     0       0          0
 wlan0: 9000000   12000    0    0    0     0          0         0  1500000    8000    0    0    0     0       0          0
enp3s0:     500       5    0    0    0     0          0         0      300       3    0    0    0     0       0          0
";

    const ROUTE: &str =
        "Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\t\tMTU\tWindow\tIRTT
enp3s0\t0000A8C0\t00000000\t0001\t0\t0\t100\t00FFFFFF\t0\t0\t0
wlan0\t00000000\t0101A8C0\t0003\t0\t0\t600\t00000000\t0\t0\t0
enp3s0\t00000000\t0101A8C0\t0003\t0\t0\t100\t00000000\t0\t0\t0
";

    #[test]
    fn dev_counters_parse() {
        let dev = parse_dev(DEV);
        assert_eq!(dev.get("wlan0"), Some(&(9_000_000, 1_500_000)));
        assert_eq!(dev.get("enp3s0"), Some(&(500, 300)));
        assert_eq!(dev.get("lo"), Some(&(123_456, 123_456)));
        assert_eq!(dev.len(), 3);
    }

    #[test]
    fn the_default_route_with_the_lowest_metric_wins() {
        assert_eq!(default_iface(ROUTE, ""), Some("enp3s0".into()));
        // Sin la del cable, el Wi-Fi.
        let wifi: String = ROUTE
            .lines()
            .filter(|l| !l.ends_with("\t100\t00000000\t0\t0\t0"))
            .map(|l| format!("{l}\n"))
            .collect();
        assert_eq!(default_iface(&wifi, ""), Some("wlan0".into()));
        // Una ruta caída (sin RTF_UP) no cuenta.
        let down = "Iface\tDestination\tGateway\tFlags\tRefCnt\tUse\tMetric\tMask\nwlan0\t00000000\t0101A8C0\t0002\t0\t0\t600\t00000000\n";
        assert_eq!(default_iface(down, ""), None);
        // Solo IPv6: la ruta por defecto de `ipv6_route` (no la de lo).
        let v6 = "00000000000000000000000000000000 00 00000000000000000000000000000000 00 00000000000000000000000000000000 ffffffff 00000001 00000000 00200200       lo
00000000000000000000000000000000 00 00000000000000000000000000000000 00 fe800000000000000000000000000001 00000400 00000001 00000000 00450003    wlan0
fe800000000000000000000000000000 40 00000000000000000000000000000000 00 00000000000000000000000000000000 00000100 00000001 00000000 00000001    wlan0
";
        assert_eq!(
            default_iface("Iface\tDestination\n", v6),
            Some("wlan0".into())
        );
        assert_eq!(default_iface("", ""), None);
    }

    fn counters(list: &[(&str, u64, u64)]) -> BTreeMap<String, (u64, u64)> {
        list.iter()
            .map(|(i, rx, tx)| (i.to_string(), (*rx, *tx)))
            .collect()
    }

    fn speed(e: &Event) -> (String, u64, u64, u64, u64) {
        match e {
            Event::NetSpeed {
                iface,
                rx,
                tx,
                today_rx,
                today_tx,
            } => (iface.clone(), *rx, *tx, *today_rx, *today_tx),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn rates_per_second_and_today_totals() {
        let t0 = Instant::now();
        let mut m = Meter::new(Today::default());
        let day = "2026-12-26";
        // La primera muestra solo toma la base.
        let e = m.sample(
            day,
            "b1",
            Some("wlan0"),
            &counters(&[("wlan0", 1000, 100)]),
            t0,
        );
        assert_eq!(speed(&e), ("wlan0".into(), 0, 0, 0, 0));
        let e = m.sample(
            day,
            "b1",
            Some("wlan0"),
            &counters(&[("wlan0", 3000, 600)]),
            t0 + Duration::from_secs(2),
        );
        assert_eq!(speed(&e), ("wlan0".into(), 1000, 250, 2000, 500));
        let e = m.sample(
            day,
            "b1",
            Some("wlan0"),
            &counters(&[("wlan0", 3500, 700)]),
            t0 + Duration::from_millis(2500),
        );
        assert_eq!(speed(&e), ("wlan0".into(), 1000, 200, 2500, 600));
    }

    #[test]
    fn interface_changes_counter_resets_and_no_route() {
        let t0 = Instant::now();
        let s = |n: u64| t0 + Duration::from_secs(n);
        let day = "2026-12-26";
        let mut m = Meter::new(Today::default());
        m.sample(
            day,
            "b1",
            Some("wlan0"),
            &counters(&[("wlan0", 1000, 100)]),
            s(0),
        );
        m.sample(
            day,
            "b1",
            Some("wlan0"),
            &counters(&[("wlan0", 2000, 200)]),
            s(1),
        );
        // Del Wi-Fi al cable: la primera muestra del cable es su base (velocidad 0).
        let both = counters(&[("wlan0", 2100, 210), ("enp3s0", 50_000, 5000)]);
        let e = m.sample(day, "b1", Some("enp3s0"), &both, s(2));
        assert_eq!(speed(&e), ("enp3s0".into(), 0, 0, 1000, 100));
        let e = m.sample(
            day,
            "b1",
            Some("enp3s0"),
            &counters(&[("enp3s0", 60_000, 5500)]),
            s(3),
        );
        assert_eq!(speed(&e), ("enp3s0".into(), 10_000, 500, 11_000, 600));
        // El contador volvió a empezar (se reconectó la interfaz): cuenta desde 0.
        let e = m.sample(
            day,
            "b1",
            Some("enp3s0"),
            &counters(&[("enp3s0", 400, 40)]),
            s(4),
        );
        assert_eq!(speed(&e), ("enp3s0".into(), 400, 40, 11_400, 640));
        // Sin ruta por defecto: sin interfaz ni velocidad, lo del día queda.
        let e = m.sample(day, "b1", None, &counters(&[("enp3s0", 500, 50)]), s(5));
        assert_eq!(speed(&e), (String::new(), 0, 0, 11_400, 640));
        // De vuelta: lo que pasó mientras tanto por esa interfaz también es de hoy.
        let e = m.sample(
            day,
            "b1",
            Some("enp3s0"),
            &counters(&[("enp3s0", 900, 90)]),
            s(6),
        );
        assert_eq!(speed(&e), ("enp3s0".into(), 0, 0, 11_900, 690));
        // Otro arranque de la PC: los contadores son otros, se toma la base de nuevo.
        let e = m.sample(
            day,
            "b2",
            Some("enp3s0"),
            &counters(&[("enp3s0", 5000, 500)]),
            s(7),
        );
        assert_eq!(speed(&e).3, 11_900);
    }

    #[test]
    fn totals_start_over_at_midnight() {
        let t0 = Instant::now();
        let s = |n: u64| t0 + Duration::from_secs(n);
        let mut m = Meter::new(Today::default());
        m.sample(
            "2026-12-26",
            "b1",
            Some("wlan0"),
            &counters(&[("wlan0", 0, 0)]),
            s(0),
        );
        let e = m.sample(
            "2026-12-26",
            "b1",
            Some("wlan0"),
            &counters(&[("wlan0", 5000, 500)]),
            s(1),
        );
        assert_eq!(speed(&e).3, 5000);
        // Pasó la medianoche: lo de hoy empieza en 0, pero la velocidad sigue.
        let e = m.sample(
            "2026-12-27",
            "b1",
            Some("wlan0"),
            &counters(&[("wlan0", 6000, 600)]),
            s(2),
        );
        assert_eq!(speed(&e), ("wlan0".into(), 1000, 100, 0, 0));
        let e = m.sample(
            "2026-12-27",
            "b1",
            Some("wlan0"),
            &counters(&[("wlan0", 7000, 700)]),
            s(3),
        );
        assert_eq!(speed(&e), ("wlan0".into(), 1000, 100, 1000, 100));
        assert_eq!(m.today.date, "2026-12-27");
    }

    #[test]
    fn the_local_date_is_asked_each_minute_and_kept_if_it_fails() {
        let t0 = Instant::now();
        let mut date = LocalDate::default();
        assert_eq!(date.get(t0, &|| Some("2026-12-26".into())), "2026-12-26");
        // Antes del minuto no vuelve a preguntar.
        assert_eq!(
            date.get(t0 + Duration::from_secs(30), &|| panic!(
                "no tenía que preguntar"
            )),
            "2026-12-26"
        );
        // Si `date` falla, queda la última fecha local (no la de UTC).
        assert_eq!(date.get(t0 + DATE_EVERY, &|| None), "2026-12-26");
        assert_eq!(
            date.get(t0 + DATE_EVERY * 2, &|| Some("2026-12-27".into())),
            "2026-12-27"
        );
        // Sin ninguna todavía, la de UTC.
        let mut date = LocalDate::default();
        let utc = date.get(t0, &|| None).to_string();
        assert_eq!(utc.len(), 10, "{utc}");
        assert_eq!(&utc[4..5], "-");
    }

    #[test]
    fn today_is_saved_and_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(".config/smooty/trafico.json");
        let t0 = Instant::now();
        let mut m = Meter::new(Today::load(&path));
        m.sample(
            "2026-12-26",
            "b1",
            Some("wlan0"),
            &counters(&[("wlan0", 100, 10)]),
            t0,
        );
        m.sample(
            "2026-12-26",
            "b1",
            Some("wlan0"),
            &counters(&[("wlan0", 4100, 410)]),
            t0 + Duration::from_secs(1),
        );
        m.today.save(&path);
        let back = Today::load(&path);
        assert_eq!(back, m.today);
        assert_eq!((back.rx, back.tx), (4000, 400));
        // Otra sesión, el mismo día y el mismo arranque: sigue sumando desde lo guardado.
        let mut m = Meter::new(back);
        let e = m.sample(
            "2026-12-26",
            "b1",
            Some("wlan0"),
            &counters(&[("wlan0", 5100, 510)]),
            t0 + Duration::from_secs(9),
        );
        assert_eq!(speed(&e), ("wlan0".into(), 0, 0, 5000, 500));
        // Un archivo roto es como no tener nada.
        fs::write(&path, "{roto").unwrap();
        assert_eq!(Today::load(&path), Today::default());
    }

    /// Un `/proc` de mentira con `wlan0` de ruta por defecto y los contadores de `rx`.
    fn fake_proc(dir: &Path, rx: u64) {
        fs::create_dir_all(dir.join("net")).unwrap();
        fs::create_dir_all(dir.join("sys/kernel/random")).unwrap();
        fs::write(dir.join("sys/kernel/random/boot_id"), "b1\n").unwrap();
        fs::write(
            dir.join("net/route"),
            "Iface\tDestination\tGateway\tFlags\tRefCnt\tUse\tMetric\tMask\nwlan0\t00000000\t0101A8C0\t0003\t0\t0\t600\t00000000\n",
        )
        .unwrap();
        fs::write(
            dir.join("net/dev"),
            format!(
                "h\nh\n wlan0: {rx} 0 0 0 0 0 0 0 {} 0 0 0 0 0 0 0\n",
                rx / 10
            ),
        )
        .unwrap();
    }

    #[test]
    fn worker_samples_only_while_watched_and_saves() {
        let dir = tempfile::tempdir().unwrap();
        let proc = dir.path().join("proc");
        fake_proc(&proc, 1000);
        let home = dir.path().join("home");
        let saved = home.join(".config/smooty/trafico.json");
        let events = Arc::new(Mutex::new(Vec::new()));
        let (tx, rx) = mpsc::channel();
        let worker = {
            let (events, proc, saved) = (events.clone(), proc.clone(), saved.clone());
            thread::spawn(move || {
                let emit = move |e: Event| events.lock().unwrap().push(e);
                run(
                    &proc,
                    Some(&saved),
                    &rx,
                    &emit,
                    &|| Some("2026-12-26".into()),
                    Duration::from_millis(30),
                );
            })
        };
        let count = || events.lock().unwrap().len();
        thread::sleep(Duration::from_millis(100));
        assert_eq!(count(), 0, "sin pedirlo no mide nada");
        tx.send(true).unwrap();
        let start = Instant::now();
        while count() < 3 {
            assert!(start.elapsed() < Duration::from_secs(5));
            thread::sleep(Duration::from_millis(10));
        }
        fake_proc(&proc, 6000);
        while speed(events.lock().unwrap().last().unwrap()).3 < 5000 {
            assert!(start.elapsed() < Duration::from_secs(5));
            thread::sleep(Duration::from_millis(10));
        }
        tx.send(false).unwrap();
        thread::sleep(Duration::from_millis(100));
        let stopped = count();
        thread::sleep(Duration::from_millis(150));
        assert_eq!(count(), stopped, "apagado no manda nada");
        // Al apagarse guardó lo del día.
        let today = Today::load(&saved);
        assert_eq!(
            (today.date.as_str(), today.rx, today.tx),
            ("2026-12-26", 5000, 500)
        );
        drop(tx);
        worker.join().unwrap();
        let last = speed(events.lock().unwrap().last().unwrap());
        assert_eq!((last.0.as_str(), last.3, last.4), ("wlan0", 5000, 500));
    }
}
