.pragma library
.import "../i18n/i18n.js" as I

// Avisos: la lista (la más nueva primero) y su historial en avisos.json.
var MAX = 50;

// Una nota a partir de los datos de un aviso. `now` en milisegundos; `seq` distingue
// los ids que se repiten.
function make(n, now, seq) {
    return {
        key: String(n.id) + ':' + seq,
        app: n.appName || '',
        icon: n.appIcon || '',
        image: n.image || '',
        title: n.summary || '',
        body: n.body || '',
        time: now,
        urgent: !!n.urgent,
        reply: !!n.hasInlineReply,
        transient: !!n.transient,
        // Los avisos propios: un ícono de Material Symbols para cuando no hay imagen.
        symbol: n.symbol || ''
    };
}

function add(list, nota) {
    return [nota].concat(list).slice(0, MAX);
}

// Cambia la nota sin moverla de lugar.
function update(list, key, fields) {
    return list.map(n => n.key === key ? Object.assign({}, n, fields) : n);
}

function remove(list, key) {
    return list.filter(n => n.key !== key);
}

// Cuánto hace de `time`, en el idioma de `t` (I18n.t).
function ago(now, time, t) {
    const tr = t || I.es;
    const min = Math.floor((now - time) / 60000);
    if (min < 1)
        return tr('ahora');
    if (min < 60)
        return tr('hace {0} min', min);
    if (min < 1440)
        return tr('hace {0} h', Math.floor(min / 60));
    return tr('hace {0} d', Math.floor(min / 1440));
}

// Con un panel abierto el aviso se ve en la lista; con No molestar o desde una app silenciada
// solo pasan los urgentes, si `crit` lo permite.
function shouldToast(dnd, crit, urgent, panelOpen, muted) {
    return !panelOpen && ((!dnd && !muted) || !!(urgent && crit));
}

// Las apps de "Por app": las de la lista y las silenciadas, sin repetir y por nombre.
function apps(list, mudas) {
    return list.map(n => n.app).concat(mudas)
        .filter((app, i, todas) => app !== '' && todas.indexOf(app) === i)
        .sort((a, b) => a.localeCompare(b));
}

// El texto de avisos.json. Lo guardado ya no se puede responder, y las imágenes que
// mandó la app viven en memoria: no sirven después de reiniciar.
function serialize(list) {
    return JSON.stringify(list.filter(n => !n.transient).slice(0, MAX).map(n => Object.assign({}, n, {
        reply: false,
        image: n.image.indexOf('image://qsimage/') === 0 ? '' : n.image
    })));
}

function parse(text) {
    let raw;
    try {
        raw = JSON.parse(text);
    } catch (e) {
        return [];
    }
    if (!Array.isArray(raw))
        return [];
    const str = v => typeof v === 'string' ? v : '';
    return raw.filter(n => n && typeof n.key === 'string' && typeof n.title === 'string' && typeof n.time === 'number')
        .slice(0, MAX)
        .map(n => ({
            key: n.key, app: str(n.app), icon: str(n.icon), image: str(n.image), title: n.title, body: str(n.body),
            time: n.time, urgent: n.urgent === true, reply: false, transient: false, symbol: str(n.symbol)
        }));
}

// El texto de avisos.json no se puede leer (no es JSON o no es una lista). Vacío no cuenta.
function broken(text) {
    if (!text.trim())
        return false;
    try {
        return !Array.isArray(JSON.parse(text));
    } catch (e) {
        return true;
    }
}

// Arrastre de una tarjeta, en px del prototipo: se va apagando y, pasados los 90, se descarta.
function swipeOpacity(dx) {
    return 1 - Math.min(1, Math.abs(dx) / 260);
}

function swipeDismiss(dx) {
    return Math.abs(dx) > 90;
}

// La imagen de una tarjeta: la del aviso o, si no trae, el ícono de la app, que puede ser
// una ruta, una URL o un nombre del tema (`theme(nombre)` da '' si no está).
function iconSource(image, icon, theme) {
    const s = image || icon;
    if (!s)
        return '';
    if (s.charAt(0) === '/')
        return 'file://' + s.split('/').map(encodeURIComponent).join('/');
    return s.indexOf(':') >= 0 ? s : theme(s);
}
