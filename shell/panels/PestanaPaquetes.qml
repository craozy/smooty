import QtQuick
import Quickshell
import "../core"
import "../widgets"
import "tools.js" as T
import "../core/paquetes.js" as Q

// La pestaña Paquetes del lanzador, como `pkBody`, `pkView` y `pkRun` del prototipo: buscar
// (primero los repos oficiales, después AUR), la tarjeta del paquete con el comando exacto y la
// contraseña de sudo, y la salida de la instalación. Lo que dura (la búsqueda y la instalación) está
// en `Paquetes`: el lanzador se puede cerrar y volver a abrir.
Column {
    id: pp

    objectName: "paquetes"

    readonly property var th: Theme.of(pp)
    readonly property real em: Config.em
    readonly property bool iconos: Ia.iconos

    // El paquete elegido, o null mientras se busca.
    property var item: null
    // La fila elegida con el teclado.
    property int sel: 0
    // La última contraseña no era.
    property bool bad: false
    // Se ve el PKGBUILD (AUR).
    property bool verPkgb: false
    // Se llegó pidiendo una búsqueda («instalar btop»): se ve aunque haya una instalación en curso.
    property bool buscar: false
    readonly property bool sacudiendo: sacudida.running

    readonly property var search: Paquetes.search
    readonly property var hits: Paquetes.hits
    readonly property int current: Math.min(sel, Math.max(0, hits.length - 1))
    readonly property var job: Paquetes.job
    // La instalación es la del paquete elegido.
    readonly property bool suyo: item !== null && job !== null && job.item.name === item.name
    // Se muestra la salida: corre o ya terminó.
    readonly property bool salida: suyo && ["corriendo", "ok", "error"].indexOf(job.state) >= 0
    // Corre la instalación de otro paquete: este no se puede instalar todavía.
    readonly property bool otraCorre: Paquetes.running && !suyo
    readonly property bool aur: item !== null && item.repo === "aur"
    readonly property string comando: item ? Q.command(item, Paquetes.helper) : ""
    // Se pide la contraseña: elegido, sin instalar y con un comando (en AUR hace falta paru o yay).
    readonly property bool pideClave: item !== null && !salida && !item.installed && comando !== ""
    // La app del paquete instalado, si el lanzador la conoce.
    readonly property var appInstalada: item && item.installed ? DesktopEntries.byId(item.name) : null

    // Abrir la app `id` (o, si el lanzador todavía no la conoce, el .desktop de `desktop`).
    signal abrir(string id, string desktop)

    function move(dir) {
        sel = T.step(current, hits.length, dir);
    }

    function elegir(i) {
        const h = hits[i];
        if (!h)
            return;
        item = h;
        bad = false;
        verPkgb = false;
        _foco();
    }

    function volver() {
        item = null;
        bad = false;
        _foco();
    }

    // Después de una instalación: se deja de mostrar y se busca de nuevo (cambió lo instalado).
    function otro() {
        Paquetes.dismiss();
        volver();
        if (Paquetes.query.trim() !== "")
            Paquetes.find(Paquetes.query);
    }

    // La contraseña sale del campo enseguida, siempre, y va directo al núcleo.
    function instalar() {
        const pw = clave.text;
        clave.text = "";
        if (pw === "" || !item || Paquetes.running)
            return;
        bad = false;
        Paquetes.install(item, pw);
    }

    // El campo que corresponde; sin campo (la salida, ya instalado), la pestaña misma, para que
    // Tab y Esc sigan llegando al lanzador. Sin `pideClave`: desde `onSalidaChanged` todavía no se
    // actualizó.
    function _foco() {
        if (!item)
            pq.forceActiveFocus();
        else if (!salida && !item.installed && comando !== "")
            clave.forceActiveFocus();
        else
            forceActiveFocus();
    }

    spacing: .7 * em
    // Al pasar a la salida, el campo de la contraseña se esconde.
    onSalidaChanged: _foco()
    // Esc vuelve a la búsqueda desde lo que no tiene campo (ya instalado, AUR sin ayudante, la
    // salida terminada). Mientras instala, o en la búsqueda, cierra el lanzador.
    Keys.onEscapePressed: event => {
        if (!item || (salida && job.state === "corriendo"))
            event.accepted = false;
        else if (salida)
            otro();
        else
            volver();
    }

    Component.onCompleted: {
        Paquetes.vistas++;
        // paru o yay se pueden haber instalado por fuera.
        Core.pkgHelperCheck();
        if (Paquetes.wrongItem) {
            // La contraseña no era mientras no se veía: la tarjeta lo dice.
            item = Paquetes.wrongItem;
            bad = true;
            Paquetes.wrongItem = null;
        } else if (Paquetes.running && !buscar) {
            // Con una instalación en curso se ve su salida.
            item = Paquetes.job.item;
        }
        pq.text = Paquetes.query;
        if (!item && Paquetes.query.trim() !== "")
            Paquetes.find(Paquetes.query);
        _foco();
    }

    Component.onDestruction: Paquetes.vistas--

    Connections {
        target: Paquetes

        function onWrong() {
            pp.bad = true;
            if (!Motion.still)
                sacudida.restart();
            pp._foco();
        }
    }

    // ---------- buscar ----------

    Field {
        id: pq
        objectName: "pq"
        width: pp.width
        visible: pp.item === null
        icon: pp.iconos ? "package_2" : ""
        placeholder: I18n.t("Buscar paquetes para instalar")
        onTextChanged: {
            pp.sel = 0;
            if (text !== Paquetes.query)
                Paquetes.find(text);
        }
        onAccepted: pp.elegir(pp.current)
        Keys.onUpPressed: pp.move(-1)
        Keys.onDownPressed: pp.move(1)
    }

    // Sin texto: qué hace y unas sugerencias.
    Column {
        width: pp.width
        visible: pp.item === null && Paquetes.query.trim() === ""
        spacing: .6 * pp.em

        Label {
            objectName: "pk-vacio"
            x: pp.em
            width: pp.width - 2 * pp.em
            topPadding: 1.2 * pp.em
            text: I18n.t("Buscá un paquete: primero en los repos oficiales y después en AUR.")
            dim: true
            wrapMode: Text.Wrap
            horizontalAlignment: Text.AlignHCenter
        }

        Flow {
            x: .3 * pp.em
            width: pp.width - .6 * pp.em
            spacing: .4 * pp.em

            Repeater {
                model: Q.HINTS

                Rectangle {
                    id: pista

                    required property string modelData
                    readonly property string text: modelData

                    objectName: "pk-pista"
                    width: pistaTexto.implicitWidth + 1.6 * pp.em
                    height: pistaTexto.implicitHeight + .7 * pp.em
                    radius: pp.em
                    color: tocar.containsMouse ? pp.th.s3 : pp.th.s2

                    Text {
                        id: pistaTexto
                        anchors.centerIn: parent
                        text: pista.text
                        color: pp.th.on
                        font.family: "monospace"
                        font.pixelSize: Math.round(.85 * pp.em)
                        font.weight: 600
                    }

                    MouseArea {
                        id: tocar
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            pq.text = pista.text;
                            pq.forceActiveFocus();
                        }
                    }
                }
            }
        }
    }

    // Los resultados: los oficiales y después AUR, cada grupo con su título.
    Column {
        width: pp.width
        visible: pp.item === null && Paquetes.query.trim() !== ""
        spacing: .2 * pp.em

        Titulo {
            width: pp.width
            origen: "repo"
            icono: "verified"
            texto: I18n.t("Repos oficiales")
            grupo: pp.search.repo
            buscando: !pp.search.repo && Q.pending(pp.search, "repo")
        }

        Repeater {
            model: pp.search.repo ? pp.search.repo.items : []

            Fila {
                required property var modelData
                required property int index

                width: pp.width
                pkg: modelData
                selected: index === pp.current
                onClicked: pp.elegir(index)
            }
        }

        Nada {
            width: pp.width
            origen: "repo"
            grupo: pp.search.repo
            vacio: I18n.t("Nada en core, extra ni multilib.")
        }

        Titulo {
            width: pp.width
            origen: "aur"
            icono: "groups"
            texto: "AUR"
            grupo: pp.search.aur
            buscando: Q.pending(pp.search, "aur")
        }

        Repeater {
            model: pp.search.aur ? pp.search.aur.items : []

            Fila {
                required property var modelData
                required property int index

                readonly property int n: (pp.search.repo ? pp.search.repo.items.length : 0) + index

                width: pp.width
                pkg: modelData
                selected: n === pp.current
                onClicked: pp.elegir(n)
            }
        }

        Nada {
            width: pp.width
            origen: "aur"
            grupo: pp.search.aur
            vacio: I18n.t("Nada en AUR.")
        }
    }

    // ---------- el paquete elegido ----------

    Rectangle {
        objectName: "pk-tarjeta"
        width: pp.width
        height: tarjeta.implicitHeight + 1.2 * pp.em
        visible: pp.item !== null && !pp.salida
        radius: 1.3 * pp.em * Config.c.redondez / 100
        color: pp.th.s1

        IconCircle {
            id: tarjetaIco
            x: .7 * pp.em
            anchors.verticalCenter: parent.verticalCenter
            icon: pp.iconos && pp.item ? (pp.aur ? "deployed_code" : "package_2") : ""
        }

        Column {
            id: tarjeta
            x: tarjetaIco.x + tarjetaIco.width + .8 * pp.em
            width: repoTarjeta.x - x - .8 * pp.em
            anchors.verticalCenter: parent.verticalCenter
            spacing: .2 * pp.em

            Row {
                width: parent.width
                spacing: .5 * pp.em

                Label {
                    id: nombre
                    objectName: "pk-nombre"
                    width: Math.min(implicitWidth, parent.width - version.implicitWidth - parent.spacing)
                    text: pp.item ? pp.item.name : ""
                    weight: 700
                    elide: Text.ElideRight
                    textFormat: Text.PlainText
                }

                Mono {
                    id: version
                    anchors.baseline: nombre.baseline
                    text: pp.item ? pp.item.version : ""
                    size: .8
                    opacity: .75
                }
            }

            Label {
                width: parent.width
                text: pp.item ? pp.item.desc + (Q.meta(pp.item, I18n.t) ? " · " + Q.meta(pp.item, I18n.t) : "") : ""
                size: .86
                dim: true
                wrapMode: Text.Wrap
                textFormat: Text.PlainText
            }
        }

        Repo {
            id: repoTarjeta
            anchors.right: parent.right
            anchors.rightMargin: .7 * pp.em
            anchors.verticalCenter: parent.verticalCenter
            repo: pp.item ? pp.item.repo : ""
            sel: false
        }
    }

    // Ya instalado: Abrir (si tiene app) y Volver.
    Aviso {
        width: pp.width
        visible: pp.item !== null && !pp.salida && pp.item.installed
        icono: "check_circle"
        hecho: true
        nombre: "pk-ya"
        texto: I18n.t("Ya está instalado")

        Btn {
            objectName: "pk-abrir"
            visible: pp.appInstalada !== null
            kind: "t"
            text: I18n.t("Abrir")
            onClicked: pp.abrir(pp.item.name, "")
        }
    }

    // AUR: lo sube la comunidad; el PKGBUILD se puede ver antes.
    Rectangle {
        width: pp.width
        height: avisoAur.height + 1.2 * pp.em
        visible: pp.item !== null && !pp.salida && !pp.item.installed && pp.aur
        radius: pp.em * Config.c.redondez / 100
        color: Qt.rgba(pp.th.ter.r, pp.th.ter.g, pp.th.ter.b, .16)

        Column {
            id: avisoAur
            x: .8 * pp.em
            y: .6 * pp.em
            width: parent.width - 1.6 * pp.em
            spacing: .4 * pp.em

            Label {
                objectName: "pk-aviso-aur"
                width: parent.width
                text: I18n.t("Los paquetes de AUR los sube la comunidad, y su PKGBUILD puede hacer cualquier cosa en tu equipo, incluso usar tu contraseña. Con --noconfirm se compila sin mostrártelo: miralo antes si no conocés el paquete.")
                size: .9
                wrapMode: Text.Wrap
            }

            Btn {
                objectName: "pk-ver-pkgbuild"
                kind: "t"
                text: pp.verPkgb ? I18n.t("Ocultar PKGBUILD") : I18n.t("Ver PKGBUILD")
                implicitHeight: 2.2 * pp.em
                onClicked: {
                    pp.verPkgb = !pp.verPkgb;
                    if (pp.verPkgb)
                        Paquetes.askPkgbuild(pp.item.name);
                }
            }
        }
    }

    Caja {
        width: pp.width
        visible: pp.item !== null && !pp.salida && pp.verPkgb && pp.aur && !pp.item.installed
        alto: 9

        Mono {
            objectName: "pk-pkgbuild"
            readonly property var p: Paquetes.pkgbuild
            text: !pp.item || p.name !== pp.item.name || p.busy ? I18n.t("Bajando el PKGBUILD…") : p.error ? I18n.msg(p.error) : p.text
            size: .78
        }
    }

    // Sin paru ni yay, AUR se ve pero no se instala.
    Aviso {
        width: pp.width
        visible: pp.item !== null && !pp.salida && !pp.item.installed && pp.aur && Paquetes.helper === ""
        icono: "error"
        nombre: "pk-sin-ayudante"
        texto: I18n.t("Para AUR hace falta paru o yay.")
    }

    // El comando exacto que se va a correr.
    Caja {
        width: pp.width
        visible: pp.pideClave

        Mono {
            objectName: "pk-comando"
            width: pp.width - 1.8 * pp.em
            text: pp.comando
            size: .88
            wrapMode: Text.WrapAnywhere
        }
    }

    Row {
        id: filaClave
        width: pp.width
        visible: pp.pideClave
        spacing: .5 * pp.em

        Field {
            id: clave
            objectName: "pk-clave"
            width: filaClave.width - instalarBtn.width - filaClave.spacing
            h: 3
            password: true
            bad: pp.bad
            icon: pp.iconos ? "lock" : ""
            placeholder: I18n.t("Contraseña de sudo")
            onAccepted: pp.instalar()
            // Esc vuelve a la búsqueda.
            Keys.onEscapePressed: pp.volver()
            // No queda nada escrito al esconderse.
            onVisibleChanged: if (!visible) text = ""
            transform: Translate {
                id: corrida
            }
        }

        Btn {
            id: instalarBtn
            objectName: "pk-instalar"
            kind: "p"
            implicitHeight: 3 * pp.em
            icon: pp.iconos ? "download" : ""
            text: I18n.t("Instalar")
            enabled: !Paquetes.running
            opacity: enabled ? 1 : .5
            onClicked: pp.instalar()
        }
    }

    // Se sacude como `pksh` del prototipo.
    SequentialAnimation {
        id: sacudida
        NumberAnimation { target: corrida; property: "x"; to: -6; duration: 88 }
        NumberAnimation { target: corrida; property: "x"; to: 5; duration: 87 }
        NumberAnimation { target: corrida; property: "x"; to: -3; duration: 88 }
        NumberAnimation { target: corrida; property: "x"; to: 0; duration: 87 }
    }

    Row {
        width: pp.width
        visible: filaClave.visible
        spacing: .3 * pp.em

        Label {
            id: mal
            objectName: "pk-mal"
            visible: pp.bad && !pp.suyo
            text: I18n.t("Contraseña incorrecta.")
            color: pp.th.err
            size: .86
            weight: 700
        }

        Label {
            objectName: "pk-nota"
            width: parent.width - (mal.visible ? mal.width + parent.spacing : 0)
            text: pp.suyo ? I18n.t("Probando la contraseña…") : pp.otraCorre ? I18n.t("Ya hay una instalación en curso.")
                : pp.aur ? I18n.t("La contraseña se le pasa a sudo durante esta instalación, también cuando paru o yay lo llaman: no se guarda ni queda en ningún registro.")
                : I18n.t("La contraseña solo se le pasa a sudo esta vez: no se guarda ni queda en ningún registro.")
            size: .86
            dim: true
            wrapMode: Text.Wrap
        }
    }

    Btn {
        objectName: "pk-volver"
        visible: pp.item !== null && !pp.salida
        icon: pp.iconos ? "arrow_back" : ""
        text: I18n.t("Volver")
        onClicked: pp.volver()
    }

    // ---------- la instalación ----------

    Item {
        width: pp.width
        height: Math.max(estado.implicitHeight, 1.5 * pp.em)
        visible: pp.salida

        Row {
            anchors.verticalCenter: parent.verticalCenter
            spacing: .6 * pp.em

            Puntos {
                anchors.verticalCenter: parent.verticalCenter
                visible: pp.salida && pp.job.state === "corriendo"
            }

            Label {
                id: estado
                objectName: "pk-estado"
                anchors.verticalCenter: parent.verticalCenter
                text: !pp.salida ? "" : pp.job.state === "ok" ? I18n.t("{0} quedó instalado", pp.job.item.name)
                    : pp.job.state === "error" ? I18n.t("No se pudo instalar") : Q.phaseText(pp.job.phase, I18n.t)
                weight: 650
                color: pp.salida && pp.job.state === "error" ? pp.th.err : pp.th.on
            }
        }

        Mono {
            objectName: "pk-nombre-salida"
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            text: pp.salida ? pp.job.item.name : ""
            size: .86
            color: pp.th.dim
        }
    }

    Rectangle {
        id: barra

        readonly property real pct: pp.salida ? pp.job.pct : 0

        objectName: "pk-barra"
        width: pp.width
        height: .4 * pp.em
        visible: pp.salida
        radius: height / 2
        color: pp.th.s2
        clip: true

        Rectangle {
            width: parent.width * barra.pct / 100
            height: parent.height
            radius: parent.radius
            color: pp.th.pri

            Behavior on width {
                NumberAnimation { duration: Motion.still ? 0 : 300 }
            }
        }
    }

    Rectangle {
        width: pp.width
        height: 13.5 * pp.em
        visible: pp.salida
        radius: pp.em * Config.c.redondez / 100
        color: pp.th.surface

        ListView {
            id: lista

            // Se va al final con cada línea, salvo que la persona haya subido (con la rueda o
            // arrastrando): vuelve a seguir cuando baja hasta el final.
            property bool sigue: true

            objectName: "pk-salida"
            x: .9 * pp.em
            y: .7 * pp.em
            width: parent.width - 1.8 * pp.em
            height: parent.height - 1.4 * pp.em
            clip: true
            model: Paquetes.out
            boundsBehavior: Flickable.StopAtBounds

            function alFinal() {
                if (sigue)
                    positionViewAtEnd();
            }

            onMovementStarted: sigue = false
            onMovementEnded: sigue = contentY + height >= contentHeight + originY - 8
            onCountChanged: Qt.callLater(alFinal)
            onVisibleChanged: {
                if (visible) {
                    sigue = true;
                    Qt.callLater(alFinal);
                }
            }
            Component.onCompleted: Qt.callLater(alFinal)

            delegate: Mono {
                required property string line
                required property string kind

                objectName: "pk-linea"
                width: lista.width
                text: line
                size: .8
                wrapMode: Text.WrapAnywhere
                color: kind === "b" ? pp.th.pri : kind === "i" ? pp.th.dim : pp.th.on
                font.weight: kind === "b" ? 700 : 500
            }
        }
    }

    Label {
        objectName: "pk-sigue"
        width: pp.width
        visible: pp.salida && pp.job.state === "corriendo"
        text: I18n.t("Podés cerrar el lanzador: la instalación sigue y te avisa cuando termina.")
        size: .86
        dim: true
        wrapMode: Text.Wrap
    }

    // Terminó: Abrir la app (si trae) y Buscar otro; o por qué falló.
    Aviso {
        width: pp.width
        visible: pp.salida && pp.job.state !== "corriendo"
        icono: pp.salida && pp.job.state === "error" ? "error" : "check_circle"
        hecho: pp.salida && pp.job.state === "ok"
        nombre: pp.salida && pp.job.state === "error" ? "pk-fallo" : "pk-listo"
        texto: !pp.salida ? "" : pp.job.state === "error" ? I18n.msg(pp.job.error) || I18n.t("Falló la instalación")
            : pp.job.apps.length ? I18n.t("Listo: ya está en Apps") : I18n.t("Listo")

        Btn {
            objectName: "pk-abrir"
            visible: pp.salida && pp.job.state === "ok" && pp.job.apps.length > 0
            kind: "p"
            text: I18n.t("Abrir")
            onClicked: pp.abrir(Q.desktopId(pp.job.apps[0].desktop), pp.job.apps[0].desktop)
        }

        Btn {
            objectName: "pk-otro"
            text: pp.salida && pp.job.state === "error" ? I18n.t("Volver") : I18n.t("Buscar otro")
            onClicked: pp.otro()
        }
    }

    // ---------- piezas ----------
    // Los componentes en línea no ven los id de afuera: usan Theme, Config e Ia.

    // Texto monoespaciado, siempre texto plano.
    component Mono: Text {
        id: mono

        property real size: 1

        color: Theme.of(mono).on
        textFormat: Text.PlainText
        font.family: "monospace"
        font.pixelSize: Math.round(size * Config.em)
        font.weight: 500
    }

    // Los tres puntos mientras busca o instala, como `.think`.
    component Puntos: Row {
        id: puntos

        spacing: .3 * Config.em

        Repeater {
            model: 3

            Rectangle {
                id: punto

                required property int index

                width: .45 * Config.em
                height: width
                radius: width / 2
                color: Theme.of(punto).pri
                opacity: .3

                SequentialAnimation on opacity {
                    running: puntos.visible && !Motion.still
                    loops: Animation.Infinite
                    PauseAnimation { duration: 150 * punto.index }
                    NumberAnimation { to: 1; duration: 300 }
                    NumberAnimation { to: .3; duration: 300 }
                    PauseAnimation { duration: 400 - 150 * punto.index }
                }
            }
        }
    }

    // El título de un grupo de resultados, como `.pkh`.
    component Titulo: Item {
        id: titulo

        property string origen
        property string icono
        property string texto
        // {items, error}, o null si todavía no llegó nada.
        property var grupo
        // Los tres puntos.
        property bool buscando

        height: 2.2 * Config.em

        Row {
            x: .6 * Config.em
            y: .55 * Config.em
            spacing: .5 * Config.em

            Loader {
                active: Ia.iconos
                visible: active
                anchors.verticalCenter: parent.verticalCenter
                source: "../bar/Icon.qml"
                onLoaded: {
                    item.text = Qt.binding(() => titulo.icono);
                    item.color = Qt.binding(() => Theme.of(titulo).dim);
                    item.size = Qt.binding(() => 1.1 * Config.em);
                }
            }

            Label {
                objectName: "pk-titulo-" + titulo.origen
                anchors.verticalCenter: parent.verticalCenter
                text: titulo.texto + (titulo.grupo && titulo.grupo.items.length ? " · " + titulo.grupo.items.length : "")
                size: .86
                weight: 650
                dim: true
            }

            Puntos {
                objectName: "pk-buscando-" + titulo.origen
                anchors.verticalCenter: parent.verticalCenter
                visible: titulo.buscando
            }
        }
    }

    // Lo que se ve si un grupo no trajo nada (o el error).
    component Nada: Label {
        property string origen
        property var grupo
        property string vacio

        objectName: "pk-nada-" + origen
        leftPadding: .6 * Config.em
        rightPadding: .6 * Config.em
        topPadding: .3 * Config.em
        bottomPadding: .5 * Config.em
        visible: !!grupo && grupo.items.length === 0
        text: !grupo ? "" : grupo.error ? I18n.msg(grupo.error) : vacio
        size: .86
        dim: true
        wrapMode: Text.Wrap
        textFormat: Text.PlainText
    }

    // El repo de un paquete, como `.pkr`: AUR con borde.
    component Repo: Rectangle {
        id: chip

        readonly property var th: Theme.of(chip)
        property string repo
        property bool sel

        readonly property bool esAur: repo === "aur"

        width: rotulo.implicitWidth + Config.em
        height: rotulo.implicitHeight + .3 * Config.em
        radius: .55 * Config.em
        color: esAur ? "transparent" : sel ? th.pri : th.s3
        border.width: esAur ? 1.5 : 0
        border.color: sel ? th.onpric : th.ter

        Mono {
            id: rotulo
            anchors.centerIn: parent
            text: chip.repo
            size: .72
            font.weight: 650
            color: chip.esAur ? (chip.sel ? chip.th.onpric : chip.th.ter) : chip.sel ? chip.th.onpri : chip.th.on
        }
    }

    // Un resultado, como `pkIt`: nombre, versión, descripción, tamaño o votos (o «Instalado») y repo.
    component Fila: Item {
        id: fila

        readonly property var th: Theme.of(fila)
        readonly property real em: Config.em
        property var pkg
        property bool selected
        // Lo de la derecha: «Instalado» o el tamaño (o los votos).
        readonly property string meta: pkg.installed ? "" : Q.meta(pkg, I18n.t)
        readonly property color fg: selected ? th.onpric : th.on

        signal clicked

        objectName: "pk-fila"
        height: Math.max(3.5 * em, textos.implicitHeight + .9 * em)

        Rectangle {
            anchors.fill: parent
            radius: 1.5 * fila.em * Math.min(1, Config.c.redondez / 100)
            color: fila.selected ? fila.th.pric : Qt.rgba(fila.th.s2.r, fila.th.s2.g, fila.th.s2.b, area.containsMouse ? 1 : 0)
        }

        IconCircle {
            id: ico
            x: .6 * fila.em
            anchors.verticalCenter: parent.verticalCenter
            icon: Ia.iconos ? (fila.pkg.repo === "aur" ? "deployed_code" : "package_2") : ""
            color: fila.selected ? fila.th.pri : fila.th.pric
            fg: fila.selected ? fila.th.onpri : fila.th.onpric
        }

        Column {
            id: textos
            x: ico.x + ico.width + .8 * fila.em
            width: derecha.x - x - .8 * fila.em
            anchors.verticalCenter: parent.verticalCenter

            Row {
                width: parent.width
                spacing: .5 * fila.em

                Label {
                    id: nombreFila
                    width: Math.min(implicitWidth, parent.width - versionFila.implicitWidth - parent.spacing)
                    text: fila.pkg.name
                    weight: 600
                    elide: Text.ElideRight
                    textFormat: Text.PlainText
                    color: fila.fg
                }

                Mono {
                    id: versionFila
                    anchors.baseline: nombreFila.baseline
                    text: fila.pkg.version
                    size: .8
                    opacity: .75
                    color: fila.fg
                }
            }

            Label {
                width: parent.width
                text: fila.pkg.desc
                size: .86
                elide: Text.ElideRight
                textFormat: Text.PlainText
                color: fila.selected ? fila.th.onpric : fila.th.dim
            }
        }

        Row {
            id: derecha
            anchors.right: parent.right
            anchors.rightMargin: .6 * fila.em
            anchors.verticalCenter: parent.verticalCenter
            spacing: .4 * fila.em

            Label {
                objectName: fila.pkg.installed ? "pk-instalado-fila" : "pk-meta"
                anchors.verticalCenter: parent.verticalCenter
                visible: text !== ""
                text: fila.pkg.installed ? I18n.t("Instalado") : fila.meta
                size: .86
                color: fila.selected ? fila.th.onpric : fila.th.dim
            }

            Repo {
                anchors.verticalCenter: parent.verticalCenter
                repo: fila.pkg.repo
                sel: fila.selected
            }
        }

        MouseArea {
            id: area
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: fila.clicked()
        }
    }

    // Una caja de texto monoespaciado, como `.iacmd` y `.pkpb`. Con `alto` (em) se desplaza.
    component Caja: Rectangle {
        id: caja

        property real alto: 0
        default property alias contenido: dentro.data
        readonly property real lleno: dentro.childrenRect.height + 1.6 * Config.em

        height: alto > 0 ? Math.min(alto * Config.em, lleno) : lleno
        radius: Config.em * Config.c.redondez / 100
        color: Theme.of(caja).surface
        clip: true

        Flickable {
            x: .9 * Config.em
            y: .8 * Config.em
            width: parent.width - 1.8 * Config.em
            height: parent.height - 1.6 * Config.em
            contentWidth: Math.max(width, dentro.childrenRect.width)
            contentHeight: dentro.childrenRect.height
            boundsBehavior: Flickable.StopAtBounds
            interactive: contentHeight > height || contentWidth > width

            Item {
                id: dentro
            }
        }
    }

    // Una tarjeta con ícono, texto y botones, como `.acard`.
    component Aviso: Rectangle {
        id: aviso

        readonly property var th: Theme.of(aviso)
        property string icono
        property string texto
        // El objectName del texto.
        property string nombre
        // Terminado bien: el ícono y el texto, apagados.
        property bool hecho: false
        default property alias botones: botonera.data

        height: Math.max(3.5 * Config.em, rotulo.implicitHeight + Config.em, botonera.height + Config.em)
        radius: Config.em * Config.c.redondez / 100
        color: th.s2

        Loader {
            id: glifo
            x: .85 * Config.em
            anchors.verticalCenter: parent.verticalCenter
            active: Ia.iconos
            visible: active
            source: "../bar/Icon.qml"
            onLoaded: {
                item.text = Qt.binding(() => aviso.icono);
                item.color = Qt.binding(() => aviso.hecho ? aviso.th.dim : aviso.th.pri);
                item.size = Qt.binding(() => 1.35 * Config.em);
            }
        }

        Label {
            id: rotulo
            objectName: aviso.nombre
            x: glifo.active ? glifo.x + glifo.width + .6 * Config.em : .85 * Config.em
            width: botonera.x - x - .6 * Config.em
            anchors.verticalCenter: parent.verticalCenter
            text: aviso.texto
            weight: 650
            dim: aviso.hecho
            wrapMode: Text.Wrap
            textFormat: Text.PlainText
        }

        Row {
            id: botonera
            anchors.right: parent.right
            anchors.rightMargin: .5 * Config.em
            anchors.verticalCenter: parent.verticalCenter
            spacing: .4 * Config.em
        }
    }
}
