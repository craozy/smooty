.pragma library
.import "../i18n/i18n.js" as I

// Los nodos de Pipewire como los muestra Ajustes → Sonido. En Quickshell un flujo de
// reproducción es `isSink && isStream`; uno de captura, `!isSink && isStream`. Los nodos
// que no son de audio tienen `audio` nulo.

// `PwNodeType.Source` de Quickshell. Un nodo `Audio/Duplex` es `isSink` y además tiene esta
// bandera: sirve de salida y de entrada.
var SOURCE = 8;

// Cómo se muestra una salida o una entrada: { label, desc, icon }. `entrada` dice en qué
// lista va; sin él, lo decide el nodo (un dúplex cuenta como salida). `t`
// traduce (I18n.t).
function device(node, entrada, t) {
    const tr = t || I.es;
    const sink = entrada === undefined ? node.isSink : !entrada;
    const texto = ((node.name || '') + ' ' + (node.description || '')).toLowerCase();
    const bluez = texto.indexOf('bluez') >= 0;
    let icon = sink ? 'speaker' : 'mic';
    if (/headphone|headset|auricular|bluez/.test(texto))
        icon = sink ? 'headphones' : 'headset_mic';
    else if (/hdmi|displayport/.test(texto))
        icon = 'desktop_windows';
    let desc = tr(sink ? 'Salida analógica' : 'Entrada');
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
    return Array.from(nodes || []).filter(n => !!n.audio && !n.isStream && (!n.isSink || (n.type & SOURCE) !== 0));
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

// El nombre de un flujo entre los demás: si la app tiene varios, suma el nombre de lo que
// suena y, si tampoco eso los distingue, un número.
function streamLabel(node, streams) {
    const app = appName(node);
    const iguales = Array.from(streams || []).filter(n => appName(n) === app);
    if (iguales.length < 2)
        return app;
    const media = n => (n.properties || {})['media.name'] || '';
    const suyo = media(node);
    const repetido = suyo === '' || iguales.filter(n => media(n) === suyo).length > 1;
    return app + (suyo ? ' · ' + suyo : '') + (repetido ? ' (' + (iguales.indexOf(node) + 1) + ')' : '');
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
