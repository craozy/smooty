pragma Singleton
import QtQuick
import "."

// Como el de Quickshell: `displayDevice` siempre existe; sin batería no es `isLaptopBattery`.
QtObject {
    property UPowerDevice displayDevice: UPowerDevice {}
    property bool onBattery: false
}
