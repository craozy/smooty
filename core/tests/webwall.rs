//! Fondos de la web de punta a punta: `serve` con un `curl` de mentira.

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use common::Serve;
use smooty_core::compositor::Env;

/// `curl` de mentira: anota cada dirección en `curl.log` y los argumentos de cada llamada
/// en `args.log` (separados por 0x1f, cada llamada cerrada por 0x1e), y contesta según
/// cuál sea: la búsqueda de Wallhaven, con la fixture; una imagen, con el comienzo de un
/// JPEG; una que se llama `co…`, con un pedazo y una falla. Lo que va a Ollama (el núcleo
/// pregunta al arrancar) no es de los fondos: falla sin anotarse.
const FAKE_CURL: &str = r#"#!/bin/sh
case "$*" in *http://127.0.0.1:11434/*) exit 7 ;; esac
line=$(printf '%s\037' "$@")
printf '%s\036' "$line" >> "@DIR@/args.log"
out=""
url=""
while [ $# -gt 0 ]; do
    case "$1" in
        -o) out="$2"; shift 2 ;;
        -w|--max-time|--proto|--connect-timeout) shift 2 ;;
        https://*) url="$1"; shift ;;
        *) shift ;;
    esac
done
echo "$url" >> "@DIR@/curl.log"
case "$url" in
    https://wallhaven.cc/api/*)
        cat "@FIXTURES@/wallhaven-sunset.json"
        printf '\n200'
        ;;
    https://w.wallhaven.cc/full/co/*)
        printf '\211PNG' > "$out"
        echo "curl: (18) transfer closed with outstanding read data remaining" >&2
        exit 18
        ;;
    https://w.wallhaven.cc/*)
        printf '\377\330\377\340' > "$out"
        printf 200
        ;;
    *) exit 3 ;;
esac
"#;

/// Una carpeta con el `curl` de mentira y el `HOME` de la prueba.
fn session() -> (tempfile::TempDir, Env) {
    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join("bin");
    fs::create_dir(&bin).unwrap();
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/webwall");
    let script = FAKE_CURL
        .replace("@DIR@", dir.path().to_str().unwrap())
        .replace("@FIXTURES@", fixtures.to_str().unwrap());
    let curl = bin.join("curl");
    fs::write(&curl, script).unwrap();
    fs::set_permissions(&curl, fs::Permissions::from_mode(0o755)).unwrap();
    let env = Env::from([
        ("HOME".to_string(), dir.path().to_str().unwrap().to_string()),
        (
            "PATH".to_string(),
            format!("{}:/usr/bin:/bin", bin.display()),
        ),
    ]);
    (dir, env)
}

fn log(dir: &Path) -> Vec<String> {
    fs::read_to_string(dir.join("curl.log"))
        .unwrap_or_default()
        .lines()
        .map(String::from)
        .collect()
}

/// Los argumentos de cada llamada a curl, en orden.
fn calls(dir: &Path) -> Vec<Vec<String>> {
    fs::read_to_string(dir.join("args.log"))
        .unwrap_or_default()
        .split('\x1e')
        .filter(|call| !call.is_empty())
        .map(|call| {
            call.split('\x1f')
                .filter(|a| !a.is_empty())
                .map(String::from)
                .collect()
        })
        .collect()
}

/// Que curl no lea `~/.curlrc` (`-q`, primero), vaya solo por https, no interprete
/// corchetes en la dirección, no siga redirecciones y tenga su tiempo máximo.
fn assert_safe(args: &[String], max_time: &str) {
    assert_eq!(args[0], "-q", "{args:?}");
    let has = |pair: &[&str]| args.windows(pair.len()).any(|w| w == pair);
    assert!(has(&["--proto", "=https"]), "{args:?}");
    assert!(has(&["--max-time", max_time]), "{args:?}");
    assert!(has(&["--connect-timeout", "5"]), "{args:?}");
    assert!(has(&["-g"]), "{args:?}");
    for follow in ["-L", "--location", "--location-trusted"] {
        assert!(!has(&[follow]), "{args:?}");
    }
}

fn walls(dir: &Path) -> PathBuf {
    dir.join("Pictures/Wallpapers")
}

