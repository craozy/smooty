pragma Singleton
import QtQuick
import Quickshell
import Quickshell.Bluetooth
import "auris.js" as A

// Los auriculares Bluetooth conectados que informan batería (del módulo Bluetooth de Quickshell).
// Con varios, cuenta el de menor batería. Al bajar a 15 % o menos, avisa.
Singleton {
    id: root

    // [{name, level, device}], el de menor batería primero (ver auris.js).
    readonly property var list: A.list(Bluetooth.devices.values)
    readonly property bool shown: list.length > 0
    // La batería del de menor batería, de 0 a 100; -1 sin auriculares.
    readonly property int level: shown ? list[0].level : -1
    readonly property bool low: shown && level <= A.LOW

    property int _antes: -1

    // También al arrancar, si ya estaban con poca batería.
    function _revisar() {
        if (A.lowCrossed(_antes, level))
            Notifs.push({
                id: "smooty",
                appName: "Smooty",
                summary: I18n.t("Auriculares con poca batería: {0} %", level),
                body: I18n.t("Guardalos un rato en el estuche para cargarlos"),
                symbol: "battery_alert"
            }, null);
        _antes = level;
    }

    onLevelChanged: _revisar()
    Component.onCompleted: _revisar()
}
