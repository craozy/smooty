import QtQuick
import "../core"
import "islands.js" as I

// Uso de CPU y GPU. Sin datos del núcleo no se muestra.
Island {
    id: isla

    readonly property var lectura: Core.sys ? I.sysParts(Core.sys) : []
    readonly property bool conGpu: lectura.length > 1

    // Se pide mientras `fit()` no la esconda, haya datos o no: sin pedirlo no llegan.
    // Escondida, `Core.sys` conserva el último valor y la isla el mismo ancho.
    readonly property bool pedir: !hides("#p-sys")
    // Si esta isla está pidiendo el uso al núcleo.
    property bool _mirando: false

    shown: Core.sys !== null
    full: natural([iconoCpu.width, cpu.implicitWidth, conGpu ? iconoGpu.width : null, conGpu ? gpu.implicitWidth : null])

    function _mirar(ver) {
        if (ver === _mirando)
            return;
        _mirando = ver;
        if (ver)
            Core.watch("sys");
        else
            Core.unwatch("sys");
    }

    onPedirChanged: _mirar(pedir)
    Component.onCompleted: _mirar(pedir)
    Component.onDestruction: _mirar(false)

    LazyIcon {
        id: iconoCpu
        text: isla.lectura.length > 0 ? isla.lectura[0][0] : ""
    }

    Text {
        id: cpu
        anchors.verticalCenter: parent.verticalCenter
        text: isla.lectura.length > 0 ? isla.lectura[0][1] : ""
        color: Theme.on
        font: isla.font(600, .94, true)
    }

    LazyIcon {
        id: iconoGpu
        visible: isla.conGpu
        text: isla.conGpu ? isla.lectura[1][0] : ""
    }

    Text {
        id: gpu
        anchors.verticalCenter: parent.verticalCenter
        visible: isla.conGpu
        text: isla.conGpu ? isla.lectura[1][1] : ""
        color: Theme.on
        font: isla.font(600, .94, true)
    }
}
