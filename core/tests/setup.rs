//! `smooty-core setup`: la configuración de cada compositor instalado, con las reglas de
//! siempre (copia, permiso, archivo personal) y la revisión de Niri.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::ExitCode;

use smooty_core::compositor::Env;
use smooty_core::setup;
use smooty_core::sys::date;

/// Un programa de mentira en `dir` que corre `body` con `sh`.
fn fake(dir: &Path, name: &str, body: &str) {
    let path = dir.join(name);
    fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// Un `Env` con solo `bin` en el `PATH`: ni `localectl` ni los compositores del equipo.
fn env(bin: &Path, runtime: &Path) -> Env {
    Env::from([
        ("PATH".to_string(), bin.display().to_string()),
        ("XDG_RUNTIME_DIR".to_string(), runtime.display().to_string()),
    ])
}

/// Corre `setup` con `answers` como lo que escribe la persona.
fn run(env: &Env, home: &Path, yes: bool, answers: &str) -> (ExitCode, String) {
    let mut out = Vec::new();
    let code = setup::run(env, home, yes, &mut answers.as_bytes(), &mut out);
    (code, String::from_utf8(out).unwrap())
}

struct Caja {
    _dir: tempfile::TempDir,
    bin: std::path::PathBuf,
    home: std::path::PathBuf,
    runtime: std::path::PathBuf,
}

fn sandbox() -> Caja {
    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join("bin");
    let home = dir.path().join("home");
    let runtime = dir.path().join("run");
    for d in [&bin, &home, &runtime] {
        fs::create_dir_all(d).unwrap();
    }
    fs::set_permissions(&runtime, fs::Permissions::from_mode(0o700)).unwrap();
    Caja {
        _dir: dir,
        bin,
        home,
        runtime,
    }
}

const SWAY: &str = r#"[ "$1" = --version ] && echo "sway version 1.10""#;

/// Las copias fechadas de `path` que hay en su carpeta.
fn backups(path: &Path) -> Vec<String> {
    let prefix = format!("{}.bak-", path.file_name().unwrap().to_string_lossy());
    let mut found: Vec<String> = fs::read_dir(path.parent().unwrap())
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with(&prefix))
        .collect();
    found.sort();
    found
}

#[test]
fn setup_writes_each_installed_compositor() {
    let b = sandbox();
    fake(
        &b.bin,
        "niri",
        r#"[ "$1" = --version ] && echo "niri 25.11 (v25.11)""#,
    );
    fake(&b.bin, "sway", SWAY);
    fake(&b.bin, "foot", "");
    fake(&b.bin, "firefox", "");
    let (code, out) = run(&env(&b.bin, &b.runtime), &b.home, false, "");
    assert_eq!(code, ExitCode::SUCCESS, "{out}");

    let niri = fs::read_to_string(b.home.join(".config/niri/config.kdl")).unwrap();
    assert!(niri.starts_with("// Generado por Smooty."), "{niri}");
    let sway = fs::read_to_string(b.home.join(".config/sway/config")).unwrap();
    assert!(sway.starts_with("# Generado por Smooty."), "{sway}");
    // Las apps predeterminadas que están instaladas.
    assert!(sway.contains("bindsym Mod4+Return exec foot"), "{sway}");
    assert!(sway.contains("exec firefox"), "{sway}");
    // Los personales, una sola vez y junto al principal.
    assert!(b.home.join(".config/niri/personal.kdl").is_file());
    assert!(b.home.join(".config/sway/personal.conf").is_file());
    // Los que no están instalados no se tocan.
    assert!(!b.home.join(".config/hypr").exists());
    assert!(!b.home.join(".config/mango").exists());

    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 2, "{out}");
    assert!(lines[0].starts_with("Niri: escrito en "), "{out}");
    assert!(lines[0].contains(".config/niri/config.kdl"), "{out}");
    assert!(lines[1].starts_with("Sway: escrito en "), "{out}");
    // Sin `kitty` ni `zen-browser`, lo que falta se avisa (no hay gestor de archivos).
    assert!(
        lines[1].contains("Abrir el gestor de archivos: no hay una app elegida"),
        "{out}"
    );
}

#[test]
fn setup_prefers_the_first_app_of_each_pair() {
    let b = sandbox();
    fake(&b.bin, "sway", SWAY);
    for app in ["kitty", "foot", "zen-browser", "firefox", "folio"] {
        fake(&b.bin, app, "");
    }
    let (code, out) = run(&env(&b.bin, &b.runtime), &b.home, false, "");
    assert_eq!(code, ExitCode::SUCCESS, "{out}");
    let sway = fs::read_to_string(b.home.join(".config/sway/config")).unwrap();
    assert!(sway.contains("bindsym Mod4+Return exec kitty"), "{sway}");
    assert!(sway.contains("exec zen-browser"), "{sway}");
    assert!(sway.contains("exec folio"), "{sway}");
    assert!(!sway.contains("exec foot"), "{sway}");
    assert!(!out.contains("no hay una app elegida"), "{out}");
}

