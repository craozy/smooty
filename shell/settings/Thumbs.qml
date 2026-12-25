import QtQuick
import Quickshell.Widgets
import "../core"
import "../core/core.js" as K
import "../wallpapers"
import "../wallpapers/espacios.js" as E
import "../wallpapers/wallpapers.js" as W
import "../widgets"

// Las miniaturas de los fondos, como `.thumbs`: los incluidos, los de la carpeta y el "+".
// También se le puede soltar una imagen encima. Los bajados de la web en esta sesión dicen "Nuevo".
// Con un fondo por escritorio, arriba van los espacios (`.wsc`): se elige uno y el fondo que se
// toca es para él; cada miniatura dice con números a qué espacios va. Los fondos animados se ven
// en su primer cuadro (o un ícono, sin miniatura) con el ícono de reproducir.
Item {
    id: thumbs

    // Icon.qml pide Qt ≥ 6.7: sin él, el "+" va como texto.
    property bool iconos: false

    readonly property real em: Config.em
    readonly property real gap: .4 * em
    readonly property real lado: Math.max(0, (width - 4 * gap) / 5)
    // El fondo que se ve ahora.
    readonly property string actual: K.wallpaperPath(Config.c, Core.fondosDir, Config.home)
    // Un fondo por escritorio: los espacios de la barra, el actual, el elegido (al que va el
    // fondo que se toca) y el fondo de cada uno.
    readonly property bool porEspacio: Config.c.porEspacio === "si"
    readonly property int cuantos: Config.c.espacios
    readonly property int cur: E.focused(Core.outputs)
    property int wsel: 1
    readonly property int elegido: Math.min(wsel, cuantos)
    readonly property var muestras: porEspacio ? Wallpapers.paths() : []
    // El que se marca: el del espacio elegido, o el de ahora.
    readonly property string marcado: porEspacio ? muestras[elegido - 1] || actual : actual
    // Dónde se hizo clic o se soltó la imagen, en el monitor: de ahí crece el fondo nuevo.
    property point _punto

    implicitWidth: 30 * em
    implicitHeight: columna.height

    onCurChanged: if (cur > 0) wsel = cur
    Component.onCompleted: wsel = Math.max(1, cur)

    // El fondo nuevo crece desde `punto`: se avisa antes de cambiarlo. Con un fondo por escritorio
    // y otro espacio elegido, se le da a ese sin tocar el de ahora.
    function _elegir(punto, cambios, path) {
        if (porEspacio && cur > 0 && elegido !== cur) {
            Wallpapers.assign(elegido, path);
            return;
        }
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
        onAdded: path => thumbs._elegir(thumbs._punto, [["fondoPropio", path], ["semilla", 0]], path)
    }

    // Una miniatura: la elegida es un círculo con anillo.
    component Tile: Item {
        id: tile

        property bool chosen: false
        property string path: ""
        property bool nuevo: false
        readonly property bool animado: W.animated(path)
        // Lo que se ve: la imagen, o el primer cuadro de uno animado.
        readonly property string quieta: path !== "" ? W.stillOf(path, Core.wallpapers.thumbs) : ""
        // Los espacios a los que va, con un fondo por escritorio.
        readonly property var espacios: thumbs.porEspacio && path !== "" ? E.spacesOf(Config.c.fondosEspacio, path, thumbs.cuantos, K.FONDOS, Core.fondosDir, Config.home) : []

        signal picked(point punto)

        Accessible.role: Accessible.Button
        Accessible.name: path !== "" ? W.spoken(path, I18n.t) : ""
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
                objectName: "imagen"
                anchors.fill: parent
                visible: tile.quieta !== ""
                source: tile.quieta !== "" ? "file://" + tile.quieta.split("/").map(encodeURIComponent).join("/") : ""
                sourceSize: Qt.size(200, 200)
                fillMode: Image.PreserveAspectCrop
                asynchronous: true
            }

            // Un video sin miniatura (sin ffmpeg): un ícono.
            Item {
                objectName: "sin-miniatura"
                anchors.fill: parent
                visible: tile.animado && tile.quieta === ""

                Loader {
                    anchors.horizontalCenter: parent.horizontalCenter
                    y: .66 * parent.height
                    active: thumbs.iconos && parent.visible
                    source: "../bar/Icon.qml"
                    onLoaded: {
                        item.text = "movie";
                        item.color = Qt.binding(() => Theme.dim);
                        item.size = Qt.binding(() => 1.3 * thumbs.em);
                    }
                }
            }
        }

        // `.pl`: el ícono de reproducir de los que se mueven.
        Rectangle {
            objectName: "play"
            visible: tile.animado
            anchors.horizontalCenter: parent.horizontalCenter
            y: .4 * parent.height - height / 2
            width: 1.45 * thumbs.em
            height: width
            radius: width / 2
            color: "#bb000000"

            Loader {
                anchors.centerIn: parent
                active: thumbs.iconos && parent.visible
                source: "../bar/Icon.qml"
                onLoaded: {
                    item.text = "play_arrow";
                    item.color = "white";
                    item.size = Qt.binding(() => 1.1 * thumbs.em);
                }
            }

            Label {
                anchors.centerIn: parent
                visible: !thumbs.iconos
                text: "▶"
                color: "white"
                size: .7
            }
        }

        // `.wsb`: abajo, en el medio, los números de los espacios; el elegido resaltado.
        Row {
            objectName: "espacios"
            visible: tile.espacios.length > 0
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.bottom: parent.bottom
            anchors.bottomMargin: .3 * thumbs.em
            spacing: .15 * thumbs.em

            Repeater {
                model: tile.espacios

                Rectangle {
                    required property int modelData
                    readonly property bool resaltada: modelData === thumbs.elegido

                    objectName: "insignia-" + modelData
                    width: Math.max(height, numero.implicitWidth + .4 * thumbs.em)
                    height: 1.2 * thumbs.em
                    radius: height / 2
                    color: resaltada ? Theme.pri : "#bb000000"

                    Label {
                        id: numero
                        anchors.centerIn: parent
                        text: parent.modelData
                        color: parent.resaltada ? Theme.onpri : "white"
                        size: .8
                        weight: 750
                        tabular: true
                    }
                }
            }
        }

        // `.nu`: abajo, en el medio; arriba si están los números de los espacios.
        Rectangle {
            objectName: "nuevo"
            visible: tile.nuevo
            anchors.horizontalCenter: parent.horizontalCenter
            y: tile.espacios.length > 0 ? .35 * thumbs.em : parent.height - height - .35 * thumbs.em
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

    // Un espacio de la barra, como `.fch.wch`: su fondo en un círculo y su número.
    component Espacio: Item {
        id: chip

        required property int index
        readonly property int ws: index + 1
        readonly property bool on: thumbs.elegido === ws
        readonly property color fg: on ? Theme.onpric : Theme.on

        objectName: "chip-espacio-" + ws
        Accessible.name: ws === thumbs.cur ? I18n.t("Espacio {0}, en el que estás", ws) : I18n.t("Espacio {0}", ws)
        Accessible.role: Accessible.Button
        width: fila.implicitWidth + 1.25 * thumbs.em
        height: 2.75 * thumbs.em

        Rectangle {
            anchors.fill: parent
            radius: .9 * Config.c.redondez / 100 * thumbs.em
            color: chip.on ? Theme.pric : area.containsMouse ? Theme.s2 : "transparent"
            border.width: chip.on ? 0 : 1.5
            border.color: Theme.s3

            Behavior on color {
                ColorAnimation { duration: Motion.still ? 0 : 200 }
            }
        }

        Row {
            id: fila
            x: .35 * thumbs.em
            anchors.verticalCenter: parent.verticalCenter
            spacing: .45 * thumbs.em

            ClippingRectangle {
                width: 2 * thumbs.em
                height: width
                radius: width / 2
                color: Theme.s2

                Image {
                    readonly property string path: W.stillOf(thumbs.muestras[chip.index] || "", Core.wallpapers.thumbs)

                    anchors.fill: parent
                    source: path !== "" ? "file://" + path.split("/").map(encodeURIComponent).join("/") : ""
                    sourceSize: Qt.size(64, 64)
                    fillMode: Image.PreserveAspectCrop
                    asynchronous: true
                }
            }

            Label {
                anchors.verticalCenter: parent.verticalCenter
                text: chip.ws
                color: chip.fg
                size: .92
                weight: 650
                tabular: true
            }
        }

        MouseArea {
            id: area
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: thumbs.wsel = chip.ws
        }
    }

    Column {
        id: columna
        width: parent.width
        spacing: thumbs.porEspacio ? .7 * thumbs.em : 0

        Flow {
            objectName: "chips-espacio"
            visible: thumbs.porEspacio
            width: parent.width
            spacing: .4 * thumbs.em

            Repeater {
                model: thumbs.porEspacio ? thumbs.cuantos : 0

                Espacio {}
            }
        }

        // `.wsh`
        Label {
            objectName: "ayuda-espacio"
            visible: thumbs.porEspacio
            width: parent.width
            leftPadding: .3 * thumbs.em
            text: thumbs.cur > 0 ? I18n.t("Elegí un espacio y tocá un fondo para dárselo. Estás en el {0}.", thumbs.cur) : I18n.t("Elegí un espacio y tocá un fondo para dárselo.")
            size: .86
            dim: true
            wrapMode: Text.Wrap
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
                    chosen: thumbs.marcado === path
                    onPicked: punto => thumbs._elegir(punto, [["fondo", index], ["fondoPropio", ""], ["semilla", 0]], path)
                }
            }

            Repeater {
                model: Core.wallpapers.files

                Tile {
                    required property string modelData
                    required property int index

                    objectName: "miniatura-" + (K.FONDOS.length + index)
                    path: modelData
                    chosen: thumbs.marcado === path
                    nuevo: Core.webNew.indexOf(path) >= 0
                    onPicked: punto => thumbs._elegir(punto, [["fondoPropio", path], ["semilla", 0]], path)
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
