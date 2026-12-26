//! Mensajes entre el núcleo y la shell: un JSON por línea.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::compositor::{Output, Toplevel};
use crate::config::{Gen, OutputCfg};
use crate::cursor::Choice;
use crate::greeter::Look;

/// Una red wifi a la vista.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Ap {
    pub ssid: String,
    pub signal: u8,
    pub secure: bool,
    pub active: bool,
}

/// Una entrada del portapapeles.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct ClipItem {
    pub id: String,
    /// `"text"` o `"image"`.
    pub kind: String,
    pub text: String,
    /// Ruta absoluta de la miniatura, o `""`.
    pub image: String,
    /// Formato y tamaño de la imagen (`"png 1920x1080"`), o `""` en el texto.
    pub info: String,
}

/// Un modo de un monitor.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Mode {
    pub width: u32,
    pub height: u32,
    pub hz: f64,
}

/// Un monitor, como lo informa el compositor.
#[derive(Serialize, Clone, Debug, PartialEq, Default)]
pub struct Monitor {
    pub name: String,
    pub desc: String,
    /// Sin repetir, de mayor a menor.
    pub modes: Vec<Mode>,
    pub mode: Mode,
    pub scale: f64,
    /// En grados: 0, 90, 180 o 270.
    pub transform: u16,
    /// `"no"`, `"si"` o `"juego"` (solo en pantalla completa).
    pub vrr: String,
    pub x: i32,
    pub y: i32,
}

/// Una fila de Atajos: la acción y su combinación de fábrica.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct BindAction {
    pub id: String,
    pub label: String,
    pub group: String,
    pub keys: String,
    /// La fila edita solo los modificadores (`Super + 1…9`, `Super + flechas`).
    pub mods_only: bool,
    /// Otra combinación fija que hace lo mismo (`""`, ninguna), como Super + F1 de la
    /// chuleta. Se escribe solo si ninguna fila usa esa combinación: la shell la muestra con
    /// la misma regla.
    pub also: String,
}

/// Una app de "Temas para otras apps".
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct ThemeApp {
    pub id: String,
    pub on: bool,
    /// La línea de importación ya está en su archivo.
    pub linked: bool,
    /// El archivo donde iría la línea, o `""` si la app no la usa.
    pub file: String,
    pub msg: String,
}

/// Lo elegido en Ajustes → Terminal. Vacío o 0: lo decide Smooty.
#[derive(Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Terminal {
    /// El estilo del prompt.
    pub prompt: String,
    /// La letra de kitty.
    pub font: String,
    /// El tamaño de la letra de kitty, en puntos.
    pub size: u32,
}

/// Una plantilla propia: el archivo elegido y dónde va el resultado.
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct Custom {
    pub input: String,
    pub output: String,
}

/// Una contraseña: no se guarda ni se muestra (`Debug` escribe `Secret(***)`), y al
/// soltarse sus bytes se ponen en cero.
#[derive(Deserialize, Clone, PartialEq)]
#[serde(transparent)]
pub struct Secret(pub String);

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(***)")
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        crate::sys::cmd::wipe_string(&mut self.0);
    }
}

/// Una hora del pronóstico. `rain` es la probabilidad de lluvia o nieve, en %.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct WeatherHour {
    pub temp: f64,
    pub icon: String,
    pub rain: Option<u8>,
}

/// Un día del pronóstico. `date` va como `2026-12-24`, y la salida y la puesta del sol, `06:04`.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct WeatherDay {
    pub date: String,
    pub icon: String,
    pub desc: String,
    pub max: i32,
    pub min: i32,
    pub rain: Option<u8>,
    pub humidity: Option<u8>,
    pub wind: Option<u32>,
    pub uv: Option<u32>,
    pub sunrise: String,
    pub sunset: String,
}

/// Un fondo encontrado en la web. `thumb` y `full` son direcciones https de su fuente;
/// `ext` es `"jpg"`, `"png"` o `"webp"`.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct WebItem {
    pub source: String,
    pub id: String,
    pub title: String,
    pub thumb: String,
    pub full: String,
    pub w: u32,
    pub h: u32,
    pub ext: String,
    /// La ruta si ya está en la carpeta de fondos; vacía si no.
    pub have: String,
}

/// Un paquete encontrado en los repos oficiales (`repo` es el repo: `"core"`, `"extra"`…) o
/// en AUR (`repo` es `"aur"`). `size` son los bytes instalados (solo los oficiales; 0 si no
/// se sabe), `votes` los votos de AUR y `outdated` si en AUR lo marcaron desactualizado.
#[derive(Serialize, Clone, Debug, PartialEq, Default)]
pub struct PkgItem {
    pub name: String,
    pub version: String,
    pub repo: String,
    pub desc: String,
    pub size: u64,
    pub votes: u64,
    pub installed: bool,
    pub outdated: bool,
}

/// Una app que trajo un paquete: su nombre y su archivo `.desktop`.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct PkgApp {
    pub name: String,
    pub desktop: String,
}

/// Un paquete con una versión nueva: la instalada (`old`), la nueva (`new`) y su repo
/// (`"core"`, `"extra"`… o `"aur"`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct UpdItem {
    pub name: String,
    pub old: String,
    pub new: String,
    pub repo: String,
}

