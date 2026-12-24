.pragma library

// La forma del notch y sus medidas, como `npath`, `nr` y `ntUI` del prototipo
// (`docs/prototipo/notch-y-fondos.html`).

// Cuánto se acerca cada punto de control a la esquina para que la curva sea un cuarto de círculo.
var Q = .4477;

// Un cuerpo de `w` × `h` pegado al borde de arriba, como path de SVG. `e` es la curva hacia afuera
// de cada lado, arriba, y `b` la esquina de abajo. Con `left` o `right`, ese lado va contra el
// costado de la pantalla: sin curva arriba, y la de abajo baja por el costado. El cuerpo empieza
// en x = `e`: la forma mide `w + 2e` de ancho.
function path(w, h, e, b, left, right) {
    // Si es muy baja (recién aparece), las curvas se achican para no cruzarse.
    const k = h < e + b ? h / Math.max(1, e + b) : 1;
    const v = e * k, c = Math.min(b * k, w / 2), l = e, r = e + w, z = [];
    const f = (...a) => a.map(n => Math.round(n * 100) / 100).join(' ');
    if (left)
        z.push(`M${f(l, 0)}L${f(l, h + e)}C${f(l, h + e * Q, l + e * Q, h, l + e, h)}`);
    else
        z.push(`M${f(0, 0)}C${f(e - e * Q, 0, l, v * Q, l, v)}L${f(l, h - c)}C${f(l, h - c * Q, l + c * Q, h, l + c, h)}`);
    if (right)
        z.push(`L${f(r - e, h)}C${f(r - e * Q, h, r, h + e * Q, r, h + e)}L${f(r, 0)}Z`);
    else
        z.push(`L${f(r - c, h)}C${f(r - c * Q, h, r, h - c * Q, r, h - c)}L${f(r, v)}C${f(r, v * Q, r + e * Q, 0, r + e, 0)}Z`);
    return z.join('');
}

// El radio de las curvas: el de las ventanas (`rounding`, en px) o, si el compositor no lo dice
// o las tiene cuadradas, el de Redondez. Si la barra es muy baja, se achica.
function radius(em, redondez, alto, rounding) {
    return Math.min(rounding > 0 ? rounding : 1.1 * em * redondez / 100, alto / 2);
}

// Ancho mínimo del notch en una pantalla de `W`: nunca más que el 38 %.
function minWidth(em, nancho, W) {
    return Math.min(nancho / 16 * em, .38 * W);
}

// Qué ocupa cada pestaña en una pantalla de `W`: [desde, hasta], o null si esa zona no tiene nada.
// `lay` es el `fit()` de la barra, `zone` dice la zona de un selector (0, 1 o 2), `x0` dónde
// empieza la fila de la barra y `m` lo que sobra después del último módulo.
function tabs(lay, zone, x0, W, m) {
    let l = null, r = null;
    for (const e of lay.order || []) {
        const x = x0 + lay.x[e.sel], z = zone(e.sel);
        if (z === 0)
            l = [0, x + lay.w[e.sel] + m];
        else if (z === 2 && !r)
            r = [x - m, W];
    }
    return { left: l, right: r };
}
