import QtQuick
import "../core"
import "islands.js" as I

// El clima de la ciudad escrita. Sin ciudad no se muestra ni se consulta.
Island {
    id: isla

    readonly property string city: Config.c.city
    readonly property bool hayDatos: I.weatherShown(Config.c, Core.weather)

    // Espera hasta volver a intentar mientras no hay datos.
    property int espera: I.FIRST_RETRY
    readonly property alias reloj: reloj

    button: false
    shown: hayDatos
    full: natural([icono.width, temperatura.implicitWidth])

    onCityChanged: {
        espera = I.FIRST_RETRY;
        Core.refreshWeather();
    }
    onHayDatosChanged: espera = I.FIRST_RETRY
    // Al crearse y cada vez que vuelve a verse.
    onVisibleChanged: {
        if (visible)
            Core.refreshWeather();
    }
    Component.onCompleted: Core.refreshWeather()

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

    LazyIcon {
        id: icono
        text: isla.hayDatos ? Core.weather.icon : ""
    }

    Text {
        id: temperatura
        anchors.verticalCenter: parent.verticalCenter
        text: isla.hayDatos ? Core.weather.temp + "°" : ""
        color: Theme.on
        font: isla.font()
    }
}
