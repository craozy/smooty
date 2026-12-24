import QtQuick
import Quickshell.Bluetooth as Qs
import "../../core"
import "../../widgets" as W
import "../net.js" as N

// Ajustes → Bluetooth.
Column {
    id: seccion

    // La ventana de Ajustes (su capa `overlay`, para las listas).
    property var win

    // Icon.qml pide Qt ≥ 6.7: con un Qt más viejo (el de los tests) las filas van sin íconos.
    readonly property bool _iconos: Qt.createComponent("../../bar/Icon.qml").status === Component.Ready

    // Con prefijo: este archivo también se llama Bluetooth.
    readonly property var adaptador: Qs.Bluetooth.defaultAdapter
    readonly property bool prendido: adaptador !== null && adaptador.enabled

    readonly property var filas: {
        const porClave = Object.create(null);
        const claves = [];
        for (const f of prendido ? N.btRows(Qs.Bluetooth.devices.values, I18n.t) : []) {
            claves.push(f.device.address);
            porClave[f.device.address] = f;
        }
        return { claves: claves, porClave: porClave };
    }

    // La búsqueda la empezó esta sección: se corta al salir.
    property bool _busque: false

    // Group no se entera de que sus filas cambiaron de orden (Qt no lo avisa) y dejaría mal las
    // esquinas: mostrar y esconder una fila vacía lo hace volver a marcarlas.
    function _ordenar() {
        N.sync(modelo, filas.claves);
        marca.visible = true;
        marca.visible = false;
    }

    spacing: 1.4 * Config.em

    onFilasChanged: _ordenar()
    Component.onCompleted: _ordenar()
    Component.onDestruction: {
        if (_busque && adaptador !== null && adaptador.discovering)
            adaptador.discovering = false;
    }

    ListModel {
        id: modelo
    }

    W.Empty {
        objectName: "sin-bluetooth"
        visible: seccion.adaptador === null
        width: parent.width
        text: I18n.t("No hay Bluetooth en esta compu.")
    }

    W.Group {
        visible: seccion.adaptador !== null
        width: parent.width

        W.SetRow {
            label: I18n.t("Bluetooth")

            W.Switch {
                objectName: "bt"
                checked: seccion.prendido
                onToggled: seccion.adaptador.enabled = !seccion.adaptador.enabled
            }
        }

        Repeater {
            model: modelo

            W.SetRow {
                id: fila

                required property string clave
                readonly property var aparato: seccion.filas.porClave[clave] || ({ name: "", desc: "", action: "conectar", device: null })

                readonly property string icono: N.btIcon(aparato.device ? aparato.device.icon : "")
                // Se pidió vincular desde acá: al quedar vinculado se conecta.
                property bool vinculando: false

                function tocar() {
                    const d = aparato.device;
                    if (aparato.action === "desconectar") {
                        d.disconnect();
                    } else if (d.paired) {
                        d.connect();
                    } else if (!vinculando) {
                        vinculando = true;
                        d.pair();
                    }
                }

                objectName: "fila"
                label: aparato.name
                desc: vinculando ? I18n.t("Vinculando…") : aparato.desc
                icon: seccion._iconos ? icono : ""

                W.Btn {
                    objectName: "accion"
                    text: fila.aparato.action === "desconectar" ? I18n.t("Desconectar") : I18n.t("Conectar")
                    kind: fila.aparato.action === "desconectar" ? "" : "t"
                    onClicked: fila.tocar()
                }

                Connections {
                    target: fila.aparato.device

                    function onPairedChanged() {
                        if (!fila.vinculando || !target.paired)
                            return;
                        fila.vinculando = false;
                        target.trusted = true;
                        target.connect();
                    }

                    function onPairingChanged() {
                        if (!target.pairing && fila.vinculando)
                            rendirse.restart();
                    }
                }

                // BlueZ puede avisar el fin del pedido antes que `paired`: se espera un poco
                // antes de darlo por fallido.
                Timer {
                    id: rendirse
                    interval: 2000
                    onTriggered: fila.vinculando = false
                }
            }
        }

        W.SetRow {
            objectName: "buscar-fila"
            visible: seccion.prendido
            label: I18n.t("Buscar dispositivos")
            icon: seccion._iconos ? "add" : ""

            W.Btn {
                objectName: "buscar-btn"
                kind: "p"
                text: seccion.adaptador !== null && seccion.adaptador.discovering ? I18n.t("Parar") : I18n.t("Buscar")
                onClicked: {
                    seccion._busque = !seccion.adaptador.discovering;
                    seccion.adaptador.discovering = seccion._busque;
                }
            }
        }

        W.SetRow {
            id: marca
            visible: false
        }
    }
}