#[test]
fn setup_asks_when_modified() {
    let b = sandbox();
    fake(&b.bin, "sway", SWAY);
    let path = b.home.join(".config/sway/config");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mine = "# mío\nbindsym Mod4+x exec algo\n";
    fs::write(&path, mine).unwrap();
    let env = env(&b.bin, &b.runtime);

    // Dice que no: nada cambia.
    let (code, out) = run(&env, &b.home, false, "n\n");
    assert_eq!(code, ExitCode::SUCCESS, "{out}");
    assert!(
        out.contains(
            "Tu configuración de Sway tiene cambios tuyos. ¿Guardar una copia y reemplazarla? [s/N]"
        ),
        "{out}"
    );
    assert!(out.contains("Sway: no se tocó "), "{out}");
    assert_eq!(fs::read_to_string(&path).unwrap(), mine);
    assert!(backups(&path).is_empty());

    // Sin respuesta (fin de la entrada), tampoco.
    let (_, out) = run(&env, &b.home, false, "");
    assert!(out.contains("Sway: no se tocó "), "{out}");
    assert_eq!(fs::read_to_string(&path).unwrap(), mine);

    // Con `--yes`: copia y reemplaza, sin preguntar.
    let (code, out) = run(&env, &b.home, true, "");
    assert_eq!(code, ExitCode::SUCCESS, "{out}");
    assert!(!out.contains("¿Guardar una copia"), "{out}");
    let copy = format!("config.bak-{}", date::today());
    assert_eq!(backups(&path), std::slice::from_ref(&copy));
    assert_eq!(
        fs::read_to_string(path.with_file_name(&copy)).unwrap(),
        mine
    );
    assert!(
        out.contains(&format!(
            "copia de lo anterior: {}",
            path.with_file_name(&copy).display()
        )),
        "{out}"
    );
    let new = fs::read_to_string(&path).unwrap();
    assert!(new.starts_with("# Generado por Smooty."), "{new}");

    // Ya es de Smooty: se reescribe sin preguntar ni otra copia.
    let (_, out) = run(&env, &b.home, false, "");
    assert!(!out.contains("¿Guardar una copia"), "{out}");
    assert_eq!(backups(&path), [copy]);
}

#[test]
fn setup_replaces_when_the_answer_is_yes() {
    let b = sandbox();
    fake(&b.bin, "sway", SWAY);
    let path = b.home.join(".config/sway/config");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, "# mío\n").unwrap();
    let (code, out) = run(&env(&b.bin, &b.runtime), &b.home, false, "s\n");
    assert_eq!(code, ExitCode::SUCCESS, "{out}");
    assert_eq!(backups(&path).len(), 1, "{out}");
    assert!(
        fs::read_to_string(&path)
            .unwrap()
            .starts_with("# Generado por Smooty.")
    );
}

#[test]
fn setup_checks_niri_without_include() {
    let b = sandbox();
    let log = b.runtime.join("niri.log");
    // Niri 25.08 no puede incluir: el personal va pegado y se revisa con `niri validate`.
    fake(
        &b.bin,
        "niri",
        &format!(
            r#"[ "$1" = --version ] && {{ echo "niri 25.08"; exit 0; }}
echo "$@" >> '{}'
[ "$1" = validate ] && {{ echo "error: nodo desconocido" >&2; exit 1; }}"#,
            log.display()
        ),
    );
    let personal = b.home.join(".config/smooty/personal/niri");
    fs::create_dir_all(personal.parent().unwrap()).unwrap();
    fs::write(&personal, "esto-no-es-de-niri\n").unwrap();
    let (code, out) = run(&env(&b.bin, &b.runtime), &b.home, true, "");

    assert_eq!(code, ExitCode::FAILURE, "{out}");
    let calls = fs::read_to_string(&log).unwrap();
    assert!(calls.starts_with("validate -c "), "{calls}");
    assert!(
        out.starts_with("Niri: Niri rechaza la configuración con tu archivo personal"),
        "{out}"
    );
    assert!(!b.home.join(".config/niri/config.kdl").exists());
    // El archivo de prueba no queda.
    let left: Vec<_> = fs::read_dir(b.runtime.join("smooty/niri"))
        .unwrap()
        .collect();
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn setup_writes_niri_when_validation_passes() {
    let b = sandbox();
    fake(
        &b.bin,
        "niri",
        r#"[ "$1" = --version ] && echo "niri 25.08"; exit 0"#,
    );
    let (code, out) = run(&env(&b.bin, &b.runtime), &b.home, false, "");
    assert_eq!(code, ExitCode::SUCCESS, "{out}");
    let niri = fs::read_to_string(b.home.join(".config/niri/config.kdl")).unwrap();
    assert!(niri.starts_with("// Generado por Smooty."), "{niri}");
    // Sin `include`, el personal va en la carpeta de Smooty.
    assert!(b.home.join(".config/smooty/personal/niri").is_file());
}

#[test]
fn setup_without_compositors_fails() {
    let b = sandbox();
    let (code, out) = run(&env(&b.bin, &b.runtime), &b.home, true, "");
    assert_eq!(code, ExitCode::FAILURE);
    assert_eq!(
        out,
        "No hay ningún compositor instalado: Hyprland, Niri, Sway o Mango.\n"
    );
}

#[test]
fn setup_respects_generar_no() {
    let b = sandbox();
    fake(&b.bin, "sway", SWAY);
    let config = b.home.join(".config/smooty/config.json");
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(&config, r#"{"generar": "no", "fondo": 2}"#).unwrap();
    // Ni con `--yes`: lo eligió la persona en Ajustes.
    let (code, out) = run(&env(&b.bin, &b.runtime), &b.home, true, "");
    assert_eq!(code, ExitCode::SUCCESS, "{out}");
    assert_eq!(
        out,
        "Sway: no se tocó: elegiste que Smooty no maneje la configuración del compositor (Ajustes → Atajos).\n"
    );
    assert!(!b.home.join(".config/sway").exists());

    // Con otro valor (o un config.json roto), sí.
    fs::write(&config, r#"{"generar": "si"}"#).unwrap();
    let (_, out) = run(&env(&b.bin, &b.runtime), &b.home, false, "");
    assert!(out.starts_with("Sway: escrito en "), "{out}");
    fs::write(&config, "{roto").unwrap();
    let (_, out) = run(&env(&b.bin, &b.runtime), &b.home, false, "");
    assert!(out.starts_with("Sway: escrito en "), "{out}");
}
