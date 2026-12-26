.pragma library
.import "tools.js" as T
.import "../i18n/i18n.js" as I

// El portapapeles: cómo se ve cada entrada y cuáles se muestran, como `clipL` del prototipo.

// Filas que se muestran como mucho.
var MAX = 7;

// Cómo se ve una entrada del núcleo: {icon, swatch, label, sub}. `t` traduce (I18n.t).
function look(item, t) {
    const tr = t || I.es;
    if (item.kind === 'image') {
        const m = /(\d+)x(\d+)/.exec(item.info);
        return { icon: 'image', swatch: '', label: m ? tr('Imagen, {0} × {1}', m[1], m[2]) : tr('Imagen'), sub: tr('Imagen') };
    }
    // En una sola línea, como `.cut`.
    const s = item.text.replace(/\s+/g, ' ').trim();
    if (/^#[0-9a-f]{6}$/i.test(s))
        return { icon: '', swatch: s, label: s, sub: tr('Color') };
    if (/^(https?|ftp):\/\/\S+$/.test(s))
        return { icon: 'link', swatch: '', label: s, sub: tr('Enlace') };
    return { icon: 'content_copy', swatch: '', label: s, sub: tr('Texto') };
}

// Las filas para lo buscado en `q`: los fijados primero y después el historial.
// `clip` es el último evento del núcleo, o null si todavía no llegó.
function rows(clip, q, t) {
    if (!clip)
        return [];
    const row = pinned => item => Object.assign({ id: item.id, pinned: pinned, image: item.image, kind: item.kind, text: item.text }, look(item, t));
    const wanted = T.nrm(q);
    return clip.pins.map(row(true)).concat(clip.items.map(row(false)))
        .filter(r => T.nrm(r.label).includes(wanted))
        .slice(0, MAX);
}

// La URL `file://` de una ruta; "" si no hay.
function url(path) {
    return path ? 'file://' + path.split('/').map(encodeURIComponent).join('/') : '';
}