/// Lo que el núcleo le manda a la shell.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(tag = "ev", rename_all = "snake_case")]
pub enum Event {
    Compositor {
        name: String,
    },
    Workspaces {
        outputs: Vec<Output>,
    },
    Window {
        app_id: String,
        title: String,
    },
    /// Las ventanas abiertas, para Alt + Tab. `used` (ms del último foco) lo lleva el núcleo.
    Windows {
        list: Vec<Toplevel>,
    },
    Palette {
        seeds: Vec<(f64, f64)>,
        colors: BTreeMap<String, String>,
        /// Los del modo oscuro, para lo que va sobre negro; iguales a `colors` si es el modo
        /// en uso.
        dark: BTreeMap<String, String>,
    },
    /// El radio de las ventanas del compositor, en px.
    Rounding {
        px: u32,
    },
    /// Cómo quedarían los colores con otro fondo (ver `Command::Preview`).
    Preview {
        path: Option<String>,
        seed: usize,
        seeds: Vec<(f64, f64)>,
        colors: BTreeMap<String, String>,
        dark: BTreeMap<String, String>,
    },
    /// Los colores de una imagen; sin ninguno si no se pudo leer.
    ImageSeeds {
        path: String,
        seeds: Vec<(f64, f64)>,
    },
    /// `source` dice de quién es (`"night"`, `"net"`, `"rec"`…), para que la shell lo
    /// ubique sin leer el texto. Sin fuente (un pedido inválido) no se manda.
    Error {
        msg: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        source: Option<String>,
    },
    /// Uso del sistema, en porcentajes; la temperatura en grados.
    Sys {
        cpu: u8,
        gpu: Option<u8>,
        ram: u8,
        temp: Option<i32>,
    },
    /// `kind` es `"wifi"`, `"ethernet"` o `"none"`.
    Network {
        available: bool,
        wifi: bool,
        kind: String,
        ssid: String,
        signal: u8,
        networks: Vec<Ap>,
    },
    Brightness {
        available: bool,
        percent: u8,
    },
    Night {
        on: bool,
        tool: String,
    },
    /// `city` es el texto que pidió la shell, tal cual. `offset` son los segundos que la hora de
    /// allá le lleva a la de Greenwich; `hours` va de a una desde las 0 del primero de `days`.
    Weather {
        city: String,
        temp: i32,
        max: i32,
        min: i32,
        icon: String,
        desc: String,
        feels: Option<i32>,
        humidity: Option<u8>,
        wind: Option<u32>,
        offset: i64,
        hours: Vec<WeatherHour>,
        days: Vec<WeatherDay>,
    },
    /// Historial del portapapeles; `available` es false si falta `cliphist`.
    Clip {
        available: bool,
        pins: Vec<ClipItem>,
        items: Vec<ClipItem>,
    },
    /// El texto entero de una entrada del portapapeles (hasta 8000 letras), para las acciones
    /// con IA; `error` si no es texto o no está.
    ClipText {
        id: String,
        pinned: bool,
        text: String,
        error: String,
    },
    /// Grabación de pantalla: `path` es el archivo y `tool`, el programa que graba.
    Rec {
        on: bool,
        path: String,
        tool: String,
    },
    /// Lo que hay instalado. `zen` es `""`, `"nativo"` o `"flatpak"`; `chooser`, `""`,
    /// `"zenity"` o `"kdialog"`; `others`, los programas de fondo ajenos que corren;
    /// `fonts`, las letras de ancho fijo.
    Caps {
        os: String,
        matugen: bool,
        rnnoise: bool,
        nvim: bool,
        starship: bool,
        zen: String,
        others: Vec<String>,
        chooser: String,
        fonts: Vec<String>,
        /// Para las miniaturas (el primer cuadro) de los fondos animados.
        ffmpeg: bool,
    },
    /// El cursor. `theme` es el tema en uso (vacío: el que ya hubiera); `preview`, la carpeta
    /// de la muestra; `themes`, los instalados; `busy`, que se está dibujando.
    Cursor {
        theme: String,
        size: u32,
        preview: String,
        themes: Vec<String>,
        busy: bool,
        msg: String,
    },
    /// Los monitores; `pending` es el que espera confirmación, o `""`. `confirmed` son los
    /// monitores que acaba de conservar un `confirm_display` (con su estado en `outputs`);
    /// vacío en cualquier otra respuesta.
    Display {
        outputs: Vec<Monitor>,
        pending: String,
        confirmed: Vec<String>,
    },
    /// Resultado de escribir la configuración del compositor. `state` es `"escrito"`,
    /// `"preguntar"`, `"no_soportado"` o `"error"`. `personal` es el archivo personal, o `""`
    /// si no se llegó a saber cuál es.
    CompositorConfig {
        state: String,
        path: String,
        backup: String,
        msg: String,
        personal: String,
    },
    /// La lista de atajos.
    Binds {
        actions: Vec<BindAction>,
    },
    /// Distribuciones del teclado, la que está en uso y su nombre corto.
    Keyboard {
        layouts: Vec<String>,
        current: usize,
        short: String,
    },
    Themes {
        apps: Vec<ThemeApp>,
    },
    Zen {
        state: String,
        msg: String,
    },
    Nvim {
        state: String,
        backup: String,
        msg: String,
    },
    /// `event` es `"lock"`, `"sleep"` o `"wake"`.
    Logind {
        event: String,
    },
    Ruido {
        available: bool,
        on: bool,
    },
    /// La carpeta de fondos y lo que tiene; `thumbs` lleva la miniatura (el primer cuadro) de
    /// cada fondo animado que ya la tiene.
    Wallpapers {
        dir: String,
        files: Vec<String>,
        thumbs: BTreeMap<String, String>,
    },
    /// La pantalla de inicio: si está instalada, si se pueden escribir sus datos, quién
    /// entra sin contraseña y las sesiones instaladas (los `Name`, los 4 compositores
    /// primero).
    Greeter {
        installed: bool,
        writable: bool,
        auto_user: String,
        msg: String,
        sessions: Vec<String>,
    },
    /// Los fondos de una fuente para la búsqueda `id`. Con `error`, esa fuente falló y
    /// `items` va vacío.
    WebResults {
        id: u64,
        source: String,
        page: u32,
        items: Vec<WebItem>,
        more: bool,
        error: String,
    },
    /// Cómo va la bajada de un fondo de la web. `state` es `"bajando"`, `"listo"` o
    /// `"error"`; `progress` va de 0 a 1 y `path` es el archivo, en `"listo"`.
    WebDownload {
        source: String,
        id: String,
        state: String,
        progress: f64,
        path: String,
        msg: String,
    },
    /// Un pedazo de la respuesta al pedido de IA `id`.
    AiDelta {
        id: u64,
        text: String,
    },
    /// Fin del pedido de IA `id`: `engine` es `"local"`, `"nube"` o `"ninguno"`; `text`, la
    /// respuesta completa (lo que llegó, si hubo un error a mitad de camino).
    AiDone {
        id: u64,
        engine: String,
        text: String,
        error: String,
    },
    /// Cómo están los motores. `ollama` es `"ok"`, `"sin_ollama"` o `"apagado"`; `cloud`,
    /// `"ok"`, `"sin_clave"` o `"error"`; `images`, si el proveedor elegido genera imágenes
    /// y tiene su clave.
    AiStatus {
        ollama: String,
        models: Vec<String>,
        cloud: String,
        provider: String,
        images: bool,
    },
    /// La clave de un proveedor: si está guardada y sus últimos 4 caracteres. Nunca entera.
    AiKey {
        provider: String,
        saved: bool,
        last4: String,
        error: String,
    },
    /// Resultado de probar un motor; `ms` es lo que tardó.
    AiTest {
        engine: String,
        ok: bool,
        ms: u64,
        error: String,
    },
    /// Fondos creados con IA: `state` es `"generando"`, `"listo"` o `"error"`.
    AiImage {
        id: u64,
        state: String,
        paths: Vec<String>,
        error: String,
    },
    /// Dictado: `state` es `"escuchando"` (con `level` de 0 a 1), `"procesando"`, `"listo"`
    /// (con `text`) o `"error"`.
    Dictate {
        state: String,
        level: f64,
        text: String,
        error: String,
    },
    /// Los paquetes de `origin` (`"repo"` o `"aur"`) para la búsqueda `id`: hasta 5, los que
    /// empiezan con lo buscado primero. Con `error`, ese origen falló y `items` va vacío.
    PkgResults {
        id: u64,
        origin: String,
        items: Vec<PkgItem>,
        error: String,
    },
    /// El ayudante de AUR instalado: `"paru"`, `"yay"` o `""`.
    PkgHelper {
        aur: String,
    },
    /// El PKGBUILD de un paquete de AUR (hasta 64 KiB), o el error.
    PkgPkgbuild {
        name: String,
        text: String,
        error: String,
    },
    /// Cómo va la instalación `id`. `state` es `"validando"`, `"mal"` (contraseña incorrecta:
    /// no se corrió nada), `"corriendo"` (con `phase` y `pct`), `"ok"` (con las `apps` que
    /// trajo) o `"error"`. El `"ok"` de «Actualizar todo» trae `reboot`: si se actualizó el
    /// kernel; su `"error"` lo trae (`true`) solo si el kernel ya se había actualizado.
    PkgState {
        id: u64,
        state: String,
        phase: String,
        pct: u8,
        error: String,
        apps: Vec<PkgApp>,
        #[serde(skip_serializing_if = "Option::is_none")]
        reboot: Option<bool>,
    },
    /// Una línea de la salida de la instalación `id`, sin colores ni secuencias de terminal.
    PkgOut {
        id: u64,
        line: String,
    },
    /// Las actualizaciones pendientes: `checked` es cuándo se revisó bien por última vez y
    /// `next` cuándo se revisa de nuevo (milisegundos desde 1970; `checked` es 0 si nunca),
    /// `download` los bytes que hay que bajar de los repos oficiales. Con `checking` se está
    /// revisando (la lista es la anterior); con `error`, la revisión falló y la lista es la
    /// anterior.
    UpdList {
        checked: u64,
        next: u64,
        repo: Vec<UpdItem>,
        aur: Vec<UpdItem>,
        download: u64,
        checking: bool,
        error: String,
    },
    /// La velocidad de la interfaz por la que sale internet (`iface`, vacía sin conexión), en
    /// bytes por segundo, y lo bajado y subido hoy, en bytes.
    NetSpeed {
        iface: String,
        rx: u64,
        tx: u64,
        today_rx: u64,
        today_tx: u64,
    },
    /// El perfil de energía en uso y los que hay; sin power-profiles-daemon, `available`
    /// vacía y `error` lo dice. Con `error` y un perfil, falló el último cambio.
    PowerProfile {
        current: String,
        available: Vec<String>,
        error: String,
    },
}

