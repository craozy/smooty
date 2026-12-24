import QtQuick
import "../../core"
import "../../widgets" as W
import "../net.js" as N

// Ajustes → Red: wifi y cable.
Column {
    id: seccion

    // La ventana de Ajustes (su capa `overlay`, para las listas).
    property var win

    // Icon.qml pide Qt ≥ 6.7: con un Qt más viejo (el de los tests) las filas van sin íconos.
    readonly property bool _iconos: Qt.createComponent("../../bar/Icon.qml").status === Component.Ready

    readonly property bool prendido: Core.net.wifi
    readonly property var redes: prendido ? N.wifiRows(Core.net, I18n.t) : []
    // La red con clave para la que se está pidiendo la contraseña.
    property string pidiendo: ""
    // El error del último intento y la red para la que fue ("" si no fue para una).
    property string fallo: ""
    property string intento: ""
    // El que no tiene una red a la vista se muestra junto al interruptor.
    readonly property bool _falloSuelto: fallo !== "" && !filas.porClave["r:" + intento]

    // Las filas del grupo, por clave: "r:<red>" y, debajo de la que la pide, "c:<red>".
    readonly property var filas: {
        const porClave = Object.create(null);
        const claves = [];
        for (const r of redes) {
            claves.push("r:" + r.ssid);
            porClave["r:" + r.ssid] = r;
            if (r.ssid === pidiendo && r.icon === "wifi_lock") {
                claves.push("c:" + r.ssid);
                porClave["c:" + r.ssid] = r;
            }
        }
        return { claves: claves, porClave: porClave };
    }

    function _actualizar() {
        // Si la red que pedía la clave ya no está, no se vuelve a abrir sola.
        if (pidiendo !== "" && !filas.porClave["c:" + pidiendo]) {
            pidiendo = "";
            return;
        }
        _ordenar();
    }

    // Group no se entera de que sus filas cambiaron de orden (Qt no lo avisa) y dejaría mal las
    // esquinas: mostrar y esconder una fila vacía lo hace volver a marcarlas.
    function _ordenar() {
        N.sync(modelo, filas.claves);
        marca.visible = true;
        marca.visible = false;
    }

    // Antes de cada pedido: el error anterior deja de mostrarse.
    function _intentar(ssid) {
        intento = ssid;
        fallo = "";
    }

    function _tocar(red) {
        if (red.action === "desconectar") {
            _intentar(red.ssid);
            Core.wifiDisconnect();
        } else if (red.icon === "wifi_lock") {
            pidiendo = red.ssid;
        } else {
            _intentar(red.ssid);
            Core.wifiConnect(red.ssid, null);
        }
    }

    spacing: 1.4 * Config.em

    onFilasChanged: _actualizar()
    Component.onCompleted: {
        Core.watch("net");
        _actualizar();
    }
    Component.onDestruction: Core.unwatch("net")

    Connections {
        target: Core

        function onFailed(source, msg) {
            if (source === "net" || source === "wifi")
                seccion.fallo = msg;
        }
    }

    ListModel {
        id: modelo
    }

    W.Group {
        width: parent.width
        title: I18n.t("Wi-Fi")

        W.SetRow {
            objectName: "wifi-fila"
            label: I18n.t("Wi-Fi")
            desc: seccion._falloSuelto ? seccion.fallo : ""
            descColor: Theme.err

            W.Switch {
                objectName: "wifi"
                enabled: Core.net.available
                checked: seccion.prendido
                onToggled: {
                    seccion._intentar("");
                    Core.wifiRadio(!seccion.prendido);
                }
            }
        }

        Repeater {
            model: modelo

            W.SetRow {
                id: fila

                required property string clave
                readonly property bool esClave: clave.charAt(0) === "c"
                readonly property var red: seccion.filas.porClave[clave] || ({ ssid: "", desc: "", icon: "wifi", action: "conectar" })

                readonly property bool conFallo: !esClave && seccion.fallo !== "" && seccion.intento === red.ssid

                // La contraseña se manda solo con el botón: `accepted` también sale al perder
                // el foco. Vacía, nmcli usa la que tenga guardada.
                function conectar() {
                    seccion._intentar(red.ssid);
                    Core.wifiConnect(red.ssid, campo.text);
                    seccion.pidiendo = "";
                }

                readonly property string icono: esClave ? "" : red.icon

                objectName: esClave ? "fila-clave" : "fila"
                full: esClave
                label: esClave ? "" : red.ssid
                desc: esClave ? "" : conFallo ? I18n.msg(seccion.fallo) : red.desc
                descColor: conFallo ? Theme.err : Theme.dim
                icon: seccion._iconos ? icono : ""

                // Se abre con el cursor en la contraseña. TextBox no expone su entrada.
                Component.onCompleted: {
                    if (esClave)
                        Qt.callLater(() => {
                            for (let i = 0; i < campo.children.length; i++) {
                                if (campo.children[i].objectName === "entrada")
                                    campo.children[i].forceActiveFocus();
                            }
                        });
                }
                Keys.onEscapePressed: event => {
                    if (esClave)
                        seccion.pidiendo = "";
                    else
                        event.accepted = false;
                }

                W.Btn {
                    objectName: "accion"
                    visible: !fila.esClave
                    text: fila.red.action === "desconectar" ? I18n.t("Desconectar") : I18n.t("Conectar")
                    kind: fila.red.action === "desconectar" ? "" : "t"
                    onClicked: seccion._tocar(fila.red)
                }

                W.TextBox {
                    id: campo
                    objectName: "clave"
                    visible: fila.esClave
                    width: fila.inner - enviar.width - fila.gap
                    password: true
                    placeholder: I18n.t("Contraseña")
                }

                W.Btn {
                    id: enviar
                    objectName: "conectar-clave"
                    visible: fila.esClave
                    text: I18n.t("Conectar")
                    kind: "t"
                    onClicked: fila.conectar()
                }
            }
        }

        W.SetRow {
            id: marca
            visible: false
        }
    }

    W.Group {
        width: parent.width
        title: I18n.t("Cable")

        W.SetRow {
            objectName: "ethernet"
            label: I18n.t("Ethernet")
            desc: N.ethernet(Core.net, I18n.t)
            icon: seccion._iconos ? "lan" : ""
        }
    }
}
