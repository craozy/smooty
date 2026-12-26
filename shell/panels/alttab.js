.pragma library
.import "../settings/keys.js" as K

// Alt + Tab: qué ventanas se muestran, en qué orden y cómo, como `atList` y `atP` del prototipo.
// Las ventanas son las del evento `windows` del núcleo ({id, app, title, workspace, output,
// focused, fullscreen, used}).

// Los estilos de Ajustes → Ventanas: [clave, nombre]. El de fábrica es el primero.
var STYLES = [['vista', 'Vista previa'], ['iconos', 'Íconos'], ['lista', 'Lista']];

// Dónde estás: el monitor con el foco (o el primero) y el número del espacio que se ve ahí, como
// los da el evento `workspaces`; null si no se sabe.
function current(outputs) {
    const o = outputs.find(x => x.focused) || outputs[0];
    const ws = o && o.workspaces ? o.workspaces.find(w => w.active) : null;
    return ws ? { output: o.output, index: ws.index } : null;
}

// El número del escritorio de una ventana (`workspace` es el número en su monitor), o el texto
// que mande el compositor.
function number(ws) {
    return /^\d+$/.test(ws) ? Number(ws) : ws;
}

// Primero las de este escritorio y después las de los otros; en cada parte, la más reciente
// primero (la que tiene el foco, siempre). Con `solo`, solo las de este escritorio. Cada una
// lleva además `here` (está en este escritorio) y `num` (el número de su escritorio). Este
// escritorio es el número que se ve en el monitor con el foco, en ese monitor (en Niri y MangoWC
// cada monitor tiene los suyos). Las de Quickshell (`fromToplevels`), que no dicen su escritorio,
// van como de este; las del núcleo sin escritorio (un espacio especial de Hyprland, el scratchpad
// de Sway o MangoWC), no: van con las de los otros, sin número.
function order(windows, outputs, solo) {
    const focused = windows.find(w => w.focused);
    const cur = current(outputs) || (focused ? { output: focused.output, index: number(focused.workspace) } : null);
    const at = w => typeof w.top === 'number' || (w.workspace !== '' && !!cur && number(w.workspace) === cur.index && (w.output === '' || cur.output === '' || w.output === cur.output));
    const recent = (a, b) => (b.focused ? Infinity : b.used) - (a.focused ? Infinity : a.used);
    const mark = w => Object.assign({}, w, { here: at(w), num: number(w.workspace) });
    const a = windows.filter(at).sort(recent);
    const b = solo ? [] : windows.filter(w => !at(w)).sort(recent);
    return a.concat(b).map(mark);
}

// Dónde está una ventana de `order`, como se lee: [texto, número] para `I18n.t`.
function where(w) {
    if (w.here)
        return ['Este escritorio'];
    return w.num === '' ? ['Fuera de los espacios'] : ['Espacio {0}', w.num];
}

// La que se elige al abrir, como `atOpen`: la anterior (la segunda) si hay ventanas en este
// escritorio y más de una; si no, la primera.
function first(list) {
    return list.length > 1 && list.some(x => x.here) ? 1 : 0;
}

// La elegida después de que cambió la lista: la misma ventana (su clave, ver `key`) o, si ya no
// está, la que quedó en su lugar (`sel`).
function keep(list, k, sel) {
    const i = k === '' ? -1 : list.findIndex(x => key(x) === k);
    return i >= 0 ? i : Math.max(0, Math.min(sel, list.length - 1));
}

// El ancho del panel, en rem, como `DF.alt.w` en `atP`.
function width(style, n) {
    if (style === 'lista')
        return 27;
    if (style === 'iconos')
        return Math.max(22, Math.min(n, 8) * 6.1 + 2.6);
    return Math.max(17, Math.min(n, 5) * 12.5 + 1.7);
}

// Lo que se lee de una ventana: su título o, sin título, su app.
function name(w) {
    return (w.title || '').trim() || (w.app || '').trim();
}

// Las ventanas que ve Quickshell (Toplevel: {appId, title, activated, fullscreen}), como las del
// núcleo, para cuando el núcleo no manda la lista: sin id ni escritorio, la activa primero.
// `top` es su lugar en `toplevels`.
function fromToplevels(toplevels) {
    return toplevels.map((t, i) => ({
        id: '', app: String(t.appId || ''), title: String(t.title || ''), workspace: '', output: '',
        focused: t.activated === true, fullscreen: t.fullscreen === true, used: 0, top: i
    }));
}

// Una dirección de Hyprland (`0x55d1…` del núcleo o `55d1…` de Quickshell) sin `0x`, en
// minúsculas y sin ceros adelante; '' si no es una.
function address(s) {
    const m = /^(?:0x)?([0-9a-f]+)$/i.exec(String(s || '').trim());
    return m ? m[1].toLowerCase().replace(/^0+(?=.)/, '') : '';
}

