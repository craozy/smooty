import QtQuick
import "."

QtObject {
    property string path
    property bool watchChanges
    property string disco: ""
    property int guardados: 0

    signal fileChanged
    signal loaded
    signal loadFailed(int error)
    signal saved
    signal saveFailed(int error)

    function text() { return disco; }
    function setText(t) { disco = t; guardados++; Stub.escrituras.push(path); saved(); }
    function reload() { loaded(); }

    Component.onCompleted: {
        if (path.endsWith(".roto"))
            Stub.respaldo = this;
        else
            Stub.archivo = this;
    }
}
