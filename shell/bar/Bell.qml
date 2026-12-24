import QtQuick
import "../core"
import "../core/config.js" as C
import "../widgets"
import "bar.js" as B
import "islands.js" as I

// Notificaciones: la campana y cuántas hay, en el estilo elegido: Insignia, Punto (un punto
// sin número) o Contador (el número en una píldora llena). Con "Animar la campanita", la
// campana se mece al llegar un aviso y, mientras haya avisos, cada 10 s más suave.
Island {
    id: isla

    readonly property var th: Theme.of(isla)

    // Estilo; las vistas previas de Ajustes → Módulos lo fijan.
    property string look: Config.c.avisos
    // Datos de muestra {count, arrive}: cada cambio de `arrive` es un aviso que llega.
    property var sample: null

    readonly property string style: B.styleOf(C.ENUMS.avisos, look)
    readonly property int count: sample !== null ? sample.count : Notifs.count
    readonly property string cuenta: I.badge(count)
    readonly property bool contador: style === "contador" && cuenta !== ""
    // Si se puede mecer: con la opción prendida y sin movimiento reducido.
    readonly property bool animada: Config.c.campana === "si" && !Motion.still
    // Ángulo de la campana, en grados.
    readonly property real angle: animada && meneo.running ? _angulo(_t, soft) : 0
    readonly property bool swinging: meneo.running
    // El último meneo fue el suave (el de cada 10 s).
    property bool soft: false

    property real _t: 0
    property var _arrive: undefined
    // El aviso más nuevo que ya se vio, para notar los que llegan de verdad.
    property real _visto: Date.now()
    property string _ultimo: ""
    // Llegó un aviso mientras su globo sale de esta isla: se mece cuando el globo vuelve. Con
    // un panel abierto (por ejemplo, las notificaciones desde la campana), se mece enseguida.
    property bool _pendiente: false
    readonly property var _primero: sample === null && Notifs.list.length > 0 ? Notifs.list[0] : null

    button: sample === null
    full: contador ? .85 * em + campana.width + gap + numero.width + .3 * em
        : natural([campana.width, style === "insignia" && cuenta !== "" ? insignia.width : null])

    // Oscilación amortiguada, con el rebote de la shell: 25 cuadros unidos en línea recta,
    // el último en 0. `x` de 0 a 1.
    function _angulo(x, suave) {
        const z = 1 - Motion.rebote / 100 * .6, A = suave ? 6 : 14, f = suave ? 1.6 : 2.3, k = [];
        for (let j = 0; j <= 24; j++) {
            const p = j / 24;
            k.push(A * Math.exp(-(1.5 + 3.5 * z) * p) * Math.sin(p * Math.PI * 2 * f));
        }
        k[24] = 0;
        return B.sample(k, x);
    }

    function mecer(suave) {
        if (!animada || !visible)
            return;
        soft = suave;
        meneo.duration = (suave ? 700 : 850) * 100 / Motion.velocidad;
        meneo.restart();
    }

    // Llega un aviso: se mece ya, o cuando vuelva el globo si sale de la campana.
    function _llega() {
        if (cadaTanto.running)
            cadaTanto.restart();
        if (sample !== null)
            mecer(false);
        else
            Qt.callLater(_trasLlegar);
    }

    // Lo que sale de la campana sin un panel abierto es el globo del aviso.
    function _trasLlegar() {
        if (morphed && Config.c.abrir === "transforma" && Panels.current === "")
            _pendiente = true;
        else
            mecer(false);
    }

    onSampleChanged: {
        const a = sample !== null ? sample.arrive : undefined;
        if (_arrive !== undefined && a !== undefined && a !== _arrive)
            _llega();
        _arrive = a;
    }
    on_PrimeroChanged: {
        const n = _primero;
        if (n && n.key !== _ultimo && n.time >= _visto) {
            _ultimo = n.key;
            _visto = n.time;
            _llega();
        }
    }
    onMorphedChanged: {
        if (!morphed && _pendiente) {
            _pendiente = false;
            mecer(false);
        }
    }
    Component.onCompleted: _arrive = sample !== null ? sample.arrive : undefined

    NumberAnimation {
        id: meneo
        target: isla
        property: "_t"
        from: 0
        to: 1
    }

    // Mientras haya avisos, cada 10 s desde el último que llegó.
    Timer {
        id: cadaTanto
        objectName: "cadaTanto"
        interval: 10000
        repeat: true
        running: isla.count > 0 && isla.animada && isla.visible
        onTriggered: isla.mecer(true)
    }

    // La campana se mece desde arriba. En Punto, el punto va en su esquina.
    Item {
        id: campana
        objectName: "campana"
        anchors.verticalCenter: parent.verticalCenter
        width: 1.2 * isla.em
        height: width

        LazyIcon {
            objectName: "icono"
            x: (parent.width - width) / 2
            text: I.bellIcon(isla.sample === null && Notifs.dnd)
            transform: Rotation {
                origin.x: campana.width / 2
                origin.y: .08 * campana.height
                angle: isla.angle
            }
        }

        // Punto: con el aro del color de fondo, como el `box-shadow` del prototipo.
        Rectangle {
            objectName: "punto"
            visible: isla.style === "punto" && isla.cuenta !== ""
            x: campana.width / 2 + .22 * isla.em - 2
            y: campana.height / 2 - .72 * isla.em - 2
            width: .6 * isla.em + 4
            height: width
            radius: width / 2
            color: isla.th.surface

            Rectangle {
                anchors.centerIn: parent
                width: .6 * isla.em
                height: width
                radius: width / 2
                color: isla.th.ter
            }
        }
    }

    // La insignia, como `.badge`.
    Rectangle {
        id: insignia
        objectName: "insignia"
        anchors.verticalCenter: parent.verticalCenter
        visible: isla.style === "insignia" && isla.cuenta !== ""
        width: Math.max(height, cifra.implicitWidth + .6 * isla.em)
        height: 1.25 * isla.em
        radius: Math.min(height / 2, isla.em)
        color: isla.th.ter

        Label {
            id: cifra
            anchors.centerIn: parent
            text: isla.cuenta
            color: isla.th.onter
            size: .8
            weight: 750
        }
    }

    // Contador: el número en una píldora llena.
    Rectangle {
        id: numero
        objectName: "contador"
        anchors.verticalCenter: parent.verticalCenter
        visible: isla.contador
        height: isla.height - .6 * isla.em
        width: Math.max(height, cifraGrande.implicitWidth + 1.5 * isla.em)
        radius: height / 2 * Math.min(1, Config.c.redondez / 100)
        color: isla.th.pri

        Text {
            id: cifraGrande
            anchors.centerIn: parent
            text: isla.cuenta
            color: isla.th.onpri
            font: isla.font(750)
        }
    }
}
