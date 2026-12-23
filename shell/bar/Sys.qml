import QtQuick
import "../core"
import "islands.js" as I

// Uso de CPU y GPU. Sin datos del núcleo no se muestra.
Island {
    id: isla

    readonly property var lectura: Core.sys ? I.sysParts(Core.sys) : []
    readonly property bool conGpu: lectura.length > 1

    shown: Core.sys !== null
    full: natural([iconoCpu.width, cpu.implicitWidth, conGpu ? iconoGpu.width : null, conGpu ? gpu.implicitWidth : null])

    // Se pide desde que existe, sin esperar a que haya datos: sin pedirlo no llegan.
    Component.onCompleted: Core.watch("sys")
    Component.onDestruction: Core.unwatch("sys")

    Icon {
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

    Icon {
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
