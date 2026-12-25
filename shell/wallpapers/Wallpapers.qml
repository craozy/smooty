pragma Singleton
import QtQuick
import Quickshell
import "../core"
import "../core/core.js" as K
import "../core/rotacion.js" as R
import "espacios.js" as E

// Lo de los fondos que sigue con el panel cerrado: elegir una imagen de la persona y el fondo de
// cada espacio (ver espacios.js).
Singleton {
    id: root

    // La imagen recién agregada: el selector se abre en ella.
    property string added: ""
    property string _screen: ""

    // Un fondo distinto por escritorio: el espacio en el que estás y el fondo de ahora, que es
    // el suyo. Lo que cambie el fondo de ahora (Mis fondos, el selector, la Web, la rotación) se
    // le guarda a ese espacio; al pasar a otro, su fondo pasa a ser el de ahora.
    readonly property bool porEspacio: Config.leido && Config.c.porEspacio === "si"
    readonly property int espacio: E.focused(Core.outputs)
    property int _espacio: 0
    // El último fondo de ahora que se vio: se mira con cada cambio de la configuración (con un
    // enlace, guardarlo en la configuración lo volvería a calcular mientras avisa).
    property string _actual: ""
    // Las islas de los espacios de cada barra: de su botón crece el fondo del espacio.
    property var _islas: []

    // El panel se queda con el teclado y tapa la ventana del sistema: se cierra mientras se
    // elige y vuelve con la imagen nueva.
    function add() {
        _screen = Panels.shown.screen;
        Panels.close();
        sumar.pick();
    }

    // Prende o apaga un fondo por escritorio. Al prenderlo, los espacios que no tienen uno
    // reciben los de Mis fondos, siguiendo desde el de ahora.
    function setPorEspacio(on) {
        if (!on) {
            Config.set("porEspacio", "no");
            return;
        }
        _espacio = espacio;
        const pool = R.pool(K.FONDOS, Core.fondosDir, Core.wallpapers.files);
        Config.setAll({
            porEspacio: "si",
            fondosEspacio: E.turnOn(Config.c.fondosEspacio, pool, _ahora(), espacio, Config.c.espacios, K.FONDOS, Core.fondosDir)
        });
    }

    // El fondo de cada espacio de la barra (1 a `espacios`), por ruta; los que no tienen, el de ahora.
    function paths() {
        const out = [];
        for (let t = 1; t <= Config.c.espacios; t++)
            out.push(E.wallOf(Object.assign({}, Config.c, { porEspacio: "si" }), t, _ahora(), K.FONDOS, Core.fondosDir, Config.home));
        return out;
    }

    // Le da `path` al espacio `ws` sin tocar el de ahora (otro espacio).
    function assign(ws, path) {
        Config.set("fondosEspacio", E.assign(Config.c.fondosEspacio, ws, E.entry(path, K.FONDOS, Core.fondosDir)));
    }

    // La isla de espacios de una barra (Tags) avisa que está, y que se va.
    function addTags(isla) {
        _islas = _islas.concat([isla]);
    }

    function removeTags(isla) {
        _islas = _islas.filter(x => x !== isla);
    }

    // El centro del botón del espacio `ws` en la barra del monitor `screen`; null si no se ve.
    function tagPoint(screen, ws) {
        for (const isla of _islas) {
            const p = isla.output === screen ? isla.spot(ws) : null;
            if (p)
                return p;
        }
        return null;
    }

    function _ahora() {
        return K.wallpaperPath(Config.c, Core.fondosDir, Config.home);
    }

    function _pasar() {
        if (espacio === _espacio)
            return;
        _espacio = espacio;
        if (!porEspacio || espacio === 0)
            return;
        const e = Config.c.fondosEspacio[String(espacio)];
        // Uno sin fondo (más allá de los de la barra, o recién sumado) se queda con el de ahora.
        if (!e)
            assign(espacio, _ahora());
        else if (E.path(e, K.FONDOS, Core.fondosDir, Config.home) !== _ahora())
            Config.setAll(E.changes(e, K.FONDOS));
    }

    function _guardar() {
        const a = _ahora();
        if (a === _actual)
            return;
        _actual = a;
        if (!porEspacio || espacio === 0 || espacio !== _espacio)
            return;
        if (Config.c.fondosEspacio[String(espacio)] !== E.entry(a, K.FONDOS, Core.fondosDir))
            assign(espacio, a);
    }

    onEspacioChanged: _pasar()
    onPorEspacioChanged: _espacio = espacio
    Component.onCompleted: {
        _espacio = espacio;
        _actual = _ahora();
    }

    Connections {
        target: Config

        function onCChanged() {
            root._guardar();
        }
    }

    Add {
        id: sumar
        onAdded: path => {
            root.added = path;
            if (Panels.current !== "fondos")
                Panels.toggle("fondos", root._screen);
        }
    }
}
