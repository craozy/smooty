import QtQuick
import "."

QtObject {
    property string path
    property bool watchChanges
    property bool printErrors: true
    property string disco: ""
    property int guardados: 0

    signal fileChanged
    signal loaded
    signal loadFailed(int error)
    signal saved
    signal saveFailed(int error)

    function text() { return disco; }
    // Como el FileView real: si el texto es el que ya tiene, no escribe ni avisa `saved`.
    function setText(t) {
        if (t === disco)
            return;
        disco = t;
        guardados++;
        Stub.escrituras.push(path);
        saved();
    }
    function reload() { loaded(); }

    Component.onCompleted: {
        Stub.archivos[path] = this;
        if (path.endsWith(".roto"))
            Stub.respaldo = this;
        else if (path.endsWith("config.json"))
            Stub.archivo = this;
    }
}
