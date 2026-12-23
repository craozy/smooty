.pragma library

// Los nodos de Pipewire como los muestra Ajustes → Sonido. En Quickshell un flujo de
// reproducción es `isSink && isStream`; uno de captura, `!isSink && isStream`. Los nodos
// que no son de audio tienen `audio` nulo.

// Cómo se muestra una salida o una entrada: { label, desc, icon }.
function device(node) {
    const texto = ((node.name || '') + ' ' + (node.description || '')).toLowerCase();
    const bluez = texto.indexOf('bluez') >= 0;
    let icon = node.isSink ? 'speaker' : 'mic';
    if (/headphone|headset|auricular|bluez/.test(texto))
        icon = node.isSink ? 'headphones' : 'headset_mic';
    else if (/hdmi|displayport/.test(texto))
        icon = 'desktop_windows';
    let desc = node.isSink ? 'Salida analógica' : 'Entrada';
    if (bluez)
        desc = 'Bluetooth';
    else if (texto.indexOf('displayport') >= 0)
        desc = 'DisplayPort';
    else if (texto.indexOf('hdmi') >= 0)
        desc = 'HDMI';
    return { label: node.nickname || node.description || node.name || '', desc: desc, icon: icon };
}

function _audio(nodes, sink, stream) {
    return Array.from(nodes || []).filter(n => !!n.audio && n.isSink === sink && n.isStream === stream);
}

function outputs(nodes) {
    return _audio(nodes, true, false);
}

function inputs(nodes) {
    return _audio(nodes, false, false);
}

// Los flujos de reproducción. No lee sus propiedades: cambian con cada canción y la lista
// tiene que seguir siendo la misma.
function streams(nodes) {
    return _audio(nodes, true, true);
}

// El nombre de un flujo: el de su app.
function appName(node) {
    const props = node.properties || {};
    return props['application.name'] || node.description || node.name || '';
}

// Hasta dónde llegan los deslizadores, en %. `mas` es el ajuste "Permitir más de 100 %".
function maxVolume(mas) {
    return mas ? 150 : 100;
}

function toVolume(percent) {
    return percent / 100;
}

function toPercent(volume) {
    return Math.round(volume * 100);
}
