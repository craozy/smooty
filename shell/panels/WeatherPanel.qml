import QtQuick
import QtQuick.Shapes
import "../bar"
import "../core"
import "../core/shapes.js" as S
import "../widgets"
import "../bar/islands.js" as I
import "weather.js" as W

// El panel del tiempo: el de ahora, las próximas 24 horas y los próximos días. Tocar un día
// muestra lo de ese día arriba; tocarlo otra vez vuelve a hoy.
Column {
    id: root

    readonly property var th: Theme.of(root)

    // Lo asigna PanelItem.
    property var panel: null

    readonly property real em: Config.em
    readonly property real rk: Config.c.redondez / 100
    readonly property string city: Config.c.city
    property var now: new Date()
    // El día elegido; 0 es hoy.
    property int sel: 0
    property bool _listo: false
    readonly property var v: I.weatherShown(Config.c, Core.weather) ? W.view(Core.weather, now, sel, Config.c.formato, I18n.t) : null
    readonly property bool ready: v !== null

    spacing: .7 * em

    onCityChanged: {
        sel = 0;
        if (_listo)
            Core.refreshWeather();
    }
    Component.onCompleted: {
        _listo = true;
        Core.refreshWeather();
    }

    Timer {
        interval: 60000
        repeat: true
        running: root.visible
        onTriggered: root.now = new Date()
    }

    // Un ícono, cargado aparte: Icon.qml pide Qt ≥ 6.7 y así lo demás se prueba igual.
    component Icono: Loader {
        id: icono

        property string text: ""
        property real size: 1.3
        property color color: root.th.on

        // Ocupa siempre lo mismo, también sin cargar.
        width: size * root.em
        height: width
        active: text !== ""
        source: "../bar/Icon.qml"
        onLoaded: {
            item.text = Qt.binding(() => icono.text);
            item.size = Qt.binding(() => icono.size * root.em);
            item.color = Qt.binding(() => icono.color);
        }
    }

    Empty {
        objectName: "vacio"
        visible: !root.ready
        width: root.width
        text: root.city.trim() === "" ? I18n.t("Escribí tu ciudad en Ajustes → Sistema para ver el pronóstico.") : I18n.t("Todavía no hay pronóstico.")
    }

    // Ahora, o el día elegido.
    Card {
        objectName: "ahora"
        visible: root.ready
        width: root.width
        pad: 1.2
        gap: .8
        color: root.th.pric

        Item {
            width: parent.width
            height: Math.max(insignia.height, izq.implicitHeight, der.implicitHeight)

            Item {
                id: insignia
                width: 5.6 * root.em
                height: width
                anchors.verticalCenter: parent.verticalCenter

                TagShape {
                    id: forma

                    readonly property int n: root.ready ? W.shape(root.v.icon) : 6

                    anchors.fill: parent
                    color: root.th.ter
                    a: S.SH[6]
                    b: S.SH[6]
                    // Una forma se transforma en la otra.
                    onNChanged: {
                        cambio.stop();
                        a = S.lerp(a, b, t);
                        b = S.SH[n];
                        t = 0;
                        cambio.start();
                    }

                    NumberAnimation {
                        id: cambio
                        target: forma
                        property: "t"
                        to: 1
                        duration: Motion.still ? 0 : 450
                        easing.type: Easing.OutBack
                    }
                }

                Icono {
                    anchors.centerIn: parent
                    text: root.ready ? root.v.icon : ""
                    size: 2.7
                    color: root.th.onter
                }
            }

            Column {
                id: izq
                x: insignia.width + 1.1 * root.em
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - x - der.width - .6 * root.em

                Text {
                    objectName: "temperatura"
                    text: root.ready ? root.v.temp : ""
                    color: root.th.onpric
                    lineHeight: .82
                    font: Qt.font({
                        family: Theme.family,
                        pixelSize: Math.round(3.7 * root.em),
                        weight: 800,
                        letterSpacing: -.03 * 3.7 * root.em,
                        features: { tnum: 1 }
                    })
                }

                Label {
                    objectName: "descripcion"
                    width: parent.width
                    text: root.ready ? root.v.desc : ""
                    color: root.th.onpric
                    size: 1.05
                    weight: 700
                    wrapMode: Text.Wrap
                }
            }

            Column {
                id: der
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                width: Math.min(12 * root.em, Math.max(titulo.implicitWidth, linea1.implicitWidth, linea2.implicitWidth))
                spacing: .2 * root.em

                Label {
                    id: titulo
                    objectName: "titulo"
                    width: parent.width
                    text: root.ready ? root.v.title : ""
                    color: root.th.onpric
                    size: 1.05
                    weight: 750
                    elide: Text.ElideRight
                    horizontalAlignment: Text.AlignRight
                }

                Label {
                    id: linea1
                    objectName: "linea1"
                    visible: text !== ""
                    width: parent.width
                    text: root.ready ? root.v.lines[0] : ""
                    color: root.th.onpric
                    size: .94
                    weight: 600
                    horizontalAlignment: Text.AlignRight
                }

                Label {
                    id: linea2
                    objectName: "linea2"
                    width: parent.width
                    text: root.ready ? root.v.lines[1] : ""
                    color: root.th.onpric
                    size: .94
                    weight: 600
                    horizontalAlignment: Text.AlignRight
                }
            }
        }

        Rectangle {
            visible: aviso.visible
            width: parent.width
            height: 1
            color: Qt.alpha(root.th.onpric, .2)
        }

        Row {
            id: aviso
            visible: root.ready && root.v.notice !== ""
            width: parent.width
            spacing: .5 * root.em

            Icono {
                anchors.verticalCenter: parent.verticalCenter
                text: "umbrella"
                size: 1.2
                color: root.th.onpric
            }

            Label {
                objectName: "aviso"
                width: parent.width - 1.7 * root.em
                anchors.verticalCenter: parent.verticalCenter
                text: root.ready ? root.v.notice : ""
                color: root.th.onpric
                size: .94
                weight: 600
                wrapMode: Text.Wrap
            }
        }
    }

    Row {
        id: datos
        visible: root.ready
        width: root.width
        spacing: .5 * root.em

        Repeater {
            model: 4

            Card {
                id: dato

                required property int index
                readonly property var d: root.ready ? root.v.stats[index] : ["", "", ""]

                width: (datos.width - 3 * datos.spacing) / 4
                pad: .75
                gap: .15
                radius: 1.1 * root.em * root.rk

                Row {
                    width: parent.width
                    spacing: .3 * root.em

                    Icono {
                        id: dibujo
                        anchors.verticalCenter: parent.verticalCenter
                        text: dato.d[0]
                        size: 1.05
                        color: root.th.pri
                    }

                    Label {
                        width: parent.width - dibujo.width - parent.spacing
                        anchors.verticalCenter: parent.verticalCenter
                        text: dato.d[1]
                        size: .82
                        dim: true
                        elide: Text.ElideRight
                    }
                }

                Label {
                    objectName: "dato"
                    width: parent.width
                    text: dato.d[2]
                    size: 1.05
                    weight: 700
                    tabular: true
                    fontSizeMode: Text.HorizontalFit
                    minimumPixelSize: Math.round(.75 * root.em)
                }
            }
        }
    }

    // Las horas: la curva de la temperatura y, abajo, el tiempo cada tres horas.
    Rectangle {
        visible: root.ready
        width: root.width
        height: horas.y + horas.implicitHeight + .8 * root.em
        radius: 1.4 * root.em * root.rk
        color: root.th.s1

        Label {
            id: tituloHoras
            objectName: "tituloHoras"
            x: root.em
            y: .9 * root.em
            text: root.ready ? root.v.hoursTitle : ""
            weight: 700
        }

        Shape {
            id: grafico

            readonly property var d: root.ready ? W.curve(Core.weather.hours, root.v.start, width, height, 1.9 * root.em, .4 * root.em) : ({ line: "", area: "", y: [] })
            readonly property string line: d.line
            readonly property string area: d.area

            y: tituloHoras.y + tituloHoras.height
            width: parent.width
            height: 5.6 * root.em
            // Bordes suaves.
            layer.enabled: true
            layer.samples: 4

            ShapePath {
                fillColor: Qt.alpha(root.th.pri, .16)
                strokeColor: "transparent"

                PathSvg {
                    path: grafico.area
                }
            }

            ShapePath {
                fillColor: "transparent"
                strokeColor: root.th.pri
                strokeWidth: .19 * root.em
                joinStyle: ShapePath.RoundJoin

                PathSvg {
                    path: grafico.line
                }
            }
        }

        Row {
            id: horas
            y: grafico.y + grafico.height + .4 * root.em
            width: parent.width

            Repeater {
                model: 8

                Item {
                    id: hora

                    required property int index
                    readonly property var d: root.ready ? root.v.columns[index] : ({ temp: "", icon: "", rain: "", hour: "" })

                    width: horas.width / 8
                    height: abajo.implicitHeight

                    Label {
                        objectName: "tempHora"
                        anchors.horizontalCenter: parent.horizontalCenter
                        y: grafico.y - horas.y + (grafico.d.y.length > hora.index ? grafico.d.y[hora.index] : 0) - height - .25 * root.em
                        text: hora.d.temp
                        size: .94
                        weight: 700
                        tabular: true
                    }

                    Column {
                        id: abajo
                        width: parent.width
                        spacing: .15 * root.em

                        Item {
                            width: parent.width
                            height: 1.3 * root.em

                            Icono {
                                anchors.centerIn: parent
                                text: hora.d.icon
                                size: 1.25
                            }
                        }

                        Label {
                            objectName: "lluviaHora"
                            width: parent.width
                            horizontalAlignment: Text.AlignHCenter
                            // Sin lluvia ocupa lo mismo.
                            text: hora.d.rain || " "
                            color: root.th.ter
                            size: .82
                            weight: 650
                            tabular: true
                        }

                        Label {
                            objectName: "hora"
                            width: parent.width
                            horizontalAlignment: Text.AlignHCenter
                            text: hora.d.hour
                            size: .82
                            weight: 600
                            dim: true
                            tabular: true
                        }
                    }
                }
            }
        }
    }

    Rectangle {
        visible: root.ready
        width: root.width
        height: lista.y + lista.implicitHeight + .5 * root.em
        radius: 1.4 * root.em * root.rk
        color: root.th.s1

        Label {
            id: tituloDias
            x: root.em
            y: .9 * root.em
            text: I18n.t("Próximos días")
            weight: 700
        }

        Column {
            id: lista
            x: .5 * root.em
            y: tituloDias.y + tituloDias.height + .35 * root.em
            width: parent.width - root.em

            Repeater {
                // Por índice: así las filas no se rehacen al elegir un día.
                model: root.ready ? root.v.days.length : 0

                Item {
                    id: dia

                    required property int index
                    readonly property var d: root.ready && root.v.days[index] || ({ name: "", icon: "", rain: "", min: "", max: "", from: 0, to: 0, now: -1 })
                    readonly property bool selected: root.ready && root.v.sel === index

                    objectName: "dia"
                    width: lista.width
                    height: 2.45 * root.em

                    Rectangle {
                        anchors.fill: parent
                        radius: .9 * root.em * root.rk
                        // Sin fondo, s2 transparente: así el color aparece sin pasar por negro.
                        color: dia.selected ? root.th.s3 : Qt.alpha(root.th.s2, area.containsMouse ? 1 : 0)

                        Behavior on color {
                            ColorAnimation { duration: Motion.still ? 0 : 200 }
                        }
                    }

                    Label {
                        objectName: "nombre"
                        x: .6 * root.em
                        width: 6.6 * root.em
                        anchors.verticalCenter: parent.verticalCenter
                        text: dia.d.name
                        size: .94
                        weight: 650
                        elide: Text.ElideRight
                    }

                    Icono {
                        x: 7.6 * root.em
                        anchors.verticalCenter: parent.verticalCenter
                        text: dia.d.icon
                    }

                    Label {
                        objectName: "lluvia"
                        x: 9.2 * root.em
                        width: 3 * root.em
                        anchors.verticalCenter: parent.verticalCenter
                        horizontalAlignment: Text.AlignRight
                        text: dia.d.rain
                        color: root.th.ter
                        size: .84
                        weight: 650
                        tabular: true
                    }

                    Label {
                        objectName: "minima"
                        x: 12.4 * root.em
                        width: 2.4 * root.em
                        anchors.verticalCenter: parent.verticalCenter
                        horizontalAlignment: Text.AlignRight
                        text: dia.d.min
                        size: .94
                        weight: 650
                        dim: true
                        tabular: true
                    }

                    // De la mínima a la máxima, en la escala de todos los días.
                    Rectangle {
                        id: riel
                        x: 15.4 * root.em
                        width: maxima.x - .6 * root.em - x
                        height: .42 * root.em
                        radius: height / 2
                        anchors.verticalCenter: parent.verticalCenter
                        color: dia.selected ? Qt.alpha(root.th.on, .18) : root.th.s3

                        Rectangle {
                            objectName: "barra"
                            x: dia.d.from * parent.width
                            width: Math.max(height, (dia.d.to - dia.d.from) * parent.width)
                            height: parent.height
                            radius: height / 2
                            gradient: Gradient {
                                orientation: Gradient.Horizontal
                                GradientStop { position: 0; color: root.th.ter }
                                GradientStop { position: 1; color: root.th.pri }
                            }
                        }

                        // La temperatura de ahora.
                        Rectangle {
                            visible: dia.d.now >= 0
                            x: dia.d.now * parent.width - width / 2
                            anchors.verticalCenter: parent.verticalCenter
                            width: .85 * root.em
                            height: width
                            radius: width / 2
                            color: root.th.on
                            border.width: .17 * root.em
                            border.color: root.th.s1
                        }
                    }

                    Label {
                        id: maxima
                        objectName: "maxima"
                        anchors.right: parent.right
                        anchors.rightMargin: .6 * root.em
                        width: 2.4 * root.em
                        anchors.verticalCenter: parent.verticalCenter
                        horizontalAlignment: Text.AlignRight
                        text: dia.d.max
                        size: .94
                        weight: 650
                        tabular: true
                    }

                    MouseArea {
                        id: area
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.sel = dia.selected ? 0 : dia.index
                    }
                }
            }
        }
    }
}
