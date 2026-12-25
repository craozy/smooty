//! Programas de mentira para las pruebas de IA: `curl`, `secret-tool`, `ollama`,
//! `pw-record` y `whisper-cli`, en una carpeta que es todo el `PATH`.

use std::fs;
use std::path::{Path, PathBuf};

use crate::ai::Ai;
use crate::compositor::Env;
use crate::sys::cmd;

/// `curl` de mentira: anota sus argumentos (separados por 0x1f, cada llamada cerrada por
/// 0x1e) y su entrada, y contesta según la dirección con `reply-<nombre>` y el código de
/// `code-<nombre>` (200 si no hay). Con `down-<nombre>` falla como si no hubiera nadie
/// escuchando; con `slow-<nombre>`, después de contestar se queda esperando.
const CURL: &str = r#"#!/bin/sh
PATH=/usr/bin:/bin
d=@DIR@
printf '%s\037' "$@" >> "$d/args.log"
printf '\036' >> "$d/args.log"
cat > "$d/stdin.now"
cat "$d/stdin.now" >> "$d/stdin.log"
printf '\036' >> "$d/stdin.log"
url=""
for a in "$@"; do
    case "$a" in http://*|https://*) url="$a" ;; esac
done
case "$url" in
    http://127.0.0.1:11434/api/tags) name=ollama-tags ;;
    http://127.0.0.1:11434/api/chat) name=ollama-chat ;;
    https://api.anthropic.com/*) name=anthropic ;;
    https://api.openai.com/v1/images/*) name=openai-image ;;
    https://api.openai.com/*) name=openai ;;
    https://generativelanguage.googleapis.com/*:generateContent) name=gemini-image ;;
    https://generativelanguage.googleapis.com/*) name=gemini ;;
    https://openrouter.ai/*) name=openrouter ;;
    *) echo "curl: (3) URL rejected" >&2; exit 3 ;;
esac
echo "$name" >> "$d/names.log"
if [ -f "$d/down-$name" ]; then
    echo "curl: (7) Failed to connect to 127.0.0.1 port 11434 after 0 ms: Couldn't connect to server" >&2
    exit 7
fi
code=200
[ -f "$d/code-$name" ] && code=$(cat "$d/code-$name")
cat "$d/reply-$name" 2>/dev/null
[ -f "$d/slow-$name" ] && exec sleep 30
printf '\nsmooty-http:%s\n' "$code"
"#;

/// `secret-tool` de mentira: guarda cada clave en `keys/<proveedor>`. Con `secret-broken`
/// falla como sin D-Bus, y con `secret-none` como sin nadie que dé el Secret Service. Con
/// `secret-locked` el llavero está bloqueado: `search` (sin `--unlock`) muestra la clave
/// guardada sin su valor, como libsecret, y `lookup` la da como si la persona lo hubiera
/// desbloqueado en el diálogo.
const SECRET_TOOL: &str = r#"#!/bin/sh
PATH=/usr/bin:/bin
d=@DIR@
printf '%s\037' "$@" >> "$d/secret-args.log"
printf '\036' >> "$d/secret-args.log"
if [ -f "$d/secret-broken" ]; then
    echo "secret-tool: Cannot autolaunch D-Bus without X11 \$DISPLAY" >&2
    exit 1
fi
if [ -f "$d/secret-none" ]; then
    echo "secret-tool: The name org.freedesktop.secrets was not provided by any .service files" >&2
    exit 1
fi
p=""
prev=""
for a in "$@"; do
    [ "$prev" = provider ] && p="$a"
    prev="$a"
done
mkdir -p "$d/keys"
case "$1" in
    store) cat > "$d/keys/$p" ;;
    lookup) [ -f "$d/keys/$p" ] || exit 1; cat "$d/keys/$p" ;;
    clear) rm -f "$d/keys/$p" ;;
    search)
        [ -f "$d/keys/$p" ] || exit 0
        echo "[/1]"
        echo "label = Smooty"
        if [ -f "$d/secret-locked" ]; then
            echo "secret-tool: Cannot get secret of a locked object" >&2
        else
            printf 'secret = '; cat "$d/keys/$p"; echo
        fi
        echo "created = 2026-12-25 10:00:00"
        echo "modified = 2026-12-25 10:00:00"
        echo "attribute.service = smooty" >&2
        echo "attribute.provider = $p" >&2
        ;;
