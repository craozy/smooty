pragma Singleton
import QtQuick

// Las apps instaladas: el test asigna `applications.values`.
QtObject {
    property var applications: ({ values: [] })
}
