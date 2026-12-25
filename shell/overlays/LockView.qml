import QtQuick
import "../core"
import "../widgets"
import "../bar/bar.js" as B
import "../core/core.js" as K
import "../wallpapers"
import "../core/rotacion.js" as R
import "../core/spring.js" as S
import "../panels/dash.js" as D
import "lock.js" as L

// La pantalla de bloqueo de un monitor, como `#lock`: hora grande, fecha, una forma por carácter
// y el botón Desbloquear. Lo que pasa lo lleva `lockState` (un LockState).
FocusScope {
    id: view

    property var lockState
    // Desbloqueada: se va desvaneciendo.
    property bool leaving: false

    readonly property real em: Config.em
    property var now: new Date()
    // La curva de --ds/--es, para lo que entra con resorte.
    readonly property var curve: S.easeCurve("sp", Motion.rebote, Motion.velocidad, Motion.still)
    // Avance del resorte de entrada, de 0 a 1.
    property real _in: 0

    // Un tramo del temblor.
    component Tramo: NumberAnimation {
        target: corre
        property: "x"
        duration: 100
        easing.type: Easing.BezierSpline
        easing.bezierCurve: [.25, .1, .25, 1, 1, 1]
    }

    // El desenfoque pide QtQuick.Effects (Qt ≥ 6.5). Si no está, el fondo va sin desenfocar;
    // cualquier otro error de LockBlur.qml se avisa.
    readonly property Component _blur: {
        const c = Qt.createComponent("LockBlur.qml");
        if (c.status === Component.Error && !/QtQuick\.Effects/.test(c.errorString()))
            console.warn("LockBlur.qml:", c.errorString());
        return c.status === Component.Ready ? c : null;
    }

    opacity: 0
    scale: 1.08 - .08 * B.sample(curve.points, _in)

    // La hora va sin segundos: alcanza con actualizar cada minuto, mientras se ve.
    function tick() {
        minuto.stop();
        if (!visible)
            return;
        now = new Date();
        minuto.interval = B.nextTick(now, false);
        minuto.start();
    }

    onVisibleChanged: tick()
    Component.onCompleted: {
        tick();
        if (Motion.still) {
            opacity = 1;
            _in = 1;
        } else {
            entrada.start();
        }
    }

    onLeavingChanged: {
        if (!leaving)
            return;
        entrada.stop();
        if (Motion.still)
            opacity = 0;
        else
            salida.start();
    }

    // La contraseña entra por un TextInput invisible y no por las teclas crudas: así llegan las
    // tildes con tecla muerta, compose y los métodos de entrada. Lo que recibe pasa enseguida a
    // `lockState` (que pone el tope y las formas) y se borra de acá, así que nunca guarda nada:
    // la contraseña vive solo en `lockState.pw`.
    TextInput {
        id: campo
        objectName: "entrada"
        // Fuera de la pantalla, y además el botón del medio, que pegaría la selección primaria,
        // no le llega: al entrar, el resorte achica la vista y el campo entra un rato.
        x: -2
        y: -2
        width: 1
        height: 1
        opacity: 0
        focus: true
        echoMode: TextInput.Password
        cursorVisible: false

        // Encima del campo, esté donde esté.
        MouseArea {
            objectName: "sinMedioCampo"
            anchors.fill: parent
            acceptedButtons: Qt.MiddleButton
        }

        onTextChanged: {
            if (text === "")
                return;
            view.lockState.type(text);
            text = "";
        }

        // Borrar, mandar y Esc van a `lockState`. No se pega nada (Shift+Insert, la tecla Pegar)
        // y con Ctrl o Alt no se escribe.
        Keys.onPressed: event => {
            event.accepted = true;
            if (event.matches(StandardKey.Paste))
                return;
            if (event.key === Qt.Key_Backspace)
                view.lockState.back();
            else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter)
                view.lockState.submit();
            else if (event.key === Qt.Key_Escape)
                view.lockState.clear();
            else if (!(event.modifiers & (Qt.ControlModifier | Qt.AltModifier)))
                event.accepted = false;
        }
    }

    Timer {
        id: minuto
        onTriggered: view.tick()
    }

    ParallelAnimation {
        id: entrada

        NumberAnimation {
            target: view
            property: "opacity"
            from: 0
            to: 1
            duration: 300
            // `ease` de CSS.
            easing.type: Easing.BezierSpline
            easing.bezierCurve: [.25, .1, .25, 1, 1, 1]
        }

        NumberAnimation {
            target: view
            property: "_in"
            from: 0
            to: 1
            duration: view.curve.duration
        }
    }

    NumberAnimation {
        id: salida
        target: view
        property: "opacity"
        to: 0
        duration: 300
        easing.type: Easing.BezierSpline
        easing.bezierCurve: [.25, .1, .25, 1, 1, 1]
    }

    // El fondo de pantalla, desenfocado si se puede, con la superficie al 62 % encima.
    Image {
        id: fondo
        anchors.fill: parent
        visible: !desenfoque.item
        asynchronous: true
        fillMode: Image.PreserveAspectCrop
        sourceSize: Qt.size(view.width, view.height)
        // De uno animado, su primer cuadro.
        source: {
            const p = Config.leido ? Wallpapers.still(K.wallpaperPath(Config.c, Core.fondosDir, Config.home)) : "";
            return p ? "file://" + p.split("/").map(encodeURIComponent).join("/") : "";
        }
    }

    Loader {
        id: desenfoque
        anchors.fill: parent
        sourceComponent: view._blur
        onLoaded: item.source = fondo
    }

    Rectangle {
        anchors.fill: parent
        color: Qt.rgba(Theme.surface.r, Theme.surface.g, Theme.surface.b, .62)
    }

    Column {
        anchors.centerIn: parent
        spacing: 1.6 * view.em

        Text {
            objectName: "hora"
            anchors.horizontalCenter: parent.horizontalCenter
            text: B.clock(view.now, Object.assign({}, Config.c, { segundos: "no" }), I18n.t).time
            color: Theme.pri
            lineHeight: .95
            font: {
                const px = Math.round(L.bigSize(view.width, view.em));
                return Qt.font({
                    family: Theme.family,
                    pixelSize: px,
                    weight: 800,
                    letterSpacing: -.03 * px,
                    features: { tnum: 1 }
                });
            }
        }

        Label {
            anchors.horizontalCenter: parent.horizontalCenter
            text: D.dateLong(view.now, I18n.t)
            size: 1.3
            weight: 650
        }

        // `#keys`: una forma por carácter escrito. Tiembla con cada intento fallido.
        Item {
            id: keys
            objectName: "keys"
            anchors.horizontalCenter: parent.horizontalCenter
            width: formas.width
            height: Math.max(3.2 * view.em, formas.height)

            transform: Translate {
                id: corre
            }

            Flow {
                id: formas

                readonly property real size: 2.8 * view.em
                readonly property int n: view.lockState ? view.lockState.shapes.length : 0

                anchors.horizontalCenter: parent.horizontalCenter
                width: L.rowWidth(n, size, spacing, .9 * view.width)
                spacing: .45 * view.em

                Repeater {
                    model: formas.n

                    Blob {
                        id: forma

                        required property int index
                        // Avance de `pop`, de 0 a 1.
                        property real p: 0

                        width: formas.size
                        height: formas.size
                        n: view.lockState.shapes[index]
                        color: Theme[L.tone(index)]
                        scale: B.sample(view.curve.points, p)
                        rotation: -90 * (1 - B.sample(view.curve.points, p))

                        NumberAnimation on p {
                            from: 0
                            to: 1
                            duration: Motion.still ? 0 : view.curve.duration
                        }
                    }
                }
            }

            // `no`: de un lado a otro en 400 ms, cada tramo con `ease` de CSS.
            SequentialAnimation {
                id: temblor
                objectName: "temblor"

                Tramo {
                    from: 0
                    to: L.SHAKE[0] * view.em
                }
                Tramo {
                    to: L.SHAKE[1] * view.em
                }
                Tramo {
                    to: L.SHAKE[2] * view.em
                }
                Tramo {
                    to: L.SHAKE[3] * view.em
                }
            }

            Connections {
                target: view.lockState

                function onBadChanged() {
                    if (view.lockState.bad > 0 && !Motion.still)
                        temblor.restart();
                }
            }
        }

        // `#lrot`: tocaba cambiar el fondo, pero con la sesión bloqueada la rotación espera.
        Row {
            anchors.horizontalCenter: parent.horizontalCenter
            visible: R.dueNow(Config.c, view.now.getTime(), R.count(K.FONDOS, Core.fondosDir, Core.wallpapers))
            spacing: .45 * view.em

            // Solo cuando se ve.
            Loader {
                active: parent.visible
                anchors.verticalCenter: parent.verticalCenter
                source: "../bar/Icon.qml"
                onLoaded: {
                    item.text = "autorenew";
                    item.color = Qt.binding(() => Theme.dim);
                    item.size = Qt.binding(() => 1.1 * view.em);
                }
            }

            Label {
                objectName: "rotacion-bloqueo"
                anchors.verticalCenter: parent.verticalCenter
                text: I18n.t("Mientras está bloqueado el fondo no cambia: el nuevo llega al desbloquear.")
                size: .86
                dim: true
            }
        }

        Label {
            anchors.horizontalCenter: parent.horizontalCenter
            visible: text !== ""
            text: view.lockState ? view.lockState.msg : ""
            horizontalAlignment: Text.AlignHCenter
            dim: true
        }

        Btn {
            anchors.horizontalCenter: parent.horizontalCenter
            kind: "t"
            text: I18n.t("Desbloquear")
            onClicked: view.lockState.submit()
        }
    }

    // Encima de todo: el botón del medio no le llega a nada (el izquierdo pasa como siempre).
    MouseArea {
        objectName: "sinMedio"
        anchors.fill: parent
        acceptedButtons: Qt.MiddleButton
    }
}
