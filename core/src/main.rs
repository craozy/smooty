use std::io::BufReader;
use std::process::ExitCode;

use smooty_core::color::Style;
use smooty_core::compositor::{Env, detect};
use smooty_core::serve::{image_seeds, palette_event, serve};

const USAGE: &str =
    "uso: smooty-core serve | detect | palette <imagen> [--style vibrante] [--light] [--seed 0]";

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
        _ => usage(),
    }
}
