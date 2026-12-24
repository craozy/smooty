.pragma library
.import "../i18n/i18n.js" as I

// Textos y datos del Dashboard, como `dash()` del prototipo. `t` traduce (I18n.t); sin él, español.

var M3 = ['enero', 'febrero', 'marzo', 'abril', 'mayo', 'junio', 'julio', 'agosto', 'septiembre', 'octubre', 'noviembre', 'diciembre'];
var DD = ['domingo', 'lunes', 'martes', 'miércoles', 'jueves', 'viernes', 'sábado'];

function dateLong(d, t) {
    const tr = t || I.es;
    return tr('{0} {1} de {2}', tr(DD[d.getDay()]), d.getDate(), tr(M3[d.getMonth()]));
}

function monthTitle(d, t) {
    const m = (t || I.es)(M3[d.getMonth()]);
    return m[0].toUpperCase() + m.slice(1);
}

function weatherLine(w, t) {
    const tr = t || I.es;
    return w ? tr('{0}, máxima {1}°', tr(w.desc), w.max) : '';
}

// [nombre, valor, unidad] de cada medidor; el valor es null si no se sabe.
function gauges(sys, t) {
    const v = k => sys && sys[k] !== undefined ? sys[k] : null;
    return [['CPU', v('cpu'), '%'], ['GPU', v('gpu'), '%'], ['RAM', v('ram'), '%'], [(t || I.es)('Temp.'), v('temp'), '°']];
}
