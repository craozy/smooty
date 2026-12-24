pragma Singleton
import QtQuick
import Quickshell
import "../core"

// Lo del selector de fondos que sigue con el panel cerrado: elegir una imagen de la persona.
Singleton {
    id: root

    // La imagen recién agregada: el selector se abre en ella.
    property string added: ""
    property string _screen: ""

    // El panel se queda con el teclado y tapa la ventana del sistema: se cierra mientras se
    // elige y vuelve con la imagen nueva.
    function add() {
        _screen = Panels.shown.screen;
        Panels.close();
        sumar.pick();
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
