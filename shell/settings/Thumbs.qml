import QtQuick
import Quickshell.Widgets
import "../core"
import "../core/core.js" as K
import "../wallpapers"
import "../widgets"

// Las miniaturas de los fondos, como `.thumbs`: los incluidos, los de la carpeta y el "+".
// También se le puede soltar una imagen encima. Los bajados de la web en esta sesión dicen "Nuevo".
Item {
    id: thumbs

    // Icon.qml pide Qt ≥ 6.7: sin él, el "+" va como texto.
    property bool iconos: false

    readonly property real em: Config.em
    readonly property real gap: .4 * em
    readonly property real lado: Math.max(0, (width - 4 * gap) / 5)
    // El fondo que se ve ahora.
    readonly property string actual: K.wallpaperPath(Config.c, Core.fondosDir, Config.home)
    // Dónde se hizo clic o se soltó la imagen, en el monitor: de ahí crece el fondo nuevo.
    property point _punto

    implicitWidth: 30 * em
    implicitHeight: grilla.height

    // El fondo nuevo crece desde `punto`: se avisa antes de cambiarlo.
    function _elegir(punto, cambios) {
        Ctl.wallFrom(Settings.screen, punto.x, punto.y);
        for (const [key, value] of cambios)
            Config.set(key, value);
    }

    // Lo que se soltó encima, en (x, y).
    function soltar(urls, x, y) {
        _punto = thumbs.mapToItem(null, x, y);
        sumar.take(urls);
    }

    // Copia la imagen a la carpeta y al terminar la elige.
    Add {
        id: sumar
        onAdded: path => thumbs._elegir(thumbs._punto, [["fondoPropio", path], ["semilla", 0]])
    }

    // Una miniatura: la elegida es un círculo con anillo.
    component Tile: Item {
        id: tile

        property bool chosen: false
        property string path: ""
        property bool nuevo: false

        signal picked(point punto)

        width: thumbs.lado
        height: thumbs.lado

        // 6 px de `pri` con 3 px de `surface` adentro.
        Repeater {
            model: [[6, Theme.pri], [3, Theme.surface]]

            Rectangle {
                required property var modelData

                anchors.fill: parent
                anchors.margins: -modelData[0]
                radius: radio.value + modelData[0]
                color: modelData[1]
                opacity: tile.chosen ? 1 : 0

                Behavior on opacity {
                    NumberAnimation { duration: Motion.still ? 0 : 200 }
                }
            }
        }

        ClippingRectangle {
            anchors.fill: parent
            radius: radio.value
            color: Theme.s2

            Image {
                anchors.fill: parent
                visible: tile.path !== ""
                source: tile.path !== "" ? "file://" + tile.path.split("/").map(encodeURIComponent).join("/") : ""
                sourceSize: Qt.size(200, 200)
                fillMode: Image.PreserveAspectCrop
                asynchronous: true
            }
        }

        // `.nu`: abajo, en el medio.
        Rectangle {
            objectName: "nuevo"
            visible: tile.nuevo
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.bottom: parent.bottom
            anchors.bottomMargin: .35 * thumbs.em
            width: nuevo.implicitWidth + thumbs.em
            height: nuevo.implicitHeight + .1 * thumbs.em
            radius: height / 2
            color: Theme.ter

            Label {
                id: nuevo
                anchors.centerIn: parent
                text: I18n.t("Nuevo")
                color: Theme.onter
                size: .8
                weight: 750
            }
        }

        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: mouse => tile.picked(mapToItem(null, mouse.x, mouse.y))
        }

        Ease {
            id: radio
            kind: "sp"
            goal: tile.chosen ? thumbs.lado / 2 : 1.2 * Config.c.redondez / 100 * thumbs.em
        }
    }

    Grid {
        id: grilla
        objectName: "grilla"
        columns: 5
        spacing: thumbs.gap

        Repeater {
            model: K.FONDOS

            Tile {
                required property string modelData
                required property int index

                objectName: "miniatura-" + index
                path: Core.fondosDir + modelData + ".jpg"
                chosen: thumbs.actual === path
                onPicked: punto => thumbs._elegir(punto, [["fondo", index], ["fondoPropio", ""], ["semilla", 0]])
            }
        }

        Repeater {
            model: Core.wallpapers.files

            Tile {
                required property string modelData
                required property int index

                objectName: "miniatura-" + (K.FONDOS.length + index)
                path: modelData
                chosen: thumbs.actual === path
                nuevo: Core.webNew.indexOf(path) >= 0
                onPicked: punto => thumbs._elegir(punto, [["fondoPropio", path], ["semilla", 0]])
            }
        }

        Tile {
            objectName: "miniatura-mas"
            Accessible.name: I18n.t("Usar una imagen tuya")
            onPicked: punto => {
                thumbs._punto = punto;
                sumar.pick();
            }

            Loader {
                anchors.centerIn: parent
                active: thumbs.iconos
                source: "../bar/Icon.qml"
                onLoaded: {
                    item.text = "add_photo_alternate";
                    item.color = Qt.binding(() => Theme.on);
                    item.size = Qt.binding(() => 1.35 * thumbs.em);
                }
            }

            Label {
                anchors.centerIn: parent
                visible: !thumbs.iconos
                text: "+"
                size: 1.5
            }
        }
    }

    DropArea {
        anchors.fill: parent
        onDropped: drop => {
            // Copiar y no mover: el original se queda donde está.
            drop.accept(Qt.CopyAction);
            thumbs.soltar(drop.hasUrls ? drop.urls : [], drop.x, drop.y);
        }
    }
}
