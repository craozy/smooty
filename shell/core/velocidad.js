.pragma library
.import "../panels/launcher.js" as L
.import "../i18n/i18n.js" as I

// La velocidad de internet, como `nF`, `nT` y `nN` del prototipo. Las muestras llegan del núcleo
// (`net_speed`, una por segundo, en bytes).

// Un decimal siempre, con la coma del idioma de `t`.
function one(v, t) {
    const r = Math.round(v * 10), comma = (t || I.es)('1.234,5')[5];
    return L.fmt(Math.floor(r / 10), t) + comma + (r % 10);
}

// Bytes por segundo en MB/s (`mb`) o en Mbit/s (`mbit`); lo chico, en KB/s o kbit/s.
function speed(v, unit, t) {
    if (unit === 'mbit') {
        const b = v * 8;
        return b >= 1e6 ? one(b / 1e6, t) + ' Mbit/s' : Math.round(b / 1e3) + ' kbit/s';
    }
    return v >= 1e6 ? one(v / 1e6, t) + ' MB/s' : Math.round(v / 1e3) + ' KB/s';
}

// Lo bajado o subido en el día.
function total(v, t) {
    return v >= 1e9 ? one(v / 1e9, t) + ' GB' : L.fmt(Math.round(v / 1e6), t) + ' MB';
}

// La lista con `v` al final, de hasta `n`.
function push(list, v, n) {
    return list.concat([v]).slice(-n);
}

// De 0 a 100 para el gráfico (ver `spark` en islands.js): el pico, a un 87 % del alto.
function norm(values) {
    const m = Math.max(1, ...values) * 1.15;
    return values.map(v => v / m * 100);
}

function peak(values) {
    return values.length ? Math.max(...values) : 0;
}

// La interfaz y la red del panel: «wlan0 · Wi-Fi «Casa 5G»»; sin interfaz, «sin conexión».
function ifaceText(iface, net, t) {
    const tr = t || I.es;
    if (!iface)
        return tr('sin conexión');
    const red = net.kind === 'wifi' && net.ssid ? tr('Wi-Fi «{0}»', net.ssid) : net.kind === 'ethernet' ? tr('Cable') : '';
    return red ? iface + ' · ' + red : iface;
}
