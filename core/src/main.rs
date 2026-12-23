use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use smooty_core::color::Style;
use smooty_core::compositor::{Env, Kind, detect};
use smooty_core::config::{Gen, write};
use smooty_core::greeter::{self, Look, auto, host};
use smooty_core::serve::{chosen_seed, image_seeds, palette_event, serve};
use smooty_core::setup;
use smooty_core::themes::Pal;

const USAGE: &str = "uso: smooty-core serve | detect
       smooty-core palette <imagen> [--style vibrante] [--light] [--seed 0]
       smooty-core setup [--yes]
       smooty-core config <compositor> < ajustes.json
       smooty-core greeter-config <compositor> [--layout <xkb>] [--qml <ruta>]
       smooty-core greeter-sync --wallpaper <imagen> [--dir <carpeta>] [--session <nombre>]
       smooty-core greetd-config --command <comando> --user <usuario> < config.toml";

fn process_env() -> Env {
    std::env::vars_os()
        .filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)))
        .collect()
}

fn usage() -> ExitCode {
    eprintln!("{USAGE}");
    ExitCode::from(2)
}

/// `palette <imagen> [--style vibrante] [--light] [--seed 0]`
fn palette(args: &[String]) -> ExitCode {
    let mut path = None;
    let mut style = Style::Vibrante;
    let mut dark = true;
    let mut seed = 0;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--style" => match args.next() {
                Some(s) => style = Style::parse(s),
                None => return usage(),
            },
            "--light" => dark = false,
            "--seed" => match args.next().and_then(|s| s.parse().ok()) {
                Some(n) => seed = n,
                None => return usage(),
            },
            _ if path.is_none() && !arg.starts_with("--") => path = Some(arg),
            _ => return usage(),
        }
    }
    let Some(path) = path else {
        return usage();
    };
    match image_seeds(path) {
        Ok(seeds) => {
            let event = palette_event(seeds, seed, style, dark);
            println!(
                "{}",
                serde_json::to_string(&event).expect("evento serializable")
            );
            ExitCode::SUCCESS
        }
        Err(msg) => {
            eprintln!("{msg}");
            ExitCode::FAILURE
        }
    }
}

/// Lee `--opción valor` de `args`: cada opción de `names`, una vez. Si sobra o falta
/// algo, `None`.
fn options<'a>(args: &'a [String], names: &[&str]) -> Option<Vec<Option<&'a str>>> {
    let mut found = vec![None; names.len()];
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let i = names.iter().position(|name| name == arg)?;
        if found[i].is_some() {
            return None;
        }
        found[i] = Some(args.next()?.as_str());
    }
    Some(found)
}

/// `greeter-config <compositor> [--layout <xkb>] [--qml <ruta>]`: la configuración del
/// compositor mínimo de la pantalla de inicio.
fn greeter_config(args: &[String]) -> ExitCode {
    let Some(kind) = args.first().and_then(|name| Kind::parse(name)) else {
        return usage();
    };
    let Some([layout, qml]) = options(&args[1..], &["--layout", "--qml"])
        .and_then(|found| <[Option<&str>; 2]>::try_from(found).ok())
    else {
        return usage();
    };
    let default_qml = format!("{}/shell/greeter/shell.qml", greeter::SHARE);
    print!(
        "{}",
        host::config(kind, layout.unwrap_or(""), qml.unwrap_or(&default_qml))
    );
    ExitCode::SUCCESS
}

/// El aspecto de fábrica de la pantalla de inicio.
fn factory_look(session: &str) -> Look {
    Look {
        same: true,
        font: "Google Sans Flex".into(),
        redondez: 100,
        rebote: 50,
        velocidad: 100,
        calma: false,
        session: session.into(),
        remember: true,
    }
}

