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
    // Por qué no sirvió la última tecla de la captura; vacío si nada.
    property string hint: ""
    // Lo escrito en "Distribución" no es una distribución de XKB.
    property bool tecladoMal: false

    readonly property var rows: K.current(Core.binds, Config.c.atajos, I18n.t)
    readonly property var dupes: K.dupes(rows)

    // Empieza a capturar en la fila `i`; si ya capturaba ahí, cancela.
    function pick(i) {
        const otra = capturing !== i;
        stop();
        if (!otra)
            return;
        capturing = i;
        hint = "";
        Settings.capturing = true;
        Core.captureBinds(true);
        captura.forceActiveFocus();
        reloj.restart();
    }

    function stop() {
        if (capturing < 0)
            return;
        capturing = -1;
        hint = "";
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
        // Un modificador solo no termina la captura.
        if (K.isModifier(key))
            return true;
        const row = rows[capturing];
        // En las filas de solo modificadores la tecla no importa.
        const name = row.mods_only ? "" : K.keyName(modifiers, key, code);
        if (name === null) {
            hint = I18n.t("Esa tecla no se puede usar");
            return true;
        }
        if (K.needsModifier(modifiers, name)) {
            hint = I18n.t("Usá Super, Ctrl o Alt con esa tecla");
            return true;
        }
        const keys = row.mods_only ? mods : K.combo(modifiers, key, code);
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
        title: I18n.t(def[1])

        Repeater {
            model: seccion.rowsOf(grupo.def[0])

            BindRow {
                required property var modelData

                row: modelData.row
                dupe: seccion.dupes[modelData.row.id] || ""
                capturing: seccion.capturing === modelData.index
                hint: capturing ? seccion.hint : ""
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

    // La chuleta (Super + /) sale de esta misma lista.
    Item {
        objectName: "chuleta"
        width: seccion.width
        height: Math.max(chuletaTexto.implicitHeight, verChuleta.height)

        Label {
            id: chuletaTexto
            x: .3 * Config.em
            width: parent.width - x - verChuleta.width - Config.em
            anchors.verticalCenter: parent.verticalCenter
            text: I18n.t("La chuleta de atajos se arma con esta misma lista.")
            dim: true
            wrapMode: Text.Wrap
        }

        Btn {
            id: verChuleta
            objectName: "ver-chuleta"
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            icon: Ia.iconos ? "keyboard" : ""
            text: I18n.t("Ver la chuleta")
            onClicked: Panels.toggle("keys", Settings.screen)
        }
    }

    Consent {}

    // Si no se pudo empezar o terminar la captura de teclas, o cambiar el teclado.
    Fallo {
        fuente: "config"
    }

    // Lo que avisa el núcleo al escribir la configuración: un error, Hyprland en Lua o una fila
    // salteada porque su combinación ya la usa otra.
    Group {
        id: aviso

        readonly property string msg: Core.compositorConfig ? Core.compositorConfig.msg : ""

        objectName: "aviso"
        visible: msg !== ""

        SetRow {
            desc: I18n.msg(aviso.msg)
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
        text: I18n.t("En {0} no se puede capturar una combinación que ya está en uso: cambiá primero la otra.", G.pretty(Core.compositor))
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
        title: I18n.t("Teclado")

        SetRow {
            objectName: "teclado"
            label: I18n.t("Distribución")
            desc: seccion.tecladoMal ? I18n.t("Eso no es una distribución de XKB. Como en XKB: latam, us, es… Con dos, Alt + Mayús cambia.") : I18n.t("Como en XKB: latam, us, es… Con dos, Alt + Mayús cambia.")
            descColor: seccion.tecladoMal ? Theme.err : Theme.dim

            TextBox {
                text: Config.c.teclado
                placeholder: "latam"
                // Vacío también vale: usa la del sistema.
                onAccepted: text => {
                    const t = text.trim();
                    seccion.tecladoMal = !K.validLayout(t);
                    if (!seccion.tecladoMal && t !== Config.c.teclado)
                        Config.set("teclado", t);
                }
            }
        }
    }

    // El selector de emojis: escribir o copiar, el tono y los recientes.
    EmojisAjustes {}
}
