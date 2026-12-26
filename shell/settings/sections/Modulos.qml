import QtQuick
import "../../core"
import "../../core/core.js" as K
import "../../wallpapers"
import "../../widgets" as W
import "../../widgets/widgets.js" as WJ
import "../../bar/bar.js" as B
import ".."
import "../settings.js" as S

// Ajustes → Módulos: el estilo de cada módulo de la barra. Una tarjeta por módulo, en el orden
// de la barra y después los que no están, con un tile por estilo: el mismo módulo de la barra
// con datos de muestra que se mueven (`pvTick` del prototipo) mientras la sección existe.
Column {
    id: seccion

    // La ventana de Ajustes (su capa `overlay`, para las listas).
    property var win

    readonly property real em: Config.em
    // Icon.qml pide Qt ≥ 6.7: con un Qt más viejo (el de los tests) van sin íconos.
    readonly property bool iconos: Qt.createComponent("../../bar/Icon.qml").status === Component.Ready
    readonly property var orden: S.cards(Config.c.mods)
    // El fondo, quieto (de uno animado, su primer cuadro).
    readonly property string tapiz: {
        const p = Config.leido ? Wallpapers.still(K.wallpaperPath(Config.c, Core.fondosDir, Config.home)) : "";
        return p ? "file://" + p.split("/").map(encodeURIComponent).join("/") : "";
    }
    // Clave → componente del módulo de la barra, o null si no carga.
    readonly property var modulos: {
        const o = {};
        for (const m in S.ST)
            o[m] = _componente(m);
        return o;
    }

    // Milisegundos de animación de las muestras: corre solo sin movimiento reducido.
    property real t: 0
    property real _antes: Date.now()
    // La hora de la muestra del reloj, al segundo.
    property var ahora: new Date()

    // Las muestras, como `pvTick`: el espacio activo recorre SEQ cada 1,7 s, la canción cambia
    // cada 5,1 s y llega un aviso cada 3 s. Lo que se mueve solo (la bandeja Plegada, el giro de
    // Ajustes, los puntos del launcher) lo anima cada módulo con su muestra.
    readonly property var _seq: [0, 1, 3, 1, 4, 2]
    readonly property var _temas: [[I18n.t("Niebla en el sur"), 300], [I18n.t("Cable a tierra"), 30], [I18n.t("Domingo eléctrico"), 190], [I18n.t("Última estación"), 110]]
    readonly property int _paso: Math.floor(t / 1700) % _seq.length
    readonly property int _tema: Math.floor(t / 5100) % _temas.length
    readonly property int _aviso: Math.floor(t / 3000)

    readonly property var _tags: ({ active: _seq[_paso], occupied: [0, 1, 3] })
    readonly property var _reloj: ({ date: ahora })
    readonly property var _musica: ({
            title: _temas[_tema][0],
            progress: (t / 80) % 100 / 100,
            playing: true,
            colors: [WJ.oklch(.66, .17, _temas[_tema][1])]
        })
    readonly property var _estado: ({
            net: "wifi",
            wifi: Math.round(74 + 10 * Math.sin(t / 2300)),
            volume: Math.round(52 + 24 * Math.sin(t / 1500)),
            battery: Math.round(78 - 5 * Math.sin(t / 4100)),
            headphones: 76
        })
    readonly property var _sistema: ({
            cpu: Math.round(_cpu(t)),
            gpu: Math.round(_gpu(t)),
            history: Array.from({ length: 14 }, (_, j) => _cpu(t - (13 - j) * 240)),
            gpuHistory: Array.from({ length: 14 }, (_, j) => _gpu(t - (13 - j) * 240))
        })
    readonly property var _avisos: ({ count: 2 + _aviso % 3, arrive: _aviso })
    readonly property var _bandeja: ({ items: ["forum", "sports_esports", "cloud_done"] })
    readonly property var _titulo: ({ title: I18n.t("Ajustes"), icon: "tune" })
    readonly property var _clima: ({ icon: "partly_cloudy_day", temp: 26, max: 31, min: 19 })
    readonly property var _idioma: ({ text: "ES" })
    // Tanda 3: las pendientes de verdad (o 23), el tráfico en ráfagas y un Pomodoro que corre 9
    // veces más rápido, como `t3pv` del prototipo.
    readonly property var _actualiz: ({ count: Actualizaciones.count || 23, running: false })
    readonly property var _trafico: ({
            down: _bajada(t),
            up: _subida(t),
            downs: Array.from({ length: 20 }, (_, j) => _bajada(t - (19 - j) * 1000)),
            ups: Array.from({ length: 20 }, (_, j) => _subida(t - (19 - j) * 1000))
        })
    readonly property var _tempo: ({ run: true, tot: 1500, left: 1500 - (t / 1000 * 9) % 1500, resting: false })
    readonly property var _nada: ({})

    // Los datos de muestra del módulo `m`. Solo lee la propiedad de ese módulo: cada tarjeta
    // se actualiza cuando cambia la suya.
    function muestra(m) {
        switch (m) {
        case "tags":
            return _tags;
        case "clock":
            return _reloj;
        case "mus":
            return _musica;
        case "ctl":
            return _estado;
        case "sys":
            return _sistema;
        case "bell":
            return _avisos;
        case "tray":
            return _bandeja;
        case "title":
            return _titulo;
        case "wea":
            return _clima;
        case "lang":
            return _idioma;
        case "upd":
            return _actualiz;
        case "net":
            return _trafico;
        case "tim":
            return _tempo;
        default:
            return _nada;
        }
    }

    function _cpu(x) {
        return 32 + 18 * Math.sin(x / 700) + 9 * Math.sin(x / 260 + 1);
    }

    function _gpu(x) {
        return 46 + 20 * Math.sin(x / 900 + 2) + 7 * Math.sin(x / 330);
    }

    // Bytes por segundo de la muestra de la velocidad.
    function _bajada(x) {
        return Math.max(0, 6.2e6 + 5.4e6 * Math.sin(x / 1700) + 1.8e6 * Math.sin(x / 530 + 1));
    }

    function _subida(x) {
        return Math.max(0, 3.2e5 + 2.1e5 * Math.sin(x / 2300 + 2) + 6e4 * Math.sin(x / 610));
    }

    function _componente(m) {
        const c = Qt.createComponent("../../bar/" + B.file(m));
        // Con Qt < 6.7 los módulos que usan Icon.qml directo no cargan: el tile queda sin vista previa.
        if (c.status === Component.Error && !/variableAxes/.test(c.errorString()))
            console.warn(B.file(m) + ":", c.errorString());
        return c.status === Component.Ready ? c : null;
    }

    function _avanzar() {
        const ya = Date.now();
        if (!Motion.still)
            t += ya - _antes;
        _antes = ya;
        if (Math.floor(ya / 1000) !== Math.floor(ahora.getTime() / 1000))
            ahora = new Date(ya);
    }

    // Las tarjetas una debajo de la otra, en el orden de `orden`. No se recrean al cambiar el
    // orden: así no se pierden las vistas previas.
    function _acomodar() {
        let y = 0;
        for (const m of orden) {
            const c = _tarjetas[m];
            if (!c)
                continue;
            c.y = y;
            y += c.height + 1.4 * em;
        }
        tarjetas.height = Math.max(0, y - 1.4 * em);
    }

    property var _tarjetas: ({})

    spacing: 1.4 * em
    onOrdenChanged: _acomodar()
    onEmChanged: _acomodar()

    // `.mtop`: el texto y "Ordenar en Barra".
    Item {
        objectName: "modulos-cabecera"
        width: parent.width
        height: Math.max(texto.implicitHeight, ordenar.height)

        W.Label {
            id: texto
            objectName: "modulos-texto"
            anchors.verticalCenter: parent.verticalCenter
            x: .3 * seccion.em
            width: ordenar.x - x - .8 * seccion.em
            text: I18n.t("Tocá un estilo y la barra cambia al instante.")
            dim: true
            wrapMode: Text.WordWrap
        }

        W.Btn {
            id: ordenar
            objectName: "ordenar"
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            icon: seccion.iconos ? "drag_indicator" : ""
            text: I18n.t("Ordenar en Barra")
            onClicked: Settings.tab = "barra"
        }
    }

    Item {
        id: tarjetas
        width: parent.width

        Repeater {
            model: Object.keys(S.ST)

            ModuleCard {
                id: tarjeta

                required property string modelData

                width: tarjetas.width
                key: modelData
                cfg: S.ST[modelData][0]
                styles: S.ST[modelData][1]
                title: I18n.t(S.ST[modelData][2])
                module: seccion.modulos[modelData]
                sample: seccion.muestra(modelData)
                wallpaper: seccion.tapiz
                iconos: seccion.iconos
                onHeightChanged: seccion._acomodar()
                Component.onCompleted: {
                    seccion._tarjetas[modelData] = tarjeta;
                    seccion._acomodar();
                }
            }
        }
    }

    // Las muestras se mueven con este reloj, que se va con la sección. Con movimiento reducido
    // solo avanza la hora.
    Timer {
        objectName: "pv-tic"
        interval: Motion.still ? 1000 : 100
        repeat: true
        running: true
        onTriggered: seccion._avanzar()
    }
}
