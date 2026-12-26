import QtQuick
import Quickshell.Services.Pipewire
import Quickshell.Services.UPower
import "../core"
import "../core/config.js" as C
import "../core/auris.js" as A
import "bar.js" as B
import "islands.js" as I

// Red, volumen, auriculares y batería. El estilo (`look`) dice si van solos (Íconos), con su
// porcentaje (Texto) o con un anillo alrededor (Anillo). Los auriculares se ven si hay unos
// conectados que informan batería: con el porcentaje en Íconos y Texto (salvo «Solo ícono») y en
// err con 15 % o menos. Con `sample` muestra esos datos y no lee nada.
Island {
    id: isla

    property string look: Config.c.estado
    // { net: ícono, wifi: señal, volume, battery: 0 a 100 o null, headphones: 0 a 100 (sin, no
    // hay) }.
    property var sample: null

    readonly property string style: B.styleOf(C.ENUMS.estado, look)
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

    // Los auriculares: la batería del de menor batería, o -1.
    readonly property int auris: sample !== null ? (sample.headphones === undefined ? -1 : sample.headphones) : Auriculares.level
    readonly property bool withAuris: auris >= 0 && Config.c.auris !== "ocultar"

    // La red se vigila solo mientras la isla se ve y no es una muestra.
    readonly property bool mirar: visible && sample === null
    // Si esta isla está pidiendo la red al núcleo.
    property bool _mirando: false

    // Lo que juntó la rueda sin llegar a un 1 %, y el volumen que pidió (-1: ninguno). PipeWire
    // tarda un momento en contestar: mientras tanto se sigue desde el pedido.
    property real _rueda: 0
    property int _pedido: -1

    pad: anillo ? .4 * em : .85 * em
    gap: anillo ? .3 * em : style === "texto" ? .75 * em : .5 * em
    full: natural([net !== "" ? red.whole : null, volumen.whole, withAuris ? auriculares.whole : null, withBattery ? bateria.whole : null])
    // Si no entra, se esconden primero los auriculares (con su separación) y después el número del
    // volumen.
    parts: {
        const p = {};
        if (withAuris)
            p["#ghp"] = auriculares.whole + gap;
        if (volumen.textWidth > 0)
            p["#volp"] = volumen.textWidth;
        return p;
    }

    function _mirar(ver) {
        if (ver === _mirando)
            return;
        _mirando = ver;
        if (ver)
            Core.watch("net");
        else
            Core.unwatch("net");
    }

    // Si `x`, en la isla, cae sobre el volumen o en la mitad de lo que lo separa de sus vecinos.
    function _enVolumen(x) {
        const p = volumen.mapFromItem(isla, x, 0).x;
        return p >= -gap / 2 && p <= volumen.width + gap / 2;
    }

    function _girar(delta) {
        const r = B.volWheel(_pedido >= 0 ? _pedido : percent, _rueda + delta);
        const antes = _rueda;
        _rueda = r.rest;
        quieta.restart();
        // Todavía no juntó un 1 %.
        if (r.rest === antes + delta)
            return;
        // Subirlo quita el silencio; bajarlo, no.
        if (delta > 0)
            sink.audio.muted = false;
        sink.audio.volume = r.percent / 100;
        _pedido = r.percent;
        // Al cambiar ya se muestra (VolumeWatch); así también se ve en las puntas. Como ahí, no
        // aparece encima de un panel abierto.
        if (Panels.current === "")
            Panels.flash("osd");
    }

    onMirarChanged: _mirar(mirar)
    Component.onCompleted: _mirar(mirar)
    Component.onDestruction: _mirar(false)

    PwObjectTracker {
        objects: isla.sink ? [isla.sink] : []
    }

    WheelHandler {
        // En todo el alto de la isla, no solo sobre el ícono.
        parent: isla
        enabled: isla.sample === null && isla.ready
        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
        onWheel: ev => {
            if (ev.angleDelta.y === 0 || !isla._enVolumen(ev.x))
                return;
            // Con el desplazamiento natural también sube hacia arriba.
            isla._girar(ev.inverted ? -ev.angleDelta.y : ev.angleDelta.y);
        }
    }

    Timer {
        id: quieta
        interval: 400
        onTriggered: {
            isla._rueda = 0;
            isla._pedido = -1;
        }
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
        id: auriculares
        objectName: "auriculares"
        visible: isla.withAuris && !isla.hides("#ghp")
        icon: isla.withAuris ? "headphones" : ""
        value: Math.max(0, isla.auris)
        text: isla.withAuris && Config.c.auris === "ambos" && isla.style !== "anillo" ? isla.auris + " %" : ""
        alert: isla.auris >= 0 && isla.auris <= A.LOW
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
