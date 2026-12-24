//! Las apps con tema (kitty, GTK, Qt, Neovim, Zen, el prompt y las plantillas propias): dónde
//! sale cada una y la línea de importación, que se agrega sola al prender el tema.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::{Pal, template, zen};
use crate::compositor::Env;
use crate::proto::{Custom, Terminal, ThemeApp};
use crate::sys::{date, files};

const KITTY: &str = include_str!("../../templates/kitty.conf");
const GTK: &str = include_str!("../../templates/gtk.css");
const QT: &str = include_str!("../../templates/qt6ct.conf");
const NVIM: &str = include_str!("../../templates/nvim-theme.lua");
const ZEN_CHROME: &str = include_str!("../../templates/zen-chrome.css");
const ZEN_CONTENT: &str = include_str!("../../templates/zen-content.css");
/// Los estilos del prompt: el de fábrica va primero.
const PROMPTS: [(&str, &str); 5] = [
    (
        "pildoras",
        include_str!("../../templates/prompt/pildoras.toml"),
    ),
    ("simple", include_str!("../../templates/prompt/simple.toml")),
    (
        "bloques",
        include_str!("../../templates/prompt/bloques.toml"),
    ),
    (
        "corchetes",
        include_str!("../../templates/prompt/corchetes.toml"),
    ),
    ("minimo", include_str!("../../templates/prompt/minimo.toml")),
];
const PROMPT_SH: &str = include_str!("../../templates/prompt/prompt.sh");
const PROMPT_FISH: &str = include_str!("../../templates/prompt/prompt.fish");

/// Los destinos conocidos, en el orden de sus filas.
const APPS: [&str; 6] = ["kitty", "gtk", "qt", "nvim", "zen", "prompt"];

const GTK_VERSIONS: [&str; 2] = ["3.0", "4.0"];

/// La sección de `qt6ct.conf` donde va la paleta.
const APPEARANCE: &str = "[Appearance]";

/// La letra de kitty si no se eligió ninguna, que instala `install.sh`. Si no está, kitty
/// usa otra.
const KITTY_FONT: &str = "JetBrains Mono";

/// Lo de fábrica de kitty que la persona puede cambiar en su `kitty.conf`: la opción que lo
/// decide y lo que se escribe si no la tiene.
const KITTY_LOOK: [(&str, &str); 2] = [
    (
        "window_padding_width",
        "\n# Aire entre el texto y el borde de la ventana.\nwindow_padding_width 12\n",
    ),
    (
        "cursor_trail",
        "\n# El cursor deja una estela al moverse, como smear-cursor en Neovim.\n\
         cursor_trail 1\ncursor_trail_decay 0.1 0.4\ncursor_trail_start_threshold 0\n",
    ),
];

/// Cuántos `include` de kitty se siguen, uno dentro de otro.
const KITTY_INCLUDES: usize = 5;

/// La línea del prompt en bash y zsh, y en fish. Con `$HOME`, no hay nada que escapar; sin
/// el archivo (el prompt apagado), no hace nada.
const LINE_SH: &str = r#"[ -r "$HOME/.config/smooty/themes/prompt.sh" ] && . "$HOME/.config/smooty/themes/prompt.sh""#;
const LINE_FISH: &str = r#"test -r "$HOME/.config/smooty/themes/prompt.fish"; and source "$HOME/.config/smooty/themes/prompt.fish""#;

/// Las rutas de plantillas propias que ya escribió Smooty, dentro de `themes`.
const OWNED: &str = "propias";

/// La configuración de Starship de `style`; si no se conoce, la de fábrica.
fn prompt_style(style: &str) -> &'static str {
    let found = PROMPTS.iter().find(|(id, _)| *id == style);
    found.unwrap_or(&PROMPTS[0]).1
}

/// Las rutas de los temas.
pub struct Paths {
    pub home: PathBuf,
    /// `~/.config/smooty/themes`.
    pub themes: PathBuf,
    /// La carpeta de configuración (`$XDG_CONFIG_HOME` o `~/.config`), donde busca Zen.
    pub config: PathBuf,
    /// El archivo que lee la shell de la persona y la línea que carga el prompt; `None`
    /// si no es bash, zsh ni fish.
    rc: Option<(PathBuf, &'static str)>,
}

/// Según `$SHELL`: el archivo que lee al abrirse y la línea que va en él.
fn shell_rc(env: &Env, home: &Path) -> Option<(PathBuf, &'static str)> {
    match Path::new(env.get("SHELL")?).file_name()?.to_str()? {
        "bash" => Some((home.join(".bashrc"), LINE_SH)),
        "zsh" => {
            let dir = env.get("ZDOTDIR").map(PathBuf::from);
            let dir = dir.filter(|dir| dir.is_absolute());
            Some((dir.unwrap_or_else(|| home.into()).join(".zshrc"), LINE_SH))
        }
        "fish" => Some((home.join(".config/fish/config.fish"), LINE_FISH)),
        _ => None,
    }
}

impl Paths {
    /// `None` sin un `HOME` absoluto.
    pub fn from_env(env: &Env) -> Option<Paths> {
        let home = PathBuf::from(env.get("HOME")?);
        home.is_absolute().then(|| Paths {
            themes: home.join(".config/smooty/themes"),
            config: zen::config_home(env, &home),
            rc: shell_rc(env, &home),
            home,
        })
    }

    /// El archivo de la persona donde va la línea de `id`; en GTK, el de 3.0.
    fn import_file(&self, id: &str) -> Option<PathBuf> {
        let file = match id {
            "kitty" => ".config/kitty/kitty.conf",
            "gtk" => ".config/gtk-3.0/gtk.css",
            "qt" => ".config/qt6ct/qt6ct.conf",
            "prompt" => return self.rc.as_ref().map(|(file, _)| file.clone()),
            _ => return None,
        };
        Some(self.home.join(file))
    }

