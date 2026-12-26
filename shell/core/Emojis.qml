pragma Singleton
import QtQuick
import Quickshell
import Quickshell.Io
import "core.js" as K
import "iaf.js" as F
import "../panels/emojis.js" as E

// El selector de emojis (Super + .): los datos de shell/data/emojis.json (se leen la primera vez
// que se abre), los recientes en ~/.config/smooty/emojis.json y qué pasa al elegir uno. Con
// «Escribir», se cierra el panel (el teclado vuelve a la ventana) y wtype lo escribe donde está
// el foco; lo elegido va por su entrada, nunca en los argumentos. Si no hay ventana con el foco,
// si se eligió «Copiar» o si wtype no anda, se copia con wl-copy y se avisa.
Singleton {
    id: root

    readonly property string rutaDatos: K.localPath(Qt.resolvedUrl("../data/emojis.json"))
    // Los emojis, como los arma `E.leer`; null hasta leerlos (o si no se pudieron leer).
    property var datos: null
    // No se pudieron leer los datos.
    property bool roto: false
    // Los últimos elegidos, primero el más nuevo (con su tono).
    property var recientes: E.DE_FABRICA.slice()
    // Ya se leyó emojis.json: recién ahí se guarda encima.
    property bool _listo: false
    // Lo que se está escribiendo o copiando.
    property string _texto: ""

    function elegir(s) {
        recientes = E.sumarReciente(recientes, s);
        guardar.restart();
        // Hay dónde escribir: una ventana con el foco.
        const ventana = Core.windowApp !== "" || Core.windowTitle !== "";
        Panels.close();
        _texto = s;
        if (Config.c.emoAl === "escribir" && ventana)
            espera.restart();
        else
            _copiar(false);
    }

    function borrarRecientes() {
        recientes = [];
        guardar.restart();
    }

    // `fallo`: no se pudo escribir.
    function _copiar(fallo) {
        copiar.enviar(F.COPY, _texto);
        Panels.tip("content_copy", fallo ? I18n.t("No se pudo escribir: quedó copiado") : I18n.t("Copiado"), _texto);
    }

    function _sinCopiar() {
        Panels.tip("error", I18n.t("No se pudo copiar con wl-copy."), "");
    }

    FileView {
        id: archivoDatos
        path: root.rutaDatos
        onLoaded: {
            root.datos = E.leer(text());
            root.roto = root.datos === null;
            if (root.roto)
                console.warn("No se pudieron leer los emojis de", root.rutaDatos);
        }
        onLoadFailed: root.roto = true
    }

    FileView {
        id: archivo
        path: Config.dir + "/emojis.json"
        // Lo normal la primera vez es que no exista: no hace falta avisarlo.
        printErrors: false
        onLoaded: {
            root.recientes = E.leerRecientes(text());
            root._listo = true;
        }
        onLoadFailed: {
            root.recientes = E.DE_FABRICA.slice();
            root._listo = true;
        }
        onSaveFailed: error => console.warn("No se pudo guardar emojis.json:", FileViewError.toString(error))
    }

    Timer {
        id: guardar
        interval: 300
        onTriggered: {
            if (root._listo)
                archivo.setText(E.guardar(root.recientes));
        }
    }

    // El panel ya soltó el teclado: un momento para que el compositor se lo devuelva a la ventana.
    Timer {
        id: espera
        interval: 200
        onTriggered: escribir.enviar(F.TYPE, root._texto)
    }

    Entrada {
        id: escribir
        objectName: "emojis-escribir"
        onFallo: root._copiar(true)
        onExited: code => {
            if (code !== 0)
                root._copiar(true);
        }
    }

    Entrada {
        id: copiar
        objectName: "emojis-copiar"
        onFallo: root._sinCopiar()
        onExited: code => {
            if (code !== 0)
                root._sinCopiar();
        }
    }
}
