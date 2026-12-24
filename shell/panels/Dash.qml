import QtQuick
import "../core"
import "../widgets"
import "../bar/bar.js" as B
import "../bar/islands.js" as I
import "dash.js" as D

// El Dashboard, como `dash()`: reloj y clima, el mes con hoy marcado y el uso del sistema.
Column {
    id: dash

    readonly property var th: Theme.of(dash)

    property var panel

    readonly property real em: Config.em
    readonly property string city: Config.c.city
    // Sin ciudad, o con el clima de otra, no hay tarjeta: lo mismo que la isla del clima.
    readonly property bool weatherShown: I.weatherShown(Config.c, Core.weather)
    readonly property var gauges: D.gauges(Core.sys, I18n.t)
    property var now: new Date()
    property bool _listo: false

    spacing: .9 * em

    onCityChanged: {
        if (_listo)
            Core.refreshWeather();
    }
    Component.onCompleted: {
        _listo = true;
        tick();
        Core.watch("sys");
        Core.refreshWeather();
    }
    Component.onDestruction: Core.unwatch("sys")

    // La hora va sin segundos: alcanza con actualizar cada minuto, mientras se ve.
    function tick() {
        minuto.stop();
        if (!visible)
            return;
        now = new Date();
        minuto.interval = B.nextTick(now, false);
        minuto.start();
    }

    onVisibleChanged: tick()

    Timer {
        id: minuto
        onTriggered: dash.tick()
    }

    Row {
        id: arriba

        width: dash.width
        spacing: .7 * dash.em

        // Dos columnas, 1 : 1.15.
        readonly property real unit: (width - spacing) / 2.15
        readonly property real alto: Math.max(izq.implicitHeight, mes.implicitHeight)

        Column {
            id: izq
            width: arriba.unit
            spacing: .7 * dash.em

            Card {
                id: reloj
                width: parent.width
                pad: 1.3
                color: dash.th.pric

                Text {
                    objectName: "hora"
                    width: parent.width
                    text: B.clock(dash.now, Object.assign({}, Config.c, { segundos: "no" }), I18n.t).time
                    color: dash.th.onpric
                    wrapMode: Text.Wrap
                    lineHeight: .95
                    font: Qt.font({
                        family: Theme.family,
                        pixelSize: Math.round(4.3 * dash.em),
                        weight: 800,
                        letterSpacing: -.03 * 4.3 * dash.em,
                        features: { tnum: 1 }
                    })
                }

                Label {
                    width: parent.width
                    text: D.dateLong(dash.now, I18n.t)
                    color: dash.th.onpric
                    weight: 650
                    wrapMode: Text.Wrap
                }
            }

            Card {
                objectName: "clima"
                width: parent.width
                visible: dash.weatherShown

                Row {
                    id: fila
                    width: parent.width
                    spacing: .6 * dash.em

                    Item {
                        id: insignia
                        width: 3.4 * dash.em
                        height: width
                        anchors.verticalCenter: parent.verticalCenter

                        Blob {
                            anchors.fill: parent
                            n: 3
                            color: dash.th.ter
                        }

                        // El ícono se carga solo si hay uno: Icon.qml pide Qt ≥ 6.7 y así lo demás se prueba igual.
                        Loader {
                            active: dash.weatherShown
                            source: "../bar/Icon.qml"
                            anchors.centerIn: parent
                            onLoaded: {
                                item.text = Qt.binding(() => Core.weather ? Core.weather.icon : "");
                                item.color = Qt.binding(() => dash.th.onter);
                                item.size = Qt.binding(() => 1.35 * dash.em);
                            }
                        }
                    }

                    Column {
                        width: fila.width - insignia.width - fila.spacing
                        anchors.verticalCenter: parent.verticalCenter

                        Label {
                            objectName: "temperatura"
                            text: dash.weatherShown ? Core.weather.temp + "°" : ""
                            size: 1.5
                            weight: 700
                        }

                        Label {
                            objectName: "resumen"
                            width: parent.width
                            text: dash.weatherShown ? D.weatherLine(Core.weather, I18n.t) : ""
                            size: .86
                            dim: true
                            wrapMode: Text.Wrap
                        }
                    }
                }
            }
        }

        Card {
            id: mes
            width: arriba.width - arriba.spacing - arriba.unit
            height: arriba.alto
            gap: .4

            Label {
                text: D.monthTitle(dash.now, I18n.t)
                size: 1.15
                weight: 700
            }

            Calendar {
                width: parent.width
                date: dash.now
            }
        }
    }

    Card {
        width: dash.width

        Row {
            id: medidores
            width: parent.width
            spacing: .5 * dash.em

            Repeater {
                // Por índice: así los medidores no se rehacen con cada lectura.
                model: 4

                Gauge {
                    required property int index

                    width: (medidores.width - 3 * medidores.spacing) / 4
                    label: dash.gauges[index][0]
                    value: dash.gauges[index][1]
                    unit: dash.gauges[index][2]
                }
            }
        }
    }
}