    /// `path` con `~/` expandido.
    fn expand(&self, path: &str) -> PathBuf {
        path.strip_prefix("~/")
            .map_or_else(|| PathBuf::from(path), |rest| self.home.join(rest))
    }

    /// Adónde va cada plantilla de `id`.
    fn outputs(&self, id: &str, terminal: &Terminal) -> Vec<(&'static str, PathBuf)> {
        let theme = |name: &str| self.themes.join(name);
        match id {
            "kitty" => vec![(KITTY, theme("kitty.conf"))],
            "gtk" => GTK_VERSIONS
                .iter()
                .map(|v| (GTK, theme(&format!("gtk-{v}.css"))))
                .collect(),
            "qt" => vec![(QT, theme("qt6ct.conf"))],
            // Solo en una configuración que puso Smooty.
            "nvim" if self.home.join(".config/nvim/.smooty").exists() => {
                vec![(NVIM, self.home.join(".config/nvim/lua/plugins/theme.lua"))]
            }
            "zen" => {
                let mut out = vec![
                    (ZEN_CHROME, theme("zen/userChrome.css")),
                    (ZEN_CONTENT, theme("zen/userContent.css")),
                ];
                // El flatpak de Zen no ve `~/.config`: una copia dentro de su perfil.
                if let Some(dir) = zen::flatpak_colors(&self.home, &self.config) {
                    out.push((ZEN_CHROME, dir.join("userChrome.css")));
                    out.push((ZEN_CONTENT, dir.join("userContent.css")));
                }
                out
            }
            "prompt" => vec![
                (prompt_style(&terminal.prompt), theme("starship.toml")),
                (PROMPT_SH, theme("prompt.sh")),
                (PROMPT_FISH, theme("prompt.fish")),
            ],
            _ => Vec::new(),
        }
    }

    /// Los archivos de GTK y la línea que va en cada uno.
    fn gtk_imports(&self) -> [(PathBuf, String); 2] {
        GTK_VERSIONS.map(|v| {
            let css = self.themes.join(format!("gtk-{v}.css"));
            (
                self.home.join(format!(".config/gtk-{v}/gtk.css")),
                format!("@import url(\"file://{}\");", css.display()),
            )
        })
    }

    fn kitty_line(&self) -> String {
        format!("include {}", self.themes.join("kitty.conf").display())
    }

    /// Si la persona ya eligió `option` de kitty, en su `kitty.conf` o en lo que incluye.
    /// La línea de Smooty suele ir al final y le ganaría.
    fn kitty_sets(&self, option: &str) -> bool {
        let conf = self.home.join(".config/kitty/kitty.conf");
        self.sets(&conf, option, KITTY_INCLUDES)
    }

    fn sets(&self, conf: &Path, option: &str, depth: usize) -> bool {
        // El tema de Smooty no cuenta: es donde va lo de fábrica.
        if depth == 0 || conf == self.themes.join("kitty.conf") {
            return false;
        }
        let Ok(text) = fs::read_to_string(conf) else {
            return false;
        };
        text.lines().any(|line| {
            let (key, value) = line
                .trim()
                .split_once(char::is_whitespace)
                .unwrap_or((line.trim(), ""));
            match key {
                _ if key == option => true,
                // No se sabe qué traen: por las dudas, no se toca.
                "globinclude" | "envinclude" | "geninclude" => true,
                "include" => {
                    let file = self.expand(value.trim());
                    let dir = conf.parent().unwrap_or(&self.home);
                    self.sets(&dir.join(file), option, depth - 1)
                }
                _ => false,
            }
        })
    }

    /// La letra y el tamaño que van en el tema de kitty. Lo elegido en Ajustes siempre; sin
    /// elegir, la de fábrica si la persona no tiene otra, y el tamaño que ya hubiera.
    fn kitty_font(&self, terminal: &Terminal) -> String {
        // En una sola línea: el resto sería otra opción de kitty.
        let chosen: String = terminal.font.chars().filter(|c| !c.is_control()).collect();
        let font = match chosen.trim() {
            "" if self.kitty_sets("font_family") => None,
            "" => Some(KITTY_FONT),
            font => Some(font),
        };
        let mut text = String::new();
        if let Some(font) = font {
            text += &format!("\n# Se elige en Ajustes → Terminal.\nfont_family {font}\n");
        }
        if terminal.size > 0 {
            text += &format!("font_size {}\n", terminal.size);
        }
        text
    }

    /// El margen y la estela del cursor de fábrica, si la persona no eligió otros.
    fn kitty_look(&self) -> String {
        let mut text = String::new();
        for (option, lines) in KITTY_LOOK {
            if !self.kitty_sets(option) {
                text += lines;
            }
        }
        text
    }

