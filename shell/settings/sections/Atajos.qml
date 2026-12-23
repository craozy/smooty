import QtQuick
import "../../core"
import "../../widgets"
import ".."
import "../../core/gen.js" as G
import "../keys.js" as K

// Sección de Ajustes: los atajos, el permiso para manejar la configuración del compositor y la
// distribución del teclado. Como `VW.atajos` y la captura (`capt`) del prototipo.
Column {
    id: seccion

    // La ventana de Ajustes (su capa `overlay`, para las listas).
    property var win
    // La fila (índice en `rows`) que espera una combinación; -1 si ninguna.
    property int capturing: -1
    // Lo que dura la captura sin que se presione nada: lo mismo que el submapa del núcleo.
    property int plazo: 15000

    readonly property var rows: K.current(Core.binds, Config.c.atajos)
    readonly property var dupes: K.dupes(rows)

    // Empieza a capturar en la fila `i`; si ya capturaba ahí, cancela.
    function pick(i) {
        const otra = capturing !== i;
        stop();
        if (!otra)
            return;
        capturing = i;
        Settings.capturing = true;
        Core.captureBinds(true);
        captura.forceActiveFocus();
        reloj.restart();
    }

    function stop() {
        if (capturing < 0)
            return;
        capturing = -1;
        reloj.stop();
        Settings.capturing = false;
        Core.captureBinds(false);
    }

    // Una tecla mientras se captura. `code` es el `nativeScanCode`. Devuelve si se la quedó.
    function press(key, modifiers, code) {
        if (capturing < 0)
            return false;
        const mods = K.modsOnly(modifiers);
        if (key === Qt.Key_Escape && mods === null) {
            stop();
            return true;
        }
        const row = rows[capturing];
        // Un modificador solo, o una tecla desconocida, no termina la captura.
        const combo = K.combo(modifiers, key, code);
        const keys = combo === null ? null : row.mods_only ? mods : combo;
        if (keys === null)
            return true;
        const atajos = Object.assign({}, Config.c.atajos);
        atajos[row.id] = keys;
        Config.set("atajos", atajos);
        stop();
        return true;
    }

    // Las filas del grupo `group`, con su índice en `rows`.
    function rowsOf(group) {
        return rows.map((r, i) => ({ row: r, index: i })).filter(x => x.row.group === group);
    }

    Component.onDestruction: stop()

    component Grupo: Group {
        id: grupo

        property var def: []

        objectName: "grupo-" + def[0]
        title: def[1]

        Repeater {
            model: seccion.rowsOf(grupo.def[0])

            BindRow {
                required property var modelData

                row: modelData.row
                dupe: seccion.dupes[modelData.row.id] || ""
                capturing: seccion.capturing === modelData.index
                onPicked: seccion.pick(modelData.index)
            }
        }
    }

    // Recibe las teclas mientras se captura (la barra toma todo el teclado con `Settings.capturing`).
    Item {
        id: captura
        objectName: "captura"
        Keys.onPressed: event => event.accepted = seccion.press(event.key, event.modifiers, event.nativeScanCode)
    }

    Timer {
        id: reloj
        interval: seccion.plazo
        onTriggered: seccion.stop()
    }

    Consent {}

    // Lo que avisa el núcleo al escribir la configuración: un error, Hyprland en Lua o una fila
    // salteada porque su combinación ya la usa otra.
    Group {
        id: aviso

        readonly property string msg: Core.compositorConfig ? Core.compositorConfig.msg : ""

        objectName: "aviso"
        visible: msg !== ""

        SetRow {
            desc: aviso.msg
            descColor: Theme.err
        }
    }

    Grupo {
        def: K.GROUPS[0]
    }

    // En Niri y Mango no hay un modo vacío para capturar lo que el compositor ya usa.
    Label {
        objectName: "nota-captura"
        visible: Core.compositor === "niri" || Core.compositor === "mango"
        width: seccion.width
        leftPadding: .3 * Config.em
        text: "En " + G.pretty(Core.compositor) + " no se puede capturar una combinación que ya está en uso: cambiá primero la otra."
        size: .86
        dim: true
        wrapMode: Text.Wrap
    }

    Grupo {
        def: K.GROUPS[1]
    }

    Grupo {
        def: K.GROUPS[2]
    }

    Group {
        title: "Teclado"

        SetRow {
            objectName: "teclado"
            label: "Distribución"
            desc: "Como en XKB: latam, us, es… Con dos, Alt + Mayús cambia."

            TextBox {
                text: Config.c.teclado
                placeholder: "latam"
                // Vacío también vale: usa la del sistema.
                onAccepted: text => Config.set("teclado", text.trim())
            }
        }
    }
}
