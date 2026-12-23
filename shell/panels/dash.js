.pragma library

// Textos y datos del Dashboard, como `dash()` del prototipo.

var M3 = ['enero', 'febrero', 'marzo', 'abril', 'mayo', 'junio', 'julio', 'agosto', 'septiembre', 'octubre', 'noviembre', 'diciembre'];
var DD = ['domingo', 'lunes', 'martes', 'miércoles', 'jueves', 'viernes', 'sábado'];

function dateLong(d) {
    return DD[d.getDay()] + ' ' + d.getDate() + ' de ' + M3[d.getMonth()];
}

function monthTitle(d) {
    const m = M3[d.getMonth()];
    return m[0].toUpperCase() + m.slice(1);
}

function weatherLine(w) {
    return w ? w.desc + ', máxima ' + w.max + '°' : '';
}

// [nombre, valor, unidad] de cada medidor; el valor es null si no se sabe.
function gauges(sys) {
    const v = k => sys && sys[k] !== undefined ? sys[k] : null;
    return [['CPU', v('cpu'), '%'], ['GPU', v('gpu'), '%'], ['RAM', v('ram'), '%'], ['Temp.', v('temp'), '°']];
}
