pragma Singleton
import QtQuick

QtObject {
    property var ejecutado: []
    // Los monitores: el test los asigna.
    property var screens: []
    // Recarga en vivo al cambiar un .qml.
    property bool watchFiles: true
    function env(name) {
        return name === "HOME" ? "/home/prueba" : name === "LANG" ? "es_AR.UTF-8" : name === "XDG_RUNTIME_DIR" ? "/run/user/1000" : null;
    }
    function execDetached(command) { ejecutado.push(command); }
    // Como con `check`: un ícono que no está en el tema no tiene ruta.
    function iconPath(name, check) { return ""; }
}
