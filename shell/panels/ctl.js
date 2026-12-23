.pragma library

// Centro de control y OSD de volumen.

// Los mosaicos de `ctl()` del prototipo, en orden: clave, ícono y nombre.
var TILES = [
    ['wifi', 'wifi', 'Wi-Fi'],
    ['bt', 'bluetooth', 'Bluetooth'],
    ['dnd', 'do_not_disturb_on', 'No molestar'],
    ['night', 'nightlight', 'Luz cálida'],
    ['awake', 'coffee', 'Sin suspender'],
    ['rec', 'radio_button_checked', 'Grabar']
];

function pct(v) {
    return v + ' %';
}

// Ícono de un deslizador de audio (`volume_up` o `mic`): tachado mientras está silenciado.
function sliderIcon(icon, muted) {
    if (!muted)
        return icon;
    return icon === 'mic' ? 'mic_off' : 'volume_off';
}

// Decide si una lectura del volumen muestra el OSD. `st` es lo que devolvió la anterior
// (null al empezar). El primer valor de cada salida es la base y no muestra nada;
// mientras no está listo, no se toca.
function osdStep(st, sinkId, ready, volume) {
    if (!ready)
        return { st: st, show: false };
    return {
        st: { sink: sinkId, volume: volume },
        show: st !== null && st.sink === sinkId && st.volume !== volume
    };
}
