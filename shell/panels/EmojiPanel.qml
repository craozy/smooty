import QtQuick
import "../core"
import "../widgets"
import "emojis.js" as E

// El selector de emojis, como la isla `#emo` del prototipo: buscar (en castellano y en el idioma
// de la shell), las categorías, la grilla, lo elegido con su nombre y el tono de piel. Se maneja
// desde el campo: las flechas mueven, Enter elige, Tab y Mayús + Tab cambian de categoría y Esc
// cierra. Lo elegido lo escribe o lo copia Emojis.
Column {
    id: root

    // Lo pone PanelHost: {name, transient, close}.
    property var panel: null

    readonly property real em: Config.em
    readonly property real rk: Config.c.redondez / 100
    // La categoría (de `E.CATS`), lo buscado y la celda elegida.
    property string cat: Emojis.recientes.length > 0 ? "rec" : "caras"
    property string q: ""
    property int sel: 0
    readonly property var lista: E.lista(Emojis.datos, cat, q, I18n.lang, Emojis.recientes, Config.c.emoTono, I18n.t)
    readonly property var filas: E.filas(lista)
    readonly property var elegido: lista[Math.min(sel, lista.length - 1)] || null
    readonly property real celda: grilla.width / E.COLS
    readonly property bool escribe: Config.c.emoAl === "escribir"

    spacing: .55 * em

    onListaChanged: sel = Math.max(0, Math.min(sel, lista.length - 1))
    onSelChanged: {
        const f = E.filaDe(filas, sel);
        if (f >= 0)
            grilla.positionViewAtIndex(f, ListView.Contain);
    }
    // Otra categoría empieza arriba.
    onCatChanged: grilla.positionViewAtBeginning()
    Component.onCompleted: buscar.forceActiveFocus()

    function _mover(i) {
        if (lista.length > 0)
            sel = Math.max(0, Math.min(lista.length - 1, i));
    }

    function _categoria(c) {
        cat = c;
        buscar.text = "";
        sel = 0;
    }

    function _elegir(i) {
        const x = lista[i];
        if (x)
            Emojis.elegir(x.e);
    }

    Field {
        id: buscar
        objectName: "buscar"
        width: root.width
        h: 2.9
        textSize: 1
        icon: "search"
        placeholder: I18n.t("Buscar: corazón, risa, fuego, ok…")
        passSides: true
        onTextChanged: {
            root.q = text;
            root.sel = 0;
        }
        onAccepted: root._elegir(root.sel)
        onSidePressed: dir => root._mover(root.sel + dir)
        Keys.onUpPressed: root._mover(E.vertical(root.lista, root.filas, root.sel, -1))
        Keys.onDownPressed: root._mover(E.vertical(root.lista, root.filas, root.sel, 1))
        Keys.onTabPressed: root._categoria(E.otraCat(root.cat, 1))
        Keys.onBacktabPressed: root._categoria(E.otraCat(root.cat, -1))
    }

    // Las categorías, como `.emk`.
    Row {
        id: pestanas
        width: root.width
        spacing: .1 * root.em

        Repeater {
            model: E.CATS

            Item {
                id: pestana

                required property var modelData
                readonly property bool sel: root.q.trim() === "" && root.cat === modelData[0]

                objectName: "cat-" + modelData[0]
                width: (pestanas.width - pestanas.spacing * (E.CATS.length - 1)) / E.CATS.length
                height: 2.3 * root.em

                Rectangle {
                    anchors.fill: parent
                    radius: pestana.sel ? 1.15 * root.em : .75 * root.em * root.rk
                    color: pestana.sel ? Theme.of(pestana).pric : toque.containsMouse ? Theme.of(pestana).s2 : "transparent"
                }

                Loader {
                    anchors.centerIn: parent
                    active: pestana.modelData[2] !== ""
                    source: "../bar/Icon.qml"
                    onLoaded: {
                        item.text = Qt.binding(() => pestana.modelData[2]);
                        item.color = Qt.binding(() => pestana.sel ? Theme.of(pestana).onpric : Theme.of(pestana).dim);
                        item.size = Qt.binding(() => 1.15 * root.em);
                    }
                }

                Label {
                    anchors.centerIn: parent
                    visible: pestana.modelData[2] === ""
                    text: "ツ"
                    size: .85
                    weight: 800
                    color: pestana.sel ? Theme.of(pestana).onpric : Theme.of(pestana).dim
                }

                MouseArea {
                    id: toque
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        root._categoria(pestana.modelData[0]);
                        buscar.forceActiveFocus();
                    }
                }
            }
        }
    }

    Label {
        objectName: "titulo"
        width: root.width
        leftPadding: .35 * root.em
        text: root.q.trim() !== "" ? I18n.t("Resultados para «{0}»", root.q.trim()) : I18n.t(E.CATS.find(c => c[0] === root.cat)[1])
        size: .8
        weight: 650
        dim: true
        elide: Text.ElideRight
        textFormat: Text.PlainText
    }

    // La grilla, como `.emg`: 8 columnas; un kaomoji ocupa media fila. Va por filas, para no
    // crear todas las celdas de una categoría larga.
    ListView {
        id: grilla
        objectName: "grilla"
        width: root.width
        height: 13.6 * root.em
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        model: root.filas

        delegate: Row {
            id: fila

            required property var modelData

            height: 2.6 * root.em
            spacing: 0

            Repeater {
                model: fila.modelData

                Item {
                    id: c

                    required property var modelData
                    readonly property int indice: modelData
                    readonly property var x_: root.lista[indice] || { e: "", n: "", kao: false }
                    readonly property string texto: x_.e
                    readonly property bool kao: x_.kao
                    readonly property bool elegida: indice === root.sel

                    objectName: "celda"
                    width: root.celda * (kao ? E.KAO_SPAN : 1)
                    height: 2.6 * root.em

                    Rectangle {
                        anchors.fill: parent
                        anchors.margins: .05 * root.em
                        radius: c.elegida ? 1.3 * root.em * root.rk : .8 * root.em * root.rk
                        color: c.elegida ? Theme.of(c).pric : sobre.containsMouse ? Theme.of(c).s2 : "transparent"
                        border.width: c.elegida ? 2 : 0
                        border.color: Theme.of(c).pri
                    }

                    Text {
                        anchors.fill: parent
                        anchors.leftMargin: c.kao ? .5 * root.em : 0
                        anchors.rightMargin: c.kao ? .5 * root.em : 0
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                        text: c.texto
                        textFormat: Text.PlainText
                        elide: Text.ElideRight
                        color: c.elegida ? Theme.of(c).onpric : Theme.of(c).on
                        font.family: c.kao ? Theme.family : "Noto Color Emoji"
                        font.pixelSize: (c.kao ? .86 : 1.45) * root.em
                        font.weight: c.kao ? 600 : 400
                    }

                    MouseArea {
                        id: sobre
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root._elegir(c.indice)
                    }
                }
            }
        }

        Label {
            objectName: "vacio"
            anchors.centerIn: parent
            width: parent.width - 2 * root.em
            visible: root.lista.length === 0
            horizontalAlignment: Text.AlignHCenter
            text: root.cat === "rec" && root.q.trim() === "" ? I18n.t("Todavía no elegiste ninguno.")
                : Emojis.roto && root.q.trim() === "" && root.cat !== "kao" ? I18n.t("No se pudieron leer los emojis.")
                : I18n.t("Ningún emoji coincide.")
            dim: true
            wrapMode: Text.Wrap
        }
    }

    // Lo elegido y el tono, como `.emf`.
    Item {
        width: root.width
        height: Math.max(pie.implicitHeight, 2.4 * root.em) + .5 * root.em

        Rectangle {
            width: parent.width
            height: 1
            color: Theme.of(parent).s2
        }

        Row {
            id: pie
            y: .5 * root.em
            width: parent.width
            spacing: .6 * root.em

            Text {
                objectName: "grande"
                width: 2.4 * root.em
                anchors.verticalCenter: parent.verticalCenter
                horizontalAlignment: Text.AlignHCenter
                text: root.elegido && !root.elegido.kao ? root.elegido.e : ""
                textFormat: Text.PlainText
                font.family: "Noto Color Emoji"
                font.pixelSize: 1.9 * root.em
            }

            Column {
                width: pie.width - 2.4 * root.em - tonos.width - 2 * pie.spacing
                anchors.verticalCenter: parent.verticalCenter

                Label {
                    objectName: "nombre"
                    width: parent.width
                    text: root.elegido ? root.elegido.n : "—"
                    weight: 700
                    elide: Text.ElideRight
                    textFormat: Text.PlainText
                }

                Label {
                    objectName: "pista"
                    width: parent.width
                    text: root.escribe ? I18n.t("↵ lo escribe · ⇥ categoría") : I18n.t("↵ lo copia · ⇥ categoría")
                    size: .8
                    dim: true
                    elide: Text.ElideRight
                }
            }

            TonosPiel {
                id: tonos
                anchors.verticalCenter: parent.verticalCenter
                onPicked: buscar.forceActiveFocus()
            }
        }
    }
}
