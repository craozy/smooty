import test from 'node:test';
import assert from 'node:assert/strict';
import { load, plain } from './run.mjs';

const G = load(new URL('../core/gen.js', import.meta.url));
const C = load(new URL('../core/config.js', import.meta.url));

const colors = { pri: '#d0bcff', s3: '#37313f', on: '#eeeeee' };
const cursor = { theme: '', size: 24 };
const apps = { terminal: { command: 'foot' }, browser: null, files: { command: 'folio' } };

test('settings_shape', () => {
    const c = C.sanitize({
        atajos: { run: 'Super + D' }, teclado: 'us,es',
        pantallas: { 'DP-1': { w: 2560, h: 1440, hz: 143.9, escala: 150, rot: 90, vrr: 'juego' } }
    });
    assert.deepEqual(plain(G.settings(c, colors, apps, 'hyprland', cursor)), {
        binds: { run: 'Super + D' },
        apps: { terminal: 'foot', browser: '', files: 'folio' },
        outputs: { 'DP-1': { width: 2560, height: 1440, hz: 143.9, scale: 1.5, transform: 90, vrr: 'juego' } },
        keyboard: 'us,es',
        blur: true,
        borders: { active: '#d0bcff', inactive: '#37313f', text: '#eeeeee' },
        cursor: null
    });
});

test('settings_blur_and_borders_off', () => {
    const c = C.sanitize({});
    assert.equal(G.settings(c, colors, apps, 'sway', cursor).blur, false);
    assert.equal(G.settings(c, colors, apps, 'niri', cursor).blur, false);
    assert.equal(G.settings(c, colors, apps, 'mango', cursor).blur, true);
    assert.equal(G.settings(C.sanitize({ blur: 'no' }), colors, apps, 'hyprland', cursor).blur, false);
    const sin = C.sanitize({ temas: { bordes: 0 } });
    assert.equal(G.settings(sin, colors, apps, 'sway', cursor).borders, null);
});

test('blur_supported_and_pretty', () => {
    assert.deepEqual(['hyprland', 'niri', 'sway', 'mango'].map(G.blurSupported), [true, false, false, true]);
    assert.deepEqual(['hyprland', 'niri', 'sway', 'mango'].map(G.pretty), ['Hyprland', 'Niri', 'Sway', 'Mango']);
    assert.deepEqual(['hyprland', 'niri', 'sway', 'mango', '', 'gnome'].map(G.supported), [true, true, true, true, false, false]);
});

test('settings_cursor_only_when_chosen_and_ready', () => {
    const got = (cambios, theme) => plain(G.settings(C.sanitize(cambios), colors, apps, 'mango', { theme, size: 32 }).cursor);
    assert.equal(got({}, 'Adwaita'), null);
    assert.equal(got({ cursor: 'smooty' }, ''), null);
    assert.deepEqual(got({ cursor: 'smooty' }, 'Smooty-1'), { theme: 'Smooty-1', size: 32 });
    assert.deepEqual(got({ cursor: 'tema', curTema: 'Adwaita' }, 'Adwaita'), { theme: 'Adwaita', size: 32 });
});
