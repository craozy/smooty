pragma Singleton
import QtQuick

// Las ventanas abiertas: el test pone en `toplevels.values` objetos con `fullscreen`,
// `minimized` y `screens` ([{name}]).
QtObject {
    property var toplevels: ({ values: [] })
}
