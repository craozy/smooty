import QtQuick
import QtTest
import Quickshell.Io
import Quickshell.Services.Mpris
import "../core"
import "../bar"
import "../panels"
import "../overlays"
import "../settings"
import "../i18n/i18n.js" as I

// Los idiomas de la shell: se cambia en vivo y no queda nada en español.
TestCase {
    id: caso
    name: "Idiomas"
    when: windowShown
    width: 2560
    height: 1440
    visible: true

    Item {
        id: barra
        property var screen: ({ name: "DP-1" })

        function islands() {
            return [{ sel: "#p-set", zone: 2, island: isla }];
        }
    }

    Item {
        id: isla
        x: 2400
        y: 10
        width: 40
        height: 40
    }

    SettingsHost {
        id: host
        width: 2560
        height: 1440
        bar: barra
    }

    Component { id: cDash; Dash { width: 800 } }
    Component { id: cLauncher; Launcher { width: 600 } }
    Component { id: cClip; Clip { width: 500 } }
    Component { id: cNotes; Notes { width: 450 } }
    Component { id: cMusica; MusicPanel { width: 450 } }
    Component { id: cControl; Control { width: 450 } }
    Component { id: cApagar; PowerPanel { width: 320 } }
    Component { id: cAsistente; Asistente { width: 480 } }
    Component { id: cActualizaciones; UpdatesPanel { width: 480 } }
    Component { id: cVelocidad; SpeedPanel { width: 380 } }
    Component { id: cTemporizador; TempoPanel { width: 380 } }
    Component { id: cReloj; Clock {} }
    Component { id: cClima; Weather { look: "detalle" } }
    Component { id: cTitulo; Title {} }
    Component { id: cLanzador; Run { look: "texto" } }
    Component { id: cBotonApagar; Power { look: "texto" } }
    Component { id: cBotonAjustes; SettingsBtn { look: "texto" } }
    Component { id: cBloqueo; LockView { width: 1200; height: 800 } }

    function evento(obj) {
        Stub.proceso.stdout.read(JSON.stringify(obj));
    }

    // Todos los textos que se ven en `it`.
    function textos(it) {
        let out = [];
        if (!it.visible)
            return out;
        for (const p of ["text", "placeholder"]) {
            if (typeof it[p] === "string" && it[p] !== "")
                out.push(it[p]);
        }
        for (let i = 0; i < it.children.length; i++)
            out = out.concat(textos(it.children[i]));
        return out;
    }

    // Los que siguen en español con la shell en `lang`.
    function enEspanol(it, lang) {
        const d = I.DICT[lang];
        return textos(it).filter(s => (Object.prototype.hasOwnProperty.call(d, s) && d[s] !== s && !Object.keys(d).some(k => d[k] === s))
            || (lang === "en" && /[áéíóúñ¿¡]/.test(s) && propios.indexOf(s) < 0));
    }

    // Lo que no se traduce: nombres, lo que escribió la persona y los idiomas con su nombre.
    readonly property var propios: ["Español", "Português", "Tucumán", "café"]

    function initTestCase() {
        Stub.archivo.disco = "{}";
        Stub.archivo.loaded();
        const red = (ssid, active) => ({ ssid: ssid, signal: 80, secure: true, active: active });
        evento({ ev: "compositor", name: "sway" });
        evento({ ev: "caps", matugen: false, nvim: true, starship: true, zen: "nada", chooser: "zenity", os: "Arch Linux", others: ["swaybg"], fonts: ["Hack"] });
        evento({ ev: "brightness", available: true, percent: 40 });
        evento({ ev: "greeter", installed: true, writable: true, auto_user: "", msg: "", sessions: ["Hyprland", "Sway"] });
        evento({ ev: "compositor_config", state: "preguntar", path: "/h/c", backup: "", msg: "no está instalado sway" });
        evento({ ev: "network", available: true, wifi: true, kind: "wifi", ssid: "casa", signal: 80, networks: [red("casa", true), red("otra", false)] });
        evento({ ev: "sys", cpu: 18, gpu: null, ram: 41, temp: 52 });
        evento({ ev: "nvim", state: "preguntar", backup: "", msg: "" });
        evento({ ev: "binds", actions: [
                { id: "run", label: "Launcher", group: "shell", keys: "Super + Espacio", mods_only: false },
                { id: "cerrar", label: "Cerrar la ventana activa", group: "ventanas", keys: "Super + Mayús + Q", mods_only: false },
                { id: "ir", label: "Ir a un espacio", group: "espacios", keys: "Super", mods_only: true }
            ] });
        evento({ ev: "display", pending: "DP-1", confirmed: [], outputs: [{ name: "DP-1", make: "Dell", model: "U2723QE", label: "Dell U2723QE",
                    mode: { width: 2560, height: 1440, hz: 60 }, modes: [{ width: 2560, height: 1440, hz: 60 }], scale: 1, transform: 0, vrr: "no", vrr_supported: true }] });
        evento({ ev: "clip", available: true, pins: [], items: [
                { id: "1", kind: "image", text: "", image: "", info: "png 10x20" }, { id: "2", kind: "text", text: "hola", image: "", info: "" }] });
        Config.set("city", "Tucumán");
        evento({ ev: "weather", city: "Tucumán", temp: 26, max: 31, min: 19, icon: "partly_cloudy_day", desc: "Algo nublado" });
        Config.set("calma", "si");
        Config.set("fecha", "si");
        Notifs.push({ id: 1, appName: "app", summary: "hola", body: "" }, null);
    }

    function cleanup() {
        Settings.close();
        Config.set("lengua", "auto");
    }

    function cleanupTestCase() {
        Config.set("calma", "no");
    }

    function test_el_del_sistema_y_el_elegido() {
        compare(I18n.system, "es_AR.UTF-8");
        compare(I18n.lang, "es");
        compare(I18n.t("Apagar"), "Apagar");
        Config.set("lengua", "pt");
        compare(I18n.t("Apagar"), "Desligar");
        compare(I18n.opts([["a", "Apagar"], ["b", "x"]]), [["a", "Desligar"], ["b", "x"]]);
    }

    function test_se_elige_en_sistema_y_cambia_en_vivo() {
        Settings.open("sistema", "DP-1");
        const s = findChild(host, "seccion");
        tryVerify(() => s.item !== null, 2000);
        const fila = findChild(host, "fila-idioma");
        compare(fila.label, "Idioma");
        findChild(fila, "idioma").picked("en");
        compare(Config.c.lengua, "en");
        compare(fila.label, "Language");
        const reloj = createTemporaryObject(cReloj, caso);
        const en = reloj.now.date;
        findChild(fila, "idioma").picked("pt");
        compare(fila.label, "Idioma");
        // El reloj no espera al próximo minuto.
        verify(reloj.now.date !== en, en);
    }

    function test_el_reloj_de_12_horas() {
        Config.set("formato", "12");
        Config.set("lengua", "en");
        const reloj = createTemporaryObject(cReloj, caso);
        verify(/^\d\d:\d\d (AM|PM)$/.test(reloj.now.time), reloj.now.time);
        Config.set("formato", "24");
    }

    function test_nada_en_espanol_en_ajustes_data() {
        const out = [];
        for (const lang of ["en", "pt"]) {
            for (const s of ["apariencia", "barra", "modulos", "movimiento", "pantalla", "sonido", "mouse", "red", "bluetooth",
                    "avisos", "atajos", "energia", "ia", "apps", "terminal", "sistema"])
                out.push({ tag: lang + "-" + s, lang: lang, seccion: s });
        }
        return out;
    }

    function test_nada_en_espanol_en_ajustes(d) {
        // Abierta en español, y se cambia con la ventana a la vista.
        Settings.open(d.seccion, "DP-1");
        const s = findChild(host, "seccion");
        tryVerify(() => s.item !== null, 2000);
        verify(textos(host).length > 15);
        Config.set("lengua", d.lang);
        waitForRendering(s.item);
        compare(enEspanol(host, d.lang), []);
    }

    function test_nada_en_espanol_en_la_shell_data() {
        const out = [];
        for (const lang of ["en", "pt"]) {
            for (const [tag, c] of [["dash", cDash], ["launcher", cLauncher], ["clip", cClip], ["notes", cNotes], ["musica", cMusica],
                    ["control", cControl], ["apagar", cApagar], ["reloj", cReloj], ["clima", cClima], ["titulo", cTitulo],
                    ["run", cLanzador], ["power", cBotonApagar], ["ajustes", cBotonAjustes], ["bloqueo", cBloqueo], ["asistente", cAsistente],
                    ["actualizaciones", cActualizaciones], ["velocidad", cVelocidad], ["temporizador", cTemporizador]])
                out.push({ tag: lang + "-" + tag, lang: lang, comp: c });
        }
        return out;
    }

    function test_nada_en_espanol_en_la_shell(d) {
        const o = createTemporaryObject(d.comp, caso);
        verify(o);
        const antes = textos(o);
        verify(antes.length > 0);
        Config.set("lengua", d.lang);
        compare(enEspanol(o, d.lang), []);
    }

    function test_busqueda_de_ajustes_en_el_idioma() {
        Config.set("lengua", "en");
        Settings.open("sistema", "DP-1");
        Settings.query = "wallpaper";
        verify(textos(host).indexOf("Wallpaper folder") >= 0, textos(host).join("|"));
        Settings.query = "";
    }
}
