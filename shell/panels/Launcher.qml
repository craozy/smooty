import QtQuick
import Quickshell
import "../core"
import "../widgets"
import "launcher.js" as L
import "tools.js" as T

// El lanzador con calculadora, como `run()` del prototipo.
Column {
    id: launcher

    // Lo pone PanelHost: {name, transient, close}.
    property var panel

    // La fila elegida con el teclado.
    property int sel: 0

    readonly property var apps: L.apps(DesktopEntries.applications.values)
    readonly property var res: L.hits(apps, field.text, I18n.t)
    // `sel`, sin pasarse si la lista se acorta.
    readonly property int current: Math.min(sel, Math.max(0, res.hits.length - 1))

    function move(dir) {
        sel = T.step(current, res.hits.length, dir);
    }

    function pick(i) {
        const h = res.hits[i];
        if (!h)
            return;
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

    spacing: .9 * Config.em
    Component.onCompleted: field.forceActiveFocus()

    Field {
        id: field
        width: launcher.width
        icon: "search"
        placeholder: I18n.t("Buscar apps, o = para calcular")
        onTextChanged: launcher.sel = 0
        onAccepted: launcher.pick(launcher.current)
        Keys.onUpPressed: launcher.move(-1)
        Keys.onDownPressed: launcher.move(1)
    }

    Column {
        width: launcher.width
        spacing: .2 * Config.em
        visible: launcher.res.hits.length > 0

        Repeater {
            model: launcher.res.hits

            ListItem {
                required property var modelData
                required property int index

                width: launcher.width
                selected: index === launcher.current
                icon: modelData.i
                source: modelData.icon ? Quickshell.iconPath(modelData.icon, true) : ""
                fit: true
                text: modelData.t
                textSize: modelData.c ? 1.5 : 1
                trailing: modelData.s
                onClicked: launcher.pick(index)
            }
        }
    }

    Empty {
        width: launcher.width
        visible: launcher.res.hits.length === 0
        text: launcher.res.empty
    }
}
