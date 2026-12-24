.pragma library

// Lo que el núcleo necesita para escribir la configuración del compositor.

// Los compositores que Smooty configura, con su nombre.
var NAMES = { hyprland: 'Hyprland', niri: 'Niri', sway: 'Sway', mango: 'Mango' };

function supported(compositor) {
    return Object.prototype.hasOwnProperty.call(NAMES, compositor);
}

function pretty(compositor) {
    return supported(compositor) ? NAMES[compositor] : compositor;
}

// Sway no desenfoca y Niri todavía no desenfoca las capas.
function blurSupported(compositor) {
    return compositor !== 'sway' && compositor !== 'niri';
}

// `apps` es {terminal, browser, files}, cada una la app elegida o null.
// `cursor` es el evento del núcleo: hasta que el tema existe, no se escribe.
function settings(c, colors, apps, compositor, cursor) {
    const command = a => a ? a.command : '';
    const outputs = {};
    for (const name in c.pantallas) {
        const p = c.pantallas[name];
        outputs[name] = { width: p.w, height: p.h, hz: p.hz, scale: p.escala / 100, transform: p.rot, vrr: p.vrr };
    }
    return {
        binds: c.atajos,
        apps: { terminal: command(apps.terminal), browser: command(apps.browser), files: command(apps.files) },
        outputs: outputs,
        keyboard: c.teclado,
        blur: c.blur === 'si' && blurSupported(compositor),
        borders: c.temas.bordes ? { active: colors.pri, inactive: colors.s3, text: colors.on } : null,
        cursor: c.cursor !== 'sistema' && cursor.theme !== '' ? { theme: cursor.theme, size: cursor.size } : null
    };
}