    fn qt_keys(&self) -> [(&'static str, String); 2] {
        let scheme = self.themes.join("qt6ct.conf");
        [
            ("color_scheme_path", scheme.display().to_string()),
            ("custom_palette", "true".into()),
        ]
    }
}

/// Escribe los temas prendidos (solo los que cambiaron) y las plantillas propias, y
/// devuelve una fila por destino conocido y una por plantilla propia (`propia:<salida>`).
pub fn render_all(p: &Paths, pal: &Pal, on: &[String], custom: &[Custom]) -> Vec<ThemeApp> {
    render_changed(p, pal, on, custom, &Terminal::default()).0
}

/// Como [`render_all`], diciendo además cuáles de los destinos conocidos cambiaron.
pub(super) fn render_changed(
    p: &Paths,
    pal: &Pal,
    on: &[String],
    custom: &[Custom],
    terminal: &Terminal,
) -> (Vec<ThemeApp>, Vec<&'static str>) {
    let mut rows = status(p, on);
    let mut changed = Vec::new();
    for (row, id) in rows.iter_mut().zip(APPS) {
        if !row.on {
            // Apagado, el prompt de Smooty se va: la línea de la shell queda sin efecto.
            if id == "prompt" {
                row.msg = remove(p.outputs(id, terminal));
            }
            continue;
        }
        let mut msgs = Vec::new();
        if id == "prompt" && p.rc.is_none() {
            msgs.push("el prompt anda en bash, zsh y fish, y tu shell es otra".into());
        }
        for (tpl, out) in p.outputs(id, terminal) {
            let (mut text, unknown) = template::render(tpl, pal);
            note_unknown(&mut msgs, unknown);
            if id == "kitty" {
                text += &p.kitty_look();
                text += &p.kitty_font(terminal);
            }
            match write_if_changed(&out, text.as_bytes()) {
                Ok(true) if !changed.contains(&id) => changed.push(id),
                Ok(_) => {}
                Err(e) => msgs.push(format!("no se pudo escribir {}: {e}", out.display())),
            }
        }
        // Sin la línea de importación el tema no se ve: se agrega sola, con copia.
        if !row.file.is_empty() && !row.linked {
            match link(id, p, &date::today()) {
                Ok(()) => {
                    row.linked = is_linked(id, p);
                    if !changed.contains(&id) {
                        changed.push(id);
                    }
                }
                Err(msg) => msgs.push(msg),
            }
        }
        row.msg = msgs.join("; ");
    }
    rows.extend(render_custom(p, pal, custom));
    (rows, changed)
}

/// Borra las salidas que haya; devuelve los errores.
fn remove(outputs: Vec<(&str, PathBuf)>) -> String {
    let errors = outputs
        .iter()
        .filter_map(|(_, out)| match fs::remove_file(out) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => {
                Some(format!("no se pudo borrar {}: {e}", out.display()))
            }
            _ => None,
        });
    errors.collect::<Vec<_>>().join("; ")
}

/// Las filas de los destinos conocidos, sin escribir nada.
pub(super) fn status(p: &Paths, on: &[String]) -> Vec<ThemeApp> {
    APPS.iter()
        .map(|&id| ThemeApp {
            id: id.into(),
            on: on.iter().any(|app| app == id),
            linked: is_linked(id, p),
            file: p
                .import_file(id)
                .map_or_else(String::new, |file| file.display().to_string()),
            msg: String::new(),
        })
        .collect()
}

/// Agrega a `msgs` lo que la plantilla no entendió.
fn note_unknown(msgs: &mut Vec<String>, unknown: Vec<String>) {
    if !unknown.is_empty() {
        msgs.push(format!("plantilla: no entendí {}", unknown.join(", ")));
    }
}

/// Escribe `bytes` si el archivo no dice ya eso; `true` si escribió.
fn write_if_changed(path: &Path, bytes: &[u8]) -> io::Result<bool> {
    if fs::read(path).is_ok_and(|old| old == bytes) {
        return Ok(false);
    }
    files::write_atomic(path, bytes)?;
    Ok(true)
}

/// Las plantillas propias. Un archivo de salida que Smooty no escribió se copia antes
/// de reemplazarlo; los que ya son suyos quedan anotados en `themes/propias`.
fn render_custom(p: &Paths, pal: &Pal, custom: &[Custom]) -> Vec<ThemeApp> {
    let record = p.themes.join(OWNED);
    let before = fs::read_to_string(&record).unwrap_or_default();
    // Las que se sacan de la lista dejan de ser de Smooty: si vuelven, se copian.
    let mut owned = Vec::new();
    let rows = custom
        .iter()
        .map(|c| {
            let out = p.expand(&c.output);
            let name = out.display().to_string();
            let ours = before.lines().any(|line| line == name);
            let mut msgs = Vec::new();
            match render_one(p, pal, &c.input, &out, ours, &mut msgs) {
                Ok(()) => owned.push(name),
                Err(msg) => {
                    msgs.push(msg);
                    if ours {
                        owned.push(name);
                    }
                }
            }
            ThemeApp {
                id: format!("propia:{}", c.output),
                on: true,
                linked: false,
                file: String::new(),
                msg: msgs.join("; "),
            }
        })
        .collect();
    let after: String = owned.iter().map(|name| format!("{name}\n")).collect();
    if after != before {
        // Si no se puede anotar, la próxima vez se hace una copia de más.
        let _ = files::write_atomic(&record, after.as_bytes());
    }
    rows
}

fn render_one(
    p: &Paths,
    pal: &Pal,
    input: &str,
    out: &Path,
    ours: bool,
    msgs: &mut Vec<String>,
) -> Result<(), String> {
    let input = p.expand(input);
    if !out.is_absolute() {
        return Err(format!(
            "la ruta del resultado tiene que empezar con / o ~/: {}",
            out.display()
        ));
    }
    let same = out == input
        || matches!((fs::canonicalize(out), fs::canonicalize(&input)), (Ok(a), Ok(b)) if a == b);
    if same {
        return Err("el resultado y la plantilla son la misma ruta".into());
    }
    let tpl = fs::read_to_string(&input)
        .map_err(|e| format!("no se pudo leer la plantilla {}: {e}", input.display()))?;
    let (text, unknown) = template::render(&tpl, pal);
    note_unknown(msgs, unknown);
    let cannot = |e: io::Error| format!("no se pudo escribir {}: {e}", out.display());
    match fs::read(out) {
        Ok(old) if old == text.as_bytes() => return Ok(()),
        Ok(_) if !ours => {
            files::backup(out, &date::today()).map_err(cannot)?;
        }
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(cannot(e)),
    }
    files::write_atomic(out, text.as_bytes()).map_err(cannot)
}

/// Si la línea de importación de `id` ya está (en GTK, en los dos archivos).
pub fn is_linked(id: &str, p: &Paths) -> bool {
    let has = |file: &Path, line: &str| {
        fs::read_to_string(file).is_ok_and(|text| text.lines().any(|l| l.trim() == line))
    };
    match id {
        "kitty" => p
            .import_file(id)
            .is_some_and(|file| has(&file, &p.kitty_line())),
        "gtk" => p.gtk_imports().iter().all(|(file, line)| has(file, line)),
        "qt" => p.import_file(id).is_some_and(|file| {
            fs::read_to_string(file).is_ok_and(|text| qt_with_keys(&text, &p.qt_keys()) == text)
        }),
        "prompt" => p.rc.as_ref().is_some_and(|(file, line)| has(file, line)),
        _ => false,
    }
}

/// Agrega la línea de importación de `id` si falta, con una copia antes. Crea el
/// archivo si no existe.
pub fn link(id: &str, p: &Paths, date: &str) -> Result<(), String> {
    let no_line = || format!("{id} no usa una línea de importación");
    let file = p.import_file(id).ok_or_else(no_line)?;
    match id {
        "kitty" | "prompt" => {
            let line = match &p.rc {
                Some((_, line)) if id == "prompt" => line.to_string(),
                _ => p.kitty_line(),
            };
            edit(&file, date, |old| {
                if old.lines().any(|l| l.trim() == line) {
                    return old.to_string();
                }
                let gap = if old.is_empty() || old.ends_with('\n') {
                    ""
                } else {
                    "\n"
                };
                format!("{old}{gap}{line}\n")
            })
        }
        "gtk" => p.gtk_imports().iter().try_for_each(|(file, line)| {
            // `@import` solo vale antes de las reglas: va al principio.
            edit(file, date, |old| {
                if old.lines().any(|l| l.trim() == line) {
                    old.to_string()
                } else {
                    format!("{line}\n{old}")
                }
            })
        }),
        _ => edit(&file, date, |old| qt_with_keys(old, &p.qt_keys())),
    }
}

/// Cambia el texto de `file` con `change`; si queda distinto, lo copia y lo escribe.
/// Un archivo que no se puede leer no se toca.
fn edit(file: &Path, date: &str, change: impl FnOnce(&str) -> String) -> Result<(), String> {
    let cannot = |e: io::Error| format!("no se pudo cambiar {}: {e}", file.display());
    let old = match fs::read_to_string(file) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(cannot(e)),
    };
    let new = change(&old);
    if new == old {
        return Ok(());
    }
    files::backup(file, date).map_err(cannot)?;
    files::write_atomic(file, new.as_bytes()).map_err(cannot)
}

