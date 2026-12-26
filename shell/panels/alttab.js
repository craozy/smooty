.pragma library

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
// cada monitor tiene los suyos). Una sin escritorio (las de `fromToplevels`) va como de este.
function order(windows, outputs, solo) {
    const focused = windows.find(w => w.focused);
    const cur = current(outputs) || (focused ? { output: focused.output, index: number(focused.workspace) } : null);
    const at = w => w.workspace === '' || (!!cur && number(w.workspace) === cur.index && (w.output === '' || cur.output === '' || w.output === cur.output));
    const recent = (a, b) => (b.focused ? Infinity : b.used) - (a.focused ? Infinity : a.used);
    const mark = w => Object.assign({}, w, { here: at(w), num: number(w.workspace) });
    const a = windows.filter(at).sort(recent);
    const b = solo ? [] : windows.filter(w => !at(w)).sort(recent);
    return a.concat(b).map(mark);
}

// La que se elige al abrir, como `atOpen`: la anterior (la segunda) si hay ventanas en este
// escritorio y más de una; si no, la primera.
function first(list) {
    return list.length > 1 && list.some(x => x.here) ? 1 : 0;
}

// La elegida después de que cambió la lista: la misma ventana (`id`) o, si ya no está, la que
// quedó en su lugar (`sel`).
function keep(list, id, sel) {
    const i = id === '' ? -1 : list.findIndex(x => x.id === id);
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
function fromToplevels(toplevels) {
    return toplevels.map(t => ({
        id: '', app: String(t.appId || ''), title: String(t.title || ''), workspace: '', output: '',
        focused: t.activated === true, fullscreen: t.fullscreen === true, used: 0
    }));
}

// El Toplevel de Quickshell (`{appId, title}`) de cada ventana de `list`, o null: el de la misma
// app y el mismo título; si no hay, el único de esa app. Cada uno va a una sola ventana.
function match(list, toplevels) {
    const free = toplevels.slice();
    const take = t => {
        free.splice(free.indexOf(t), 1);
        return t;
    };
    const same = (t, w) => String(t.appId || '').toLowerCase() === String(w.app || '').toLowerCase();
    const out = list.map(w => {
        const t = free.find(t => same(t, w) && t.title === w.title);
        return t ? take(t) : null;
    });
    return out.map((t, i) => {
        if (t)
            return t;
        const w = list[i];
        const all = toplevels.filter(x => same(x, w));
        return all.length === 1 && free.indexOf(all[0]) >= 0 ? take(all[0]) : null;
    });
}

// El pie, como `atk` del prototipo: [['k', tecla] o ['t', texto]]. `kb`: se abrió con Alt + Tab y
// se va al soltar Alt.
function hint(kb) {
    const k = s => ['k', s], t = s => ['t', s];
    const keys = kb ? [k('Tab'), t('siguiente ·'), k('Mayús'), t('+'), k('Tab'), t('anterior · soltá'), k('Alt'), t('para ir ·')]
        : [k('Tab'), t('o las flechas para moverte ·'), k('Enter'), t('para ir ·')];
    return keys.concat([k('Esc'), t('cancela')]);
}
