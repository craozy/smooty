import QtQuick
import Quickshell.Widgets
import "../../core"
import ".."
import "../../core/core.js" as K
import "../../core/gen.js" as G
import "../../wallpapers"
import "../../widgets" as W
import "../display.js" as D

// Ajustes → Pantalla, como `VW.pantalla` del prototipo: el monitor, su imagen (en vivo, con 15 s
// para volver atrás: la cuenta y la vuelta atrás son del núcleo) y la luz.
Column {
    id: seccion

    // La ventana de Ajustes (su capa `overlay`, para las listas).
    property var win

    readonly property real em: Config.em
    readonly property real rk: Config.c.redondez / 100
    readonly property var c: Config.c
    readonly property var outputs: Core.display.outputs
    // El monitor elegido: de entrada, el de la ventana.
    property string elegido: Settings.screen
    readonly property var monitor: outputs.find(o => o.name === elegido) || outputs[0] || null
    // Lo último pedido a cada monitor mientras el núcleo no responde (en Hyprland tarda un
    // poco): así se ve enseguida y el próximo cambio sale de ahí, no de lo anterior.
    property var _enviado: ({})
    // El monitor como se muestra: el del núcleo con lo pedido encima.
    readonly property var vista: {
        if (!monitor)
            return null;
        const p = _enviado[monitor.name];
        if (!p)
            return monitor;
        return Object.assign({}, monitor, {
            mode: { width: p.width, height: p.height, hz: p.hz },
            scale: p.scale,
            transform: p.transform,
            vrr: p.vrr
        });
    }
    // Icon.qml pide Qt ≥ 6.7: sin él, los deslizadores van sin ícono (lo resuelve la ventana).
    readonly property bool iconos: !!win && !!win.iconos
    readonly property bool sinCiudad: c.city.trim() === ""
    readonly property string nombreCompositor: G.pretty(Core.compositor)

    // Aplica `change` en vivo en el monitor elegido, salvo que no cambie nada.
    function _aplicar(change) {
        if (!vista)
            return;
        const cfg = D.request(vista, change);
        if (D.same(vista, cfg))
            return;
        const enviado = Object.assign({}, _enviado);
        enviado[vista.name] = cfg;
        _enviado = enviado;
        Core.setDisplay(vista.name, cfg);
    }

    Component.onCompleted: {
        Core.queryDisplay();
        Core.watch("brightness");
    }
    Component.onDestruction: Core.unwatch("brightness")

    // Lo pedido a un monitor se suelta cuando el núcleo lo muestra aplicado, o cuando ya no
    // queda nada pendiente (se conservó, volvió atrás o lo rechazó). Así, con tres toques
    // rápidos, la respuesta al primero no tapa los otros dos.
    function _soltar() {
        const queda = {};
        if (Core.display.pending !== "") {
            for (const nombre in _enviado) {
                const m = outputs.find(o => o.name === nombre);
                if (!m || !D.same(m, _enviado[nombre]))
                    queda[nombre] = _enviado[nombre];
            }
        }
        _enviado = queda;
    }

    Connections {
        target: Core

        function onDisplayChanged() {
            seccion._soltar();
        }

        // Un error de la pantalla: lo pedido no se aplicó.
        function onFailed(source, msg) {
            if (source === "display")
                seccion._enviado = {};
        }

        // El núcleo volvió a arrancar (y empieza sin monitores): se los vuelve a pedir.
        function onStarted() {
            Core.queryDisplay();
        }
    }

    // Si el compositor rechazó un modo (la fila ya volvió atrás) o no se pudo volver atrás.
    Fallo {
        fuente: "display"
    }

    W.Group {
        width: parent.width
        visible: seccion.outputs.length > 1

        W.SetRow {
            objectName: "fila-monitor"
            label: I18n.t("Monitor")

            W.Seg {
                objectName: "monitor"
                options: seccion.outputs.map(o => [o.name, o.name])
                current: seccion.monitor ? seccion.monitor.name : ""
                onPicked: v => seccion.elegido = v
            }
        }
    }

    // `.mon`: el fondo en 16:9 con el borde pri, girado como el monitor.
    Rectangle {
        objectName: "mon"
        width: parent.width
        height: marco.height + 2.4 * seccion.em
        radius: 1.4 * seccion.rk * seccion.em
        color: Theme.s1

        Item {
            id: marco
            anchors.centerIn: parent
            width: Math.min(17 * seccion.em, .7 * (parent.width - 2.4 * seccion.em))
            height: width * 9 / 16
            rotation: giro.value

            // El `box-shadow: 0 0 0 4px` del prototipo.
            Rectangle {
                anchors.fill: parent
                anchors.margins: -4
                radius: .8 * seccion.em + 4
                color: Theme.pri
            }

            ClippingRectangle {
                anchors.fill: parent
                radius: .8 * seccion.em
                color: Theme.s2

                Image {
                    // Quieto: de uno animado, su primer cuadro.
                    readonly property string path: Config.leido ? Wallpapers.still(K.wallpaperPath(Config.c, Core.fondosDir, Config.home)) : ""

                    anchors.fill: parent
                    source: path ? "file://" + path.split("/").map(encodeURIComponent).join("/") : ""
                    sourceSize.width: Math.round(2 * width)
                    fillMode: Image.PreserveAspectCrop
                    asynchronous: true
                }
            }

            Rectangle {
                x: .6 * seccion.em
                y: parent.height - height - .6 * seccion.em
                width: nombre.implicitWidth + 1.4 * seccion.em
                height: nombre.implicitHeight + .4 * seccion.em
                radius: seccion.em
                color: Theme.surface

                W.Label {
                    id: nombre
                    objectName: "mon-nombre"
                    anchors.centerIn: parent
                    text: seccion.monitor ? seccion.monitor.name : seccion.elegido
                    size: .86
                    weight: 650
                }
            }
        }

        W.Ease {
            id: giro
            kind: "sp"
            goal: seccion.vista ? seccion.vista.transform : 0
        }
    }

    W.Group {
        objectName: "grupo-imagen"
        width: parent.width
        title: I18n.t("Imagen")
        visible: seccion.vista !== null

        W.SetRow {
            label: I18n.t("Resolución")

            W.Select {
                objectName: "resolucion"
                overlay: seccion.win && seccion.win.overlay ? seccion.win.overlay : null
                options: seccion.vista ? D.resolutions(seccion.vista) : []
                current: seccion.vista ? seccion.vista.mode.width + "x" + seccion.vista.mode.height : ""
                onPicked: v => {
                    const p = v.split("x");
                    seccion._aplicar({ width: Number(p[0]), height: Number(p[1]) });
                }
            }
        }

        W.SetRow {
            label: I18n.t("Frecuencia")

            W.Seg {
                objectName: "frecuencia"
                options: seccion.vista ? D.rates(seccion.vista, seccion.vista.mode.width, seccion.vista.mode.height) : []
                current: seccion.vista ? seccion.vista.mode.hz : 0
                onPicked: v => seccion._aplicar({ hz: v })
            }
        }

        W.SetRow {
            label: I18n.t("Escala")
            desc: I18n.t("Tamaño de todo, también de las apps")

            W.Seg {
                objectName: "escala"
                options: D.SCALES
                current: seccion.vista ? Math.round(seccion.vista.scale * 100) : 0
                onPicked: v => seccion._aplicar({ scale: v / 100 })
            }
        }

        W.SetRow {
            label: I18n.t("Rotación")

            W.Seg {
                objectName: "rotacion"
                options: I18n.opts(D.ROTS)
                current: seccion.vista ? seccion.vista.transform : 0
                onPicked: v => seccion._aplicar({ transform: v })
            }
        }

        W.SetRow {
            objectName: "fila-vrr"
            label: I18n.t("Frecuencia variable")
            // En Sway y Mango no hay "solo en pantalla completa".
            desc: Core.compositor === "sway" || Core.compositor === "mango" ? I18n.t("Evita cortes en juegos. En {0}, Pantalla completa es lo mismo que Siempre.", seccion.nombreCompositor) : I18n.t("Evita cortes en juegos")

            W.Seg {
                objectName: "vrr"
                options: I18n.opts(D.VRR)
                current: seccion.vista ? seccion.vista.vrr : ""
                onPicked: v => seccion._aplicar({ vrr: v })
            }
        }

        W.SetRow {
            objectName: "nota-generar"
            visible: seccion.c.generar === "no"
            label: I18n.t("Se aplica, pero no se guarda: Smooty no maneja la configuración de {0}.", seccion.nombreCompositor)
        }
    }

    W.Group {
        objectName: "grupo-luz"
        width: parent.width
        title: I18n.t("Luz")

        W.SetRow {
            objectName: "fila-brillo"
            full: true
            visible: Core.brightness.available

            W.Opt {
                objectName: "brillo"
                width: parent.width
                label: I18n.t("Brillo")
                valueText: Core.brightness.percent + " %"

                W.Slider {
                    width: parent.width
                    icon: seccion.iconos ? "brightness_6" : ""
                    value: Core.brightness.percent
                    onMoved: v => Core.setBrightness(v)
                }
            }
        }

        W.SetRow {
            label: I18n.t("Luz cálida")
            desc: I18n.t("Reduce el azul de noche")

            W.Switch {
                objectName: "luz"
                checked: seccion.c.night === 1
                onToggled: Config.set("night", seccion.c.night === 1 ? 0 : 1)
            }
        }

        W.SetRow {
            full: true

            W.Opt {
                objectName: "intensidad"
                width: parent.width
                label: I18n.t("Intensidad")
                valueText: seccion.c.warm + " %"

                W.Slider {
                    width: parent.width
                    icon: seccion.iconos ? "nightlight" : ""
                    value: seccion.c.warm
                    onMoved: v => Config.set("warm", Math.round(v))
                }
            }
        }

        W.SetRow {
            objectName: "fila-cuando"
            label: I18n.t("Cuándo")
            // Sin ciudad no se sabe cuándo sale y se pone el sol.
            desc: seccion.sinCiudad ? I18n.t("Escribí tu ciudad en Sistema") : ""

            W.Seg {
                objectName: "cuando"
                options: [["manual", I18n.t("A mano")], ["sol", I18n.t("Del atardecer al amanecer")]]
                disabled: seccion.sinCiudad ? ["sol"] : []
                current: seccion.c.hor === "sol" && !seccion.sinCiudad ? "sol" : "manual"
                onPicked: v => Config.set("hor", v)
            }
        }
    }
}
