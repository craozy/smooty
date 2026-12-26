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
// el foco (recién cuando el panel terminó de cerrarse: ver `Panels.settled`); lo elegido va por
// su entrada, nunca en los argumentos. Si no hay ventana con el foco,
// si se eligió «Copiar» o si wtype no anda, se copia con wl-copy y se avisa.
Singleton {
    id: root

    readonly property string rutaDatos: K.localPath(Qt.resolvedUrl("../data/emojis.json"))
    // Los emojis, como los arma `E.leer` (con el castellano y el idioma de la shell); null hasta
    // leerlos (o si no se pudieron leer).
    readonly property var datos: _crudo !== "" ? E.leer(_crudo, I18n.lang) : null
    // No se pudieron leer los datos.
    readonly property bool roto: _falta || (_crudo !== "" && datos === null)
    // El texto de shell/data/emojis.json, y si no estaba.
    property string _crudo: ""
    property bool _falta: false
    // Los últimos elegidos, primero el más nuevo (con su tono).
    property var recientes: E.DE_FABRICA.slice()
    // Ya se leyó emojis.json: recién ahí se guarda encima.
    property bool _listo: false
    // Lo que wtype está escribiendo, y lo elegido que espera para escribirse.
    property string _texto: ""
    property string _cola: ""
    // El monitor donde se eligió lo que espera: solo cuenta que se cierren los paneles de ese.
    property string _pantalla: ""
    // El panel ya se cerró del todo (o se cansó de esperar) y wtype está escribiendo.
    property bool _soltado: true
    property bool _escribiendo: false

    function elegir(s) {
        recientes = E.sumarReciente(recientes, s);
        guardar.restart();
        // Hay dónde escribir: una ventana con el foco.
        const ventana = Core.windowApp !== "" || Core.windowTitle !== "";
        const pantalla = Panels.shown.screen;
        Panels.close();
        if (Config.c.emoAl === "escribir" && ventana) {
            // Se escribe recién cuando el panel terminó de cerrarse; lo que se elija mientras
            // tanto (o mientras wtype escribe) va después.
            _cola += s;
            _pantalla = pantalla;
            _soltado = false;
            limite.restart();
        } else {
            _copiar(s, false);
        }
    }

    // El teclado ya debería estar en la ventana. Con un panel abierto otra vez (en cualquier
    // monitor) se sigue esperando: wtype escribiría en él; cuando se cierre, vuelve a probar. Con
    // la sesión bloqueada, lo que espera queda copiado.
    function _soltar() {
        limite.stop();
        if (Panels.current !== "")
            return;
        _soltado = true;
        if (Ctl.locked && _cola !== "") {
            const t = _cola;
            _cola = "";
            _copiar(t, true);
            return;
        }
        _escribirCola();
    }

    // Escribe lo que espera, si el teclado ya volvió a la ventana y wtype no está escribiendo.
    function _escribirCola() {
        if (!_soltado || _escribiendo || _cola === "")
            return;
        if (Panels.current !== "" || Ctl.locked) {
            _soltado = false;
            return;
        }
        _texto = _cola;
        _cola = "";
        _escribiendo = true;
        escribir.enviar(F.TYPE, _texto);
    }

    // wtype terminó (`ok`) o no anduvo: lo que no se escribió queda copiado.
    function _escrito(ok) {
        _escribiendo = false;
        if (!ok)
            _copiar(_texto, true);
        _escribirCola();
    }

    function borrarRecientes() {
        recientes = [];
        guardar.restart();
    }

    // Copia `texto`; `fallo`: no se pudo escribir.
    function _copiar(texto, fallo) {
        copiar.enviar(F.COPY, texto);
        Panels.tip("content_copy", fallo ? I18n.t("No se pudo escribir: quedó copiado") : I18n.t("Copiado"), texto);
    }

    function _sinCopiar() {
        Panels.tip("error", I18n.t("No se pudo copiar con wl-copy."), "");
    }

    FileView {
        id: archivoDatos
        path: root.rutaDatos
        onLoaded: {
            root._crudo = text();
            if (root.roto)
                console.warn("No se pudieron leer los emojis de", root.rutaDatos);
        }
        onLoadFailed: root._falta = true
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

    // El panel terminó de cerrarse: un momento para que el compositor devuelva el teclado a la
    // ventana. Si no avisa (la barra sigue con un aviso de paso, por ejemplo), al segundo igual.
    Connections {
        target: Panels

        function onSettled(screen) {
            if (!root._soltado && (screen === root._pantalla || root._pantalla === ""))
                espera.restart();
        }

        // Se cerró un panel abierto mientras se esperaba (quizás en otro monitor): si su monitor
        // no avisa, al rato igual.
        function onShownChanged() {
            if (!root._soltado && Panels.current === "" && !espera.running)
                limite.restart();
        }
    }

    Timer {
        id: espera
        interval: 80
        onTriggered: root._soltar()
    }

    Timer {
        id: limite
        interval: 1000
        onTriggered: espera.restart()
    }

    Entrada {
        id: escribir
        objectName: "emojis-escribir"
        onFallo: root._escrito(false)
        onExited: code => root._escrito(code === 0)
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
