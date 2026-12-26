import QtQuick
import "../core"
import "../widgets"
import "../core/actualiz.js" as U
import "../core/paquetes.js" as Q

// El panel de las actualizaciones, como `upP`, `upConf` y `upRun` del prototipo: la lista de los
// repos oficiales y de AUR, cuándo se revisó, ↻ y «Actualizar todo»; antes de actualizar, el
// comando exacto y la contraseña de sudo; después, la salida embebida con la etapa y el avance. Lo
// que dura está en `Actualizaciones`: el panel se puede cerrar y la actualización sigue.
Column {
    id: root

    objectName: "actualizaciones"

    readonly property var th: Theme.of(root)
    readonly property real em: Config.em
    readonly property var c: Config.c
    // Icon.qml pide Qt ≥ 6.7: con un Qt más viejo (el de los tests) va sin íconos.
    readonly property bool iconos: Qt.createComponent("../bar/Icon.qml").status === Component.Ready

    // Lo asigna PanelItem.
    property var panel: null
    // 'list', 'conf' (Actualizar todo: el comando y la contraseña) o 'run' (la salida).
    property string vista: "list"
    // La última contraseña no era.
    property bool bad: false
    // La hora, para «Revisado hace …»: cambia cada 30 s.
    property real ahora: Date.now()

    readonly property var list: Actualizaciones.list
    readonly property int n: Actualizaciones.count
    readonly property var job: Actualizaciones.job
    readonly property var aur: U.aur(list, c)
    // La salida se ve: corre o terminó (no mientras prueba la contraseña).
    readonly property bool salida: job !== null && ["corriendo", "ok", "error"].indexOf(job.state) >= 0
    readonly property bool conAur: aur.length > 0 && Core.pkgHelper !== ""
    readonly property var comandos: U.commands(list, c, Core.pkgHelper)
    // Mientras corre, más ancho (como `DF.upd.w` del prototipo).
    readonly property real ancho: vista === "run" ? 34 : 0

    function irA(v) {
        vista = v;
        Qt.callLater(_foco);
    }

    // La contraseña sale del campo enseguida, siempre, y va directo al núcleo.
    function actualizar() {
        const pw = clave.text;
        clave.text = "";
        if (pw === "" || Core.pkgBusy)
            return;
        bad = false;
        Actualizaciones.run(pw);
    }

    function abrirAjustes() {
        Settings.open("modulos", Panels.shown.screen);
        Settings.jump = "mc-upd";
    }

    function reiniciar() {
        Panels.toggle("pow", Panels.shown.screen);
    }

    // El campo de la contraseña, o el panel (así Esc lo cierra).
    function _foco() {
        if (vista === "conf")
            clave.forceActiveFocus();
        else
            forceActiveFocus();
    }

    spacing: .7 * em

    // Llegó otra lista: «Revisado …» se cuenta desde ahora.
    onListChanged: ahora = Date.now()
    onSalidaChanged: {
        if (salida)
            irA("run");
    }

    Component.onCompleted: {
        if (Actualizaciones.running) {
            vista = Actualizaciones.job.state === "validando" ? "conf" : "run";
        } else if (Actualizaciones.wrongPending) {
            // La contraseña no era mientras no se veía: la tarjeta lo dice.
            vista = "conf";
            bad = true;
            Actualizaciones.wrongPending = false;
        }
        Qt.callLater(_foco);
    }

    Connections {
        target: Actualizaciones

        function onWrong() {
            root.bad = true;
            if (!Motion.still)
                sacudida.restart();
            root.irA("conf");
        }
    }

    Timer {
        interval: 30000
        repeat: true
        running: root.visible
        onTriggered: root.ahora = Date.now()
    }

    // ---------- la lista ----------

    Head {
        width: root.width
        visible: root.vista === "list"
        title: root.n === 1 ? I18n.t("1 actualización") : root.n > 0 ? I18n.t("{0} actualizaciones", root.n) : I18n.t("Actualizaciones")

        Btn {
            objectName: "ajustes-modulo"
            square: true
            icon: root.iconos ? "tune" : ""
            onClicked: root.abrirAjustes()
        }
    }

    // Todo al día (o recién actualizado).
    Column {
        width: root.width
        visible: root.vista === "list" && root.list !== null && root.n === 0
        topPadding: 1.4 * root.em
        bottomPadding: 1.4 * root.em
        spacing: .4 * root.em

        Ico {
            anchors.horizontalCenter: parent.horizontalCenter
            text: "check_circle"
            size: 2.4
            color: root.th.pri
        }

        Label {
            objectName: "al-dia"
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            text: I18n.t("Está todo al día")
            weight: 700
        }

        Label {
            objectName: "al-dia-nota"
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
            text: root.job && root.job.state === "ok"
                ? I18n.t("Se actualizaron {0} paquetes", root.job.n) + (root.job.reboot ? I18n.t(". Conviene reiniciar: se actualizó el kernel") : "")
                : I18n.t("No hay paquetes para actualizar")
            size: .86
            dim: true
        }

        Btn {
            objectName: "reiniciar"
            anchors.horizontalCenter: parent.horizontalCenter
            visible: root.job !== null && root.job.state === "ok" && root.job.reboot
            kind: "t"
            icon: root.iconos ? "restart_alt" : ""
            text: I18n.t("Reiniciar")
            onClicked: root.reiniciar()
        }
    }

    // Cuándo se revisó y cuándo toca, y ↻.
    Item {
        width: root.width
        height: Math.max(revisado.implicitHeight, revisar.height)
        visible: root.vista === "list"

        Ico {
            id: reloj
            anchors.verticalCenter: parent.verticalCenter
            text: "schedule"
            size: 1.1
            color: root.th.dim
        }

        Label {
            id: revisado
            objectName: "revisado"
            x: reloj.width + .5 * root.em
            width: revisar.x - x - .5 * root.em
            anchors.verticalCenter: parent.verticalCenter
            text: Actualizaciones.checking ? I18n.t("Buscando actualizaciones…") : U.checkedText(root.list, root.ahora, I18n.t)
            size: .86
            dim: true
            wrapMode: Text.Wrap
        }

        Btn {
            id: revisar
            objectName: "revisar"
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            implicitHeight: 2.4 * root.em
            square: true
            icon: root.iconos && !Actualizaciones.checking ? "refresh" : ""
            enabled: !Actualizaciones.checking
            onClicked: Actualizaciones.check()

            Puntos {
                anchors.centerIn: parent
                visible: Actualizaciones.checking
            }
        }
    }

    // Lo que dijo el núcleo si no pudo revisar (sin pacman-contrib, sin red…).
    Label {
        objectName: "error-revisar"
        width: root.width
        visible: root.vista === "list" && root.list !== null && root.list.error !== ""
        text: root.list ? I18n.msg(root.list.error) : ""
        color: root.th.err
        size: .86
        wrapMode: Text.Wrap
        textFormat: Text.PlainText
    }

    Label {
        objectName: "aur-afuera"
        width: root.width
        visible: root.vista === "list" && root.n === 0 && root.list !== null && root.c.incAur !== "si" && root.list.aur.length > 0
        text: root.list ? I18n.t("AUR tiene {0} pendientes, pero no se incluye: lo cambiás en Ajustes del módulo.", root.list.aur.length) : ""
        size: .86
        dim: true
        wrapMode: Text.Wrap
    }

    // La lista, como `.upl`: se desplaza si no entra.
    Flickable {
        id: lista
        width: root.width
        height: Math.min(19 * root.em, filas.implicitHeight)
        visible: root.vista === "list" && root.n > 0
        contentHeight: filas.implicitHeight
        boundsBehavior: Flickable.StopAtBounds
        clip: true

        Column {
            id: filas
            width: lista.width
            spacing: .1 * root.em

            Titulo {
                width: filas.width
                icono: "verified"
                texto: I18n.t("Repos oficiales") + " · " + (root.list ? root.list.repo.length : 0)
            }

            Repeater {
                model: root.list ? root.list.repo : []

                Fila {
                    required property var modelData

                    width: filas.width
                    pkg: modelData
                }
            }

            Label {
                visible: root.list !== null && root.list.repo.length === 0
                leftPadding: .6 * root.em
                bottomPadding: .5 * root.em
                text: I18n.t("Nada en core, extra ni multilib.")
                size: .86
                dim: true
            }

            Titulo {
                width: filas.width
                visible: root.c.incAur === "si"
                icono: "groups"
                texto: "AUR · " + root.aur.length
            }

            Repeater {
                model: root.aur

                Fila {
                    required property var modelData

                    width: filas.width
                    pkg: modelData
                }
            }

            Label {
                visible: root.c.incAur === "si" && root.aur.length === 0
                leftPadding: .6 * root.em
                bottomPadding: .5 * root.em
                text: I18n.t("Nada en AUR.")
                size: .86
                dim: true
            }
        }
    }

    Item {
        width: root.width
        height: todo.height
        visible: root.vista === "list" && root.n > 0

        Label {
            objectName: "para-bajar"
            width: todo.x - .6 * root.em
            anchors.verticalCenter: parent.verticalCenter
            text: U.downloadText(root.list, root.c, I18n.t)
            size: .86
            dim: true
            wrapMode: Text.Wrap
        }

        Btn {
            id: todo
            objectName: "actualizar-todo"
            anchors.right: parent.right
            kind: "p"
            icon: root.iconos ? "system_update_alt" : ""
            text: I18n.t("Actualizar todo")
            enabled: !Core.pkgBusy
            opacity: enabled ? 1 : .5
            onClicked: {
                root.bad = false;
                root.irA("conf");
            }
        }
    }

    Label {
        objectName: "otra-corre"
        width: root.width
        visible: root.vista === "list" && root.n > 0 && Core.pkgBusy && !Actualizaciones.running
        text: I18n.t("Ya hay una instalación en curso.")
        size: .86
        dim: true
    }

    // ---------- Actualizar todo ----------

    Head {
        width: root.width
        visible: root.vista === "conf"
        title: I18n.t("Actualizar todo")
    }

    Rectangle {
        objectName: "up-tarjeta"
        width: root.width
        height: tarjeta.implicitHeight + 1.2 * root.em
        visible: root.vista === "conf"
        radius: 1.3 * root.em * Config.c.redondez / 100
        color: root.th.s1

        IconCircle {
            id: tarjetaIco
            x: .7 * root.em
            anchors.verticalCenter: parent.verticalCenter
            icon: root.iconos ? "system_update_alt" : ""
        }

        Column {
            id: tarjeta
            x: tarjetaIco.x + tarjetaIco.width + .8 * root.em
            width: parent.width - x - .8 * root.em
            anchors.verticalCenter: parent.verticalCenter
            spacing: .2 * root.em

            Label {
                text: I18n.t("{0} paquetes", root.n)
                weight: 700
            }

            Label {
                objectName: "up-resumen"
                width: parent.width
                text: root.list ? U.summary(root.list, root.c, I18n.t) : ""
                size: .86
                dim: true
                wrapMode: Text.Wrap
            }
        }
    }

    // Con AUR: --noconfirm compila sin mostrar el PKGBUILD.
    Rectangle {
        width: root.width
        height: avisoAur.implicitHeight + 1.2 * root.em
        visible: root.vista === "conf" && root.conAur
        radius: root.em * Config.c.redondez / 100
        color: Qt.rgba(root.th.ter.r, root.th.ter.g, root.th.ter.b, .16)

        Label {
            id: avisoAur
            objectName: "up-aviso-aur"
            x: .8 * root.em
            y: .6 * root.em
            width: parent.width - 1.6 * root.em
            text: I18n.t("Con --noconfirm los paquetes de AUR se compilan sin mostrarte qué cambió en su PKGBUILD. Si alguno cambió de mantenedor, miralo antes en Paquetes.")
            size: .9
            wrapMode: Text.Wrap
        }
    }

    // El comando exacto.
    Caja {
        width: root.width
        visible: root.vista === "conf"

        Mono {
            objectName: "up-comando"
            width: root.width - 1.8 * root.em
            text: root.comandos.join("\n")
            size: .88
            wrapMode: Text.WrapAnywhere
        }
    }

    Row {
        id: filaClave
        width: root.width
        visible: root.vista === "conf"
        spacing: .5 * root.em

        Field {
            id: clave
            objectName: "up-clave"
            width: filaClave.width - actualizarBtn.width - filaClave.spacing
            h: 3
            password: true
            bad: root.bad
            icon: root.iconos ? "lock" : ""
            placeholder: I18n.t("Contraseña de sudo")
            onAccepted: root.actualizar()
            // Esc vuelve a la lista.
            Keys.onEscapePressed: root.irA("list")
            // No queda nada escrito al esconderse.
            onVisibleChanged: if (!visible) text = ""
            transform: Translate {
                id: corrida
            }
        }

        Btn {
            id: actualizarBtn
            objectName: "up-actualizar"
            kind: "p"
            implicitHeight: 3 * root.em
            icon: root.iconos ? "system_update_alt" : ""
            text: I18n.t("Actualizar")
            enabled: !Core.pkgBusy
            opacity: enabled ? 1 : .5
            onClicked: root.actualizar()
        }
    }

    // Se sacude como la de Paquetes.
    SequentialAnimation {
        id: sacudida
        NumberAnimation { target: corrida; property: "x"; to: -6; duration: 88 }
        NumberAnimation { target: corrida; property: "x"; to: 5; duration: 87 }
        NumberAnimation { target: corrida; property: "x"; to: -3; duration: 88 }
        NumberAnimation { target: corrida; property: "x"; to: 0; duration: 87 }
    }

    Row {
        width: root.width
        visible: root.vista === "conf"
        spacing: .3 * root.em

        Label {
            id: mal
            objectName: "up-mal"
            visible: root.bad && !Actualizaciones.running
            text: I18n.t("Contraseña incorrecta.")
            color: root.th.err
            size: .86
            weight: 700
        }

        Label {
            objectName: "up-nota"
            width: parent.width - (mal.visible ? mal.width + parent.spacing : 0)
            text: Actualizaciones.running ? I18n.t("Probando la contraseña…")
                : Core.pkgBusy ? I18n.t("Ya hay una instalación en curso.")
                : root.conAur ? I18n.t("La contraseña se le pasa a sudo durante esta actualización, también cuando {0} la pide: no se guarda ni queda en ningún registro.", Core.pkgHelper)
                : I18n.t("La contraseña se le pasa a sudo durante esta actualización: no se guarda ni queda en ningún registro.")
            size: .86
            dim: true
            wrapMode: Text.Wrap
        }
    }

    Btn {
        objectName: "up-volver"
        visible: root.vista === "conf"
        icon: root.iconos ? "arrow_back" : ""
        text: I18n.t("Volver")
        onClicked: root.irA("list")
    }

    // ---------- la salida ----------

    Item {
        width: root.width
        height: Math.max(estado.implicitHeight, 1.5 * root.em)
        visible: root.vista === "run" && root.job !== null

        Row {
            anchors.verticalCenter: parent.verticalCenter
            spacing: .6 * root.em

            Puntos {
                anchors.verticalCenter: parent.verticalCenter
                visible: root.job !== null && Actualizaciones.running
            }

            Ico {
                anchors.verticalCenter: parent.verticalCenter
                visible: root.job !== null && !Actualizaciones.running
                text: root.job && root.job.state === "error" ? "error" : "check_circle"
                color: root.job && root.job.state === "error" ? root.th.err : root.th.pri
            }

            Label {
                id: estado
                objectName: "up-estado"
                anchors.verticalCenter: parent.verticalCenter
                text: !root.job ? "" : root.job.state === "ok" ? I18n.t("Sistema actualizado")
                    : root.job.state === "error" ? I18n.t("No se pudo actualizar") : Q.phaseText(root.job.phase, I18n.t)
                weight: 650
                color: root.job && root.job.state === "error" ? root.th.err : root.th.on
            }
        }

        Mono {
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            text: root.job ? I18n.t("{0} paquetes", root.job.n) : ""
            size: .86
            color: root.th.dim
        }
    }

    Salida {
        width: root.width
        visible: root.vista === "run" && root.job !== null
        prefijo: "up"
        pct: root.job ? root.job.pct : 0
        model: Actualizaciones.out
    }

    Label {
        objectName: "up-sigue"
        width: root.width
        visible: root.vista === "run" && Actualizaciones.running
        text: I18n.t("Podés cerrar el panel: la actualización sigue y te avisa cuando termina.")
        size: .86
        dim: true
        wrapMode: Text.Wrap
    }

    Aviso {
        width: root.width
        visible: root.vista === "run" && root.job !== null && !Actualizaciones.running
        icono: root.job && root.job.state === "error" ? "error" : "check_circle"
        hecho: root.job !== null && root.job.state === "ok"
        nombre: root.job && root.job.state === "error" ? "up-fallo" : "up-listo"
        texto: !root.job ? "" : root.job.state === "error" ? I18n.msg(root.job.error) || I18n.t("Falló la actualización")
            : I18n.t("Listo: {0} paquetes actualizados", root.job.n)

        Btn {
            objectName: "up-ver"
            text: root.job && root.job.state === "error" ? I18n.t("Volver") : I18n.t("Ver estado")
            onClicked: root.irA("list")
        }
    }

    Aviso {
        width: root.width
        // También si falló después de actualizar el kernel (lo de AUR).
        visible: root.vista === "run" && root.job !== null && !Actualizaciones.running && root.job.reboot
        icono: "restart_alt"
        nombre: "up-reiniciar"
        texto: I18n.t("Conviene reiniciar: se actualizó el kernel")

        Btn {
            objectName: "up-reiniciar-btn"
            kind: "t"
            text: I18n.t("Reiniciar")
            onClicked: root.reiniciar()
        }
    }

    // ---------- piezas ----------
    // Los componentes en línea no ven los id de afuera: usan Theme y Config.

    // Un ícono, cargado aparte (Icon.qml pide Qt ≥ 6.7); sin él, nada. `size` va en em.
    component Ico: Loader {
        id: ico

        property string text: ""
        property real size: 1.2
        property color color: Theme.of(ico).on

        active: Qt.createComponent("../bar/Icon.qml").status === Component.Ready && text !== ""
        visible: active
        source: "../bar/Icon.qml"
        onLoaded: {
            item.text = Qt.binding(() => ico.text);
            item.size = Qt.binding(() => ico.size * Config.em);
            item.color = Qt.binding(() => ico.color);
        }
    }

    // El título de un grupo, como `.pkh`.
    component Titulo: Row {
        id: titulo

        property string icono
        property string texto

        leftPadding: .6 * Config.em
        topPadding: .55 * Config.em
        bottomPadding: .3 * Config.em
        spacing: .5 * Config.em

        Ico {
            anchors.verticalCenter: parent.verticalCenter
            text: titulo.icono
            size: 1.1
            color: Theme.of(titulo).dim
        }

        Label {
            objectName: "up-titulo"
            anchors.verticalCenter: parent.verticalCenter
            text: titulo.texto
            size: .86
            weight: 650
            dim: true
        }
    }

    // Un paquete, como `.upr`: el nombre (con «kernel»), `viejo → nuevo` y el repo.
    component Fila: Item {
        id: fila

        readonly property var th: Theme.of(fila)
        readonly property real em: Config.em
        property var pkg

        objectName: "up-fila"
        height: Math.max(2.4 * em, nombre.implicitHeight + .5 * em)

        Rectangle {
            anchors.fill: parent
            radius: .9 * fila.em * Config.c.redondez / 100
            color: Qt.rgba(fila.th.s1.r, fila.th.s1.g, fila.th.s1.b, area.containsMouse ? 1 : 0)
        }

        Row {
            x: .6 * fila.em
            width: versiones.x - x - .7 * fila.em
            anchors.verticalCenter: parent.verticalCenter
            spacing: .4 * fila.em

            Label {
                id: nombre
                objectName: "up-nombre"
                width: Math.min(implicitWidth, parent.width - (chip.visible ? chip.width + parent.spacing : 0))
                anchors.verticalCenter: parent.verticalCenter
                text: fila.pkg.name
                weight: 600
                elide: Text.ElideRight
                textFormat: Text.PlainText
            }

            Rectangle {
                id: chip
                objectName: "kernel"
                anchors.verticalCenter: parent.verticalCenter
                visible: U.kernel(fila.pkg.name)
                width: kn.implicitWidth + .9 * fila.em
                height: kn.implicitHeight + .1 * fila.em
                radius: .5 * fila.em
                color: fila.th.pric

                Label {
                    id: kn
                    anchors.centerIn: parent
                    text: "kernel"
                    size: .72
                    weight: 750
                    color: fila.th.onpric
                }
            }
        }

        Row {
            id: versiones
            anchors.right: repo.left
            anchors.rightMargin: .7 * fila.em
            anchors.verticalCenter: parent.verticalCenter
            spacing: .3 * fila.em

            Mono {
                objectName: "up-version"
                text: fila.pkg.old + " →"
                size: .78
                color: fila.th.dim
            }

            Mono {
                text: fila.pkg.new
                size: .78
                color: fila.th.pri
                font.weight: 650
            }
        }

        Repo {
            id: repo
            anchors.right: parent.right
            anchors.rightMargin: .6 * fila.em
            anchors.verticalCenter: parent.verticalCenter
            repo: fila.pkg.repo
            sel: false
        }

        MouseArea {
            id: area
            anchors.fill: parent
            hoverEnabled: true
        }
    }
}
