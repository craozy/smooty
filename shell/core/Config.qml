pragma Singleton
import QtQuick
import Quickshell
import Quickshell.Io
import "config.js" as C

// Ajustes guardados en ~/.config/smooty/config.json.
Singleton {
    id: root

    // Carpeta personal: con ella se expande `~/` en las rutas.
    readonly property string home: Quickshell.env("HOME")
    readonly property string dir: home + "/.config/smooty"
    // Siempre saneado; para cambiarlo, usar set().
    property var c: C.sanitize(null)
    // Tamaño de letra base, en píxeles.
    property real em: 16 * c.escala / 100

    // Ya se intentó leer config.json, y si se pudo, `c` ya lo tiene.
    readonly property bool leido: _leido
    property bool _leido: false

    // Cambios hechos con set() que todavía no se guardaron: le ganan a lo del disco.
    property var _cambios: ({})
    // config.json no se pudo leer: antes de guardar encima se respalda lo que tenía.
    property bool _roto: false
    property string _textoRoto: ""
    // Lo que se sabe que tiene config.json.roto en el disco. No alcanza con respaldo.text():
    // si una escritura falla, FileView se queda en memoria con el texto que no pudo escribir.
    property string _respaldado: ""
    // Se escribió el respaldo y falta leerlo para confirmar que llegó al disco.
    property bool _verificando: false

    function set(key, value) {
        setAll({ [key]: value });
    }

    // Varios ajustes de una vez: los demás ven un solo cambio.
    function setAll(changes) {
        c = C.sanitize(Object.assign({}, c, changes));
        _cambios = Object.assign({}, _cambios, changes);
        // Hasta leer config.json no se guarda: se pisaría lo que tiene.
        if (_leido)
            guardar.restart();
    }

    function _aplicar(text) {
        const r = C.leer(text, _cambios);
        _roto = r.roto;
        if (r.roto) {
            // Se conserva lo último bueno, en vez de volver todo a los valores por defecto.
            _textoRoto = text;
            console.warn("config.json está roto, se conserva lo anterior:", r.error);
            return;
        }
        if (JSON.stringify(r.c) !== JSON.stringify(c))
            c = r.c;
        // Un config.json de antes del asistente: la marca se guarda ya, para no migrar dos veces.
        if (r.migrado)
            guardar.restart();
    }

    // Después de escribir el respaldo: si está en el disco, recién ahí se guarda config.json.
    function _verificar() {
        if (!_verificando)
            return;
        _verificando = false;
        if (_roto && _respaldado === _textoRoto) {
            _roto = false;
            _guardar();
        } else if (_roto) {
            console.warn("El respaldo de config.json no quedó en el disco, no se guarda");
        }
    }

    function _guardar() {
        _cambios = {};
        archivo.setText(JSON.stringify(c, null, 1));
    }

    Binding { target: Motion; property: "rebote"; value: root.c.rebote }
    Binding { target: Motion; property: "velocidad"; value: root.c.velocidad }
    Binding { target: Motion; property: "still"; value: root.c.calma === "si" }

    FileView {
        id: archivo
        path: root.dir + "/config.json"
        watchChanges: true
        onFileChanged: reload()
        onLoaded: {
            root._aplicar(text());
            // Lo cambiado antes de leer se guarda recién ahora, ya sumado al archivo.
            if (!root._leido && Object.keys(root._cambios).length > 0)
                guardar.restart();
            root._leido = true;
        }
        onLoadFailed: error => {
            // Solo en el primer arranque: si desaparece después, se conserva lo que hay.
            if (!root._leido && error === FileViewError.FileNotFound)
                guardar.restart();
            root._leido = true;
        }
        // Recargar vuelve a armar la vigilancia, que no existe si el archivo no estaba.
        onSaved: reload()
        onSaveFailed: error => console.warn("No se pudo guardar config.json:", FileViewError.toString(error))
    }

    // Copia de un config.json roto, para no perder lo que tenía al guardar encima.
    FileView {
        id: respaldo
        path: archivo.path + ".roto"
        // Lo normal es que no exista: no hace falta avisarlo.
        printErrors: false
        onLoaded: {
            root._respaldado = text();
            root._verificar();
        }
        onLoadFailed: {
            root._respaldado = "";
            root._verificar();
        }
        // FileView avisa `saved` aunque falle el commit atómico: se lee antes de guardar config.json.
        // Mientras avisa no puede volver a leer, por eso reload() va después.
        onSaved: {
            root._verificando = true;
            Qt.callLater(respaldo.reload);
        }
        onSaveFailed: error => {
            console.warn("No se pudo respaldar config.json, no se guarda:", FileViewError.toString(error));
            // En memoria quedó el texto que no se pudo escribir: se vuelve a leer el disco,
            // para que el próximo intento lo escriba de nuevo.
            Qt.callLater(respaldo.reload);
        }
    }

    Timer {
        id: guardar
        interval: 300
        onTriggered: {
            // Si el respaldo ya tiene ese texto, setText no avisa `saved`: se guarda directo.
            if (root._roto && root._respaldado === root._textoRoto)
                root._roto = false;
            if (root._roto)
                respaldo.setText(root._textoRoto);
            else
                root._guardar();
        }
    }

    Component.onCompleted: Quickshell.execDetached(["mkdir", "-p", root.dir])
}