#[test]
fn search_answers_only_for_wallhaven() {
    let (dir, env) = session();
    let mut serve = Serve::start(env);
    serve.send(
        r#"{"cmd":"web_search","id":7,"query":"sunset","sources":["wallhaven","otra"],"min_w":3840,"min_h":2160,"page":1}"#,
    );
    let (wallhaven, _) = serve.until("web_results");
    assert_eq!(wallhaven["source"], "wallhaven");
    assert_eq!(wallhaven["id"], 7);
    assert_eq!(wallhaven["items"].as_array().unwrap().len(), 24);
    assert_eq!(wallhaven["items"][0]["id"], "3ll3wd");
    assert_eq!(wallhaven["more"], true);
    assert_eq!(wallhaven["error"], "");
    // "otra" no es una fuente: no contesta nada.
    assert_eq!(serve.idle(Duration::from_millis(500)), None);
    assert_eq!(
        log(dir.path()),
        [
            "https://wallhaven.cc/api/v1/search?q=sunset&purity=100&categories=111&atleast=3840x2160&sorting=relevance&page=1"
        ]
    );
    let calls = calls(dir.path());
    assert_eq!(calls.len(), 1);
    assert_safe(&calls[0], "15");
    serve.close();
}

/// Lo que ya está en la carpeta de fondos viene marcado con su ruta, aunque sea de hace
/// mucho (la lista de fondos de la shell solo tiene los más nuevos).
#[test]
fn search_marks_what_is_already_in_the_folder() {
    let (dir, env) = session();
    let walls = walls(dir.path());
    fs::create_dir_all(&walls).unwrap();
    let have = walls.join("wallhaven-3ll3wd.png");
    fs::write(&have, b"\x89PNG").unwrap();
    let mut serve = Serve::start(env);
    serve.send(
        r#"{"cmd":"web_search","id":1,"query":"","sources":["wallhaven"],"min_w":3840,"min_h":2160,"page":1}"#,
    );
    let (results, _) = serve.until("web_results");
    let items = results["items"].as_array().unwrap();
    assert_eq!(items[0]["id"], "3ll3wd");
    assert_eq!(items[0]["have"], have.to_str().unwrap());
    assert!(items[1..].iter().all(|i| i["have"] == ""), "{items:?}");
    serve.close();
}

#[test]
fn download_lands_in_the_wallpaper_folder() {
    let (dir, env) = session();
    let mut serve = Serve::start(env);
    let full = "https://w.wallhaven.cc/full/3l/wallhaven-3ll3wd.jpg";
    let ask = format!(
        r#"{{"cmd":"web_download","source":"wallhaven","id":"3ll3wd","full":"{full}","ext":"jpg"}}"#
    );
    serve.send(&ask);
    let (first, _) = serve.until("web_download");
    assert_eq!(first["state"], "bajando");
    assert_eq!(first["progress"], 0.0);
    let (done, _) = serve.until("web_download");
    let path = walls(dir.path()).join("wallhaven-3ll3wd.jpg");
    assert_eq!(done["state"], "listo", "{done}");
    assert_eq!(done["progress"], 1.0);
    assert_eq!(done["path"], path.to_str().unwrap());
    assert_eq!(done["source"], "wallhaven");
    assert_eq!(done["id"], "3ll3wd");
    assert_eq!(&fs::read(&path).unwrap()[..3], b"\xff\xd8\xff");

    // Otra vez: ya está, no se baja.
    serve.send(&ask);
    let (again, _) = serve.until("web_download");
    assert_eq!(again["state"], "listo");
    assert_eq!(log(dir.path()), [full]);
    let calls = calls(dir.path());
    assert_eq!(calls.len(), 1);
    // Bajar puede tardar: se corta si pesa más de 64 MB o si se traba (menos de 10 kB/s
    // durante 30 s), y como mucho a los 10 minutos.
    assert_safe(&calls[0], "600");
    let has = |pair: &[&str]| calls[0].windows(pair.len()).any(|w| w == pair);
    assert!(has(&["--max-filesize", "67108864"]), "{:?}", calls[0]);
    assert!(has(&["--speed-limit", "10000"]), "{:?}", calls[0]);
    assert!(has(&["--speed-time", "30"]), "{:?}", calls[0]);
    serve.close();
}

#[test]
fn a_cut_download_leaves_nothing_behind() {
    let (dir, env) = session();
    let mut serve = Serve::start(env);
    serve.send(
        r#"{"cmd":"web_download","source":"wallhaven","id":"co1234","full":"https://w.wallhaven.cc/full/co/wallhaven-co1234.png","ext":"png"}"#,
    );
    assert_eq!(serve.until("web_download").0["state"], "bajando");
    let (failed, _) = serve.until("web_download");
    assert_eq!(failed["state"], "error");
    assert_ne!(failed["msg"], "");
    assert_eq!(failed["path"], "");
    let left: Vec<_> = fs::read_dir(walls(dir.path())).unwrap().collect();
    assert!(left.is_empty(), "{left:?}");

    // Una dirección de otro sitio ni se pide.
    serve.send(
        r#"{"cmd":"web_download","source":"wallhaven","id":"x1","full":"https://malo.example/x1.jpg","ext":"jpg"}"#,
    );
    assert_eq!(serve.until("web_download").0["state"], "error");
    assert_eq!(log(dir.path()).len(), 1);
    serve.close();
}
