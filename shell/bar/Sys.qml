import QtQuick
import "../core"
import "../core/config.js" as C
import "bar.js" as B
import "islands.js" as I

// Uso de CPU y GPU. El estilo (`look`) dice si va el número (Texto), un anillo (Anillo) o un
// gráfico chico de lo último (Onda). Sin datos del núcleo no se muestra. Con `sample` muestra
// esos datos y no pide nada al núcleo.
Island {
    id: isla

    property string look: Config.c.sistema
    // { cpu, gpu: 0 a 100 o null, history y gpuHistory: los últimos valores de cada uno, para
    // Onda }. Sin `gpuHistory`, la GPU dibuja lo que fue llegando.
    property var sample: null

    readonly property string style: B.styleOf(C.ENUMS.sistema, look)
    readonly property var datos: sample !== null ? { cpu: sample.cpu, gpu: sample.gpu === undefined ? null : sample.gpu } : Core.sys
    readonly property var lectura: datos ? I.sysParts(datos) : []
    readonly property bool conGpu: lectura.length > 1

    // Los últimos valores de cada uno, para Onda.
    readonly property int largo: 14
    property var _cpus: []
    property var _gpus: []

    // Se pide mientras `fit()` no la esconda, haya datos o no: sin pedirlo no llegan.
    // Escondida, `Core.sys` conserva el último valor y la isla el mismo ancho.
    readonly property bool pedir: sample === null && !hides("#p-sys")
    // Si esta isla está pidiendo el uso al núcleo.
    property bool _mirando: false

    shown: datos !== null
    pad: style === "anillo" ? .4 * em : .85 * em
    gap: style === "anillo" ? .3 * em : .5 * em
    full: natural([cpu.whole, conGpu ? gpu.whole : null])

    function _mirar(ver) {
        if (ver === _mirando)
            return;
        _mirando = ver;
        if (ver)
            Core.watch("sys");
        else
            Core.unwatch("sys");
    }

    function _sumar(lista, v) {
        return lista.concat([v]).slice(-largo);
    }

    function _anotar() {
        if (!datos)
            return;
        _cpus = _sumar(_cpus, datos.cpu);
        if (datos.gpu !== null)
            _gpus = _sumar(_gpus, datos.gpu);
    }

    onDatosChanged: _anotar()
    onPedirChanged: _mirar(pedir)
    Component.onCompleted: {
        // Si los datos llegaron al crearla, `onDatosChanged` ya los anotó.
        if (_cpus.length === 0)
            _anotar();
        _mirar(pedir);
    }
    Component.onDestruction: _mirar(false)

    // Lo de cada valor según el estilo. En Texto, como siempre: todo separado igual.
    component Valor: Stat {
        ring: isla.style === "anillo"
        size: isla.implicitHeight - .55 * isla.em
        spacing: isla.style === "texto" ? isla.gap : .3 * isla.em
        font: isla.font(600, .94, true)
    }

    Valor {
        id: cpu
        objectName: "cpu"
        icon: isla.lectura.length > 0 ? isla.lectura[0][0] : ""
        value: isla.datos ? isla.datos.cpu : 0
        text: isla.style === "texto" && isla.lectura.length > 0 ? isla.lectura[0][1] : ""
        history: isla.style !== "onda" ? null : isla.sample !== null && isla.sample.history ? isla.sample.history : isla._cpus
    }

    Valor {
        id: gpu
        objectName: "gpu"
        visible: isla.conGpu
        icon: isla.conGpu ? isla.lectura[1][0] : ""
        value: isla.conGpu ? isla.datos.gpu : 0
        text: isla.style === "texto" && isla.conGpu ? isla.lectura[1][1] : ""
        history: isla.style !== "onda" ? null : isla.sample !== null && isla.sample.gpuHistory ? isla.sample.gpuHistory : isla._gpus
    }
}
