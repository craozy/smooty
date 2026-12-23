.pragma library

// Ajustes → Pantalla: las opciones de cada monitor y el pedido `set_display`.
// `m` es un monitor como lo da el evento `display` del núcleo.

// Las opciones del prototipo: [valor, texto].
var SCALES = [[100, '100 %'], [125, '125 %'], [150, '150 %'], [200, '200 %']];
var ROTS = [[0, 'Normal'], [90, '90°'], [180, '180°']];
var VRR = [['no', 'Nunca'], ['juego', 'Pantalla completa'], ['si', 'Siempre']];

// Los modos de `m`, con el actual aunque falte en la lista.
function _modes(m) {
    const list = (m.modes || []).slice();
    if (!list.some(o => o.width === m.mode.width && o.height === m.mode.height && o.hz === m.mode.hz))
        list.push(m.mode);
    return list;
}

// [['WxH', 'W × H']], sin repetir y de mayor a menor área.
function resolutions(m) {
    const seen = {};
    const list = [];
    for (const o of _modes(m)) {
        const key = o.width + 'x' + o.height;
        if (!seen[key]) {
            seen[key] = true;
            list.push(o);
        }
    }
    list.sort((a, b) => b.width * b.height - a.width * a.height || b.width - a.width);
    return list.map(o => [o.width + 'x' + o.height, o.width + ' × ' + o.height]);
}

// [[hz, 'N Hz']] de la resolución `w`×`h`, de menor a mayor. Los que se ven iguales
// (60 y 59,94) quedan en uno: el actual si es uno de ellos, si no el más alto.
function rates(m, w, h) {
    const byLabel = {};
    for (const o of _modes(m)) {
        if (o.width !== w || o.height !== h)
            continue;
        const n = Math.round(o.hz);
        const kept = byLabel[n];
        const isCurrent = o.width === m.mode.width && o.height === m.mode.height && o.hz === m.mode.hz;
        if (kept === undefined || isCurrent || (!kept.current && o.hz > kept.hz))
            byLabel[n] = { hz: o.hz, current: isCurrent };
    }
    return Object.keys(byLabel)
        .map(Number)
        .sort((a, b) => a - b)
        .map(n => [byLabel[n].hz, n + ' Hz']);
}

// El pedido para `set_display`: lo de ahora en `m` con `change` encima (en las mismas
// unidades: escala como fracción, rotación en grados). Al cambiar la resolución sin decir
// la frecuencia, va la más alta de esa resolución.
function request(m, change) {
    const out = {
        width: m.mode.width,
        height: m.mode.height,
        hz: m.mode.hz,
        scale: m.scale,
        transform: m.transform,
        vrr: m.vrr
    };
    for (const k in change)
        out[k] = change[k];
    const resized = 'width' in change && (change.width !== m.mode.width || change.height !== m.mode.height);
    if (resized && !('hz' in change)) {
        const list = rates(m, out.width, out.height);
        out.hz = list.length > 0 ? Math.max.apply(null, list.map(r => r[0])) : out.hz;
    }
    return out;
}

// Si aplicar `cfg` no cambiaría nada en `m`.
function same(m, cfg) {
    return cfg.width === m.mode.width && cfg.height === m.mode.height && cfg.hz === m.mode.hz
        && cfg.scale === m.scale && cfg.transform === m.transform && cfg.vrr === m.vrr;
}
