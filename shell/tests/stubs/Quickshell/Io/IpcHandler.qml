import QtQuick

// Las funciones las llama el test, como lo haría `qs ipc call`.
QtObject {
    property string target
    property bool enabled: true
}
