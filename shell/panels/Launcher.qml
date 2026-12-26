import QtQuick
import Quickshell
import "../core"
import "../widgets"
import "../settings" as S
import "launcher.js" as L
import "../core/paquetes.js" as Q
import "tools.js" as T
import "../core/ia.js" as A

// El lanzador con calculadora, como `run()` del prototipo. Con "Lanzador que entiende frases"
// prendido, las órdenes que entiende el asistente van en una fila arriba y lo demás, en
// "Preguntar a la IA", que abre el asistente (`aiHits` y `aiPick` del prototipo). Arriba, las
// pestañas Apps y Paquetes (Tab cambia); «instalar btop» lleva a Paquetes.
Column {
    id: launcher

    // Lo pone PanelHost: {name, transient, close}.
    property var panel

    // 'apps' o 'paq'. Abre en Apps, salvo que haya una instalación en curso.
    property string tab: "apps"
    // En Paquetes el panel es más ancho (`DF.run.w` del prototipo): lo lee PanelItem.
    readonly property real ancho: tab === "paq" ? 40 : 0
    // Se pasó a Paquetes con «instalar btop»: muestra la búsqueda aunque haya una instalación.
    property bool _buscar: false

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
            return { hits: L.withInstall(r.hits, q, I18n.t), empty: r.empty };
        const o = Ia.intentFor(q);
        const rows = L.aiRows(q, o ? o.d : null, o ? A.rowNote(o.d, I18n.t) : "", I18n.t);
        return { hits: L.withInstall(L.withAi(r.hits, rows), q, I18n.t), empty: r.empty };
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
        if (h.pk) {
            Paquetes.find(h.pk);
            _buscar = true;
            cambiar("paq");
            return;
        }
        if (h.c)
            Quickshell.execDetached(["wl-copy", "--", h.t]);
        else
            lanzar(h.entry);
        panel.close();
    }

    // Abre una app de DesktopEntries; las de terminal, en la terminal elegida.
    function lanzar(entry) {
        if (entry.runInTerminal)
            Quickshell.execDetached({
                command: L.terminalCommand(entry.command, Gen.terminal ? Gen.terminal.command : "kitty"),
                workingDirectory: entry.workingDirectory
            });
        else
            entry.execute();
    }

    // La app que trajo un paquete (por su id exacto) o, si todavía no está en DesktopEntries, su
    // .desktop (solo uno de las carpetas de apps).
    function abrirApp(id, desktop) {
        const e = DesktopEntries.byId(id);
        if (e)
            lanzar(e);
        else if (Q.launchable(desktop, Config.home))
            Quickshell.execDetached(["gio", "launch", desktop]);
        else
            return;
        panel.close();
    }

    function cambiar(t) {
        tab = t;
        if (t === "apps")
            field.forceActiveFocus();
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
    Component.onCompleted: {
        if (Paquetes.running || Paquetes.wrongItem)
            tab = "paq";
        else
            field.forceActiveFocus();
    }
    // Tab cambia de pestaña, también desde los campos.
    Keys.onTabPressed: cambiar(tab === "apps" ? "paq" : "apps")
    Keys.onBacktabPressed: cambiar(tab === "apps" ? "paq" : "apps")

    S.Pestanas {
        objectName: "pestanas"
        width: launcher.width
        iconos: Ia.iconos
        options: [["apps", I18n.t("Apps"), "apps", 0], ["paq", I18n.t("Paquetes"), "package_2", Paquetes.running ? 1 : 0]]
        current: launcher.tab
        onPicked: v => launcher.cambiar(v)
    }

    Field {
        id: field
        objectName: "campo-apps"
        visible: launcher.tab === "apps"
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
        visible: launcher.tab === "apps" && launcher.confirmando !== null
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
        visible: launcher.tab === "apps" && launcher.res.hits.length > 0 && launcher.confirmando === null

        Repeater {
            model: launcher.res.hits

            ListItem {
                id: fila

                required property var modelData
                required property int index

                objectName: "fila-apps"
                width: launcher.width
                selected: index === launcher.current
                // Las filas de la IA, sin ícono si no hay Material Symbols (Qt < 6.7).
                icon: (modelData.ai || modelData.pk) && !Ia.iconos ? "" : modelData.i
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
        visible: launcher.tab === "apps" && launcher.res.hits.length === 0 && launcher.confirmando === null
        text: launcher.res.empty
    }

    Loader {
        width: launcher.width
        active: launcher.tab === "paq"
        visible: active

        onLoaded: launcher._buscar = false

        sourceComponent: PestanaPaquetes {
            width: launcher.width
            buscar: launcher._buscar
            onAbrir: (id, desktop) => launcher.abrirApp(id, desktop)
        }
    }

    // `kbd` y el texto, como el pie del prototipo.
    Row {
        x: .3 * Config.em
        spacing: .45 * Config.em

        Rectangle {
            anchors.verticalCenter: parent.verticalCenter
            width: tecla.implicitWidth + .8 * Config.em
            height: tecla.implicitHeight + .24 * Config.em
            radius: .4 * Config.em
            color: Theme.of(launcher).s3

            Text {
                id: tecla
                anchors.centerIn: parent
                text: I18n.t("Tab")
                color: Theme.of(launcher).on
                font.family: "monospace"
                font.pixelSize: Math.round(.8 * Config.em)
                font.weight: 650
            }
        }

        Label {
            objectName: "pie"
            anchors.verticalCenter: parent.verticalCenter
            text: I18n.t("cambia entre Apps y Paquetes")
            size: .86
            dim: true
        }
    }
}
