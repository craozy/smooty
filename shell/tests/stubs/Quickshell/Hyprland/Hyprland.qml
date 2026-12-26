pragma Singleton
import QtQuick

// Las ventanas de Hyprland: el test pone en `toplevels.values` objetos con `address` y `wayland`.
QtObject {
    property var toplevels: ({ values: [] })
}
