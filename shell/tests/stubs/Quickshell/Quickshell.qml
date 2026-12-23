pragma Singleton
import QtQuick

QtObject {
    property var ejecutado: []
    // Los monitores: el test los asigna.
    property var screens: []
    function env(name) { return name === "HOME" ? "/home/prueba" : null; }
    function execDetached(command) { ejecutado.push(command); }
    // Como con `check`: un ícono que no está en el tema no tiene ruta.
    function iconPath(name, check) { return ""; }
}
