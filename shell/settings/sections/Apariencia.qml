import QtQuick
import Quickshell
import "../../core"
import "../../core/config.js" as C
import "../../core/core.js" as KC
import "../../core/dirs.js" as D
import "../../core/gen.js" as G
import "../../core/rotacion.js" as R
import "../../core/iaf.js" as F
import "../../panels" as P
import "../../wallpapers"
import "../../wallpapers/wallpapers.js" as WP
import "../../widgets" as W
import "../keys.js" as K
import ".."

// Ajustes → Apariencia: el fondo, los colores, las superficies y la letra.
Column {
    id: seccion

    // La ventana de Ajustes (su capa `overlay`, para las listas).
    property var win

    readonly property var c: Config.c
    readonly property bool iconos: !!win && win.iconos === true
    readonly property bool delFondo: c.fuente === "wallpaper"
    readonly property bool matugen: !!Core.caps && Core.caps.matugen === true
    readonly property bool desenfoca: G.blurSupported(Core.compositor)
    readonly property var otros: (Core.caps && Core.caps.others) || []
    // Sin zenity ni kdialog no hay con qué elegir otra carpeta.
    readonly property bool sinSelector: !!Core.caps && !Core.caps.chooser
    readonly property string carpeta: c.carpeta
    // La combinación del selector de fondos, o vacía.
    readonly property string atajo: {
        const r = K.current(Core.binds, c.atajos, I18n.t).find(x => x.id === "fondo");
        return r ? K.shown(r) : "";
    }
    property bool _mirando: false
    // La pestaña del fondo: `mis` (Mis fondos), `web` o `crear` (fondos creados con IA).
    property string pestana: "mis"
    // Cuántos de los bajados en esta sesión ya se vieron en Mis fondos: los demás se cuentan en
    // la pestaña mientras se mira la Web.
    property int _vistos: 0
    readonly property int nuevos: pestana === "web" ? Math.max(0, Core.webNew.length - _vistos) : 0
    // La rotación automática, y la hora con la que se cuenta lo que falta para el próximo cambio.
    readonly property bool rota: c.rotar === "si"
    readonly property bool porEspacio: c.porEspacio === "si"
    property real ahora: Date.now()
    // Las funciones de IA de esta sección: la pestaña Crear y la paleta por descripción.
    readonly property bool crea: c.ia.funciones.crear === 1
    readonly property bool paletaIa: c.ia.funciones.paleta === 1
    readonly property var pal: IaExtras.paleta
    // Cuántos fondos recorre: los incluidos y los de la carpeta.
    readonly property int rotables: R.pool(KC.FONDOS, Core.fondosDir, Core.wallpapers.files).length
    // Si se mueve el fondo del monitor con el foco (el de Ajustes si no se sabe), o por qué no.
    readonly property string pantalla: KC.focusedOutput(Core.outputs) || Settings.screen
    readonly property string animado: Wallpapers.motivo(pantalla, Wallpapers.pathOn(pantalla))

    spacing: 1.4 * Config.em

    onCarpetaChanged: if (_mirando) Core.wallpaperDir(carpeta)
    onCChanged: ahora = Date.now()
    onPestanaChanged: {
        if (pestana === "mis")
            _vistos = Core.webNew.length;
    }
    // Si se apaga Crear mientras se mira, vuelve a Mis fondos.
    onCreaChanged: if (!crea && pestana === "crear") pestana = "mis"

    // "Fondos de la web" y sus favoritos en la búsqueda de Ajustes llevan a la pestaña Web; la
    // rotación, el fondo por escritorio y los fondos animados, a Mis fondos, donde están.
    function _salto() {
        if (Settings.jump === "mc-web" || Settings.jump === "mc-fav")
            pestana = "web";
        else if (Settings.jump === "mc-gen" && seccion.crea)
            pestana = "crear";
        else if (["mc-rot", "mc-esc", "mc-anim"].indexOf(Settings.jump) >= 0)
            pestana = "mis";
    }

    // La línea de estado de los fondos animados (`aSt` del prototipo).
    function _estadoAnimado(m) {
        const b = t => "<b>" + I18n.t(t) + "</b>";
        switch (m) {
        case "calma":
            return b("Quieto en el primer cuadro") + ": " + I18n.t("Movimiento reducido está encendido.");
        case "sinnada":
            return b("No se ve") + ": " + I18n.t("para mostrar videos hacen falta qt6-multimedia o ffmpeg.");
        case "bloqueo":
            return b("En pausa") + ": " + I18n.t("la sesión está bloqueada.");
        case "fallo":
            return b("No se mueve") + ": " + I18n.t("no se pudo reproducir el video.");
        case "sinvideo":
            return b("Quieto en el primer cuadro") + ": " + I18n.t("falta qt6-multimedia para reproducir videos.");
        case "fs":
            return b("En pausa") + ": " + I18n.t("hay una ventana en pantalla completa.");
        case "win":
            return b("En pausa") + ": " + I18n.t("hay ventanas abiertas en este espacio.");
        case "juego":
            return b("En pausa") + ": " + I18n.t("el Modo juego está encendido.");
        case "play":
            return b("Se está moviendo.");
        }
        return porEspacio ? I18n.t("El fondo de este espacio es una imagen fija.") : I18n.t("El fondo de ahora es una imagen fija.");
    }

    // Un renglón de nota con su ícono, como `.wn`.
    component Nota: Row {
        id: nota

        property string icono: ""
        property alias text: texto.text
        property alias textFormat: texto.textFormat

        x: .3 * Config.em
        width: parent.width - 2 * x
        spacing: .5 * Config.em

        Loader {
            active: seccion.iconos
            visible: active
            source: "../../bar/Icon.qml"
            onLoaded: {
                item.text = Qt.binding(() => nota.icono);
                item.color = Qt.binding(() => Theme.dim);
                item.size = Qt.binding(() => 1.1 * Config.em);
            }
        }

        W.Label {
            id: texto
            width: parent.width - (seccion.iconos ? 1.6 * Config.em : 0)
            size: .86
            dim: true
            wrapMode: Text.Wrap
        }
    }

    Component.onCompleted: {
        Core.watch("wallpapers");
        Core.wallpaperDir(carpeta);
        _mirando = true;
        _vistos = Core.webNew.length;
        _salto();
    }
    Component.onDestruction: Core.unwatch("wallpapers")

    Connections {
        target: Settings

        function onJumpChanged() {
            seccion._salto();
        }
    }

    Connections {
        target: Core

        function onWebNewChanged() {
            if (seccion.pestana === "mis")
                seccion._vistos = Core.webNew.length;
        }
    }

    Chooser {
        id: chooser
        onChosen: path => Config.set("carpeta", path)
    }

    // Si no se pudo leer o crear la carpeta de fondos.
    Fallo {
        fuente: "wallpapers"
    }

    W.Group {
        objectName: "fondo"
        width: parent.width

        // El título, con el botón de la rotación automática (`.fh`).
        Item {
            width: parent.width
            height: rotacion.height + .5 * Config.em - 3

            W.Label {
                anchors.verticalCenter: rotacion.verticalCenter
                leftPadding: .3 * Config.em
                text: I18n.t("Fondo")
                size: .92
                weight: 650
                dim: true
            }

            RotChip {
                id: rotacion
                objectName: "rotacion"
                anchors.right: parent.right
            }
        }

        W.SetRow {
            objectName: "selector"
            label: I18n.t("Selector de fondos")
            desc: I18n.keys(seccion.atajo)

            W.Btn {
                kind: "t"
                icon: seccion.iconos ? "wallpaper" : ""
                text: I18n.t("Abrir")
                onClicked: Panels.toggle("fondos", Settings.screen)
            }
        }

        W.SetRow {
            objectName: "mc-web"
            full: true

            Pestanas {
                width: parent.width
                iconos: seccion.iconos
                options: [["mis", I18n.t("Mis fondos"), "photo_library", seccion.nuevos], ["web", I18n.t("Web"), "travel_explore", 0]]
                    .concat(seccion.crea ? [["crear", I18n.t("Crear"), "auto_awesome", 0]] : [])
                current: seccion.pestana
                onPicked: v => seccion.pestana = v
            }
        }

        W.SetRow {
            full: true
            visible: seccion.pestana === "mis"

            Thumbs {
                objectName: "miniaturas"
                width: parent.width
                iconos: seccion.iconos
            }
        }

        W.SetRow {
            objectName: "mc-esc"
            visible: seccion.pestana === "mis"
            icon: seccion.iconos ? "desktop_windows" : ""
            label: I18n.t("Un fondo distinto por escritorio")
            desc: seccion.porEspacio ? I18n.t("Al cambiar de espacio cambia el fondo") : I18n.t("Todos los espacios usan el mismo")

            W.Switch {
                objectName: "sw-espacio"
                checked: seccion.porEspacio
                onToggled: Wallpapers.setPorEspacio(!seccion.porEspacio)
            }
        }

        WebWalls {
            objectName: "web"
            width: parent.width
            visible: seccion.pestana === "web"
            iconos: seccion.iconos
        }

        Crear {
            objectName: "mc-gen"
            width: parent.width
            visible: seccion.pestana === "crear"
            iconos: seccion.iconos
        }

        W.SetRow {
            objectName: "carpeta"
            visible: seccion.pestana === "mis"
            label: I18n.t("Carpeta de fondos")
            desc: D.relHome(Core.wallpapers.dir, Config.home)
                + (seccion.sinSelector ? "\n" + I18n.t("Para cambiarla hace falta zenity o kdialog") : "")

            W.Btn {
                text: I18n.t("Abrir")
                onClicked: {
                    if (Core.wallpapers.dir !== "")
                        Quickshell.execDetached(["xdg-open", Core.wallpapers.dir]);
                }
            }

            W.Btn {
                text: I18n.t("Cambiar")
                enabled: !seccion.sinSelector
                opacity: enabled ? 1 : .45
                onClicked: chooser.pick("carpeta", Core.wallpapers.dir)
            }
        }

        W.SetRow {
            objectName: "otros"
            visible: seccion.pestana === "mis" && seccion.otros.length > 0
            icon: seccion.iconos ? "warning" : ""
            label: I18n.t("Hay otro programa de fondo corriendo: {0}", seccion.otros.join(", "))
            desc: I18n.t("Smooty pinta su propio fondo. Sacalo del arranque en tu archivo personal.")
        }
    }

    // La rotación automática de fondos, en Mis fondos.
    Column {
        objectName: "mc-rot"
        width: parent.width
        visible: seccion.pestana === "mis"
        spacing: .7 * Config.em

        W.Group {
            width: parent.width
            title: I18n.t("Rotación automática")

            W.SetRow {
                objectName: "fila-rotar"
                icon: seccion.iconos ? "autorenew" : ""
                label: I18n.t("Cambiar el fondo solo")
                desc: I18n.t("Va pasando por tus fondos; los colores siguen al nuevo")

                W.Switch {
                    objectName: "sw-rotar"
                    checked: seccion.rota
                    onToggled: Config.setAll(R.toggle(Config.c, Date.now()))
                }
            }

            W.SetRow {
                objectName: "fila-cada"
                // Apagada, atenuada y sin responder.
                dim: !seccion.rota
                enabled: seccion.rota
                label: I18n.t("Cada")

                W.Seg {
                    objectName: "seg-cada"
                    options: I18n.opts(R.CADA)
                    current: seccion.c.cada
                    onPicked: v => Config.setAll(R.every(v, Date.now()))
                }
            }

            W.SetRow {
                objectName: "orden"
                // Apagada, atenuada y sin responder.
                dim: !seccion.rota
                enabled: seccion.rota
                label: I18n.t("Orden")
                desc: seccion.c.orden === "azar" ? I18n.t("No repite ninguno hasta mostrarlos todos") : I18n.t("Como están en la carpeta")

                W.Seg {
                    objectName: "seg-orden"
                    options: I18n.opts(R.ORDEN)
                    current: seccion.c.orden
                    onPicked: v => Config.set("orden", v)
                }
            }

            W.SetRow {
                objectName: "fila-siguiente"
                // Apagada, atenuada y sin responder.
                dim: !seccion.rota
                enabled: seccion.rota
                label: I18n.t("Cambiar ahora")
                desc: I18n.t("La cuenta empieza de nuevo")

                W.Btn {
                    objectName: "siguiente"
                    icon: seccion.iconos ? "skip_next" : ""
                    text: I18n.t("Siguiente")
                    onClicked: Ctl.nextWall()
                }
            }
        }

        // `.rnote`: cuándo es el próximo cambio y de dónde salen los fondos.
        Row {
            x: .3 * Config.em
            width: parent.width - 2 * x
            spacing: .5 * Config.em

            Loader {
                active: seccion.iconos
                visible: active
                source: "../../bar/Icon.qml"
                onLoaded: {
                    item.text = "schedule";
                    item.color = Qt.binding(() => Theme.dim);
                    item.size = Qt.binding(() => 1.1 * Config.em);
                }
            }

            Column {
                width: parent.width - (seccion.iconos ? 1.6 * Config.em : 0)

                W.Label {
                    objectName: "estado-rotacion"
                    width: parent.width
                    text: R.status(seccion.c, seccion.ahora, seccion.rotables, Ctl.locked, I18n.t)
                    size: .86
                    weight: 650
                    wrapMode: Text.Wrap
                }

                W.Label {
                    objectName: "nota-rotacion"
                    width: parent.width
                    text: R.note(seccion.rotables, I18n.t)
                    size: .86
                    dim: true
                    wrapMode: Text.Wrap
                }
            }
        }

        // Con un fondo por escritorio, la rotación cambia solo el del espacio actual.
        Row {
            objectName: "nota-espacio"
            visible: seccion.porEspacio
            x: .3 * Config.em
            width: parent.width - 2 * x
            spacing: .5 * Config.em

            Loader {
                active: seccion.iconos
                visible: active
                anchors.verticalCenter: parent.verticalCenter
                source: "../../bar/Icon.qml"
                onLoaded: {
                    item.text = "desktop_windows";
                    item.color = Qt.binding(() => Theme.dim);
                    item.size = Qt.binding(() => 1.1 * Config.em);
                }
            }

            W.Label {
                width: parent.width - (seccion.iconos ? 1.6 * Config.em : 0)
                text: I18n.t("Con un fondo por escritorio, cambia solo el del espacio en el que estás.")
                size: .86
                dim: true
                wrapMode: Text.Wrap
            }
        }

        // Lo que falta para el próximo cambio se cuenta mientras se ve.
        Timer {
            interval: 1000
            repeat: true
            running: seccion.rota && parent.visible
            onTriggered: seccion.ahora = Date.now()
        }
    }

    // Los fondos animados, en Mis fondos: cuándo se pausan y si el de ahora se mueve.
    Column {
        objectName: "mc-anim"
        width: parent.width
        visible: seccion.pestana === "mis"
        spacing: .7 * Config.em

        W.Group {
            width: parent.width
            title: I18n.t("Fondos animados")

            W.SetRow {
                objectName: "fila-pausa"
                label: I18n.t("Pausar los fondos animados")

                W.Seg {
                    objectName: "seg-pausa"
                    options: I18n.opts(WP.PAUSA)
                    current: seccion.c.pausaAnimados
                    onPicked: v => Config.set("pausaAnimados", v)
                }
            }
        }

        // `#anst`: si se mueve el de ahora, o por qué no.
        Nota {
            objectName: "estado-animado"
            icono: ({ calma: "motion_photos_paused", sinvideo: "motion_photos_paused", fallo: "error", sinnada: "error", bloqueo: "pause_circle", juego: "sports_esports", fs: "pause_circle", win: "pause_circle", play: "play_circle" })[seccion.animado] || "image"
            textFormat: Text.StyledText
            text: seccion._estadoAnimado(seccion.animado)
        }

        Nota {
            objectName: "nota-bateria"
            icono: "battery_charging_50"
            text: I18n.t("Los fondos animados usan más batería.")
        }

        Nota {
            objectName: "nota-animados"
            icono: "movie"
            text: I18n.t("Mis fondos acepta videos cortos y GIF: los que tienen el ícono de reproducir se mueven. Con Movimiento reducido quedan en el primer cuadro.")
        }

        Nota {
            objectName: "sin-multimedia"
            visible: Wallpapers.sinMultimedia
            icono: "warning"
            text: I18n.t("Para que los videos se muevan hace falta qt6-multimedia; mientras, se ven quietos.")
        }
    }

    // Si no se pudieron calcular los colores (también los avisos de matugen).
    Fallo {
        fuente: "palette"
    }

    W.Group {
        width: parent.width
        title: I18n.t("Color")

        // La paleta por descripción, como `palRow` del prototipo: la IA devuelve tono y croma y
        // se aplica al instante, con Deshacer.
        W.SetRow {
            objectName: "mc-pal"
            visible: seccion.paletaIa
            label: I18n.t("Describí tus colores")
            desc: seccion.pal.last ? I18n.t("«{0}» → {1}", seccion.pal.q, seccion.pal.last[0]) : I18n.t("La IA arma una paleta y la aplica al instante")
            textFormat: Text.PlainText

            W.Field {
                id: campoPaleta
                objectName: "campo-paleta"
                width: 14 * Config.em
                h: 2.75
                pad: .9
                textSize: .95
                icon: seccion.iconos ? "auto_awesome" : ""
                placeholder: I18n.t("atardecer en la playa")
                onAccepted: t => IaExtras.paletaPedir(t)
            }

            W.Btn {
                objectName: "aplicar-paleta"
                kind: "p"
                enabled: !seccion.pal.busy
                opacity: enabled ? 1 : .45
                text: seccion.pal.busy ? I18n.t("Pensando…") : I18n.t("Aplicar")
                onClicked: {
                    if (campoPaleta.text.trim() === "")
                        campoPaleta.forceActiveFocus();
                    else
                        IaExtras.paletaPedir(campoPaleta.text);
                }
            }
        }

        // La paleta aplicada (cinco muestras, el motor y Deshacer) o el error.
        W.SetRow {
            visible: seccion.paletaIa && !seccion.pal.busy && (seccion.pal.undo || seccion.pal.error !== "")
            full: true

            Item {
                width: parent.width
                height: Math.max(muestras.height, deshacer.height, errorPaleta.height)

                Row {
                    id: muestras
                    visible: seccion.pal.undo && !!seccion.pal.last
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: .5 * Config.em

                    Row {
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 2

                        Repeater {
                            model: seccion.pal.last ? F.swatches(seccion.pal.last[1], seccion.pal.last[2]) : []

                            Rectangle {
                                required property string modelData
                                required property int index

                                objectName: "muestra-paleta"
                                width: 1.6 * Config.em
                                height: 1.6 * Config.em
                                radius: index === 0 || index === 4 ? .8 * Config.em : .25 * Config.em
                                color: modelData
                            }
                        }
                    }

                    P.EngineChip {
                        objectName: "chip-paleta"
                        anchors.verticalCenter: parent.verticalCenter
                        engine: IaExtras.chip(seccion.pal.engine)
                    }
                }

                W.Label {
                    id: errorPaleta
                    objectName: "error-paleta"
                    visible: seccion.pal.error !== ""
                    width: parent.width
                    anchors.verticalCenter: parent.verticalCenter
                    text: seccion.pal.error
                    color: Theme.err
                    size: .9
                    wrapMode: Text.Wrap
                }

                W.Btn {
                    id: deshacer
                    objectName: "deshacer-paleta"
                    visible: seccion.pal.undo
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    kind: "t"
                    icon: seccion.iconos ? "undo" : ""
                    text: I18n.t("Deshacer")
                    onClicked: IaExtras.paletaDeshacer()
                }
            }
        }

        W.SetRow {
            label: I18n.t("Origen")

            W.Seg {
                options: [["wallpaper", I18n.t("Del fondo")], ["tema", I18n.t("Tema fijo")]]
                current: seccion.c.fuente
                onPicked: v => Config.set("fuente", v)
            }
        }

        W.SetRow {
            objectName: "motor"
            visible: seccion.delFondo
            label: I18n.t("Motor")
            desc: seccion.matugen ? "" : I18n.t("Hace falta instalar matugen")

            W.Seg {
                objectName: "seg-motor"
                options: [["smooty", "Smooty"], ["matugen", "Matugen"]]
                current: seccion.c.motor
                // Sin matugen no hay qué elegir, salvo para volver a Smooty.
                enabled: seccion.matugen || seccion.c.motor === "matugen"
                opacity: enabled ? 1 : .45
                // Se atenúa entero: si no, se ven las piezas encimadas de cada botón.
                layer.enabled: !enabled
                onPicked: v => {
                    if (v !== "matugen" || seccion.matugen)
                        Config.set("motor", v);
                }
            }
        }

        W.SetRow {
            objectName: "color-principal"
            // Con matugen el color lo elige él.
            visible: seccion.delFondo && seccion.c.motor === "smooty"
            label: I18n.t("Color principal")

            Swatches {
                objectName: "muestras"
                seeds: Core.seeds
                current: seccion.c.semilla < Core.seeds.length ? seccion.c.semilla : 0
                onPicked: i => Config.set("semilla", i)
            }
        }

        W.SetRow {
            objectName: "temas"
            visible: !seccion.delFondo
            label: I18n.t("Tema")

            W.Seg {
                objectName: "seg-temas"
                // Más el que armó la IA, si hay.
                options: Object.keys(C.TH).map(k => [k, I18n.t(C.TH[k][0])])
                    .concat(seccion.c.iaPal.length === 3 ? [["ia", seccion.c.iaPal[0]]] : seccion.c.tema === "ia" ? [["ia", I18n.t("Tu paleta")]] : [])
                current: seccion.c.tema
                onPicked: v => Config.set("tema", v)
            }
        }

        W.SetRow {
            label: I18n.t("Intensidad")

            W.Seg {
                options: [["sobrio", I18n.t("Sobria")], ["vibrante", I18n.t("Vibrante")], ["intenso", I18n.t("Intensa")]]
                current: seccion.c.estilo
                onPicked: v => Config.set("estilo", v)
            }
        }

        W.SetRow {
            label: I18n.t("Modo")

            W.Seg {
                options: [["oscuro", I18n.t("Oscuro")], ["claro", I18n.t("Claro")]]
                current: seccion.c.modo
                onPicked: v => Config.set("modo", v)
            }
        }
    }

    W.Group {
        width: parent.width
        title: I18n.t("Superficies")

        W.SetRow {
            full: true

            W.RangeOpt {
                label: I18n.t("Redondez")
                key: "redondez"
                max: 150
                unit: " %"
            }
        }

        W.SetRow {
            full: true

            W.RangeOpt {
                label: I18n.t("Opacidad")
                key: "opacidad"
                min: 35
                unit: " %"
            }
        }

        W.SetRow {
            objectName: "desenfoque"
            label: I18n.t("Desenfoque")
            desc: seccion.desenfoca ? "" : Core.compositor === "sway" ? I18n.t("Sway no desenfoca.") : I18n.t("Niri todavía no desenfoca las capas.")

            W.Seg {
                objectName: "seg-desenfoque"
                options: [["si", I18n.t("Sí")], ["no", I18n.t("No")]]
                current: seccion.c.blur
                enabled: seccion.desenfoca
                opacity: enabled ? 1 : .45
                                layer.enabled: !enabled
                onPicked: v => Config.set("blur", v)
            }
        }
    }

    W.Group {
        width: parent.width
        title: I18n.t("Texto")

        W.SetRow {
            label: I18n.t("Letra")

            W.Seg {
                options: [["Google Sans Flex", "Google Sans"], ["Nunito", "Nunito"], ["Rubik", "Rubik"]]
                current: seccion.c.letra
                onPicked: v => Config.set("letra", v)
            }
        }

        W.SetRow {
            full: true

            W.RangeOpt {
                label: I18n.t("Tamaño general de la shell")
                key: "escala"
                min: 80
                max: 130
                unit: " %"
            }
        }
    }
}
