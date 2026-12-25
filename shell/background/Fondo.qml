import QtQuick
import "../core"
import "../core/core.js" as K
import "../wallpapers"
import "../wallpapers/espacios.js" as E

// Lo que se ve de fondo en un monitor (`screenName`): el de su espacio activo si hay un fondo
// por escritorio, si no el de siempre. Al pasar a otro espacio, el nuevo crece desde su botón
// en la barra; lo demás, desde donde se eligió (`Ctl.wallFrom`). Wallpaper lo dibuja con la
// máscara de `reveal`.
Item {
    id: root

    property string screenName: ""
    // Punto desde el que crece la próxima transición.
    property point origin: Qt.point(width / 2, 0)
    readonly property alias reveal: circulo
    readonly property int espacio: _estado[0]
    // Nombrarlo lo crea: es quien le guarda a cada espacio lo que cambia el fondo de ahora (la
    // rotación, por ejemplo), aunque no esté la isla de los espacios en la barra.
    readonly property bool _sinc: Wallpapers.porEspacio

    // El espacio activo y su fondo, juntos: así al pasar de espacio se sabe desde dónde crece
    // antes de cambiar la imagen. Hasta leer config.json no se sabe cuál es: así no arranca con otro.
    readonly property var _estado: {
        const ws = E.active(Core.outputFor(screenName));
        if (!Config.leido)
            return [ws, ""];
        return [ws, E.wallOf(Config.c, ws, K.wallpaperPath(Config.c, Core.fondosDir, Config.home), K.FONDOS, Core.fondosDir, Config.home)];
    }
    property int _espacio: 0

    function _poner() {
        const [ws, path] = _estado;
        if (ws !== _espacio) {
            _espacio = ws;
            if (path !== circulo.path)
                origin = Wallpapers.tagPoint(screenName, ws) || Qt.point(width / 2, Config.c.lugar === "abajo" ? height : 0);
        }
        circulo.path = path;
    }

    on_EstadoChanged: _poner()
    Component.onCompleted: _poner()

    Connections {
        target: Ctl

        function onWallFrom(screen, x, y) {
            if (screen === root.screenName)
                root.origin = Qt.point(x, y);
        }
    }

    CircleReveal {
        id: circulo
        anchors.fill: parent
        origin: root.origin
        still: Motion.still
    }
}