impl Event {
    /// Un error que no es de ninguna fuente.
    pub fn error(msg: impl Into<String>) -> Event {
        Event::Error {
            msg: msg.into(),
            source: None,
        }
    }

    /// Un error de `source`.
    pub fn error_from(source: &str, msg: impl Into<String>) -> Event {
        Event::Error {
            msg: msg.into(),
            source: Some(source.into()),
        }
    }
}

/// Pedido de paleta: de la imagen `path` o, sin ella, de `hue` y `chroma`.
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct PaletteRequest {
    pub path: Option<String>,
    pub hue: f64,
    pub chroma: f64,
    pub seed: usize,
    pub style: String,
    pub dark: bool,
    /// `"matugen"` para que la calcule matugen; cualquier otro, Smooty.
    #[serde(default)]
    pub engine: String,
}

/// Lo que la shell le pide al núcleo.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Command {
    FocusWorkspace {
        id: String,
    },
    /// Enfoca la ventana con ese id del compositor, cambiando de espacio si hace falta.
    FocusWindow {
        id: String,
    },
    /// Cierra la ventana con ese id del compositor (como su botón de cerrar).
    CloseWindow {
        id: String,
    },
    /// Cambia el perfil de energía: `power-saver`, `balanced` o `performance`.
    PowerProfile {
        set: String,
    },
    WorkspaceCount {
        n: u32,
    },
    Palette(PaletteRequest),
    /// La paleta de otro fondo, sin aplicarla a nada. Solo se contesta la última.
    Preview(PaletteRequest),
    /// Los colores de cada una de estas imágenes; reemplaza lo que faltaba del pedido anterior.
    ImageSeeds {
        paths: Vec<String>,
    },
    /// Empieza a mirar una fuente (`sys`, `net`, `brightness`).
    Watch {
        source: String,
    },
    /// Deja de mirarla.
    Unwatch {
        source: String,
    },
    SetBrightness {
        percent: u8,
    },
    WifiRadio {
        on: bool,
    },
    WifiConnect {
        ssid: String,
        password: Option<Secret>,
    },
    WifiDisconnect,
    /// Con `city`, la luz se prende solo de noche allá.
    Night {
        on: bool,
        warm: u8,
        #[serde(default)]
        city: String,
    },
    Weather {
        city: String,
    },
    /// Copia una entrada del portapapeles (`pinned` si es un fijado).
    ClipCopy {
        id: String,
        pinned: bool,
    },
    /// Borra una entrada del portapapeles (`pinned` si es un fijado).
    ClipDelete {
        id: String,
        pinned: bool,
    },
    /// Fija una entrada del historial, o la desfija si `pinned`.
    ClipPin {
        id: String,
        pinned: bool,
    },
    /// Pide el texto entero de una entrada (`pinned` si es un fijado): contesta `clip_text`.
    ClipText {
        id: String,
        pinned: bool,
    },
    /// Empieza a grabar `output` en `path` (`on`), o para la grabación.
    Rec {
        on: bool,
        #[serde(default)]
        output: String,
        #[serde(default)]
        path: String,
    },
    /// Genera y escribe la configuración del compositor; `force` reemplaza un archivo
    /// con cambios de la persona.
    WriteConfig {
        settings: Gen,
        #[serde(default)]
        force: bool,
    },
    /// Empieza o termina de capturar una combinación de teclas.
    CaptureBinds {
        on: bool,
    },
    SwitchLayout,
    DisplayQuery,
    /// Aplica un modo en vivo, con 15 s para confirmar.
    SetDisplay {
        output: String,
        mode: OutputCfg,
    },
    ConfirmDisplay,
    RevertDisplay,
    ScreenPower {
        on: bool,
    },
    /// Las apps prendidas en "Temas para otras apps" y las plantillas propias.
    Themes {
        apps: Vec<String>,
        #[serde(default)]
        custom: Vec<Custom>,
        #[serde(default)]
        terminal: Terminal,
    },
    /// Lo elegido en Ajustes → Mouse.
    Cursor {
        #[serde(flatten)]
        choice: Choice,
    },
    /// Agrega la línea de importación en el archivo de la app `id`.
    ThemeLink {
        id: String,
    },
    ZenInstall {
        password: Secret,
    },
    NvimInstall {
        force: bool,
    },
    /// La shell ya bloqueó: se puede suspender.
    SleepReady,
    Ruido {
        on: bool,
    },
    WallpaperDir {
        path: String,
    },
    /// El aspecto que se le pasa a la pantalla de inicio.
    GreeterSync {
        look: Look,
    },
    /// Entrar sin contraseña con `user` y `session`.
    GreeterAuto {
        on: bool,
        user: String,
        session: String,
        password: Secret,
    },
    /// Busca fondos en la web, en cada una de `sources`, que lleguen a `min_w × min_h`.
    WebSearch {
        id: u64,
        query: String,
        sources: Vec<String>,
        min_w: u32,
        min_h: u32,
        page: u32,
    },
    /// Baja un fondo de la web a la carpeta de fondos.
    WebDownload {
        source: String,
        id: String,
        full: String,
        ext: String,
    },
    /// Un pedido a la IA. `task` es `"chat"`, `"clip"`, `"avisos"`, `"captura"`, `"paleta"`
    /// o `"cmd"`: decide a qué motor va.
    AiAsk {
        id: u64,
        task: String,
        messages: Vec<AiMessage>,
        #[serde(default)]
        system: String,
        #[serde(default)]
        json: bool,
    },
    AiCancel {
        id: u64,
    },
    AiStatus,
    /// Guarda la clave de un proveedor en el llavero; vacía, la borra.
    AiKey {
        provider: String,
        key: Secret,
    },
    /// Prueba un motor (`"local"` o `"nube"`).
    AiTest {
        engine: String,
    },
    /// Crea `n` fondos de `w × h` a partir de `prompt`.
    AiImage {
        id: u64,
        prompt: String,
        w: u32,
        h: u32,
        n: u32,
    },
    /// Empieza a escuchar (`on`) o termina y pasa a texto.
    Dictate {
        on: bool,
    },
    /// Busca paquetes: contesta `pkg_results` de los repos oficiales y después de AUR.
    PkgSearch {
        id: u64,
        q: String,
    },
    /// Qué ayudante de AUR hay.
    PkgHelper,
    /// El PKGBUILD de un paquete de AUR.
    PkgPkgbuild {
        name: String,
    },
    /// Instala `name` de `origin` (`"repo"` o `"aur"`) con `sudo`; la contraseña es solo
    /// para esta instalación.
    PkgInstall {
        id: u64,
        name: String,
        origin: String,
        password: Secret,
    },
    /// Revisa ya si hay actualizaciones: contesta `upd_list`.
    UpdCheck,
    /// «Actualizar todo» con `sudo`: contesta como `pkg_install`, con el mismo `id`. `aur`:
    /// si la tarjeta que se confirmó incluía lo de AUR (sin el campo, no).
    UpdRun {
        id: u64,
        password: Secret,
        #[serde(default)]
        aur: bool,
    },
    /// Empieza (`on`) o deja de mandar `net_speed` una vez por segundo.
    NetWatch {
        on: bool,
    },
}