/// `greeter-sync --wallpaper <imagen> [--dir <carpeta>] [--session <nombre>]`: deja en
/// la carpeta de la pantalla de inicio el aspecto de fábrica con la paleta de la imagen.
fn greeter_sync(args: &[String]) -> ExitCode {
    let Some([Some(wallpaper), dir, session]) =
        options(args, &["--wallpaper", "--dir", "--session"])
            .and_then(|found| <[Option<&str>; 3]>::try_from(found).ok())
    else {
        return usage();
    };
    let dir = dir.map_or_else(
        || greeter::Paths::from_env(&process_env()).data,
        PathBuf::from,
    );
    let pal = match image_seeds(wallpaper) {
        Ok(seeds) => {
            let (hue, chroma) = chosen_seed(&seeds, 0);
            Pal::smooty(hue, chroma, Style::Vibrante, true)
        }
        Err(msg) => {
            eprintln!("{msg}");
            return ExitCode::FAILURE;
        }
    };
    let look = factory_look(session.unwrap_or(""));
    match greeter::sync::write(&dir, &look, Some(&pal), Some(Path::new(wallpaper))) {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("{msg}");
            ExitCode::FAILURE
        }
    }
}

/// `greetd-config --command <comando> --user <usuario>`: lee el `config.toml` de greetd
/// por la entrada e imprime el mismo con esa `[default_session]`.
fn greetd_config(args: &[String]) -> ExitCode {
    let Some([Some(command), Some(user)]) = options(args, &["--command", "--user"])
        .and_then(|found| <[Option<&str>; 2]>::try_from(found).ok())
    else {
        return usage();
    };
    let mut old = String::new();
    if let Err(e) = std::io::stdin().read_to_string(&mut old) {
        eprintln!("no se pudo leer la configuración de greetd: {e}");
        return ExitCode::FAILURE;
    }
    print!("{}", auto::default_session(&old, command, user));
    ExitCode::SUCCESS
}

/// `config <compositor>`: lee los ajustes (un `Gen` en JSON) por la entrada e imprime el
/// archivo que Smooty escribiría, sin escribirlo. Los atajos que no se pudieron armar
/// van a stderr.
fn print_config(args: &[String]) -> ExitCode {
    let [name] = args else {
        return usage();
    };
    let Some(kind) = Kind::parse(name) else {
        return usage();
    };
    let env = process_env();
    let Some(home) = env.get("HOME").filter(|home| !home.is_empty()) else {
        eprintln!("falta HOME");
        return ExitCode::FAILURE;
    };
    let mut input = String::new();
    if let Err(e) = std::io::stdin().read_to_string(&mut input) {
        eprintln!("no se pudieron leer los ajustes: {e}");
        return ExitCode::FAILURE;
    }
    // Sin nada, los de fábrica.
    let settings: Gen = if input.trim().is_empty() {
        Gen::default()
    } else {
        match serde_json::from_str(&input) {
            Ok(settings) => settings,
            Err(e) => {
                eprintln!("ajustes inválidos: {e}");
                return ExitCode::FAILURE;
            }
        }
    };
    let (text, _, problems) = write::render(kind, &settings, &env, Path::new(home));
    for problem in problems {
        eprintln!("{problem}");
    }
    print!("{text}");
    ExitCode::SUCCESS
}

/// `setup [--yes]`: configura los compositores instalados.
fn run_setup(args: &[String]) -> ExitCode {
    let yes = match args {
        [] => false,
        [flag] if flag == "--yes" => true,
        _ => return usage(),
    };
    let env = process_env();
    let Some(home) = env.get("HOME").filter(|home| !home.is_empty()).cloned() else {
        eprintln!("falta HOME");
        return ExitCode::FAILURE;
    };
    setup::run(
        &env,
        Path::new(&home),
        yes,
        &mut std::io::stdin().lock(),
        &mut std::io::stdout(),
    )
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("serve") if args.len() == 1 => {
            serve(
                process_env(),
                BufReader::new(std::io::stdin()),
                std::io::stdout(),
            );
            ExitCode::SUCCESS
        }
        Some("detect") => {
            let name = detect(&process_env()).map_or("unknown", |k| k.name());
            println!("{}", serde_json::json!({ "name": name }));
            ExitCode::SUCCESS
        }
        Some("palette") => palette(&args[1..]),
        Some("setup") => run_setup(&args[1..]),
        Some("config") => print_config(&args[1..]),
        Some("greeter-config") => greeter_config(&args[1..]),
        Some("greeter-sync") => greeter_sync(&args[1..]),
        Some("greetd-config") => greetd_config(&args[1..]),
        _ => usage(),
    }
}
