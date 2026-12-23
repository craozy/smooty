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
