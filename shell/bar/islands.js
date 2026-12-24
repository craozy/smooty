.pragma library

// Lo que muestran las islas de red, notificaciones, sistema y clima.

// Cada cuánto se actualiza el clima, y la primera espera para reintentar sin datos; en ms.
var REFRESH = 30 * 60 * 1000;
var FIRST_RETRY = 60 * 1000;

// La espera se duplica en cada intento, sin pasar de REFRESH.
function nextRetry(ms) {
    return Math.min(REFRESH, ms * 2);
}

// Ícono de la red; vacío si no se puede saber nada de la red.
function netIcon(net) {
    if (!net.available)
        return '';
    return net.kind === 'ethernet' ? 'lan' : net.kind === 'wifi' ? 'wifi' : 'wifi_off';
}

// Texto de la insignia de la campana; vacío sin notificaciones.
function badge(n) {
    return n === 0 ? '' : String(n);
}

function bellIcon(dnd) {
    return dnd ? 'notifications_paused' : 'notifications';
}

// Pares [ícono, texto] de la isla de sistema. Sin GPU (`null`) queda solo la CPU.
function sysParts(sys) {
    const parts = [['memory', sys.cpu + ' %']];
    if (sys.gpu !== null)
        parts.push(['developer_board', sys.gpu + ' %']);
    return parts;
}

// El clima se muestra solo si hay una ciudad escrita y los datos son de esa ciudad.
function weatherShown(c, w) {
    return c.city !== '' && !!w && w.city === c.city;
}

function clamp(v, a, b) {
    return Math.min(b, Math.max(a, v));
}

// Ícono de la batería en seis rayas, como `battery_${…}_bar` del prototipo; `p` de 0 a 100.
function batIcon(p) {
    return 'battery_' + Math.round(clamp(p, 0, 100) / 100 * 6) + '_bar';
}

// Cuánto se llena el anillo de la red (0 a 100): la señal del wifi; el cable, lleno.
function netLevel(icon, signal) {
    return icon === 'wifi' ? signal : icon === 'lan' ? 100 : 0;
}

// El porcentaje de la red en el estilo Texto: la señal del wifi; sin wifi, una raya.
function netText(icon, signal) {
    return icon === 'wifi' ? signal + ' %' : '–';
}

// El gráfico chico del estilo Onda, como `skp()` del prototipo, en un cuadro de `w` × `h`:
// el relleno (`area`) y la línea (`line`) como paths SVG. Con menos de dos valores, nada.
function spark(values, w, h) {
    const n = values.length;
    if (n < 2)
        return { area: '', line: '' };
    const p = values.map((v, i) => +(i * w / (n - 1)).toFixed(1) + ' ' + +(h * (15 - clamp(v, 0, 100) / 100 * 14) / 16).toFixed(1));
    const line = 'M' + p.join('L');
    return { area: line + 'L' + w + ' ' + h + 'L0 ' + h + 'Z', line: line };
}
