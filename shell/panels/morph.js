.pragma library
.import "panels.js" as P

// La cuenta del panel que nace de su isla, como `open`, `place` y `tick` del prototipo.
// geo = {W, H, em, gap, bar, redondez, abajo, desprende}: tamaño del monitor y ajustes, en px.
// src = {x, y, w, h}: el rectángulo de la isla de origen.

function cl(v, a, b) {
    const lo = a === undefined ? 0 : a, hi = b === undefined ? 1 : b;
    return Math.min(hi, Math.max(lo, v));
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
    return { x: geo.W / 2, y: geo.abajo ? geo.H - geo.gap - geo.bar : geo.gap, w: 0, h: geo.bar };
}

// Con `desprende` el panel se abre debajo de la barra.
function offset(geo) {
    return geo.desprende ? geo.bar + geo.gap : 0;
}

function maxHeight(geo) {
    return geo.H - 2 * geo.gap - offset(geo);
}

// Adónde va el panel abierto. `contentH` es el alto del contenido con su relleno.
function target(name, a, src, geo, contentH) {
    const w = Math.min(P.DF[name].w * geo.em, geo.W - 2 * geo.gap);
    const h = Math.min(contentH, maxHeight(geo));
    const off = offset(geo);
    const x = a === 'c' ? (geo.W - w) / 2 : a === 'l' ? src.x : src.x + src.w - w;
    return {
        x: cl(x, geo.gap, Math.max(geo.gap, geo.W - w - geo.gap)),
        y: geo.abajo ? src.y + src.h - off : src.y + off,
        w: w,
        h: h,
        r: Math.min(1.9 * geo.em * geo.redondez / 100, h / 2),
        o: 1
    };
}

// Adónde vuelve al cerrarse: la píldora de la isla.
function rest(src, geo) {
    return {
        x: src.x,
        y: geo.abajo ? src.y + src.h : src.y,
        w: src.w,
        h: src.h,
        r: src.h / 2 * Math.min(1, geo.redondez / 100),
        o: 0
    };
}

// Un cuadro de la animación a partir de los resortes `s = {x, y, w, h, r, o}`.
// ctx = {a, on, old, abajo, desprende, targetW, inW, ghostW}: `targetW` es el destino de
// `w`, `inW` el ancho del contenido y `ghostW` el del fantasma.
function frame(s, ctx) {
    const w = Math.max(8, s.w), h = Math.max(8, s.h), o = cl(s.o), q = cl((o - .2) / .7);
    let inLeft = ctx.a === 'l' ? 0 : ctx.a === 'c' ? (w - ctx.targetW) / 2 : w - (ctx.on ? ctx.targetW : ctx.inW);
    if (!ctx.on && ctx.a === 'c')
        inLeft = (w - ctx.inW) / 2;
    return {
        x: s.x,
        y: ctx.abajo ? s.y - h : s.y,
        w: w,
        h: h,
        radius: cl(s.r, 0, Math.min(w, h) / 2),
        inOpacity: q,
        inScale: .92 + .08 * q,
        inLeft: inLeft,
        ghostOpacity: ctx.desprende && !ctx.old ? 0 : cl(1 - o / .4),
        ghostLeft: ctx.a === 'l' ? 0 : ctx.a === 'c' ? (w - ctx.ghostW) / 2 : w - ctx.ghostW
    };
}

// Un panel que se cierra ya terminó: quieto, o casi invisible y de vuelta en la isla.
// f = {x, w, h, o} del cuadro actual; t = {x, w, h} de destino.
function done(f, t, moving) {
    return !moving || (f.o < .02 && Math.abs(f.w - t.w) < 2 && Math.abs(f.h - t.h) < 2 && Math.abs(f.x - t.x) < 2);
}
