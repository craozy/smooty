.pragma library
.import "panels.js" as P

// La cuenta del panel que nace de su isla, como `open`, `place` y `tick` del prototipo.
// geo = {W, H, em, gap, bar, redondez, abajo, desprende}: tamaño del monitor y ajustes, en px.
// src = {x, y, w, h}: el rectángulo de la isla de origen.
//
// Con la barra en Notch, geo lleva además `notch`, `pest` (los costados en pestañas) y `nr` (el
// radio de sus curvas), y el panel cuelga del borde de la pantalla: tiene una curva hacia afuera
// de `e` px arriba de cada lado. Uno que sale de una pestaña va pegado al costado de la pantalla:
// su `src` llega hasta ahí y lleva `flush` ('l' o 'r') y `gx`, lo que se estiró.

function cl(v, a, b) {
    const lo = a === undefined ? 0 : a, hi = b === undefined ? 1 : b;
    return Math.min(hi, Math.max(lo, v));
}

// El panel cuelga del borde: con el notch y `transforma`.
function hang(geo) {
    return !!geo.notch && !geo.desprende;
}

// La curva hacia afuera de un panel abierto.
function curve(geo) {
    return hang(geo) ? 1.1 * geo.em * geo.redondez / 100 : 0;
}

// El origen de un panel que cuelga, desde el rectángulo `r` de su isla en el costado `a` ('l' o
// 'r'), o del notch entero ('c').
function edgeSource(r, a, geo) {
    const out = { x: r.x, y: geo.abajo ? geo.H - r.h : 0, w: r.w, h: r.h, flush: '', gx: 0 };
    if (!geo.pest || a === 'c')
        return out;
    const right = geo.W - r.x - r.w;
    return Object.assign(out, a === 'l' ? { x: 0, w: r.x + r.w, flush: 'l', gx: r.x } : { w: geo.W - r.x, flush: 'r', gx: right });
}

// La isla de la que sale el panel. `islands` = [{sel, zone, …}], visibles y en orden.
// Si falta la propia, la primera del centro (o de la derecha para los avisos), si no
// cualquiera; null si la barra no tiene islas.
function source(name, islands) {
    const own = islands.find(i => i.sel === P.DF[name].s);
    if (own)
        return own;
    const zone = name === 'toast' || name === 'notes' ? 2 : 1;
    return islands.find(i => i.zone === zone) || islands[0] || null;
}

// Hacia dónde se abre: según la zona de la isla o, si no hay, según el panel.
function anchor(name, zone) {
    return 'lcr'[zone] || P.DF[name].a;
}

// Un punto arriba (o abajo) al centro, para cuando no hay ninguna isla.
function virtualSource(geo) {
    const gap = geo.notch ? 0 : geo.gap;
    return { x: geo.W / 2, y: geo.abajo ? geo.H - gap - geo.bar : gap, w: 0, h: geo.bar };
}

// Con `desprende` el panel se abre debajo de la barra.
function offset(geo) {
    return geo.desprende ? geo.bar + geo.gap : 0;
}

function maxHeight(geo) {
    return geo.H - 2 * geo.gap - offset(geo);
}

// Adónde va el panel abierto. `contentH` es el alto del contenido con su relleno; `wide`, el
// ancho en rem que pide el contenido (0: el de `DF`).
function target(name, a, src, geo, contentH, wide) {
    if (P.DF[name].mid)
        return middle(name, geo, contentH, wide);
    // La curva tampoco se sale de la pantalla.
    const e = curve(geo), m = geo.gap + e;
    const w = Math.min((wide > 0 ? wide : P.DF[name].w) * geo.em, geo.W - 2 * m);
    const h = Math.min(contentH, maxHeight(geo));
    const off = offset(geo);
    const x = a === 'c' ? (geo.W - w) / 2 : a === 'l' ? src.x : src.x + src.w - w;
    return {
        x: src.flush ? (src.flush === 'l' ? 0 : geo.W - w) : cl(x, m, Math.max(m, geo.W - w - m)),
        y: geo.abajo ? src.y + src.h - off : src.y + off,
        w: w,
        h: h,
        r: Math.min((hang(geo) ? 2.1 : 1.9) * geo.em * geo.redondez / 100, h / 2),
        e: e,
        o: 1
    };
}

// Uno de los que van en el medio de la pantalla (`mid`), sin curva ni nada que lo pegue a la barra.
// Con la barra abajo, `y` es su borde de abajo, como el de los demás.
function middle(name, geo, contentH, wide) {
    const w = Math.min((wide > 0 ? wide : P.DF[name].w) * geo.em, geo.W - 2 * geo.gap);
    const h = Math.min(contentH, maxHeight(geo));
    return {
        x: (geo.W - w) / 2,
        y: geo.abajo ? (geo.H + h) / 2 : (geo.H - h) / 2,
        w: w,
        h: h,
        r: Math.min(1.9 * geo.em * geo.redondez / 100, h / 2),
        e: 0,
        o: 1
    };
}

// Adónde vuelve al cerrarse: la píldora de la isla, o el notch.
function rest(src, geo) {
    return {
        x: src.x,
        y: geo.abajo ? src.y + src.h : src.y,
        w: src.w,
        h: src.h,
        r: hang(geo) ? geo.nr : src.h / 2 * Math.min(1, geo.redondez / 100),
        e: hang(geo) ? geo.nr : 0,
        o: 0
    };
}

// Un cuadro de la animación a partir de los resortes `s = {x, y, w, h, r, o}`.
// ctx = {a, on, old, abajo, desprende, targetW, inW, ghostW}: `targetW` es el destino de
// `w`, `inW` el ancho del contenido y `ghostW` el del fantasma. Los que van contra un costado
// llevan `flush`, `gx` y `W`, el ancho de la pantalla: de ese lado no se despegan nunca.
function frame(s, ctx) {
    const x = ctx.flush === 'l' ? 0 : s.x, gx = ctx.gx || 0;
    const w = Math.max(8, ctx.flush === 'l' ? s.x + s.w : ctx.flush === 'r' ? ctx.W - s.x : s.w), h = Math.max(ctx.minH || 8, s.h), o = cl(s.o), q = cl((o - .2) / .7);
    let inLeft = ctx.a === 'l' ? 0 : ctx.a === 'c' ? (w - ctx.targetW) / 2 : w - (ctx.on ? ctx.targetW : ctx.inW);
    if (!ctx.on && ctx.a === 'c')
        inLeft = (w - ctx.inW) / 2;
    return {
        x: x,
        y: ctx.abajo ? s.y - h : s.y,
        w: w,
        h: h,
        radius: cl(s.r, 0, Math.min(w, h) / 2),
        inOpacity: q,
        inScale: .92 + .08 * q,
        inLeft: inLeft,
        ghostOpacity: ctx.desprende && !ctx.old ? 0 : cl(1 - o / .4),
        ghostLeft: ctx.a === 'l' ? gx : ctx.a === 'c' ? (w - ctx.ghostW) / 2 : w - ctx.ghostW - gx
    };
}

// Un panel que se cierra ya terminó: quieto, o casi invisible y de vuelta en la isla.
// f = {x, w, h, o} del cuadro actual; t = {x, w, h} de destino.
function done(f, t, moving) {
    return !moving || (f.o < .02 && Math.abs(f.w - t.w) < 2 && Math.abs(f.h - t.h) < 2 && Math.abs(f.x - t.x) < 2);
}
