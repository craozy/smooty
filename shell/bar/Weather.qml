import QtQuick
import "../core"
import "../core/config.js" as C
import "bar.js" as B
import "islands.js" as I

// El clima de la ciudad escrita, en el estilo elegido: Clásico, Píldora (en una píldora llena)
// o Detalle (con la máxima y la mínima). Sin ciudad no se muestra ni se consulta. Al tocarlo se
// abre el pronóstico.
Island {
    id: isla

    readonly property var th: Theme.of(isla)

    // Estilo; las vistas previas de Ajustes → Módulos lo fijan.
    property string look: Config.c.clima
    // Datos de muestra {icon, temp, max, min}: con ellos no se consulta nada.
    property var sample: null

    readonly property string style: B.styleOf(C.ENUMS.clima, look)
    readonly property bool pildora: style === "pildora"
    readonly property string city: sample !== null ? "" : Config.c.city
    readonly property bool hayDatos: sample !== null || I.weatherShown(Config.c, Core.weather)
    readonly property var datos: sample !== null ? sample : hayDatos ? Core.weather : null
    // "máx 31° · mín 19°"; sin la mínima (un núcleo viejo no la manda), solo la máxima.
    readonly property string detalle: datos === null ? "" : I18n.t("máx {0}°", datos.max) + (typeof datos.min === "number" ? " · " + I18n.t("mín {0}°", datos.min) : "")

    // Espera hasta volver a intentar mientras no hay datos.
    property int espera: I.FIRST_RETRY
    readonly property alias reloj: reloj

    // Una vista previa no es un botón.
    button: sample === null
    shown: hayDatos
    pad: pildora ? .3 * em : .85 * em
    full: natural([caja.width, style === "detalle" ? extra.implicitWidth : null])

    function consultar() {
        if (sample === null)
            Core.refreshWeather();
    }

    onCityChanged: {
        espera = I.FIRST_RETRY;
        consultar();
    }
    onHayDatosChanged: espera = I.FIRST_RETRY
    // Al crearse y cada vez que vuelve a verse.
    onVisibleChanged: {
        if (visible)
            consultar();
    }
    Component.onCompleted: consultar()

    // Con datos, cada 30 min mientras se ve. Sin datos (por ejemplo, al entrar sin red),
    // vuelve a intentar al minuto y va duplicando la espera.
    Timer {
        id: reloj
        interval: isla.hayDatos ? I.REFRESH : isla.espera
        repeat: true
        running: isla.city !== "" && (isla.visible || !isla.hayDatos)
        onTriggered: {
            Core.refreshWeather();
            if (!isla.hayDatos)
                isla.espera = I.nextRetry(isla.espera);
        }
    }

    // El ícono y la temperatura; en Píldora, sobre un fondo lleno.
    Item {
        id: caja
        anchors.verticalCenter: parent.verticalCenter
        width: icono.width + fila.spacing + temperatura.implicitWidth + (isla.pildora ? 1.35 * isla.em : 0)
        height: isla.pildora ? isla.height - .6 * isla.em : fila.height

        Rectangle {
            objectName: "pildora"
            anchors.fill: parent
            visible: isla.pildora
            radius: height / 2 * Math.min(1, Config.c.redondez / 100)
            color: isla.th.ter
        }

        Row {
            id: fila
            x: isla.pildora ? .55 * isla.em : 0
            anchors.verticalCenter: parent.verticalCenter
            spacing: isla.pildora ? .3 * isla.em : isla.gap

            LazyIcon {
                id: icono
                objectName: "icono"
                text: isla.datos !== null ? isla.datos.icon : ""
                onLoaded: {
                    item.size = Qt.binding(() => (isla.pildora ? 1.05 : 1.2) * isla.em);
                    item.color = Qt.binding(() => isla.pildora ? isla.th.onter : isla.th.on);
                }
            }

            Text {
                id: temperatura
                objectName: "temperatura"
                anchors.verticalCenter: parent.verticalCenter
                text: isla.datos !== null ? isla.datos.temp + "°" : ""
                color: isla.pildora ? isla.th.onter : isla.th.on
                font: isla.font()
            }
        }
    }

    Text {
        id: extra
        objectName: "detalle"
        anchors.verticalCenter: parent.verticalCenter
        visible: isla.style === "detalle"
        text: isla.detalle
        color: isla.th.dim
        font: isla.font(600, .82, true)
    }
}