esac
"#;

/// Una carpeta con los programas de mentira y un `HOME`.
pub struct FakeBin {
    pub dir: tempfile::TempDir,
}

impl FakeBin {
    pub fn new() -> FakeBin {
        let bin = FakeBin {
            dir: tempfile::tempdir().unwrap(),
        };
        fs::create_dir_all(bin.bin()).unwrap();
        fs::create_dir_all(bin.home()).unwrap();
        bin.script("curl", CURL);
        bin.script("secret-tool", SECRET_TOOL);
        bin
    }

    pub fn path(&self) -> &Path {
        self.dir.path()
    }

    pub fn bin(&self) -> PathBuf {
        self.path().join("bin")
    }

    pub fn home(&self) -> PathBuf {
        self.path().join("home")
    }

    pub fn curl(&self) -> PathBuf {
        self.bin().join("curl")
    }

    /// Escribe el programa `name` (`@DIR@` es la carpeta de la prueba).
    pub fn script(&self, name: &str, text: &str) {
        let text = text.replace("@DIR@", self.path().to_str().unwrap());
        cmd::write_program(&self.bin().join(name), &text);
    }

    pub fn remove(&self, name: &str) {
        let _ = fs::remove_file(self.bin().join(name));
    }

    pub fn env(&self) -> Env {
        Env::from([
            ("HOME".into(), self.home().to_str().unwrap().into()),
            ("PATH".into(), self.bin().to_str().unwrap().into()),
            (
                "XDG_RUNTIME_DIR".into(),
                self.path().to_str().unwrap().into(),
            ),
        ])
    }

    pub fn ai(&self) -> Ai {
        Ai::from_env(&self.env())
    }

    /// Lo que contesta `name` (ver `CURL`).
    pub fn reply(&self, name: &str, body: &str, code: u16) {
        fs::write(self.path().join(format!("reply-{name}")), body).unwrap();
        fs::write(self.path().join(format!("code-{name}")), code.to_string()).unwrap();
    }

    /// Como `reply`, con una fixture de `tests/fixtures/ai`.
    pub fn fixture(&self, name: &str, fixture: &str, code: u16) {
        self.reply(name, &fixture_text(fixture), code);
    }

    pub fn down(&self, name: &str) {
        fs::write(self.path().join(format!("down-{name}")), "").unwrap();
    }

    pub fn slow(&self, name: &str) {
        fs::write(self.path().join(format!("slow-{name}")), "").unwrap();
    }

    /// Escribe `config.json` con esta sección `ia`.
    pub fn config(&self, ia: &str) {
        let dir = self.home().join(".config/smooty");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("config.json"), format!("{{\"ia\":{ia}}}")).unwrap();
    }

    /// Guarda una clave como si estuviera en el llavero.
    pub fn key(&self, provider: &str, key: &str) {
        let dir = self.path().join("keys");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(provider), key).unwrap();
    }

    pub fn stored(&self, provider: &str) -> Option<String> {
        fs::read_to_string(self.path().join("keys").join(provider)).ok()
    }

    fn split(&self, file: &str) -> Vec<String> {
        fs::read_to_string(self.path().join(file))
            .unwrap_or_default()
            .split('\x1e')
            .filter(|s| !s.is_empty())
            .map(String::from)
            .collect()
    }

    /// Los argumentos de cada llamada a curl.
    pub fn calls(&self) -> Vec<Vec<String>> {
        self.split("args.log")
            .iter()
            .map(|call| {
                call.split('\x1f')
                    .filter(|s| !s.is_empty())
                    .map(String::from)
                    .collect()
            })
            .collect()
    }

    /// Lo que recibió curl por su entrada, en cada llamada.
    pub fn stdin(&self) -> Vec<String> {
        self.split("stdin.log")
    }

    /// A qué servicio fue cada llamada a curl (ver `CURL`).
    pub fn names(&self) -> Vec<String> {
        fs::read_to_string(self.path().join("names.log"))
            .unwrap_or_default()
            .lines()
            .map(String::from)
            .collect()
    }

    /// Los argumentos de cada llamada a secret-tool.
    pub fn secret_calls(&self) -> Vec<String> {
        self.split("secret-args.log")
    }
}

pub fn fixture_text(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/ai")
        .join(name);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}
