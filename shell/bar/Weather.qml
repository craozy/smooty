import QtQuick
import "../core"
import "islands.js" as I

// El clima de la ciudad escrita. Sin ciudad no se muestra ni se consulta.
Island {
    id: isla

    readonly property string city: Config.c.city
    readonly property bool hayDatos: I.weatherShown(Config.c, Core.weather)

    button: false
    shown: hayDatos
    full: natural([icono.width, temperatura.implicitWidth])

    onCityChanged: Core.refreshWeather()
    Component.onCompleted: Core.refreshWeather()

    // Cada 30 min mientras se ve; y sin datos todavía, para volver a intentar.
    Timer {
        interval: 30 * 60 * 1000
        repeat: true
        running: isla.city !== "" && (isla.visible || !isla.hayDatos)
        onTriggered: Core.refreshWeather()
    }

    Icon {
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
