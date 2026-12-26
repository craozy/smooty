import QtQuick
import Quickshell
import "../core"
import "../widgets"
import "launcher.js" as L
import "tools.js" as T
import "../core/ia.js" as A

// El lanzador con calculadora, como `run()` del prototipo. Con "Lanzador que entiende frases"
// prendido, las órdenes que entiende el asistente van en una fila arriba y lo demás, en
// "Preguntar a la IA", que abre el asistente (`aiHits` y `aiPick` del prototipo).
Column {
    id: launcher

    // Lo pone PanelHost: {name, transient, close}.
    property var panel

    // La fila elegida con el teclado.
    property int sel: 0

    readonly property var apps: L.apps(DesktopEntries.applications.values)
    // Las frases las entiende y las hace el asistente: sin él, no hay filas de IA.
    readonly property bool frases: Config.c.ia.funciones.lanzador === 1 && Config.c.ia.funciones.asistente === 1
    // Con la orden que entienden las reglas arriba, o "Preguntar a la IA". Todo en una sola
    // cuenta: así las filas se arman una vez por tecla.
    readonly property var res: {
        const r = L.hits(apps, field.text, I18n.t);
        const q = field.text.trim();
        if (!frases || q.length < 4 || q[0] === "=")
            return r;
        const o = Ia.intentFor(q);
        const rows = L.aiRows(q, o ? o.d : null, o ? A.rowNote(o.d, I18n.t) : "", I18n.t);
        return { hits: L.withAi(r.hits, rows), empty: r.empty };
    }
    // La orden que espera confirmación ({a, d, q}), o null: se ve en el lugar de las filas.
    property var confirmando: null
    // `sel`, sin pasarse si la lista se acorta.
    readonly property int current: Math.min(sel, Math.max(0, res.hits.length - 1))

    function move(dir) {
        sel = T.step(current, res.hits.length, dir);
    }

    function pick(i) {
        const h = res.hits[i];
        if (!h)
            return;
        if (h.ai) {
            _ia(h);
            return;
        }
        if (h.c)
            Quickshell.execDetached(["wl-copy", "--", h.t]);
        else if (h.entry.runInTerminal)
            Quickshell.execDetached({
                command: L.terminalCommand(h.entry.command, Gen.terminal ? Gen.terminal.command : "kitty"),
                workingDirectory: h.entry.workingDirectory
            });
        else
            h.entry.execute();
        panel.close();
    }

    // Una fila de la IA: lo que pide confirmación se confirma acá, la búsqueda de fondos va
    // directo y lo demás lo hace (o lo contesta) el asistente.
    function _ia(h) {
        const x = h.ai === "act" ? Ia.intentFor(h.q) : null;
        if (x && x.d.direct) {
            panel.close();
            Ia.run(x.a);
        } else if (x && x.d.conf) {
            confirmando = Object.assign({ q: h.q }, x);
        } else {
            Ia.ask(h.q);
        }
    }

    // Confirmada, la hace el asistente, que se abre con "Hecho" (y Deshacer).
    function confirmar(ok) {
        const x = confirmando;
        confirmando = null;
        if (ok && x)
            Ia.done(x.q, x.a);
    }

    spacing: .9 * Config.em
    Component.onCompleted: field.forceActiveFocus()

    Field {
        id: field
        width: launcher.width
        icon: "search"
        placeholder: launcher.frases ? I18n.t("Buscar apps, = para calcular, o una frase") : I18n.t("Buscar apps, o = para calcular")
        onTextChanged: {
            launcher.sel = 0;
            launcher.confirmando = null;
        }
        onAccepted: {
            if (launcher.confirmando)
                launcher.confirmar(true);
            else
                launcher.pick(launcher.current);
        }
        // Esc cancela la confirmación; si no hay, cierra el lanzador.
        Keys.onEscapePressed: event => {
            event.accepted = launcher.confirmando !== null;
            launcher.confirmando = null;
        }
        Keys.onUpPressed: launcher.move(-1)
        Keys.onDownPressed: launcher.move(1)
    }

    // Lo que pide confirmación, en el lugar de las filas.
    Rectangle {
        objectName: "confirmacion"
        width: launcher.width
        height: Math.max(botones.height, texto.implicitHeight) + Config.em
        visible: launcher.confirmando !== null
        radius: Config.em * Config.c.redondez / 100
        color: Theme.of(launcher).s2

        Label {
            id: texto
            objectName: "confirmacion-texto"
            x: .85 * Config.em
            width: botones.x - x - .6 * Config.em
            anchors.verticalCenter: parent.verticalCenter
            text: launcher.confirmando ? launcher.confirmando.d.conf : ""
            weight: 650
            wrapMode: Text.Wrap
        }

        Row {
            id: botones
            anchors.right: parent.right
            anchors.rightMargin: .5 * Config.em
            anchors.verticalCenter: parent.verticalCenter
            spacing: .4 * Config.em

            Btn {
                objectName: "confirmacion-no"
                text: I18n.t("Cancelar")
                onClicked: launcher.confirmar(false)
            }

            Btn {
                objectName: "confirmacion-si"
                kind: "p"
                text: launcher.confirmando ? launcher.confirmando.d.ok : ""
                onClicked: launcher.confirmar(true)
            }
        }
    }

    Column {
        width: launcher.width
        spacing: .2 * Config.em
        visible: launcher.res.hits.length > 0 && launcher.confirmando === null

        Repeater {
            model: launcher.res.hits

            ListItem {
                id: fila

                required property var modelData
                required property int index

                width: launcher.width
                selected: index === launcher.current
                // Las filas de la IA, sin ícono si no hay Material Symbols (Qt < 6.7).
                icon: modelData.ai && !Ia.iconos ? "" : modelData.i
                source: modelData.icon ? Quickshell.iconPath(modelData.icon, true) : ""
                fit: true
                text: modelData.t
                textSize: modelData.c ? 1.5 : 1
                trailing: modelData.s
                reserve: chip.visible ? chip.width + .6 * Config.em : 0
                onClicked: launcher.pick(index)

                // "Preguntar a la IA" dice qué motor contestaría.
                EngineChip {
                    id: chip
                    objectName: "chip-ia"
                    visible: fila.modelData.ai === "ask"
                    anchors.right: parent.right
                    anchors.rightMargin: .6 * Config.em
                    anchors.verticalCenter: parent.verticalCenter
                    engine: visible ? A.engine(A.kind(fila.modelData.q), Config.c.ia, Core.ai) : "local"
                }
            }
        }
    }

    Empty {
        width: launcher.width
        visible: launcher.res.hits.length === 0 && launcher.confirmando === null
        text: launcher.res.empty
    }
}
