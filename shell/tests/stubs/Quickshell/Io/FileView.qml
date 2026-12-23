import QtQuick
import "."

QtObject {
    property string path
    property bool watchChanges
    property bool printErrors: true
    property string disco: ""
    property int guardados: 0
    // Si es true, setText falla: como el FileView real, el texto queda en memoria aunque no esté en el disco.
    property bool falla: false
    // Lo que tiene en memoria si no coincide con el disco; null si coincide.
    property var memoria: null

    signal fileChanged
    signal loaded
    signal loadFailed(int error)
    signal saved
    signal saveFailed(int error)

    function text() { return memoria !== null ? memoria : disco; }
    // Como el FileView real: si el texto es el que ya tiene, no escribe ni avisa `saved`.
    function setText(t) {
        if (t === text())
            return;
        if (falla) {
            memoria = t;
            saveFailed(FileViewError.Unknown);
            return;
        }
        disco = t;
        memoria = null;
        guardados++;
        Stub.escrituras.push(path);
        saved();
    }
    function reload() {
        memoria = null;
        loaded();
    }

    Component.onCompleted: {
        Stub.archivos[path] = this;
        if (path.endsWith(".roto"))
            Stub.respaldo = this;
        else if (path.endsWith("config.json"))
            Stub.archivo = this;
    }
}
