import QtQuick
import "."

QtObject {
    property string path
    property bool watchChanges
    property bool printErrors: true
    property string disco: ""
    // Si el archivo está en el disco; si no, reload() avisa loadFailed.
    property bool existe: true
    property int guardados: 0
    // Si es true, setText falla: como el FileView real, el texto queda en memoria aunque no esté en el disco.
    property bool falla: false
    // Si es true, setText avisa `saved` pero no llega al disco, como un commit atómico que falla.
    property bool pierde: false
    // Lo que tiene en memoria si no coincide con el disco; null si coincide.
    property var memoria: null
    // Avisando el fin de una escritura: como el real, mientras tanto reload() no lee.
    property bool _operando: false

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
        _operando = true;
        if (falla) {
            memoria = t;
            saveFailed(FileViewError.Unknown);
        } else if (pierde) {
            memoria = t;
            saved();
        } else {
            disco = t;
            existe = true;
            memoria = null;
            guardados++;
            Stub.escrituras.push(path);
            saved();
        }
        _operando = false;
    }
    function reload() {
        if (_operando)
            return;
        memoria = null;
        if (existe) {
            loaded();
        } else {
            // Una lectura fallida deja el texto vacío.
            disco = "";
            loadFailed(FileViewError.FileNotFound);
        }
    }

    Component.onCompleted: {
        Stub.archivos[path] = this;
        if (path.endsWith(".roto"))
            Stub.respaldo = this;
        else if (path.endsWith("config.json"))
            Stub.archivo = this;
    }
}