// El Toplevel de Quickshell (`{appId, title}`) de cada ventana de `list`, o null. Las de
// `fromToplevels`, el suyo. En Hyprland, `hypr` ([{address, wayland}], de Quickshell.Hyprland)
// da el de cada dirección: el id de la ventana. Si no, el de la misma app y el mismo título, o el
// único de esa app, pero solo si no hay dudas: con dos iguales, ninguno (mejor el ícono que la
// imagen de otra ventana).
function match(list, toplevels, hypr) {
    const byAddress = {};
    for (const h of hypr || []) {
        const a = address(h.address);
        if (a && h.wayland)
            byAddress[a] = h.wayland;
    }
    const out = list.map(w => {
        if (typeof w.top === 'number')
            return toplevels[w.top] || null;
        const a = address(w.id);
        return a && byAddress[a] ? byAddress[a] : null;
    });
    const lower = v => String(v || '').toLowerCase();
    const sameApp = (t, w) => lower(t.appId) === lower(w.app);
    const sameAll = (t, w) => sameApp(t, w) && t.title === w.title;
    // Una vuelta con app y título, y otra solo con la app, con lo que queda libre.
    for (const same of [sameAll, sameApp]) {
        const free = toplevels.filter(t => out.indexOf(t) < 0);
        const left = list.map((w, i) => i).filter(i => out[i] === null && typeof list[i].top !== 'number');
        for (const i of left) {
            const w = list[i];
            const ts = free.filter(t => same(t, w));
            const ws = left.filter(j => same({ appId: list[j].app, title: list[j].title }, w));
            if (ts.length === 1 && ws.length === 1 && out.indexOf(ts[0]) < 0)
                out[i] = ts[0];
        }
    }
    return out;
}

// La clave de una ventana en la lista de Alt + Tab: su id o, las de Quickshell, su lugar.
function key(w) {
    return w.id !== '' ? w.id : '#' + w.top;
}

// Lo que hay que hacerle a una lista con las claves `old` para que tenga `keys`, sin volver a
// crear las que siguen: [['remove', i]], [['move', desde, hasta]] o [['insert', i, clave]], en
// orden (como `remove`, `move` e `insert` de un ListModel).
function sync(old, keys) {
    const cur = old.slice(), ops = [];
    for (let i = cur.length - 1; i >= 0; i--) {
        if (keys.indexOf(cur[i]) < 0) {
            ops.push(['remove', i]);
            cur.splice(i, 1);
        }
    }
    keys.forEach((k, i) => {
        if (cur[i] === k)
            return;
        const j = cur.indexOf(k);
        if (j >= 0) {
            ops.push(['move', j, i]);
            cur.splice(i, 0, cur.splice(j, 1)[0]);
        } else {
            ops.push(['insert', i, k]);
            cur.splice(i, 0, k);
        }
    });
    return ops;
}

// Qué es cada modificador para Qt: [bit de `event.modifiers`, teclas que lo sueltan].
var _MODS = {
    Super: [K.QT.MetaModifier, [K.QT.Key_Meta, K.QT.Key_Super_L, K.QT.Key_Super_R]],
    Ctrl: [K.QT.ControlModifier, [K.QT.Key_Control]],
    Alt: [K.QT.AltModifier, [K.QT.Key_Alt]],
    'Mayús': [K.QT.ShiftModifier, [K.QT.Key_Shift]]
};

// Los modificadores de la combinación de la fila `alttab` (`Super + Tab`), en la notación de
// Smooty: ['Super']. Son los que hay que mantener apretados. Sin ninguno, Alt, el de fábrica.
function mods(combo) {
    const parts = String(combo || '').split(' + ');
    const out = parts.slice(0, -1).filter(p => Object.prototype.hasOwnProperty.call(_MODS, p));
    return out.length > 0 ? out : ['Alt'];
}

// Si con `modifiers` (de Qt) siguen apretados todos los de `names`.
function held(names, modifiers) {
    const mask = names.reduce((m, n) => m | _MODS[n][0], 0);
    return (modifiers & mask) === mask;
}

// Si soltar la tecla `key` (de Qt) es soltar uno de `names`.
function isRelease(names, key) {
    return names.some(n => _MODS[n][1].indexOf(key) >= 0);
}

// El pie, como `atk` del prototipo: [['k', tecla] o ['t', texto]]. `kb`: se abrió con el atajo y
// se va al soltar sus modificadores (`names`, de `mods`; Alt si no se dicen).
function hint(kb, names) {
    const k = s => ['k', s], t = s => ['t', s];
    const soltar = [];
    (names && names.length > 0 ? names : ['Alt']).forEach((n, i) => {
        if (i > 0)
            soltar.push(t('+'));
        soltar.push(k(n));
    });
    const keys = kb ? [k('Tab'), t('siguiente ·'), k('Mayús'), t('+'), k('Tab'), t('anterior · soltá')].concat(soltar, [t('para ir ·')])
        : [k('Tab'), t('o las flechas para moverte ·'), k('Enter'), t('para ir ·')];
    return keys.concat([k('Esc'), t('cancela')]);
}
