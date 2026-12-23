import QtQuick

// Como el de Quickshell: un modelo que sigue a `values` sin rehacer las filas de lo que no
// cambió (compara por identidad). El delegado recibe `modelData`. Solo para valores únicos
// que sean QObject.
ListModel {
    id: modelo

    property var values: []

    // Lo que hay hoy en el modelo, en orden.
    property var _puestos: []

    function _seguir() {
        const nuevos = Array.from(values || []);
        const puestos = _puestos.slice();
        for (let i = puestos.length - 1; i >= 0; i--) {
            if (nuevos.indexOf(puestos[i]) < 0) {
                puestos.splice(i, 1);
                modelo.remove(i);
            }
        }
        for (let i = 0; i < nuevos.length; i++) {
            const ya = puestos.indexOf(nuevos[i]);
            if (ya === i)
                continue;
            if (ya < 0) {
                puestos.splice(i, 0, nuevos[i]);
                modelo.insert(i, { modelData: nuevos[i] });
            } else {
                puestos.splice(i, 0, puestos.splice(ya, 1)[0]);
                modelo.move(ya, i, 1);
            }
        }
        _puestos = puestos;
    }

    onValuesChanged: _seguir()
    Component.onCompleted: _seguir()
}
