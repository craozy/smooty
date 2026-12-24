//! Uso de CPU, GPU, RAM y temperatura.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use super::cmd;
use crate::proto::Event;

/// Espera antes de la primera lectura: la CPU se mide entre dos instantes.
const FIRST: Duration = Duration::from_millis(500);
/// Cada cuánto se lee después.
const EVERY: Duration = Duration::from_secs(2);
/// Cada cuánto se mira si hay que parar.
const TICK: Duration = Duration::from_millis(250);
const NVIDIA_TIMEOUT: Duration = Duration::from_secs(2);

/// Chips de temperatura de CPU, del preferido al último recurso.
const CHIPS: [&str; 5] = ["k10temp", "zenpower", "coretemp", "cpu_thermal", "acpitz"];
/// Etiquetas que miden el procesador entero y no un núcleo suelto.
const PACKAGE_LABELS: [&str; 3] = ["Package id 0", "Tctl", "Tdie"];

/// Tiempos acumulados de CPU, en tics de `/proc/stat`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CpuTimes {
    /// Sin hacer nada, incluida la espera de disco.
    pub idle: u64,
    pub total: u64,
}

/// Lee la línea `cpu` (la suma de todos los núcleos) de `/proc/stat`.
pub fn cpu_times(stat: &str) -> Option<CpuTimes> {
    let line = stat.lines().find_map(|l| l.strip_prefix("cpu "))?;
    // Hasta `steal`: `guest` y `guest_nice` ya están sumados en `user` y `nice`.
    let fields = line
        .split_whitespace()
        .take(8)
        .map(|f| f.parse().ok())
        .collect::<Option<Vec<u64>>>()?;
    Some(CpuTimes {
        idle: fields.get(3)? + fields.get(4)?,
        total: fields.iter().sum(),
    })
}

/// Porcentaje de CPU ocupada entre dos lecturas.
pub fn cpu_percent(prev: CpuTimes, now: CpuTimes) -> u8 {
    let total = now.total.saturating_sub(prev.total);
    // `iowait` puede retroceder, así que las restas no pueden bajar de cero.
    let idle = now.idle.saturating_sub(prev.idle);
    percent(total.saturating_sub(idle), total).unwrap_or(0)
}

/// Porcentaje de RAM en uso según `/proc/meminfo`.
pub fn ram_percent(meminfo: &str) -> Option<u8> {
    let field = |name: &str| -> Option<u64> {
        let rest = meminfo.lines().find_map(|l| l.strip_prefix(name))?;
        rest.split_whitespace().next()?.parse().ok()
    };
    let total = field("MemTotal:")?;
    percent(total.saturating_sub(field("MemAvailable:")?), total)
}

/// `part` sobre `total`, redondeado; `None` si `total` es 0.
fn percent(part: u64, total: u64) -> Option<u8> {
    (total > 0).then(|| (part as f64 * 100.0 / total as f64).round() as u8)
}

/// Una lectura de temperatura de `hwmon`.
#[derive(Clone, Debug, PartialEq)]
pub struct Sensor {
    pub chip: String,
    pub label: String,
    pub millideg: i64,
}

/// La temperatura de la CPU, en grados.
pub fn pick_temp(s: &[Sensor]) -> Option<i32> {
    let chip = CHIPS
        .iter()
        .find(|&&chip| s.iter().any(|x| x.chip == chip))?;
    let of_chip = || s.iter().filter(|x| x.chip == *chip);
    let sensor = of_chip()
        .find(|x| PACKAGE_LABELS.contains(&x.label.as_str()))
        .or_else(|| of_chip().next())?;
    Some((sensor.millideg as f64 / 1000.0).round() as i32)
}

/// Uso de la primera GPU según la salida de `nvidia-smi`.
pub fn nvidia_util(out: &str) -> Option<u8> {
    amd_busy(out.lines().next()?)
}

/// Uso de la GPU según `gpu_busy_percent`.
pub fn amd_busy(text: &str) -> Option<u8> {
    text.trim().parse().ok().filter(|&p| p <= 100)
}

fn read_cpu() -> Option<CpuTimes> {
    cpu_times(&fs::read_to_string("/proc/stat").ok()?)
}

/// El número de un nombre como `card1` o `temp2_input`.
fn number(name: &str, prefix: &str, suffix: &str) -> Option<u32> {
    name.strip_prefix(prefix)?
        .strip_suffix(suffix)?
        .parse()
        .ok()
}

/// Lo que hay en `dir` con nombre `prefix<N>suffix`, ordenado por `N`.
fn numbered(dir: &Path, prefix: &str, suffix: &str) -> Vec<(u32, PathBuf)> {
    let mut found: Vec<_> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let n = number(e.file_name().to_str()?, prefix, suffix)?;
            Some((n, e.path()))
        })
        .collect();
    found.sort();
    found
}

fn read_sensors() -> Vec<Sensor> {
    let mut sensors = Vec::new();
    for (_, dir) in numbered(Path::new("/sys/class/hwmon"), "hwmon", "") {
        let Ok(chip) = fs::read_to_string(dir.join("name")) else {
            continue;
        };
        // Los demás chips no se usan y leerlos puede ser lento (discos, por ejemplo).
        let chip = chip.trim();
        if !CHIPS.contains(&chip) {
            continue;
        }
        for (n, input) in numbered(&dir, "temp", "_input") {
            let Some(millideg) = fs::read_to_string(input)
                .ok()
                .and_then(|t| t.trim().parse().ok())
            else {
                continue;
            };
            let label = fs::read_to_string(dir.join(format!("temp{n}_label"))).unwrap_or_default();
            sensors.push(Sensor {
                chip: chip.to_string(),
                label: label.trim().to_string(),
                millideg,
            });
        }
    }
    sensors
}

