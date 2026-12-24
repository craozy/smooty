import QtQuick
import Quickshell.Widgets
import "../core"
import "../widgets"
import "wallpapers.js" as F

// Los fondos en una tira: cada uno es una franja y el elegido se abre a 16:9, en el medio.
Item {
    id: tira

    // Los de wallpapers.js, la ruta del elegido y la del que está puesto.
    property var items: []
    property string selected: ""
    property string current: ""

    readonly property real em: Config.em
    readonly property real gap: .4 * em
    readonly property real slat: 3.4 * em
    readonly property real big: height * 16 / 9
    readonly property real radius: 1.4 * em * Config.c.redondez / 100
    readonly property int k: Math.max(0, F.find(items, selected))
    // Cuántos entran a cada lado: los demás no cargan la imagen.
    readonly property int around: Math.ceil(width / (slat + gap)) + 2

    signal picked(string path)
    // `d` lugares con la rueda.
    signal moved(int d)

    implicitHeight: 15 * em

    ClippingRectangle {
        anchors.fill: parent
        radius: tira.radius
        color: "transparent"

        Row {
            objectName: "tira"
            x: corrido.value
            height: parent.height
            spacing: tira.gap

            Repeater {
                model: tira.items

                Picture {
                    id: franja

                    required property var modelData
                    required property int index
                    readonly property bool sel: modelData.path === tira.selected

                    objectName: "fondo-" + index
                    Accessible.name: F.label(modelData.path)
                    path: modelData.path
                    current: modelData.path === tira.current
                    width: ancho.value
                    height: tira.height
                    radius: tira.radius
                    dim: sel ? 0 : .28
                    dimHover: sel ? 0 : .08
                    full: Qt.size(tira.big * 1.04, tira.height * 1.04)
                    near: Math.abs(index - tira.k) <= tira.around
                    onClicked: tira.picked(modelData.path)

                    Ease {
                        id: ancho
                        kind: "sp"
                        goal: franja.sel ? tira.big : tira.slat
                    }
                }
            }
        }
    }

    Ease {
        id: corrido
        kind: "sp"
        goal: F.offset(tira.width, tira.items.length, tira.k, tira.slat, tira.gap, tira.big)
    }

    // Uno por vez, aunque la rueda mande muchos pasos juntos.
    WheelHandler {
        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
        orientation: Qt.Vertical | Qt.Horizontal
        onWheel: ev => {
            const d = Math.abs(ev.angleDelta.y) >= Math.abs(ev.angleDelta.x) ? ev.angleDelta.y : ev.angleDelta.x;
            if (d === 0 || pausa.running)
                return;
            pausa.start();
            tira.moved(d < 0 ? 1 : -1);
        }
    }

    Timer {
        id: pausa
        interval: 90
    }
}