/// Un mensaje de una conversación con la IA. `role` es `"user"` o `"assistant"`; `image`, la
/// ruta de una imagen adjunta (o `""`).
#[derive(Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct AiMessage {
    pub role: String,
    pub text: String,
    pub image: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(json: &str) -> Command {
        serde_json::from_str(json).unwrap_or_else(|e| panic!("{json}: {e}"))
    }

    #[test]
    fn new_commands_parse() {
        assert_eq!(
            parse(r#"{"cmd":"watch","source":"sys"}"#),
            Command::Watch {
                source: "sys".into()
            }
        );
        assert_eq!(
            parse(r#"{"cmd":"wifi_disconnect"}"#),
            Command::WifiDisconnect
        );
        assert_eq!(
            parse(r#"{"cmd":"wifi_connect","ssid":"Casa"}"#),
            Command::WifiConnect {
                ssid: "Casa".into(),
                password: None
            }
        );
        // La clave del Wi-Fi también es un `Secret`: no sale en `Debug`.
        let connect = parse(r#"{"cmd":"wifi_connect","ssid":"Casa","password":"clave-wifi"}"#);
        assert_eq!(
            connect,
            Command::WifiConnect {
                ssid: "Casa".into(),
                password: Some(Secret("clave-wifi".into()))
            }
        );
        let debug = format!("{connect:?}");
        assert!(!debug.contains("clave-wifi"), "{debug}");
        assert_eq!(
            parse(r#"{"cmd":"night","on":true,"warm":60}"#),
            Command::Night {
                on: true,
                warm: 60,
                city: String::new()
            }
        );
        assert_eq!(
            parse(r#"{"cmd":"weather","city":"Tucumán"}"#),
            Command::Weather {
                city: "Tucumán".into()
            }
        );
    }

    #[test]
    fn stage_three_commands_parse() {
        assert_eq!(
            parse(r#"{"cmd":"clip_copy","id":"12","pinned":false}"#),
            Command::ClipCopy {
                id: "12".into(),
                pinned: false
            }
        );
        assert_eq!(
            parse(r#"{"cmd":"clip_pin","id":"a1.txt","pinned":true}"#),
            Command::ClipPin {
                id: "a1.txt".into(),
                pinned: true
            }
        );
        assert_eq!(
            parse(r#"{"cmd":"clip_delete","id":"7","pinned":false}"#),
            Command::ClipDelete {
                id: "7".into(),
                pinned: false
            }
        );
        assert_eq!(
            parse(r#"{"cmd":"rec","on":false}"#),
            Command::Rec {
                on: false,
                output: String::new(),
                path: String::new()
            }
        );
        assert_eq!(
            parse(r#"{"cmd":"rec","on":true,"output":"DP-1","path":"/v/a.mp4"}"#),
            Command::Rec {
                on: true,
                output: "DP-1".into(),
                path: "/v/a.mp4".into()
            }
        );
    }

    #[test]
    fn clip_text_parses_and_serializes() {
        assert_eq!(
            parse(r#"{"cmd":"clip_text","id":"12","pinned":false}"#),
            Command::ClipText {
                id: "12".into(),
                pinned: false
            }
        );
        let event = Event::ClipText {
            id: "12".into(),
            pinned: false,
            text: "hola\nchau".into(),
            error: String::new(),
        };
        assert_eq!(
            serde_json::to_string(&event).unwrap(),
            r#"{"ev":"clip_text","id":"12","pinned":false,"text":"hola\nchau","error":""}"#
        );
    }

    #[test]
    fn clip_event_serializes() {
        let event = Event::Clip {
            available: true,
            pins: vec![],
            items: vec![ClipItem {
                id: "3".into(),
                kind: "text".into(),
                text: "hola".into(),
                image: String::new(),
                info: String::new(),
            }],
        };
        assert_eq!(
            serde_json::to_string(&event).unwrap(),
            r#"{"ev":"clip","available":true,"pins":[],"items":[{"id":"3","kind":"text","text":"hola","image":"","info":""}]}"#
        );
    }

    #[test]
    fn error_names_its_source_only_when_it_has_one() {
        assert_eq!(
            serde_json::to_string(&Event::error("pedido inválido")).unwrap(),
            r#"{"ev":"error","msg":"pedido inválido"}"#
        );
        assert_eq!(
            serde_json::to_string(&Event::error_from("night", "no está wlsunset")).unwrap(),
            r#"{"ev":"error","msg":"no está wlsunset","source":"night"}"#
        );
    }

    #[test]
    fn greeter_commands_parse() {
        assert_eq!(
            parse(r#"{"cmd":"greeter_sync","look":{"same":true,"session":"niri"}}"#),
            Command::GreeterSync {
                look: Look {
                    same: true,
                    session: "niri".into(),
                    ..Look::default()
                }
            }
        );
        let auto = parse(
            r#"{"cmd":"greeter_auto","on":true,"user":"ana","session":"Hyprland","password":"x"}"#,
        );
        assert_eq!(
            auto,
            Command::GreeterAuto {
                on: true,
                user: "ana".into(),
                session: "Hyprland".into(),
                password: Secret("x".into()),
            }
        );
        let debug = format!("{auto:?}");
        assert!(debug.contains("password: Secret(***)"), "{debug}");
        assert!(!debug.contains("\"x\""), "{debug}");
    }

    #[test]
    fn stage_four_commands_parse() {
        let mut binds = BTreeMap::new();
        binds.insert("run".to_string(), "Super + Espacio".to_string());
        assert_eq!(
            parse(
                r#"{"cmd":"write_config","settings":{"binds":{"run":"Super + Espacio"},"blur":true}}"#
            ),
            Command::WriteConfig {
                settings: Gen {
                    binds,
                    blur: true,
                    ..Gen::default()
                },
                force: false,
            }
        );
        assert_eq!(
            parse(
                r#"{"cmd":"set_display","output":"DP-1","mode":{"width":2560,"height":1440,"hz":144.0,"scale":1.5,"transform":90,"vrr":"juego"}}"#
            ),
            Command::SetDisplay {
                output: "DP-1".into(),
                mode: OutputCfg {
                    width: 2560,
                    height: 1440,
                    hz: 144.0,
                    scale: 1.5,
                    transform: 90,
                    vrr: "juego".into(),
                },
            }
        );
        assert_eq!(
            parse(r#"{"cmd":"zen_install","password":"x"}"#),
            Command::ZenInstall {
                password: Secret("x".into())
            }
        );
        assert_eq!(
            parse(
                r#"{"cmd":"palette","path":null,"hue":1,"chroma":0.1,"seed":0,"style":"vibrante","dark":true}"#
            ),
            Command::Palette(PaletteRequest {
                path: None,
                hue: 1.0,
                chroma: 0.1,
                seed: 0,
                style: "vibrante".into(),
                dark: true,
                engine: String::new(),
            })
        );
        assert!(matches!(
            parse(
                r#"{"cmd":"preview","path":"/a.jpg","hue":1,"chroma":0.1,"seed":2,"style":"sobrio","dark":false,"engine":"matugen"}"#
            ),
            Command::Preview(PaletteRequest { path: Some(p), seed: 2, dark: false, .. }) if p == "/a.jpg"
        ));
        assert_eq!(
            parse(r#"{"cmd":"image_seeds","paths":["/a.jpg"]}"#),
            Command::ImageSeeds {
                paths: vec!["/a.jpg".into()]
            }
        );
        assert_eq!(
            parse(r#"{"cmd":"night","on":true,"warm":60}"#),
            Command::Night {
                on: true,
                warm: 60,
                city: String::new()
            }
        );
        assert_eq!(
            parse(r#"{"cmd":"themes","apps":["kitty"]}"#),
            Command::Themes {
                apps: vec!["kitty".into()],
                custom: vec![],
                terminal: Terminal::default()
            }
        );
        assert_eq!(
            parse(
                r#"{"cmd":"themes","apps":[],"terminal":{"prompt":"simple","font":"Hack","size":9}}"#
            ),
            Command::Themes {
                apps: vec![],
                custom: vec![],
                terminal: Terminal {
                    prompt: "simple".into(),
                    font: "Hack".into(),
                    size: 9
                }
            }
        );
    }

    #[test]
    fn secret_debug_hides() {
        let debug = format!(
            "{:?}",
            Command::ZenInstall {
                password: Secret("clave".into())
            }
        );
        assert!(!debug.contains("clave"), "{debug}");
        assert!(debug.contains("***"), "{debug}");
    }

    #[test]
    fn display_event_serializes() {
        let mode = Mode {
            width: 2560,
            height: 1440,
            hz: 143.998,
        };
        let event = Event::Display {
            outputs: vec![Monitor {
                name: "DP-1".into(),
                desc: "Dell".into(),
                modes: vec![mode.clone()],
                mode,
                scale: 1.25,
                transform: 90,
                vrr: "si".into(),
                x: 0,
                y: 0,
            }],
            pending: String::new(),
            confirmed: vec!["DP-1".into()],
        };
        assert_eq!(
            serde_json::to_string(&event).unwrap(),
            r#"{"ev":"display","outputs":[{"name":"DP-1","desc":"Dell","modes":[{"width":2560,"height":1440,"hz":143.998}],"mode":{"width":2560,"height":1440,"hz":143.998},"scale":1.25,"transform":90,"vrr":"si","x":0,"y":0}],"pending":"","confirmed":["DP-1"]}"#
        );
    }

    #[test]
    fn keyboard_and_greeter_events_serialize() {
        assert_eq!(
            serde_json::to_string(&Event::Keyboard {
                layouts: vec!["Spanish".into(), "English (US)".into()],
                current: 0,
                short: "ES".into(),
            })
            .unwrap(),
            r#"{"ev":"keyboard","layouts":["Spanish","English (US)"],"current":0,"short":"ES"}"#
        );
        assert_eq!(
            serde_json::to_string(&Event::Greeter {
                installed: true,
                writable: false,
                auto_user: "ana".into(),
                msg: String::new(),
                sessions: vec!["Niri".into()],
            })
            .unwrap(),
            r#"{"ev":"greeter","installed":true,"writable":false,"auto_user":"ana","msg":"","sessions":["Niri"]}"#
        );
    }

    #[test]
    fn wallpapers_event_serializes_thumbs() {
        assert_eq!(
            serde_json::to_string(&Event::Wallpapers {
                dir: "/f".into(),
                files: vec!["/f/mar.mp4".into(), "/f/a.png".into()],
                thumbs: BTreeMap::from([("/f/mar.mp4".into(), "/t/1.png".into())]),
            })
            .unwrap(),
            r#"{"ev":"wallpapers","dir":"/f","files":["/f/mar.mp4","/f/a.png"],"thumbs":{"/f/mar.mp4":"/t/1.png"}}"#
        );
    }

    #[test]
    fn sys_event_serializes_null_gpu() {
        let event = Event::Sys {
            cpu: 18,
            gpu: None,
            ram: 41,
            temp: Some(52),
        };
        assert_eq!(
            serde_json::to_string(&event).unwrap(),
            r#"{"ev":"sys","cpu":18,"gpu":null,"ram":41,"temp":52}"#
        );
    }

    #[test]
    fn web_commands_parse_and_events_serialize() {
        assert_eq!(
            parse(
                r#"{"cmd":"web_search","id":3,"query":"sunset","sources":["wallhaven","otra"],"min_w":3840,"min_h":2160,"page":1}"#
            ),
            Command::WebSearch {
                id: 3,
                query: "sunset".into(),
                sources: vec!["wallhaven".into(), "otra".into()],
                min_w: 3840,
                min_h: 2160,
                page: 1,
            }
        );
        assert_eq!(
            parse(
                r#"{"cmd":"web_download","source":"wallhaven","id":"3ll3wd","full":"https://w.wallhaven.cc/full/3l/wallhaven-3ll3wd.jpg","ext":"jpg"}"#
            ),
            Command::WebDownload {
                source: "wallhaven".into(),
                id: "3ll3wd".into(),
                full: "https://w.wallhaven.cc/full/3l/wallhaven-3ll3wd.jpg".into(),
                ext: "jpg".into(),
            }
        );
        let item = WebItem {
            source: "wallhaven".into(),
            id: "3ll3wd".into(),
            title: String::new(),
            thumb: "https://th.wallhaven.cc/lg/3l/3ll3wd.jpg".into(),
            full: "https://w.wallhaven.cc/full/3l/wallhaven-3ll3wd.jpg".into(),
            w: 3840,
            h: 2160,
            ext: "jpg".into(),
            have: String::new(),
        };
        assert_eq!(
            serde_json::to_string(&Event::WebResults {
                id: 3,
                source: "wallhaven".into(),
                page: 1,
                items: vec![item],
                more: false,
                error: String::new(),
            })
            .unwrap(),
            r#"{"ev":"web_results","id":3,"source":"wallhaven","page":1,"items":[{"source":"wallhaven","id":"3ll3wd","title":"","thumb":"https://th.wallhaven.cc/lg/3l/3ll3wd.jpg","full":"https://w.wallhaven.cc/full/3l/wallhaven-3ll3wd.jpg","w":3840,"h":2160,"ext":"jpg","have":""}],"more":false,"error":""}"#
        );
        assert_eq!(
            serde_json::to_string(&Event::WebDownload {
                source: "wallhaven".into(),
                id: "3ll3wd".into(),
                state: "listo".into(),
                progress: 1.0,
                path: "/h/wallhaven-3ll3wd.jpg".into(),
                msg: String::new(),
            })
            .unwrap(),
            r#"{"ev":"web_download","source":"wallhaven","id":"3ll3wd","state":"listo","progress":1.0,"path":"/h/wallhaven-3ll3wd.jpg","msg":""}"#
        );
    }

    #[test]
    fn pkg_commands_parse_and_events_serialize() {
        assert_eq!(
            parse(r#"{"cmd":"pkg_search","id":4,"q":"btop"}"#),
            Command::PkgSearch {
                id: 4,
                q: "btop".into()
            }
        );
        assert_eq!(parse(r#"{"cmd":"pkg_helper"}"#), Command::PkgHelper);
        assert_eq!(
            parse(r#"{"cmd":"pkg_pkgbuild","name":"visual-studio-code-bin"}"#),
            Command::PkgPkgbuild {
                name: "visual-studio-code-bin".into()
            }
        );
        let install = parse(
            r#"{"cmd":"pkg_install","id":9,"name":"btop","origin":"repo","password":"clave-sudo"}"#,
        );
        assert_eq!(
            install,
            Command::PkgInstall {
                id: 9,
                name: "btop".into(),
                origin: "repo".into(),
                password: Secret("clave-sudo".into()),
            }
        );
        // La contraseña no sale en `Debug`.
        let debug = format!("{install:?}");
        assert!(!debug.contains("clave-sudo"), "{debug}");

        let item = PkgItem {
            name: "btop".into(),
            version: "1.4.5-1".into(),
            repo: "extra".into(),
            desc: "A monitor of resources".into(),
            size: 1993216,
            votes: 0,
            installed: true,
            outdated: false,
        };
        let json = |e: Event| serde_json::to_string(&e).unwrap();
        assert_eq!(
            json(Event::PkgResults {
                id: 4,
                origin: "repo".into(),
                items: vec![item],
                error: String::new(),
            }),
            r#"{"ev":"pkg_results","id":4,"origin":"repo","items":[{"name":"btop","version":"1.4.5-1","repo":"extra","desc":"A monitor of resources","size":1993216,"votes":0,"installed":true,"outdated":false}],"error":""}"#
        );
        assert_eq!(
            json(Event::PkgHelper { aur: "paru".into() }),
            r#"{"ev":"pkg_helper","aur":"paru"}"#
        );
        assert_eq!(
            json(Event::PkgPkgbuild {
                name: "x".into(),
                text: "pkgname=x\n".into(),
                error: String::new(),
            }),
            r#"{"ev":"pkg_pkgbuild","name":"x","text":"pkgname=x\n","error":""}"#
        );
        assert_eq!(
            json(Event::PkgState {
                id: 9,
                state: "ok".into(),
                phase: "instalando".into(),
                pct: 100,
                error: String::new(),
                apps: vec![PkgApp {
                    name: "btop++".into(),
                    desktop: "/usr/share/applications/btop.desktop".into(),
                }],
                reboot: None,
            }),
            r#"{"ev":"pkg_state","id":9,"state":"ok","phase":"instalando","pct":100,"error":"","apps":[{"name":"btop++","desktop":"/usr/share/applications/btop.desktop"}]}"#
        );
        assert_eq!(
            json(Event::PkgOut {
                id: 9,
                line: "installing btop...".into(),
            }),
            r#"{"ev":"pkg_out","id":9,"line":"installing btop..."}"#
        );
    }

    #[test]
    fn upd_and_net_commands_parse_and_events_serialize() {
        assert_eq!(parse(r#"{"cmd":"upd_check"}"#), Command::UpdCheck);
        let run = parse(r#"{"cmd":"upd_run","id":5,"password":"clave-sudo","aur":true}"#);
        assert_eq!(
            run,
            Command::UpdRun {
                id: 5,
                password: Secret("clave-sudo".into()),
                aur: true,
            }
        );
        // Sin `aur`, lo de AUR no se corre.
        assert_eq!(
            parse(r#"{"cmd":"upd_run","id":5,"password":"clave-sudo"}"#),
            Command::UpdRun {
                id: 5,
                password: Secret("clave-sudo".into()),
                aur: false,
            }
        );
        // La contraseña no sale en `Debug`.
        let debug = format!("{run:?}");
        assert!(!debug.contains("clave-sudo"), "{debug}");
        assert_eq!(
            parse(r#"{"cmd":"net_watch","on":true}"#),
            Command::NetWatch { on: true }
        );
        assert_eq!(
            parse(r#"{"cmd":"net_watch","on":false}"#),
            Command::NetWatch { on: false }
        );

        let json = |e: Event| serde_json::to_string(&e).unwrap();
        let item = |name: &str, old: &str, new: &str, repo: &str| UpdItem {
            name: name.into(),
            old: old.into(),
            new: new.into(),
            repo: repo.into(),
        };
        assert_eq!(
            json(Event::UpdList {
                checked: 1_798_000_000_000,
                next: 1_798_021_600_000,
                repo: vec![item("linux", "6.18.1.arch1-1", "6.18.2.arch1-1", "core")],
                aur: vec![item("paru", "2.0.4-1", "2.0.5-1", "aur")],
                download: 145_000_000,
                checking: false,
                error: String::new(),
            }),
            r#"{"ev":"upd_list","checked":1798000000000,"next":1798021600000,"repo":[{"name":"linux","old":"6.18.1.arch1-1","new":"6.18.2.arch1-1","repo":"core"}],"aur":[{"name":"paru","old":"2.0.4-1","new":"2.0.5-1","repo":"aur"}],"download":145000000,"checking":false,"error":""}"#
        );
        assert_eq!(
            json(Event::NetSpeed {
                iface: "wlan0".into(),
                rx: 1_250_000,
                tx: 40_000,
                today_rx: 3_000_000_000,
                today_tx: 120_000_000,
            }),
            r#"{"ev":"net_speed","iface":"wlan0","rx":1250000,"tx":40000,"today_rx":3000000000,"today_tx":120000000}"#
        );
        // El final de «Actualizar todo» dice si conviene reiniciar; el de Paquetes, no.
        assert_eq!(
            json(Event::PkgState {
                id: 5,
                state: "ok".into(),
                phase: "instalando".into(),
                pct: 100,
                error: String::new(),
                apps: vec![],
                reboot: Some(true),
            }),
            r#"{"ev":"pkg_state","id":5,"state":"ok","phase":"instalando","pct":100,"error":"","apps":[],"reboot":true}"#
        );
    }

    #[test]
    fn ai_commands_parse() {
        assert_eq!(
            parse(
                r#"{"cmd":"ai_ask","id":7,"task":"chat","messages":[{"role":"user","text":"hola","image":"/tmp/c.png"},{"role":"assistant","text":"¿qué tal?"}],"system":"Sé breve.","json":true}"#
            ),
            Command::AiAsk {
                id: 7,
                task: "chat".into(),
                messages: vec![
                    AiMessage {
                        role: "user".into(),
                        text: "hola".into(),
                        image: "/tmp/c.png".into(),
                    },
                    AiMessage {
                        role: "assistant".into(),
                        text: "¿qué tal?".into(),
                        image: String::new(),
                    },
                ],
                system: "Sé breve.".into(),
                json: true,
            }
        );
        // `system` y `json` son opcionales.
        assert!(matches!(
            parse(r#"{"cmd":"ai_ask","id":1,"task":"cmd","messages":[]}"#),
            Command::AiAsk { system, json: false, .. } if system.is_empty()
        ));
        assert_eq!(
            parse(r#"{"cmd":"ai_cancel","id":7}"#),
            Command::AiCancel { id: 7 }
        );
        assert_eq!(parse(r#"{"cmd":"ai_status"}"#), Command::AiStatus);
        assert_eq!(
            parse(r#"{"cmd":"ai_test","engine":"nube"}"#),
            Command::AiTest {
                engine: "nube".into()
            }
        );
        assert_eq!(
            parse(r#"{"cmd":"ai_image","id":2,"prompt":"un faro","w":3840,"h":2160,"n":4}"#),
            Command::AiImage {
                id: 2,
                prompt: "un faro".into(),
                w: 3840,
                h: 2160,
                n: 4,
            }
        );
        assert_eq!(
            parse(r#"{"cmd":"dictate","on":true}"#),
            Command::Dictate { on: true }
        );
        // La clave es un `Secret`: no sale en `Debug`.
        let key = parse(r#"{"cmd":"ai_key","provider":"openai","key":"sk-clave-larga"}"#);
        assert_eq!(
            key,
            Command::AiKey {
                provider: "openai".into(),
                key: Secret("sk-clave-larga".into()),
            }
        );
        let debug = format!("{key:?}");
        assert!(!debug.contains("sk-clave-larga"), "{debug}");
    }

    #[test]
    fn ai_events_serialize() {
        let json = |e: Event| serde_json::to_string(&e).unwrap();
        assert_eq!(
            json(Event::AiDelta {
                id: 7,
                text: "Ho".into()
            }),
            r#"{"ev":"ai_delta","id":7,"text":"Ho"}"#
        );
        assert_eq!(
            json(Event::AiDone {
                id: 7,
                engine: "local".into(),
                text: "Hola".into(),
                error: String::new(),
            }),
            r#"{"ev":"ai_done","id":7,"engine":"local","text":"Hola","error":""}"#
        );
        assert_eq!(
            json(Event::AiStatus {
                ollama: "ok".into(),
                models: vec!["llama3.2:3b".into()],
                cloud: "sin_clave".into(),
                provider: "anthropic".into(),
                images: false,
            }),
            r#"{"ev":"ai_status","ollama":"ok","models":["llama3.2:3b"],"cloud":"sin_clave","provider":"anthropic","images":false}"#
        );
        assert_eq!(
            json(Event::AiKey {
                provider: "openai".into(),
                saved: true,
                last4: "w9Zq".into(),
                error: String::new(),
            }),
            r#"{"ev":"ai_key","provider":"openai","saved":true,"last4":"w9Zq","error":""}"#
        );
        assert_eq!(
            json(Event::AiTest {
                engine: "local".into(),
                ok: true,
                ms: 840,
                error: String::new(),
            }),
            r#"{"ev":"ai_test","engine":"local","ok":true,"ms":840,"error":""}"#
        );
        assert_eq!(
            json(Event::AiImage {
                id: 2,
                state: "listo".into(),
                paths: vec!["/f/ia-20261225-101500-1.png".into()],
                error: String::new(),
            }),
            r#"{"ev":"ai_image","id":2,"state":"listo","paths":["/f/ia-20261225-101500-1.png"],"error":""}"#
        );
        assert_eq!(
            json(Event::Dictate {
                state: "escuchando".into(),
                level: 0.5,
                text: String::new(),
                error: String::new(),
            }),
            r#"{"ev":"dictate","state":"escuchando","level":0.5,"text":"","error":""}"#
        );
    }

    #[test]
    fn window_and_power_messages() {
        assert_eq!(
            parse(r#"{"cmd":"focus_window","id":"0x55d0c8a1b2c0"}"#),
            Command::FocusWindow {
                id: "0x55d0c8a1b2c0".into()
            }
        );
        assert_eq!(
            parse(r#"{"cmd":"close_window","id":"12"}"#),
            Command::CloseWindow { id: "12".into() }
        );
        assert_eq!(
            parse(r#"{"cmd":"power_profile","set":"performance"}"#),
            Command::PowerProfile {
                set: "performance".into()
            }
        );

        let json = |e: Event| serde_json::to_string(&e).unwrap();
        let window = Toplevel {
            id: "12".into(),
            app: "kitty".into(),
            title: "~".into(),
            workspace: "2".into(),
            output: "DP-1".into(),
            focused: true,
            fullscreen: false,
            used: 1_798_000_000_000,
            rank: 3,
        };
        // El orden que informa el compositor no sale: el núcleo lo pasa a `used`.
        assert_eq!(
            json(Event::Windows { list: vec![window] }),
            r#"{"ev":"windows","list":[{"id":"12","app":"kitty","title":"~","workspace":"2","output":"DP-1","focused":true,"fullscreen":false,"used":1798000000000}]}"#
        );
        assert_eq!(
            json(Event::PowerProfile {
                current: "balanced".into(),
                available: vec![
                    "power-saver".into(),
                    "balanced".into(),
                    "performance".into()
                ],
                error: String::new(),
            }),
            r#"{"ev":"power_profile","current":"balanced","available":["power-saver","balanced","performance"],"error":""}"#
        );
    }
}
