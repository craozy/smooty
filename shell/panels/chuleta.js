.pragma library
.import "tools.js" as T
.import "../settings/keys.js" as K

// La chuleta de atajos, como `KG`, `kyG` y `ksL` del prototipo: la misma lista que Ajustes →
// Atajos (`keys.js current`), en grupos, con buscador y los choques marcados.

// [título, ícono, [acciones del núcleo, en orden]]. Lo que no está en ninguno va a `OTHERS`.
var GROUPS = [
    ['Ventanas', 'select_window', ['alttab', 'cerrar', 'completa', 'foco', 'mover', 'flotante']],
    ['Escritorios', 'space_dashboard', ['espacio', 'llevar', 'fondo']],
    ['Apps', 'apps', ['run', 'clip', 'emojis', 'ctl', 'notes', 'ajustes', 'terminal', 'navegador', 'archivos']],
    ['Capturas', 'screenshot_region', ['area', 'pantalla', 'grabar']],
    ['Sistema', 'settings', ['bloquear', 'juego', 'atajos', 'energia', 'salir']],
    ['Inteligencia artificial', 'auto_awesome', ['asistente', 'dictado']]
];
var OTHERS = ['Otros', 'more_horiz'];

// Dónde guarda Smooty los atajos en cada compositor, o lo que cambia ahí.
var NOTES = {
    hyprland: 'En Hyprland Smooty guarda estos atajos en la configuración de Hyprland: si cambiás alguno en Ajustes → Atajos, se ve acá.',
    niri: 'En Niri los escritorios van uno debajo del otro: con <b>Mover el foco</b>, ← y → pasan de columna, y ↑ y ↓, de ventana en la columna.',
    mango: 'En MangoWC los escritorios son etiquetas: <b>Llevar la ventana a un espacio</b> le cambia la etiqueta.',
    sway: 'En Sway Smooty los escribe en el config de Sway: si cambiás alguno en Ajustes → Atajos, se ve acá.'
};

function note(compositor) {
    return Object.prototype.hasOwnProperty.call(NOTES, compositor) ? NOTES[compositor] : '';
}

// Los grupos con lo que coincide con `q` (en el nombre, las teclas o el grupo, sin mayúsculas ni
// tildes): [{title, icon, items: [{id, label, keys: [tecla], dupe}]}]. `rows` es `keys.js
// current` (los nombres ya traducidos); `t` traduce los títulos (null: en castellano). `dupe` es
// el nombre de otra fila con la misma combinación, o ''.
function sheet(rows, q, t) {
    const tr = t || (s => s);
    const n = T.nrm(q.trim());
    const dupes = K.dupes(rows);
    const known = GROUPS.reduce((a, g) => a.concat(g[2]), []);
    const groups = GROUPS.map(g => [g[0], g[1], g[2].map(id => rows.find(r => r.id === id)).filter(r => r)])
        .concat([[OTHERS[0], OTHERS[1], rows.filter(r => known.indexOf(r.id) < 0)]]);
    return groups.map(([title, icon, list]) => {
        const shown = tr(title);
        const items = list.filter(r => !n || T.nrm(r.label + ' ' + K.shown(r) + ' ' + shown).includes(n)).map(r => ({
            id: r.id,
            label: r.label,
            keys: K.shown(r).split(' + '),
            dupe: dupes[r.id] || ''
        }));
        return { title: shown, icon: icon, items: items };
    }).filter(g => g.items.length > 0);
}

// Cuántas columnas entran en `w` px: de 15 em o más, con 1,2 em entre ellas; hasta 3.
function count(w, em) {
    return Math.max(1, Math.min(3, Math.floor((w + 1.2 * em) / (16.2 * em))));
}

// Los grupos (índices) de cada una de `n` columnas, en orden, como las columnas de CSS: se llenan
// una después de otra, lo más parejas posible. Cada grupo pesa sus filas más el título.
function columns(groups, n) {
    const weights = groups.map(g => g.items.length + 1);
    const fill = cap => {
        const cols = [[]];
        let used = 0;
        weights.forEach((w, i) => {
            if (used + w > cap && cols[cols.length - 1].length > 0) {
                cols.push([]);
                used = 0;
            }
            cols[cols.length - 1].push(i);
            used += w;
        });
        return cols;
    };
    let cap = Math.max(0, ...weights);
    while (fill(cap).length > n)
        cap++;
    const cols = fill(cap);
    while (cols.length < n)
        cols.push([]);
    return cols;
}

// El pie, como el de `ksP`: con qué se abre (la fila `atajos` y su otra combinación fija, `also`,
// que el núcleo escribe solo si ninguna fila usa esa combinación, ni la misma) y que Esc la cierra.
// [['k', tecla] o ['t', texto]], como el de Alt + Tab.
function foot(rows) {
    const k = s => ['k', s], t = s => ['t', s];
    const row = rows.find(x => x.id === 'atajos');
    const combos = row ? [row.keys] : [];
    if (row && row.also && !rows.some(r => K.expand(r).indexOf(row.also) >= 0))
        combos.push(row.also);
    const out = [];
    combos.forEach((c, j) => {
        if (j > 0)
            out.push(t('o'));
        c.split(' + ').forEach((p, i) => {
            if (i > 0)
                out.push(t('+'));
            out.push(k(p));
        });
    });
    if (combos.length > 0)
        out.push(t(combos.length > 1 ? 'la abren desde cualquier lado ·' : 'la abre desde cualquier lado ·'));
    return out.concat([k('Esc'), t('la cierra')]);
}
