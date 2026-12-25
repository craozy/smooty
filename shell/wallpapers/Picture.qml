import QtQuick
import Quickshell.Widgets
import "../core"
import "../widgets"
import "wallpapers.js" as W

// Un fondo del selector: la imagen recortada, su sombra si no es el elegido y la tilde del que
// está puesto. De uno animado, su primer cuadro con el ícono de reproducir.
Item {
    id: pic

    readonly property var th: Theme.of(pic)

    property string path: ""
    // El que está puesto ahora.
    property bool current: false
    property real radius: 0
    // Cuánto se oscurece, y con el puntero encima.
    property real dim: 0
    property real dimHover: dim
    // La imagen se dibuja de este tamaño, centrada; lo que sobra se recorta.
    property size full: Qt.size(width, height)
    // Las que no se ven no se cargan.
    property bool near: true

    readonly property real em: Config.em
    readonly property real _dpr: Screen.devicePixelRatio
    readonly property string _quieta: path !== "" ? W.stillOf(path, Core.wallpapers.thumbs) : ""

    signal clicked

    // Su nombre, y si es animado o creado con IA.
    Accessible.role: Accessible.Button
    Accessible.name: path !== "" ? W.spoken(path, I18n.t) : ""

    ClippingRectangle {
        anchors.fill: parent
        radius: pic.radius
        color: pic.th.s2

        Image {
            objectName: "imagen"
            anchors.centerIn: parent
            width: pic.full.width
            height: pic.full.height
            source: pic.near && pic._quieta !== "" ? "file://" + pic._quieta.split("/").map(encodeURIComponent).join("/") : ""
            sourceSize: Qt.size(Math.ceil(pic.full.width * pic._dpr), Math.ceil(pic.full.height * pic._dpr))
            fillMode: Image.PreserveAspectCrop
            asynchronous: true
        }

        Rectangle {
            anchors.fill: parent
            color: "#000000"
            opacity: area.containsMouse ? pic.dimHover : pic.dim

            Behavior on opacity {
                NumberAnimation { duration: Motion.still ? 0 : 250 }
            }
        }
    }

    // `.pl`: se mueve.
    Rectangle {
        objectName: "play"
        visible: W.animated(pic.path)
        anchors.centerIn: parent
        width: 1.9 * pic.em
        height: width
        radius: width / 2
        color: "#bb000000"

        // Icon.qml pide Qt ≥ 6.7: sin él, un triángulo de texto.
        Loader {
            id: jugar
            anchors.centerIn: parent
            active: parent.visible
            source: "../bar/Icon.qml"
            onLoaded: {
                item.text = "play_arrow";
                item.color = "white";
                item.size = Qt.binding(() => 1.3 * pic.em);
            }
        }

        Label {
            anchors.centerIn: parent
            visible: jugar.status !== Loader.Ready
            text: "▶"
            color: "white"
            size: .9
        }
    }

    Blob {
        objectName: "puesto"
        visible: pic.current
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: .6 * pic.em
        width: 1.9 * pic.em
        height: width
        color: pic.th.pri

        // Icon.qml pide Qt ≥ 6.7: así lo demás se prueba igual.
        Loader {
            anchors.centerIn: parent
            active: pic.current
            source: "../bar/Icon.qml"
            onLoaded: {
                item.text = "check";
                item.color = Qt.binding(() => pic.th.onpri);
                item.size = Qt.binding(() => 1.15 * pic.em);
            }
        }
    }

    MouseArea {
        id: area
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: pic.clicked()
    }
}
