import QtQuick
import "../core"

// Lista desplegable de Ajustes (`select`). No cambia `current` solo: avisa con `picked`.
Item {
    id: sel

    readonly property var th: Theme.of(sel)

    // [[valor, texto]].
    property var options: []
    // El valor elegido.
    property var current
    // La capa de la ventana donde se abre la lista.
    property Item overlay: null

    signal picked(var value)

    readonly property real em: Config.em
    readonly property real rk: Config.c.redondez / 100
    readonly property string currentText: {
        const found = options.find(o => o[0] === current);
        return found ? found[1] : "";
    }
    // Mide lo que la opción más larga, como un `select`.
    readonly property real _textWidth: {
        // Se lee `font` para que la cuenta se rehaga si cambia la letra.
        if (metrics.font.family === "")
            return 0;
        return Math.ceil(options.reduce((w, o) => Math.max(w, metrics.advanceWidth(o[1])), 0));
    }
    property Item _list: null

    implicitWidth: _textWidth + 3.7 * em
    implicitHeight: 2.75 * em

    function open() {
        if (!overlay || _list)
            return;
        _list = dropdown.createObject(overlay, { previous: overlay.Window.activeFocusItem });
    }

    function close() {
        const list = _list;
        if (!list)
            return;
        _list = null;
        list.visible = false;
        if (list.previous)
            list.previous.forceActiveFocus();
        list.destroy();
    }

    function _choose(value) {
        close();
        picked(value);
    }

    onVisibleChanged: if (!visible) close()
    Component.onDestruction: if (_list) _list.destroy()

    FontMetrics {
        id: metrics
        font: Qt.font({ family: Theme.family, pixelSize: Math.round(.94 * sel.em), weight: 650 })
    }

    Rectangle {
        anchors.fill: parent
        radius: 1.4 * sel.em
        color: sel.th.s2
    }

    Label {
        x: 1.1 * sel.em
        width: sel.width - 3.7 * sel.em
        anchors.verticalCenter: parent.verticalCenter
        text: sel.currentText
        size: .94
        weight: 650
        elide: Text.ElideRight
    }

    // El triángulo del `select`: la mitad de arriba a la derecha de un cuadrado de .4 em.
    Item {
        id: flecha
        x: sel.width - 1.75 * sel.em
        y: .55 * (sel.height - height)
        width: .4 * sel.em
        height: width
        clip: true

        Rectangle {
            x: flecha.width - width / 2
            y: -height / 2
            width: flecha.width * Math.SQRT2
            height: width
            rotation: 45
            antialiasing: true
            color: sel.th.on
        }
    }

    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.PointingHandCursor
        onClicked: sel.open()
    }

    Component {
        id: dropdown

        // Cubre toda la capa: un clic fuera de la lista la cierra.
        Item {
            id: layer

            // Quién tenía el foco antes de abrir.
            property Item previous: null

            anchors.fill: parent
            focus: true
            Keys.onEscapePressed: sel.close()
            // Con la lista abierta, el foco no pasa a los campos de abajo.
            Keys.onTabPressed: event => event.accepted = true
            Keys.onBacktabPressed: event => event.accepted = true

            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.AllButtons
                onPressed: sel.close()
                // La rueda no llega a lo de abajo.
                onWheel: wheel => wheel.accepted = true
            }

            Rectangle {
                id: panel
                objectName: "lista"

                readonly property real pad: .4 * sel.em
                readonly property real rowHeight: 2.5 * sel.em
                readonly property real gap: .1 * sel.em
                readonly property int shownRows: Math.min(7, sel.options.length)
                // Dónde está el control en la capa, al abrir.
                property point at

                width: Math.max(sel.width, sel._textWidth + 1.2 * sel.em + 2 * pad)
                height: shownRows * (rowHeight + gap) - gap + 2 * pad
                x: Math.max(0, Math.min(at.x, layer.width - width))
                // Debajo del control; si no entra, arriba.
                y: at.y + sel.height + pad + height <= layer.height ? at.y + sel.height + pad : Math.max(0, at.y - pad - height)
                radius: 1.2 * sel.em
                color: sel.th.s1
                border.width: 2
                border.color: sel.th.s3

                Flickable {
                    id: view
                    objectName: "vista"
                    anchors.fill: parent
                    anchors.margins: panel.pad
                    contentWidth: width
                    contentHeight: rows.height
                    boundsBehavior: Flickable.StopAtBounds
                    clip: true

                    Column {
                        id: rows
                        width: view.width
                        spacing: panel.gap

                        Repeater {
                            model: sel.options

                            Rectangle {
                                id: row

                                required property var modelData
                                required property int index
                                readonly property bool chosen: modelData[0] === sel.current

                                objectName: "fila-" + index
                                width: rows.width
                                height: panel.rowHeight
                                radius: (chosen ? sel.rk : 1.5 * Math.min(1, sel.rk)) * sel.em
                                color: chosen ? sel.th.pric : Qt.rgba(sel.th.s2.r, sel.th.s2.g, sel.th.s2.b, area.containsMouse ? 1 : 0)

                                Label {
                                    x: .6 * sel.em
                                    width: row.width - 2 * x
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: row.modelData[1]
                                    color: row.chosen ? sel.th.onpric : sel.th.on
                                    weight: 600
                                    elide: Text.ElideRight
                                }

                                MouseArea {
                                    id: area
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: sel._choose(row.modelData[0])
                                }
                            }
                        }
                    }
                }
            }

            Component.onCompleted: {
                panel.at = sel.mapToItem(layer, 0, 0);
                forceActiveFocus();
                // La elegida queda a la vista, en el medio si se puede.
                const i = sel.options.findIndex(o => o[0] === sel.current);
                const step = panel.rowHeight + panel.gap;
                const last = Math.max(0, sel.options.length - panel.shownRows) * step;
                view.contentY = Math.max(0, Math.min(last, (i - 3) * step));
            }
        }
    }
}
