import QtQuick
import Quickshell.Services.Pipewire
import Quickshell.Services.UPower
import "../core"
import "../core/config.js" as C
import "bar.js" as B
import "islands.js" as I

// Red, volumen y batería. El estilo (`look`) dice si van solos (Íconos), con su porcentaje
// (Texto) o con un anillo alrededor (Anillo). Con `sample` muestra esos datos y no lee nada.
Island {
    id: isla

    property string look: Config.c.estado
    // { net: ícono, wifi: señal, volume, battery: 0 a 100 o null }.
    property var sample: null

    readonly property string style: C.ENUMS.estado.indexOf(look) >= 0 ? look : C.DEF.estado
    readonly property bool anillo: style === "anillo"

    readonly property var sink: sample === null ? Pipewire.defaultAudioSink : null
    readonly property bool ready: sample !== null || (sink !== null && sink.audio !== null)
    readonly property int percent: sample !== null ? sample.volume : ready ? B.volPercent(sink.audio.volume) : 0
    readonly property bool muted: sample === null && (!ready || sink.audio.muted)
    readonly property bool withPercent: ready && (style === "texto" || style === "iconos" && Config.c.volnum === "si")
    readonly property string net: sample !== null ? sample.net : I.netIcon(Core.net)
    readonly property int senal: sample !== null ? sample.wifi : Core.net.signal

    // La batería: solo si se pide y la hay (UPower la da en `displayDevice`).
    readonly property var device: sample === null && Config.c.bateria === "si" ? UPower.displayDevice : null
    readonly property var battery: sample !== null ? (sample.battery === undefined ? null : sample.battery)
        : device !== null && device.isLaptopBattery && device.isPresent ? Math.round(device.percentage * 100) : null
    readonly property bool withBattery: Config.c.bateria === "si" && battery !== null

    // La red se vigila solo mientras la isla se ve y no es una muestra.
    readonly property bool mirar: visible && sample === null
    // Si esta isla está pidiendo la red al núcleo.
    property bool _mirando: false

    pad: anillo ? .4 * em : .85 * em
    gap: anillo ? .3 * em : style === "texto" ? .75 * em : .5 * em
    full: natural([net !== "" ? red.whole : null, volumen.whole, withBattery ? bateria.whole : null])
    parts: volumen.textWidth > 0 ? { "#volp": volumen.textWidth } : ({})

    function _mirar(ver) {
        if (ver === _mirando)
            return;
        _mirando = ver;
        if (ver)
            Core.watch("net");
        else
            Core.unwatch("net");
    }

    onMirarChanged: _mirar(mirar)
    Component.onCompleted: _mirar(mirar)
    Component.onDestruction: _mirar(false)

    PwObjectTracker {
        objects: isla.sink ? [isla.sink] : []
    }

    // Lo de cada valor según el estilo.
    component Valor: Stat {
        ring: isla.anillo
        size: isla.implicitHeight - .55 * isla.em
        // En Íconos el número del volumen queda separado como siempre.
        spacing: isla.style === "iconos" ? isla.gap : .3 * isla.em
        font: isla.font(600, .94, true)
    }

    Valor {
        id: red
        objectName: "red"
        visible: isla.net !== ""
        icon: isla.net
        value: I.netLevel(isla.net, isla.senal)
        text: isla.style === "texto" ? I.netText(isla.net, isla.senal) : ""
    }

    Valor {
        id: volumen
        objectName: "volumen"
        icon: B.volIcon(isla.percent, isla.muted)
        value: isla.percent
        text: isla.withPercent ? B.volText(isla.percent) : ""
        cut: isla.hides("#volp")
    }

    Valor {
        id: bateria
        objectName: "bateria"
        visible: isla.withBattery
        icon: isla.withBattery ? I.batIcon(isla.battery) : ""
        value: isla.withBattery ? isla.battery : 0
        text: isla.withBattery && isla.style === "texto" ? isla.battery + " %" : ""
    }
}
