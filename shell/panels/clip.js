.pragma library
.import "tools.js" as T

// El portapapeles: cómo se ve cada entrada y cuáles se muestran, como `clipL` del prototipo.

// Filas que se muestran como mucho.
var MAX = 7;

// Cómo se ve una entrada del núcleo: {icon, swatch, label, sub}.
function look(item) {
    if (item.kind === 'image') {
        const m = /(\d+)x(\d+)/.exec(item.info);
        return { icon: 'image', swatch: '', label: m ? 'Imagen, ' + m[1] + ' × ' + m[2] : 'Imagen', sub: 'Imagen' };
    }
    // En una sola línea, como `.cut`.
    const t = item.text.replace(/\s+/g, ' ').trim();
    if (/^#[0-9a-f]{6}$/i.test(t))
        return { icon: '', swatch: t, label: t, sub: 'Color' };
    if (/^(https?|ftp):\/\/\S+$/.test(t))
        return { icon: 'link', swatch: '', label: t, sub: 'Enlace' };
    return { icon: 'content_copy', swatch: '', label: t, sub: 'Texto' };
}

// Las filas para lo buscado en `q`: los fijados primero y después el historial.
// `clip` es el último evento del núcleo, o null si todavía no llegó.
function rows(clip, q) {
    if (!clip)
        return [];
    const row = pinned => item => Object.assign({ id: item.id, pinned: pinned, image: item.image }, look(item));
    const wanted = T.nrm(q);
    return clip.pins.map(row(true)).concat(clip.items.map(row(false)))
        .filter(r => T.nrm(r.label).includes(wanted))
        .slice(0, MAX);
}

// La URL `file://` de una ruta; "" si no hay.
function url(path) {
    return path ? 'file://' + path.split('/').map(encodeURIComponent).join('/') : '';
}
