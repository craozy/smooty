import QtQuick
import "../core"
import "../widgets"
import "settings.js" as S

// La lista del costado, como `#nv`: las secciones en sus grupos o, con algo escrito en el
// buscador, los ajustes que coinciden.
Flickable {
    id: nav

    readonly property real em: Config.em
    readonly property real rk: Config.c.redondez / 100
    readonly property bool buscando: Settings.query.trim() !== ""
    readonly property var filas: buscando ? S.search(Settings.query, I18n.t, Config.c.ia.funciones) : secciones()

    // Si Icon.qml se puede cargar.
    property bool iconos: false

    // Se eligió una fila: la sección vuelve arriba.
    signal picked

    // Las filas sin búsqueda: el título de cada grupo ({ title }) y sus secciones.
    function secciones() {
        return S.GROUPS.reduce((out, g) => out.concat({ title: I18n.t(g[0]) }, g[1].map(k => {
            const s = S.section(k);
            return { label: I18n.t(s[1]), tab: k, icon: s[2], short: "", jump: "" };
        })), []);
    }

    // Baja o sube lo justo para que se vea la sección elegida.
    function showCurrent() {
        lista.forceLayout();
        // Con índice: en Qt 6.4 `children` no se puede recorrer con for-of.
        for (let i = 0; i < lista.children.length; i++) {
            const c = lista.children[i];
            if (c.objectName !== "nav-fila" || !c.current)
                continue;
            contentY = Math.max(0, Math.min(c.y, Math.max(contentY, c.y + c.height - height)));
            return;
        }
    }

    contentWidth: width
    contentHeight: buscando && !filas.length ? nada.height : lista.height
    boundsBehavior: Flickable.StopAtBounds
    // Si entra entera, los clics en lo que sobra pasan al fondo de la ventana.
    interactive: contentHeight > height
    clip: true
    onBuscandoChanged: contentY = 0

    Column {
        id: lista
        objectName: "nav-lista"
        width: nav.width
        spacing: .15 * nav.em

        Repeater {
            model: nav.filas

            Rectangle {
                id: fila

                required property var modelData
                // El título de un grupo, como `.ng`: no es una sección ni se puede elegir.
                readonly property bool titulo: !!modelData.title
                readonly property bool current: !titulo && modelData.tab === Settings.tab
                readonly property color fg: current ? Theme.onpri : Theme.on

                objectName: titulo ? "nav-titulo" : "nav-fila"
                width: lista.width
                height: titulo ? grupo.y + grupo.height + .15 * nav.em : 2.75 * nav.em
                radius: esquina.value
                color: current ? Theme.pri : area.containsMouse ? Theme.s2 : "transparent"

                Behavior on color {
                    ColorAnimation { duration: Motion.still ? 0 : 200 }
                }

                Label {
                    id: grupo
                    x: nav.em
                    y: (fila.modelData === nav.filas[0] ? .1 : .65) * nav.em
                    visible: fila.titulo
                    text: fila.modelData.title || ""
                    size: .8
                    weight: 650
                    dim: true
                }

                Loader {
                    id: icono
                    x: nav.em
                    width: 1.2 * nav.em
                    anchors.verticalCenter: parent.verticalCenter
                    active: nav.iconos && !fila.titulo
                    source: "../bar/Icon.qml"
                    onLoaded: {
                        item.text = Qt.binding(() => fila.modelData.icon);
                        item.color = Qt.binding(() => fila.fg);
                    }
                }

                Label {
                    anchors.verticalCenter: parent.verticalCenter
                    x: icono.x + icono.width + .8 * nav.em
                    width: (corto.visible ? corto.x - .8 * nav.em : fila.width - nav.em) - x
                    text: fila.modelData.label || ""
                    color: fila.fg
                    weight: 600
                    elide: Text.ElideRight
                }

                Label {
                    id: corto
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.right: parent.right
                    anchors.rightMargin: nav.em
                    visible: text !== ""
                    text: fila.modelData.short || ""
                    color: fila.fg
                    opacity: .75
                    size: .8
                    weight: 600
                }

                MouseArea {
                    id: area
                    anchors.fill: parent
                    visible: !fila.titulo
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        Settings.tab = fila.modelData.tab;
                        // Un ajuste de Módulos baja hasta la tarjeta de su módulo.
                        Settings.jump = fila.modelData.jump;
                        nav.picked();
                    }
                }

                Ease {
                    id: esquina
                    kind: "sp"
                    goal: (fila.current ? .9 * nav.rk : 1.4 * Math.min(1, nav.rk)) * nav.em
                }
            }
        }
    }

    Label {
        id: nada
        objectName: "nav-nada"
        width: nav.width
        visible: nav.buscando && !nav.filas.length
        topPadding: 2 * nav.em
        bottomPadding: 2 * nav.em
        leftPadding: nav.em
        rightPadding: nav.em
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
        text: I18n.t("Ningún ajuste coincide.")
        dim: true
    }
}
