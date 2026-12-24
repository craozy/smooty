pragma Singleton
import QtQuick
import Quickshell
import "apps.js" as A
import "core.js" as K
import "gen.js" as G

// Lo que la shell le pide escribir al núcleo: la configuración del compositor, los temas para
// otras apps y la reducción de ruido. También resuelve las apps predeterminadas.
Singleton {
    id: root

    // Las apps elegidas, o la primera instalada de cada rol; null si no hay ninguna.
    readonly property var terminal: A.chosen(DesktopEntries.applications.values, Config.c, "ter")
    readonly property var browser: A.chosen(DesktopEntries.applications.values, Config.c, "nav")
    readonly property var files: A.chosen(DesktopEntries.applications.values, Config.c, "arc")
    readonly property var editor: A.chosen(DesktopEntries.applications.values, Config.c, "ed")

    // Cada texto cambia solo cuando cambia lo que hay que mandar. Vacío: no se manda nada.
    readonly property string _texto: Config.leido && G.supported(Core.compositor) && Config.c.generar !== "no"
        ? JSON.stringify(G.settings(Config.c, Core.colors, { terminal: terminal, browser: browser, files: files }, Core.compositor, Core.cursor))
        : ""
    readonly property string _temas: Config.leido ? JSON.stringify(K.themesRequest(Config.c)) : ""
    readonly property string _cursor: Config.leido ? JSON.stringify(K.cursorRequest(Config.c)) : ""
    readonly property bool _ruido: Config.leido && Config.c.ruido === 1
    // El permiso se pide una vez por sesión.
    property bool _avisado: false

    // Lo llama shell.qml: con nombrarlo alcanza para que el singleton exista.
    function start() {}

    // La persona deja que Smooty reemplace su configuración (el núcleo guarda una copia).
    function accept() {
        Config.set("generar", "si");
        if (!_texto)
            return;
        Core.writeConfig(JSON.parse(_texto), true);
        // Ya va en este pedido.
        escribir.stop();
    }

    function decline() {
        Config.set("generar", "no");
    }

    on_TextoChanged: {
        if (_texto)
            escribir.restart();
        else
            escribir.stop();
    }
    on_TemasChanged: {
        if (_temas)
            temas.restart();
    }
    on_CursorChanged: {
        if (_cursor)
            cursor.restart();
    }
    on_RuidoChanged: Core.setRuido(_ruido)

    Connections {
        target: Core

        // El núcleo que vuelve a arrancar tiene que recibirlo de nuevo.
        function onStarted() {
            if (root._texto)
                escribir.restart();
            if (root._cursor)
                cursor.restart();
        }

        function onCompositorConfigChanged() {
            const state = Core.compositorConfig.state;
            if (Config.c.generar !== "")
                return;
            if (state === "escrito") {
                Config.set("generar", "si");
            } else if (state === "preguntar" && !root._avisado) {
                root._avisado = true;
                Notifs.push({
                    id: 0,
                    summary: I18n.t("Smooty quiere manejar la configuración de {0}", G.pretty(Core.compositor)),
                    body: I18n.t("Abrí Ajustes → Atajos para decidir."),
                    symbol: "settings_alert"
                }, null);
            }
        }
    }

    Timer {
        id: escribir
        interval: 500
        onTriggered: {
            if (root._texto)
                Core.writeConfig(JSON.parse(root._texto), false);
        }
    }

    // Mover el tamaño manda muchos cambios: se dibuja uno solo.
    Timer {
        id: cursor
        interval: 300
        onTriggered: Core.setCursor(JSON.parse(root._cursor))
    }

    Timer {
        id: temas
        interval: 500
        onTriggered: {
            const r = JSON.parse(root._temas);
            Core.setThemes(r.apps, r.custom, r.terminal);
        }
    }
}
