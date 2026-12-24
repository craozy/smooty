//! Los temas para otras apps dentro de `serve`.

mod common;

use std::fs;

use common::Serve;
use smooty_core::compositor::Env;

#[test]
fn themes_are_written_with_the_palette() {
    let home = tempfile::tempdir().unwrap();
    let env = Env::from([("HOME".to_string(), home.path().display().to_string())]);
    let input = home.path().join("mia.tpl");
    fs::write(&input, "sin colores\n").unwrap();

    let mut serve = Serve::start(env);
    serve.send(
        r#"{"cmd":"themes","apps":["kitty"],"custom":[{"input":"~/mia.tpl","output":"~/mia.conf"}]}"#,
    );
    serve.send(
        r#"{"cmd":"palette","path":null,"hue":302,"chroma":0.14,"seed":0,"style":"vibrante","dark":true}"#,
    );
    let (event, _) = serve.until("themes");
    let apps = event["apps"].as_array().unwrap();
    assert_eq!(apps[0]["id"], "kitty", "{event}");
    assert_eq!(apps[0]["on"], true, "{event}");
    assert_eq!(apps[1]["on"], false, "{event}");
    assert_eq!(apps[6]["id"], "propia:~/mia.conf", "{event}");

    let themes = home.path().join(".config/smooty/themes");
    let kitty = fs::read_to_string(themes.join("kitty.conf")).unwrap();
    assert!(kitty.contains("cursor_text_color"), "{kitty}");
    assert!(!themes.join("gtk-3.0.css").exists());
    assert_eq!(
        fs::read_to_string(home.path().join("mia.conf")).unwrap(),
        "sin colores\n"
    );
    serve.close();
}
