pragma Singleton
import QtQuick
import Quickshell
import Quickshell.Io
import "greeter.js" as G
import "../i18n/i18n.js" as I

// El único proveedor de colores y medidas de la pantalla de inicio: lo que el núcleo deja en
// `/var/lib/smooty/greeter/greeter.json`. Sin el archivo, o sin colores, Jacarandá oscuro y fondo
// liso. No usa los singletons de la shell (Config, Theme, Core): esos leen `~/.config/smooty` y
// lanzan el núcleo.
QtObject {
    id: look

    readonly property string dir: "/var/lib/smooty/greeter"
    readonly property string system: Quickshell.env("LC_ALL") || Quickshell.env("LC_MESSAGES") || Quickshell.env("LANG") || ""
    property var data: G.look("", system)

    readonly property bool dark: data.dark
    readonly property color surface: data.colors.surface
    readonly property color s1: data.colors.s1
    readonly property color s2: data.colors.s2
    readonly property color s3: data.colors.s3
    readonly property color on: data.colors.on
    readonly property color dim: data.colors.dim
    readonly property color pri: data.colors.pri
    readonly property color onpri: data.colors.onpri
    readonly property color pric: data.colors.pric
    readonly property color onpric: data.colors.onpric
    readonly property color ter: data.colors.ter
    readonly property color onter: data.colors.onter

    // La letra elegida o, si no está instalada, Nunito (como la shell).
    readonly property string family: Qt.fontFamilies().indexOf(data.font) >= 0 ? data.font : "Nunito"
    // `1rem`: la pantalla de inicio no tiene la escala de la shell.
    readonly property real em: 16
    // `--rk`.
    readonly property real rk: data.redondez / 100
    // Movimiento reducido: todo salta al valor final.
    readonly property bool still: data.calma
    // El fondo, o vacío para el fondo liso.
    readonly property string wallpaper: data.wallpaper ? "file://" + dir + "/" + data.wallpaper : ""
    // La sesión predeterminada (la de Ajustes) y si se recuerda el último usuario.
    readonly property string session: data.session
    readonly property bool remember: data.remember
    // La distribución del teclado, como `latam` o `us,es`.
    readonly property string layout: data.layout

    // El ícono y el desenfoque piden Qt ≥ 6.7 y 6.5: si no están, no se dibujan. Cualquier otro
    // error de esos archivos se avisa.
    readonly property Component glyph: _optional("Glifo.qml", /variableAxes/)
    readonly property Component blur: _optional("Desenfoque.qml", /QtQuick\.Effects/)

    // El resorte muestreado: `sp` es --ds/--es y `fast` es --df/--ef.
    function curve(kind) {
        return G.easeCurve(kind, data.rebote, data.velocidad);
    }

    // `text` (en español) en el idioma de la shell o, sin `greeter.json`, en el del sistema.
    function t(text, ...args) {
        return I.tr(data.lang, text, args);
    }

    function apply(text) {
        data = G.look(text, system);
    }

    function _optional(file, missing) {
        const c = Qt.createComponent(file);
        if (c.status === Component.Error && !missing.test(c.errorString()))
            console.warn(file + ":", c.errorString());
        return c.status === Component.Ready ? c : null;
    }

    readonly property FileView _file: FileView {
        path: look.dir + "/greeter.json"
        // Que no esté es normal (sin instalar, o sin "Mismo fondo y colores").
        printErrors: false
        onLoaded: look.apply(text())
        onLoadFailed: look.apply("")
    }
}
