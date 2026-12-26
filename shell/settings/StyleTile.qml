import QtQuick
import Quickshell.Widgets
import "../core"
import "../widgets" as W

// Un estilo de un módulo en Ajustes → Módulos, como `.stt` del prototipo: arriba la vista previa
// (el mismo módulo de la barra, con ese estilo y datos de muestra, sobre el fondo de pantalla) y
// abajo el nombre, con la tilde si es el elegido.
Item {
    id: tile

    // El módulo de la barra; sin él (si no carga), el tile queda sin vista previa.
    property Component module: null
    property string look: ""
    property string name: ""
    property bool selected: false
    // Datos de muestra de la vista previa: con ellos el módulo no lee servicios.
    property var sample: ({})
    // La imagen del fondo de pantalla, o "".
    property string wallpaper: ""
    // Si Icon.qml carga (Qt ≥ 6.7); si no, va sin la tilde.
    property bool iconos: false
    // El alto de la vista previa, en px; 0: el de la barra con su margen.
    property real boxH: 0

    // El módulo que se ve en la vista previa.
    readonly property Item preview: _preview
    property Item _preview: null
    property bool _listo: false

    readonly property real em: Config.em
    readonly property real rk: Config.c.redondez / 100
    property color fg: selected ? Theme.onpric : Theme.on

    signal picked

    // El "pop" del prototipo: un poco más chico y vuelve con el resorte.
    function pop() {
        salto.jump(.9);
        salto.target = 1;
    }

    function _crear() {
        if (_preview)
            _preview.destroy();
        // El estilo y la muestra van de entrada: así el módulo nunca lee los servicios.
        _preview = module ? module.createObject(vista, { look: look, sample: sample }) : null;
        if (_preview && "sample" in _preview)
            _preview.sample = Qt.binding(() => tile.sample);
    }

    implicitHeight: .4 * em + caja.height + .45 * em + nombre.implicitHeight + .55 * em
    scale: apretar.value * salto.value

    onModuleChanged: {
        if (_listo)
            _crear();
    }
    Component.onCompleted: {
        _listo = true;
        _crear();
    }

    Behavior on fg {
        ColorAnimation { duration: Motion.still ? 0 : 200 }
    }

    // El aro del elegido: 3 px del color de la ventana y 2,5 px del primario, por fuera.
    Rectangle {
        objectName: "aro"
        anchors.fill: parent
        anchors.margins: -5.5
        radius: radio.value + 5.5
        color: Theme.pri
        opacity: tile.selected ? 1 : 0

        Behavior on opacity {
            NumberAnimation { duration: Motion.still ? 0 : 250 }
        }

        Rectangle {
            anchors.fill: parent
            anchors.margins: 2.5
            radius: radio.value + 3
            color: Theme.surface
        }
    }

    Rectangle {
        objectName: "fondo"
        anchors.fill: parent
        radius: radio.value
        color: tile.selected ? Theme.pric : area.containsMouse ? Theme.s3 : Theme.s2

        Behavior on color {
            ColorAnimation { duration: Motion.still ? 0 : 200 }
        }
    }

    // `.stg`: el fondo de pantalla, como `50% 22% / cover`, y el módulo en el medio.
    ClippingRectangle {
        id: caja
        x: .4 * tile.em
        y: .4 * tile.em
        width: tile.width - .8 * tile.em
        height: tile.boxH > 0 ? tile.boxH : Config.c.alto / 16 * tile.em + 1.9 * tile.em
        radius: esquina.value
        color: Theme.s1

        Image {
            id: tapiz
            objectName: "tapiz"

            readonly property real k: implicitWidth > 0 && implicitHeight > 0 ? Math.max(caja.width / implicitWidth, caja.height / implicitHeight) : 0

            x: (caja.width - width) * .5
            y: (caja.height - height) * .22
            width: implicitWidth * k
            height: implicitHeight * k
            source: tile.wallpaper
            // El mismo tamaño en todos los tiles: la imagen se decodifica una vez.
            sourceSize.width: 640
            asynchronous: true
        }

        // Se achica si no entra, como `pvFit` del prototipo. No responde al puntero.
        Item {
            id: vista
            objectName: "vista"
            anchors.centerIn: parent
            width: tile._preview ? tile._preview.width : 0
            height: tile._preview ? tile._preview.height : 0
            scale: width > 0 ? Math.min(1, (caja.width - 14) / width) : 1
            visible: tile._preview !== null && tile._preview.shown
            enabled: false

            // En Continua y en Notch el fondo lo pone la barra: acá, detrás del módulo.
            Rectangle {
                anchors.fill: parent
                visible: Config.c.barra !== "islas"
                radius: height / 2 * Math.min(1, tile.rk)
                color: Theme.glass
            }
        }
    }

    // `.stn`: el nombre y la tilde.
    W.Label {
        id: nombre
        objectName: "nombre"
        x: .85 * tile.em
        y: caja.y + caja.height + .45 * tile.em
        width: tile.width - x - (tilde.width + .7 * tile.em)
        text: tile.name
        color: tile.fg
        size: .92
        weight: 650
        elide: Text.ElideRight
    }

    Loader {
        id: tilde
        objectName: "tilde"
        anchors.right: parent.right
        anchors.rightMargin: .7 * tile.em
        anchors.verticalCenter: nombre.verticalCenter
        width: 1.15 * tile.em
        height: width
        active: tile.iconos
        source: "../bar/Icon.qml"
        opacity: tile.selected ? 1 : 0
        scale: marca.value

        Behavior on opacity {
            NumberAnimation { duration: Motion.still ? 0 : 200 }
        }

        onLoaded: {
            item.text = "check_circle";
            item.size = Qt.binding(() => 1.15 * tile.em);
            item.color = Qt.binding(() => tile.fg);
        }
    }

    MouseArea {
        id: area
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: {
            tile.pop();
            tile.picked();
        }
    }

    W.Ease {
        id: radio
        kind: "sp"
        goal: (tile.selected ? .8 : 1.3) * tile.em * tile.rk
    }

    W.Ease {
        id: esquina
        kind: "sp"
        goal: (tile.selected ? .55 : 1) * tile.em * tile.rk
    }

    W.Ease {
        id: marca
        kind: "sp"
        goal: tile.selected ? 1 : .3
    }

    W.Ease {
        id: apretar
        goal: area.pressed ? .95 : 1
    }

    Spring {
        id: salto
        target: 1
    }
}
