import QtQuick
import Quickshell.Widgets
import "greeter.js" as G
import "../bar/bar.js" as B
import "../panels/dash.js" as D
import "../overlays/lock.js" as L

// La pantalla de inicio en un monitor, como `#login` y `lview()` del prototipo: el fondo
// desenfocado (o liso), la hora y la fecha grandes y, si `card`, la tarjeta (`.lc`) con la
// persona y la contraseña, y abajo la sesión, el teclado y Suspender / Reiniciar / Apagar.
// Lo que pasa lo lleva `st` (un GreeterState).
FocusScope {
    id: view

    property var st
    // La tarjeta va en este monitor; en los demás, solo el fondo y la hora.
    property bool card: true

    // El mouse entró en este monitor.
    signal hovered

    readonly property real em: Look.em
    property var now: new Date()
    // La curva de --ds/--es, para lo que entra con resorte.
    readonly property var curve: Look.curve("sp")
    property bool _shown: false

    // Un tramo del temblor.
    component Tramo: NumberAnimation {
        target: corre
        property: "x"
        duration: 100
        easing.type: Easing.BezierSpline
        easing.bezierCurve: [.25, .1, .25, 1, 1, 1]
    }

    // Una forma que entra con `pop` (escala 0 y -90°).
    component Pop: Forma {
        property real p: 0

        scale: B.sample(view.curve.points, p)
        rotation: -90 * (1 - B.sample(view.curve.points, p))

        function restart() {
            p = 0;
            entra.restart();
        }

        NumberAnimation on p {
            id: entra
            from: 0
            to: 1
            duration: Look.still ? 0 : view.curve.duration
        }
    }

    // `#login.on`: aparece en .35 s.
    opacity: _shown ? 1 : 0

    Behavior on opacity {
        NumberAnimation { duration: Look.still ? 0 : 350 }
    }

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
        _shown = true;
    }

    Timer {
        id: minuto
        onTriggered: view.tick()
    }

    // La tarjeta: `.92` antes de aparecer; con `.go`, `.7`. La hora y el pie suben 1rem.
    Curva {
        id: entrada
        kind: "sp"
        goal: view._shown ? 1 : 0
    }

    Curva {
        id: salida
        kind: "sp"
        goal: view.st && view.st.leaving ? 1 : 0
    }

    // La contraseña entra por un TextInput invisible y no por las teclas crudas, como en el
    // bloqueo: así llegan las tildes con tecla muerta, compose y los métodos de entrada. Lo que
    // recibe pasa enseguida a `st` (que pone el tope y las formas) y se borra de acá, así que
    // nunca guarda nada: la contraseña vive solo en `st.pw`.
    TextInput {
        id: campo
        objectName: "entrada"
        // Fuera de la pantalla, y además el botón del medio, que pegaría la selección primaria,
        // no le llega.
        x: -2
        y: -2
        width: 1
        height: 1
        opacity: 0
        focus: true
        echoMode: TextInput.Password
        inputMethodHints: Qt.ImhSensitiveData | Qt.ImhNoPredictiveText | Qt.ImhNoAutoUppercase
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
            view.st.type(text);
            text = "";
        }

        // Borrar, mandar y Esc van a `st`. No se pega nada (Shift+Insert, la tecla Pegar) y con
        // Ctrl o Alt no se escribe.
        Keys.onPressed: event => {
            event.accepted = true;
            if (event.matches(StandardKey.Paste))
                return;
            if (event.key === Qt.Key_Backspace)
                view.st.back();
            else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter)
                view.st.submit();
            else if (event.key === Qt.Key_Escape)
                view.st.esc();
            else if (!(event.modifiers & (Qt.ControlModifier | Qt.AltModifier)))
                event.accepted = false;
        }
    }

    // El fondo: liso, o el de la shell desenfocado con la superficie al 40 % encima.
    Rectangle {
        anchors.fill: parent
        color: Look.surface
    }

    Image {
        id: fondo
        // `inset: -3rem`, para que el desenfoque no aclare los bordes.
        anchors.fill: parent
        anchors.margins: -3 * view.em
        visible: Look.wallpaper !== "" && !desenfoque.item
        asynchronous: true
        fillMode: Image.PreserveAspectCrop
        sourceSize: Qt.size(view.width, view.height)
        source: Look.wallpaper
    }

    Loader {
        id: desenfoque
        anchors.fill: fondo
        active: Look.wallpaper !== ""
        sourceComponent: Look.blur
        onLoaded: item.source = fondo
    }

    Rectangle {
        anchors.fill: parent
        visible: Look.wallpaper !== ""
        color: Qt.rgba(Look.surface.r, Look.surface.g, Look.surface.b, .4)
    }

    // Para saber en qué monitor está el mouse al arrancar.
    MouseArea {
        anchors.fill: parent
        hoverEnabled: true
        acceptedButtons: Qt.NoButton
        onContainsMouseChanged: {
            if (containsMouse)
                view.hovered();
        }
    }

    // `.top`: la hora y la fecha.
    Column {
        anchors.horizontalCenter: parent.horizontalCenter
        y: 1.2 * view.em + .05 * view.height - view.em * salida.value
        spacing: .3 * view.em
        opacity: view.st && view.st.leaving ? 0 : 1

        Behavior on opacity {
            NumberAnimation { duration: Look.still ? 0 : 300 }
        }

        Text {
            objectName: "hora"
            anchors.horizontalCenter: parent.horizontalCenter
            text: B.clock(view.now, { formato: "24", segundos: "no", fecha: "no" }, Look.t).time
            color: Look.pri
            lineHeight: .95
            font: {
                // `clamp(4rem, 12vw, 8rem)`.
                const px = Math.round(Math.min(8 * view.em, Math.max(4 * view.em, .12 * view.width)));
                return Qt.font({
                    family: Look.family,
                    pixelSize: px,
                    weight: 800,
                    letterSpacing: -.03 * px,
                    features: { tnum: 1 }
                });
            }
        }

        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            text: D.dateLong(view.now, Look.t)
            color: Look.on
            textFormat: Text.PlainText
            font.family: Look.family
            font.pixelSize: Math.round(1.2 * view.em)
            font.weight: 650
        }
    }

    // `.lc`: la persona y la contraseña.
    Rectangle {
        id: tarjeta
        objectName: "tarjeta"
        visible: view.card
        anchors.centerIn: parent
        width: Math.min(24 * view.em, view.width - 2.4 * view.em)
        height: contenido.implicitHeight + 2.9 * view.em
        radius: 2.2 * view.em * Look.rk
        color: Qt.rgba(Look.surface.r, Look.surface.g, Look.surface.b, .72)
        scale: (.92 + .08 * entrada.value) * (1 - .3 * salida.value)
        opacity: view.st && view.st.leaving ? 0 : 1

        Behavior on opacity {
            NumberAnimation { duration: Look.still ? 0 : 300 }
        }

        Column {
            id: contenido
            anchors.top: parent.top
            anchors.topMargin: 1.6 * view.em
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.leftMargin: 1.3 * view.em
            anchors.rightMargin: 1.3 * view.em
            spacing: .9 * view.em

            // `.av`: la foto de AccountsService o una forma con la inicial.
            Item {
                id: avatar

                readonly property var who: view.st ? view.st.current : null
                readonly property bool hasPhoto: who !== null && view.st.photos.indexOf(who.name) >= 0

                anchors.horizontalCenter: parent.horizontalCenter
                width: 6 * view.em
                height: 6 * view.em

                onWhoChanged: forma.restart()

                Pop {
                    id: forma
                    anchors.fill: parent
                    visible: !foto.visible
                    n: avatar.who ? avatar.who.uid % 8 : 0
                }

                Text {
                    anchors.centerIn: parent
                    visible: !foto.visible
                    text: view.st ? G.initial(view.st.userLabel) : ""
                    color: Look.onpri
                    textFormat: Text.PlainText
                    font.family: Look.family
                    font.pixelSize: Math.round(2.5 * view.em)
                    font.weight: 800
                }

                ClippingRectangle {
                    id: foto
                    anchors.fill: parent
                    radius: width / 2
                    color: "transparent"
                    visible: avatar.hasPhoto && imagen.status === Image.Ready

                    Image {
                        id: imagen
                        anchors.fill: parent
                        asynchronous: true
                        fillMode: Image.PreserveAspectCrop
                        sourceSize: Qt.size(avatar.width, avatar.height)
                        source: avatar.hasPhoto ? "file:///var/lib/AccountsService/icons/" + encodeURIComponent(avatar.who.name) : ""
                    }
                }
            }

            // El nombre: un clic pasa a la persona siguiente.
            Boton {
                objectName: "usuario"
                anchors.horizontalCenter: parent.horizontalCenter
                flat: true
                size: 1.25
                text: view.st ? view.st.userLabel : ""
                icon: "unfold_more"
                iconAfter: true
                onClicked: view.st.nextUser()
            }

            // `#lf`: un candado, una forma por carácter y el botón de entrar. Tiembla con cada
            // intento fallido.
            Item {
                width: parent.width
                height: 3.4 * view.em

                transform: Translate {
                    id: corre
                }

                Rectangle {
                    anchors.fill: parent
                    radius: 1.7 * Math.min(1, Look.rk) * view.em
                    color: Look.s2
                    // `:focus-within`.
                    border.width: campo.activeFocus ? 2 : 0
                    border.color: Look.pri
                }

                Icono {
                    id: candado
                    anchors.left: parent.left
                    anchors.leftMargin: 1.2 * view.em
                    anchors.verticalCenter: parent.verticalCenter
                    name: "lock"
                }

                // `#lkeys`.
                Item {
                    objectName: "teclas"
                    anchors.left: candado.right
                    anchors.leftMargin: .7 * view.em
                    anchors.right: entrar.left
                    anchors.rightMargin: .7 * view.em
                    height: parent.height
                    clip: true

                    Row {
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: .25 * view.em

                        Repeater {
                            model: view.st ? view.st.shapes.length : 0

                            Pop {
                                required property int index

                                width: 1.5 * view.em
                                height: 1.5 * view.em
                                n: view.st.shapes[index]
                                color: Look[L.tone(index)]
                            }
                        }
                    }

                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        visible: !view.st || view.st.shapes.length === 0
                        text: Look.t("Contraseña")
                        color: Look.dim
                        textFormat: Text.PlainText
                        font.family: Look.family
                        font.pixelSize: Math.round(view.em)
                        font.weight: 600
                    }
                }

                Boton {
                    id: entrar
                    objectName: "entrar"
                    anchors.right: parent.right
                    anchors.rightMargin: .35 * view.em
                    anchors.verticalCenter: parent.verticalCenter
                    square: true
                    kind: "p"
                    icon: "arrow_forward"
                    onClicked: view.st.submit()
                }

                // `no`: de un lado a otro en 400 ms, cada tramo con `ease` de CSS.
                SequentialAnimation {
                    id: temblor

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
                    target: view.st

                    function onBadChanged() {
                        if (view.st.bad > 0 && !Look.still)
                            temblor.restart();
                    }
                }
            }

            Text {
                width: parent.width
                visible: text !== ""
                text: view.st ? view.st.msg : ""
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
                color: Look.dim
                textFormat: Text.PlainText
                font.family: Look.family
                font.pixelSize: Math.round(.86 * view.em)
            }
        }
    }

    // `.foot`: la sesión a la izquierda; el teclado y la energía a la derecha.
    Item {
        objectName: "pie"
        visible: view.card
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.margins: 1.2 * view.em
        anchors.bottomMargin: 1.2 * view.em - view.em * salida.value
        height: 2.75 * view.em
        opacity: view.st && view.st.leaving ? 0 : 1

        Behavior on opacity {
            NumberAnimation { duration: Look.still ? 0 : 300 }
        }

        Row {
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            spacing: .6 * view.em

            Icono {
                anchors.verticalCenter: parent.verticalCenter
                name: "desktop_windows"
            }

            Selector {
                anchors.verticalCenter: parent.verticalCenter
                options: view.st ? view.st.sessions.map(s => s.name) : []
                current: view.st ? view.st.session : ""
                overlay: capa
                onPicked: value => view.st.chooseSession(value)
            }
        }

        Row {
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            spacing: .6 * view.em

            Boton {
                visible: text !== ""
                interactive: false
                icon: "keyboard"
                text: G.layoutLabel(Look.layout)
            }

            Boton {
                objectName: "suspender"
                square: true
                icon: "bedtime"
                onClicked: view.st.power("suspend")
            }

            Boton {
                objectName: "reiniciar"
                square: true
                icon: "restart_alt"
                onClicked: view.st.power("reboot")
            }

            Boton {
                objectName: "apagar"
                square: true
                icon: "power_settings_new"
                onClicked: view.st.power("poweroff")
            }
        }
    }

    // Donde se abre la lista de sesiones, encima de todo.
    Item {
        id: capa
        anchors.fill: parent
    }

    // Encima de todo: el botón del medio no le llega a nada (el izquierdo pasa como siempre).
    MouseArea {
        objectName: "sinMedio"
        anchors.fill: parent
        acceptedButtons: Qt.MiddleButton
    }
}