/// `text` con `keys` puestas dentro de `[Appearance]`; lo demás queda igual.
fn qt_with_keys(text: &str, keys: &[(&str, String)]) -> String {
    let mut lines: Vec<String> = text.split_inclusive('\n').map(String::from).collect();
    if let Some(last) = lines.last_mut()
        && !last.ends_with('\n')
    {
        last.push('\n');
    }
    let start = match lines.iter().position(|l| l.trim() == APPEARANCE) {
        Some(at) => at + 1,
        None => {
            lines.push(format!("{APPEARANCE}\n"));
            lines.len()
        }
    };
    let end = lines[start..]
        .iter()
        .position(|l| l.trim_start().starts_with('['))
        .map_or(lines.len(), |n| start + n);
    let mut missing = Vec::new();
    for (key, value) in keys {
        let line = format!("{key}={value}\n");
        let found = lines[start..end]
            .iter_mut()
            .find(|l| l.split_once('=').is_some_and(|(k, _)| k.trim() == *key));
        match found {
            Some(old) => *old = line,
            None => missing.push(line),
        }
    }
    for line in missing {
        lines.insert(start, line);
    }
    lines.concat()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::Style;
    use std::fs;
    use std::time::{Duration, SystemTime};

    const DATE: &str = "2026-12-23";

    fn setup() -> (tempfile::TempDir, Paths) {
        let dir = tempfile::tempdir().unwrap();
        let env = Env::from([("HOME".into(), dir.path().display().to_string())]);
        let paths = Paths::from_env(&env).unwrap();
        (dir, paths)
    }

    fn pal() -> Pal {
        Pal::smooty(302.0, 0.14, Style::Vibrante, true)
    }

    fn ids(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|id| id.to_string()).collect()
    }

    fn row<'a>(rows: &'a [ThemeApp], id: &str) -> &'a ThemeApp {
        rows.iter().find(|row| row.id == id).unwrap()
    }

    fn put(path: &std::path::Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(path: &std::path::Path) -> String {
        fs::read_to_string(path).unwrap()
    }

    fn custom(input: &str, output: &str) -> Custom {
        Custom {
            input: input.into(),
            output: output.into(),
        }
    }

    #[test]
    fn paths_need_an_absolute_home() {
        assert!(Paths::from_env(&Env::new()).is_none());
        let env = Env::from([("HOME".into(), "casa".into())]);
        assert!(Paths::from_env(&env).is_none());
        let env = Env::from([("HOME".into(), "/casa".into())]);
        let paths = Paths::from_env(&env).unwrap();
        assert_eq!(paths.themes, PathBuf::from("/casa/.config/smooty/themes"));
    }

    #[test]
    fn renders_only_enabled() {
        let (_dir, p) = setup();
        let rows = render_all(&p, &pal(), &ids(&["kitty"]), &[]);
        assert!(p.themes.join("kitty.conf").is_file());
        assert!(!p.themes.join("gtk-3.0.css").exists());
        assert!(!p.themes.join("qt6ct.conf").exists());
        assert!(!p.themes.join("zen").exists());
        let listed: Vec<&str> = rows.iter().map(|row| row.id.as_str()).collect();
        assert_eq!(listed, ["kitty", "gtk", "qt", "nvim", "zen", "prompt"]);
        let kitty = row(&rows, "kitty");
        assert!(kitty.on && kitty.linked);
        let conf = p.home.join(".config/kitty/kitty.conf");
        assert_eq!(kitty.file, conf.display().to_string());
        assert!(!row(&rows, "gtk").on);
        assert_eq!(row(&rows, "nvim").file, "");
    }

    #[test]
    fn gtk_qt_and_zen_outputs() {
        let (_dir, p) = setup();
        render_all(&p, &pal(), &ids(&["gtk", "qt", "zen"]), &[]);
        assert_eq!(
            read(&p.themes.join("gtk-3.0.css")),
            read(&p.themes.join("gtk-4.0.css"))
        );
        assert!(read(&p.themes.join("qt6ct.conf")).contains("[ColorScheme]"));
        assert!(p.themes.join("zen/userChrome.css").is_file());
        assert!(p.themes.join("zen/userContent.css").is_file());
    }

    #[test]
    fn zen_flatpak_gets_a_copy_in_its_profile() {
        let (_dir, p) = setup();
        let root = p.home.join(".var/app/app.zen_browser.zen/.zen");
        put(
            &root.join("profiles.ini"),
            "[Install1]\nDefault=x.default\n",
        );
        fs::create_dir_all(root.join("x.default")).unwrap();
        let colors = root.join("x.default/chrome/smooty");

        // Sin preparar el perfil, no se escribe nada en él.
        render_all(&p, &pal(), &ids(&["zen"]), &[]);
        assert!(!colors.exists());

        let no_sudo = |_: &[&str], _: &[u8]| -> io::Result<Vec<u8>> { panic!("sin sudo") };
        let secret = crate::proto::Secret("clave".into());
        zen::install(&p.home, &p.config, &secret, &|_| None, &no_sudo, DATE);
        render_all(&p, &pal(), &ids(&["zen"]), &[]);
        for name in ["userChrome.css", "userContent.css"] {
            let copy = read(&colors.join(name));
            assert_eq!(copy, read(&p.themes.join("zen").join(name)), "{name}");
            assert!(copy.contains(&pal().colors["pri"]), "{name}");
        }
    }

    #[test]
    fn nvim_needs_marker() {
        let (_dir, p) = setup();
        let theme = p.home.join(".config/nvim/lua/plugins/theme.lua");
        render_all(&p, &pal(), &ids(&["nvim"]), &[]);
        assert!(!theme.exists());
        put(&p.home.join(".config/nvim/.smooty"), "");
        render_all(&p, &pal(), &ids(&["nvim"]), &[]);
        assert!(read(&theme).contains("bjarneo/aether.nvim"));
    }

    #[test]
    fn custom_expands_home() {
        let (_dir, p) = setup();
        put(&p.home.join("mia.tpl"), "fijo\n");
        let rows = render_all(&p, &pal(), &[], &[custom("~/mia.tpl", "~/sale/mia.conf")]);
        assert_eq!(read(&p.home.join("sale/mia.conf")), "fijo\n");
        let row = row(&rows, "propia:~/sale/mia.conf");
        assert!(
            row.on && row.file.is_empty() && row.msg.is_empty(),
            "{row:?}"
        );
    }

    #[test]
    fn custom_backs_up_a_foreign_file_once() {
        let (_dir, p) = setup();
        let out = p.home.join("app.conf");
        put(&out, "mío\n");
        put(&p.home.join("mia.tpl"), "uno\n");
        let list = [custom("~/mia.tpl", "~/app.conf")];
        render_all(&p, &pal(), &[], &list);
        let copy = p
            .home
            .join(format!("app.conf.bak-{}", crate::sys::date::today()));
        assert_eq!(read(&copy), "mío\n");
        assert_eq!(read(&out), "uno\n");
        put(&p.home.join("mia.tpl"), "dos\n");
        render_all(&p, &pal(), &[], &list);
        assert_eq!(read(&out), "dos\n");
        assert_eq!(read(&copy), "mío\n");
        let copies = fs::read_dir(&p.home)
            .unwrap()
            .filter(|e| {
                let name = e.as_ref().unwrap().file_name();
                name.to_string_lossy().contains(".bak-")
            })
            .count();
        assert_eq!(copies, 1);
    }

    #[test]
    fn custom_errors_are_reported_and_nothing_is_lost() {
        let (_dir, p) = setup();
        put(&p.home.join("mia.tpl"), "plantilla\n");
        let rows = render_all(
            &p,
            &pal(),
            &[],
            &[
                custom("~/no-esta.tpl", "~/a.conf"),
                custom("~/mia.tpl", "relativa.conf"),
                custom("~/mia.tpl", "~/mia.tpl"),
            ],
        );
        for (id, what) in [
            ("propia:~/a.conf", "no se pudo leer la plantilla"),
            ("propia:relativa.conf", "ruta"),
            ("propia:~/mia.tpl", "misma"),
        ] {
            let msg = &row(&rows, id).msg;
            assert!(msg.contains(what), "{id}: {msg}");
        }
        assert!(!p.home.join("a.conf").exists());
        assert_eq!(read(&p.home.join("mia.tpl")), "plantilla\n");
    }

    #[test]
    fn write_errors_go_to_msg() {
        let (_dir, p) = setup();
        fs::create_dir_all(p.themes.join("kitty.conf")).unwrap();
        let rows = render_all(&p, &pal(), &ids(&["kitty"]), &[]);
        let msg = &row(&rows, "kitty").msg;
        assert!(msg.contains("kitty.conf"), "{msg}");
    }

    #[test]
    fn unchanged_content_not_rewritten() {
        let (_dir, p) = setup();
        render_all(&p, &pal(), &ids(&["kitty"]), &[]);
        let file = p.themes.join("kitty.conf");
        let old = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
        fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(old)
            .unwrap();
        render_all(&p, &pal(), &ids(&["kitty"]), &[]);
        assert_eq!(fs::metadata(&file).unwrap().modified().unwrap(), old);
    }

    /// Un tema prendido agrega solo su línea de importación, con copia fechada de lo que
    /// había; uno apagado no toca nada.
    #[test]
    fn enabled_themes_add_their_line_by_themselves() {
        let (_dir, p) = setup_with(&[("SHELL", "/bin/bash")]);
        let kitty = p.home.join(".config/kitty/kitty.conf");
        put(&kitty, "font_size 12\n");
        let on = ids(&["kitty", "gtk", "qt", "prompt"]);

        let (rows, changed) = render_changed(&p, &pal(), &on, &[], &Terminal::default());
        for id in ["kitty", "gtk", "qt", "prompt"] {
            let row = row(&rows, id);
            assert!(row.linked && row.msg.is_empty(), "{row:?}");
            assert!(is_linked(id, &p), "{id}");
        }
        assert!(changed.contains(&"kitty"), "{changed:?}");
        let line = format!("include {}", p.themes.join("kitty.conf").display());
        assert_eq!(read(&kitty), format!("font_size 12\n{line}\n"));
        let copy = kitty.with_file_name(format!("kitty.conf.bak-{}", date::today()));
        assert_eq!(read(&copy), "font_size 12\n");

        // La segunda vez no hay nada que agregar ni copiar.
        render_all(&p, &pal(), &on, &[]);
        assert_eq!(read(&kitty), format!("font_size 12\n{line}\n"));
        let copies = fs::read_dir(kitty.parent().unwrap()).unwrap().count();
        assert_eq!(copies, 2);

        // Apagados, nada.
        let (_dir, p) = setup_with(&[("SHELL", "/bin/bash")]);
        let rows = render_all(&p, &pal(), &[], &[]);
        assert!(rows.iter().all(|row| !row.linked), "{rows:?}");
        assert!(!p.home.join(".config/kitty").exists());
        assert!(!p.home.join(".config/gtk-3.0").exists());
        assert!(!p.home.join(".bashrc").exists());
    }

    /// Si no se puede agregar la línea, el error sale en la fila y el archivo queda igual.
    #[test]
    fn line_errors_go_to_msg() {
        let (_dir, p) = setup();
        let conf = p.home.join(".config/kitty/kitty.conf");
        fs::create_dir_all(conf.parent().unwrap()).unwrap();
        fs::write(&conf, b"\xff\xfe").unwrap();
        let rows = render_all(&p, &pal(), &ids(&["kitty"]), &[]);
        let kitty = row(&rows, "kitty");
        assert!(!kitty.linked, "{kitty:?}");
        assert!(kitty.msg.contains("kitty.conf"), "{}", kitty.msg);
        assert_eq!(fs::read(&conf).unwrap(), b"\xff\xfe");
    }

    #[test]
    fn link_kitty_appends_once_with_backup() {
        let (_dir, p) = setup();
        let conf = p.home.join(".config/kitty/kitty.conf");
        put(&conf, "font_size 12");
        assert!(!is_linked("kitty", &p));
        link("kitty", &p, DATE).unwrap();
        link("kitty", &p, DATE).unwrap();
        let line = format!("include {}", p.themes.join("kitty.conf").display());
        assert_eq!(read(&conf), format!("font_size 12\n{line}\n"));
        assert!(is_linked("kitty", &p));
        let dir = conf.parent().unwrap();
        assert_eq!(read(&dir.join("kitty.conf.bak-2026-12-23")), "font_size 12");
        assert!(!dir.join("kitty.conf.bak-2026-12-23-2").exists());
    }

    /// Como `setup`, con `vars` además de HOME.
    fn setup_with(vars: &[(&str, &str)]) -> (tempfile::TempDir, Paths) {
        let dir = tempfile::tempdir().unwrap();
        let mut env = Env::from([("HOME".into(), dir.path().display().to_string())]);
        for (key, value) in vars {
            env.insert(key.to_string(), value.to_string());
        }
        let paths = Paths::from_env(&env).unwrap();
        (dir, paths)
    }

    #[test]
    fn prompt_fits_in_one_line() {
        for (id, text) in PROMPTS {
            assert!(!text.contains("line_break"), "{id}");
            assert!(text.contains("\nadd_newline = false\n"), "{id}");
        }
    }

    #[test]
    fn prompt_goes_away_when_turned_off() {
        let (_dir, p) = setup_with(&[("SHELL", "/bin/bash")]);
        let files = ["starship.toml", "prompt.sh", "prompt.fish"].map(|f| p.themes.join(f));
        let rows = render_all(&p, &pal(), &ids(&["prompt"]), &[]);
        assert!(files.iter().all(|f| f.is_file()));
        assert_eq!(row(&rows, "prompt").msg, "");
        render_all(&p, &pal(), &[], &[]);
        assert!(files.iter().all(|f| !f.exists()));
        // Otra vez apagado, sin nada que borrar.
        let rows = render_all(&p, &pal(), &[], &[]);
        assert_eq!(row(&rows, "prompt").msg, "");
    }

    #[test]
    fn prompt_line_goes_in_the_file_of_the_shell() {
        let sh = r#"[ -r "$HOME/.config/smooty/themes/prompt.sh" ] && . "$HOME/.config/smooty/themes/prompt.sh""#;
        let fish = r#"test -r "$HOME/.config/smooty/themes/prompt.fish"; and source "$HOME/.config/smooty/themes/prompt.fish""#;
        for (shell, file, line) in [
            ("/bin/bash", ".bashrc", sh),
            ("/usr/bin/zsh", ".zshrc", sh),
            ("/usr/bin/fish", ".config/fish/config.fish", fish),
        ] {
            let (_dir, p) = setup_with(&[("SHELL", shell)]);
            let rc = p.home.join(file);
            put(&rc, "alias ll='ls -l'\n");
            assert!(!is_linked("prompt", &p), "{shell}");
            link("prompt", &p, DATE).unwrap();
            link("prompt", &p, DATE).unwrap();
            assert_eq!(read(&rc), format!("alias ll='ls -l'\n{line}\n"), "{shell}");
            assert!(is_linked("prompt", &p), "{shell}");
            let copy = p.home.join(format!("{file}.bak-{DATE}"));
            assert_eq!(read(&copy), "alias ll='ls -l'\n", "{shell}");
            let rows = render_all(&p, &pal(), &ids(&["prompt"]), &[]);
            assert_eq!(row(&rows, "prompt").file, rc.display().to_string());
        }
    }

    #[test]
    fn prompt_respects_zdotdir() {
        let zdot = tempfile::tempdir().unwrap();
        let dir = zdot.path().display().to_string();
        let (_dir, p) = setup_with(&[("SHELL", "/bin/zsh"), ("ZDOTDIR", &dir)]);
        link("prompt", &p, DATE).unwrap();
        assert!(zdot.path().join(".zshrc").is_file());
        assert!(!p.home.join(".zshrc").exists());
    }

    #[test]
    fn prompt_says_when_the_shell_is_unknown() {
        for vars in [&[][..], &[("SHELL", "/usr/bin/nu")]] {
            let (_dir, p) = setup_with(vars);
            let rows = render_all(&p, &pal(), &ids(&["prompt"]), &[]);
            let prompt = row(&rows, "prompt");
            assert_eq!(prompt.file, "");
            assert!(prompt.msg.contains("bash, zsh y fish"), "{}", prompt.msg);
            assert!(link("prompt", &p, DATE).is_err());
        }
    }

    /// La línea, en un bash de verdad con un `starship` de mentira: solo hace algo en una
    /// terminal interactiva que no sea la consola, y nunca falla.
    #[test]
    fn prompt_line_never_breaks_bash() {
        use std::os::unix::fs::PermissionsExt;
        use std::process::Command;
        let (_dir, p) = setup_with(&[("SHELL", "/bin/bash")]);
        link("prompt", &p, DATE).unwrap();
        let bin = p.home.join("bin");
        let starship = bin.join("starship");
        put(&starship, "#!/bin/sh\necho 'PS1=smooty'\n");
        fs::set_permissions(&starship, fs::Permissions::from_mode(0o755)).unwrap();
        // Con `setsid`: un bash interactivo en segundo plano se pelea por la terminal y
        // dejaría detenidas las pruebas.
        let shell = |term: &str, path: &Path, args: &[&str]| {
            let out = Command::new("/usr/bin/setsid")
                .args(["-w", "/bin/bash"])
                .args(args)
                .env_clear()
                .env("HOME", &p.home)
                .env("TERM", term)
                .env("PATH", path)
                .output()
                .unwrap();
            let err = String::from_utf8_lossy(&out.stderr);
            assert!(!err.contains("prompt.sh"), "{err}");
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        };
        let show = "echo \"$PS1|$STARSHIP_CONFIG\"";
        let rc = p.home.join(".bashrc").display().to_string();
        let inter = ["--rcfile", &rc, "-i", "-c", show];
        // Sin los archivos (apagado), nada.
        assert!(shell("xterm-kitty", &bin, &inter).ends_with('|'));
        render_all(&p, &pal(), &ids(&["prompt"]), &[]);
        let config = p.themes.join("starship.toml").display().to_string();
        assert_eq!(
            shell("xterm-kitty", &bin, &inter),
            format!("smooty|{config}")
        );
        // En la consola, en un guion que lee el .bashrc y sin starship, tampoco.
        assert!(shell("linux", &bin, &inter).ends_with('|'));
        let script = format!(". '{rc}'; {show}");
        assert_eq!(shell("xterm-kitty", &bin, &["-c", &script]), "|");
        assert!(shell("xterm-kitty", &p.home, &inter).ends_with('|'));
    }

    #[test]
    fn kitty_font_unless_the_person_chose_one() {
        const FONT: &str = "\nfont_family JetBrains Mono\n";
        let theme = |conf: Option<&str>, other: &str| {
            let (_dir, p) = setup();
            if let Some(conf) = conf {
                put(&p.home.join(".config/kitty/kitty.conf"), conf);
            }
            put(&p.home.join(".config/kitty/letras.conf"), other);
            link("kitty", &p, DATE).unwrap();
            // Dos veces: la segunda ya hay un tema con la letra, que no cuenta como elegida.
            render_all(&p, &pal(), &ids(&["kitty"]), &[]);
            render_all(&p, &pal(), &ids(&["kitty"]), &[]);
            read(&p.themes.join("kitty.conf"))
        };
        for conf in [
            None,
            Some("font_size 12\n"),
            Some("# font_family Hack\n"),
            Some("include letras.conf\n"),
            Some("include no-esta.conf\n"),
        ] {
            assert!(theme(conf, "font_size 12\n").contains(FONT), "{conf:?}");
        }
        for conf in [
            "font_family Hack\n",
            "  font_family\tfamily=\"Fira Code\"\n",
            "include letras.conf\n",
            "include ~/.config/kitty/letras.conf\n",
            // No se sabe qué traen: por las dudas, no se toca.
            "globinclude kitty.d/*.conf\n",
            "envinclude KITTY_*\n",
            "geninclude letra.py\n",
        ] {
            let text = theme(Some(conf), "font_family Hack\n");
            assert!(!text.contains("font_family"), "{conf:?}");
            assert!(text.contains("\nforeground "), "{conf:?}");
        }
    }

    /// El tema de kitty y el prompt con lo elegido en Ajustes → Terminal.
    fn chosen(p: &Paths, prompt: &str, font: &str, size: u32) -> (String, String) {
        let terminal = Terminal {
            prompt: prompt.into(),
            font: font.into(),
            size,
        };
        render_changed(p, &pal(), &ids(&["kitty", "prompt"]), &[], &terminal);
        let file = |name: &str| read(&p.themes.join(name));
        (file("kitty.conf"), file("starship.toml"))
    }

    #[test]
    fn terminal_choices_reach_the_files() {
        let (_dir, p) = setup();
        let conf = p.home.join(".config/kitty/kitty.conf");
        put(&conf, "font_family Hack\nfont_size 14\n");
        let (kitty, prompt) = chosen(&p, "", "", 0);
        assert!(!kitty.contains("font_family") && !kitty.contains("font_size"));
        assert_eq!(prompt, PROMPTS[0].1);
        // Lo elegido le gana a lo que diga kitty.conf.
        let (kitty, _) = chosen(&p, "", "Fira Code", 9);
        assert!(kitty.contains("\nfont_family Fira Code\nfont_size 9\n"));
        for (id, text) in PROMPTS {
            assert_eq!(chosen(&p, id, "", 0).1, text, "{id}");
        }
        assert_eq!(chosen(&p, "no-existe", "", 0).1, PROMPTS[0].1);
        // Un nombre con un salto de línea no agrega otra opción.
        let (kitty, _) = chosen(&p, "", "Hack\nshell /bin/malo", 0);
        assert!(kitty.contains("\nfont_family Hackshell /bin/malo\n"));
        assert!(!kitty.contains("\nshell"));
    }

    #[test]
    fn kitty_padding_and_trail_unless_the_person_chose_them() {
        const PAD: &str = "\nwindow_padding_width 12\n";
        const TRAIL: &str = "\ncursor_trail 1\n";
        let theme = |conf: &str| {
            let (_dir, p) = setup();
            put(&p.home.join(".config/kitty/kitty.conf"), conf);
            render_all(&p, &pal(), &ids(&["kitty"]), &[]);
            read(&p.themes.join("kitty.conf"))
        };
        let text = theme("font_size 14\n");
        assert!(text.contains(PAD) && text.contains(TRAIL), "{text}");
        // Cada una por separado: lo que eligió la persona no se pisa.
        let text = theme("window_padding_width 4\n");
        assert!(!text.contains("window_padding_width") && text.contains(TRAIL));
        let text = theme("cursor_trail 0\n");
        assert!(text.contains(PAD) && !text.contains("cursor_trail"));
    }

    #[test]
    fn kitty_includes_in_a_loop_do_not_hang() {
        let (_dir, p) = setup();
        let conf = p.home.join(".config/kitty/kitty.conf");
        put(&conf, "include kitty.conf\n");
        render_all(&p, &pal(), &ids(&["kitty"]), &[]);
        assert!(read(&p.themes.join("kitty.conf")).contains("font_family"));
    }

    #[test]
    fn link_creates_a_missing_file() {
        let (_dir, p) = setup();
        link("kitty", &p, DATE).unwrap();
        assert!(is_linked("kitty", &p));
    }

    #[test]
    fn link_gtk_prepends_to_both() {
        let (_dir, p) = setup();
        let three = p.home.join(".config/gtk-3.0/gtk.css");
        let four = p.home.join(".config/gtk-4.0/gtk.css");
        put(&three, "window {}\n");
        link("gtk", &p, DATE).unwrap();
        for (file, version) in [(&three, "3.0"), (&four, "4.0")] {
            let css = p.themes.join(format!("gtk-{version}.css"));
            let line = format!("@import url(\"file://{}\");", css.display());
            assert_eq!(read(file).lines().next(), Some(line.as_str()));
        }
        assert!(read(&three).ends_with("\nwindow {}\n"));
        assert!(is_linked("gtk", &p));
        // Con una sola de las dos líneas no cuenta, y `link` agrega la que falta.
        fs::write(&four, "").unwrap();
        assert!(!is_linked("gtk", &p));
        let before = read(&three);
        link("gtk", &p, DATE).unwrap();
        assert!(is_linked("gtk", &p));
        assert_eq!(read(&three), before);
    }

    #[test]
    fn link_qt_sets_keys_in_appearance() {
        let (_dir, p) = setup();
        let conf = p.home.join(".config/qt6ct/qt6ct.conf");
        put(
            &conf,
            "[Appearance]\nstyle=Fusion\ncustom_palette=false\n[Fonts]\nfixed=Mono\n",
        );
        assert!(!is_linked("qt", &p));
        link("qt", &p, DATE).unwrap();
        let scheme = p.themes.join("qt6ct.conf");
        assert_eq!(
            read(&conf),
            format!(
                "[Appearance]\ncolor_scheme_path={}\nstyle=Fusion\ncustom_palette=true\n\
                 [Fonts]\nfixed=Mono\n",
                scheme.display()
            )
        );
        assert!(is_linked("qt", &p));
    }

    #[test]
    fn link_qt_adds_the_section() {
        let (_dir, p) = setup();
        let conf = p.home.join(".config/qt6ct/qt6ct.conf");
        put(&conf, "[Fonts]\nfixed=Mono\n");
        link("qt", &p, DATE).unwrap();
        assert!(read(&conf).starts_with("[Fonts]\nfixed=Mono\n[Appearance]\n"));
        assert!(is_linked("qt", &p));
    }

    #[test]
    fn link_never_overwrites_what_it_cannot_read() {
        let (_dir, p) = setup();
        let conf = p.home.join(".config/kitty/kitty.conf");
        fs::create_dir_all(conf.parent().unwrap()).unwrap();
        fs::write(&conf, b"\xff\xfe").unwrap();
        assert!(link("kitty", &p, DATE).is_err());
        assert_eq!(fs::read(&conf).unwrap(), b"\xff\xfe");
        assert!(link("zen", &p, DATE).is_err());
    }
}