fn read_gpu() -> Option<u8> {
    let nvidia = || {
        if !cmd::installed("nvidia-smi") {
            return None;
        }
        let args = [
            "--query-gpu=utilization.gpu",
            "--format=csv,noheader,nounits",
        ];
        nvidia_util(&cmd::run("nvidia-smi", &args, NVIDIA_TIMEOUT).ok()?)
    };
    nvidia().or_else(|| {
        numbered(Path::new("/sys/class/drm"), "card", "")
            .into_iter()
            .find_map(|(_, card)| {
                amd_busy(&fs::read_to_string(card.join("device/gpu_busy_percent")).ok()?)
            })
    })
}

/// Una lectura completa. La CPU se mide contra `prev`, que queda actualizado; sin
/// lectura anterior vale 0.
pub fn sample(prev: &mut Option<CpuTimes>) -> Event {
    let now = read_cpu();
    let cpu = match (*prev, now) {
        (Some(prev), Some(now)) => cpu_percent(prev, now),
        _ => 0,
    };
    *prev = now;
    Event::Sys {
        cpu,
        gpu: read_gpu(),
        ram: fs::read_to_string("/proc/meminfo")
            .ok()
            .and_then(|m| ram_percent(&m))
            .unwrap_or(0),
        temp: pick_temp(&read_sensors()),
    }
}

/// Espera `time` mirando `stop`; devuelve false si hay que parar.
fn pause(stop: &AtomicBool, time: Duration) -> bool {
    let mut left = time;
    while !stop.load(Ordering::Relaxed) {
        if left.is_zero() {
            return true;
        }
        let step = left.min(TICK);
        thread::sleep(step);
        left -= step;
    }
    false
}

/// Fuente `sys`.
pub fn run(stop: &AtomicBool, emit: &dyn Fn(Event)) {
    let mut prev = read_cpu();
    let mut last = None;
    let mut wait = FIRST;
    while pause(stop, wait) {
        let event = sample(&mut prev);
        if last.as_ref() != Some(&event) {
            emit(event.clone());
            last = Some(event);
        }
        wait = EVERY;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sensor(chip: &str, label: &str, millideg: i64) -> Sensor {
        Sensor {
            chip: chip.into(),
            label: label.into(),
            millideg,
        }
    }

    #[test]
    fn cpu_times_first_line() {
        let stat = "cpu  4705 356 584 3699 23 23 0 0 0 0\ncpu0 1 2 3 4 5 6 7 8 9 10\n";
        let t = cpu_times(stat).unwrap();
        assert_eq!((t.idle, t.total), (3722, 9390));
        assert!(cpu_times("intr 1 2 3\n").is_none());
        assert!(cpu_times("cpu  1 2 x\n").is_none());
    }

    #[test]
    fn cpu_percent_half() {
        let a = CpuTimes {
            idle: 3722,
            total: 9390,
        };
        let b = CpuTimes {
            idle: 3822,
            total: 9590,
        };
        assert_eq!(cpu_percent(a, b), 50);
        assert_eq!(cpu_percent(a, a), 0);
    }

    #[test]
    fn ram_from_available() {
        let info = "MemTotal:       16000000 kB\nMemFree:          100000 kB\n\
                    MemAvailable:    9440000 kB\n";
        assert_eq!(ram_percent(info), Some(41));
        assert_eq!(ram_percent("MemTotal: 16000000 kB\n"), None);
        assert_eq!(ram_percent("MemTotal: 0 kB\nMemAvailable: 0 kB\n"), None);
    }

    #[test]
    fn temp_prefers_cpu_package() {
        let amd = [
            sensor("acpitz", "", 40000),
            sensor("k10temp", "Tctl", 52125),
            sensor("nvme", "Composite", 38000),
        ];
        assert_eq!(pick_temp(&amd), Some(52));
        let intel = [
            sensor("coretemp", "Core 0", 58000),
            sensor("coretemp", "Package id 0", 61000),
        ];
        assert_eq!(pick_temp(&intel), Some(61));
        assert_eq!(pick_temp(&[sensor("acpitz", "", 40600)]), Some(41));
        assert_eq!(pick_temp(&[sensor("nvme", "Composite", 38000)]), None);
        assert_eq!(pick_temp(&[]), None);
    }

    #[test]
    fn gpu_parsers() {
        assert_eq!(nvidia_util("34\n10\n"), Some(34));
        assert_eq!(nvidia_util("[N/A]"), None);
        assert_eq!(amd_busy("12\n"), Some(12));
        assert_eq!(amd_busy(""), None);
    }

    #[test]
    fn sample_reads_this_machine() {
        let mut prev = None;
        sample(&mut prev);
        assert!(prev.is_some());
        std::thread::sleep(std::time::Duration::from_millis(50));
        let Event::Sys { cpu, ram, .. } = sample(&mut prev) else {
            panic!("sample no devolvió Sys");
        };
        assert!(cpu <= 100 && ram <= 100, "cpu {cpu}, ram {ram}");
    }
}
