pragma Singleton
import QtQuick

QtObject {
    property var ejecutado: []
    function env(name) { return name === "HOME" ? "/home/prueba" : null; }
    function execDetached(command) { ejecutado.push(command); }
}
