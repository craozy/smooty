//! `smooty-core setup`: escribe la configuración de cada compositor instalado, con
//! los ajustes de fábrica.

use std::io::{BufRead, Write};
use std::path::Path;
use std::process::ExitCode;

use crate::compositor::Env;

/// Configura los compositores instalados en `home`; con `yes`, reemplaza sin
/// preguntar (con copia) los archivos que tienen cambios de la persona.
pub fn run(
    _env: &Env,
    _home: &Path,
    _yes: bool,
    _input: &mut dyn BufRead,
    out: &mut dyn Write,
) -> ExitCode {
    let _ = writeln!(out, "todavía no");
    ExitCode::SUCCESS
}
