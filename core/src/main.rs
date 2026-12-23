use std::process::ExitCode;

use smooty_core::compositor::{Env, detect};

fn main() -> ExitCode {
    match std::env::args().nth(1).as_deref() {
        Some("detect") => {
            let env: Env = std::env::vars_os()
                .filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)))
                .collect();
            let name = detect(&env).map_or("unknown", |k| k.name());
            println!("{}", serde_json::json!({ "name": name }));
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("uso: smooty-core detect");
            ExitCode::from(2)
        }
    }
}
