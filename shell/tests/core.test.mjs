import test from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { load, plain } from './run.mjs';

const K = load(new URL('../core/core.js', import.meta.url));
const C = load(new URL('../core/config.js', import.meta.url));

const DIR = '/opt/smooty/shell/assets/fondos/';
const HOME = '/home/a';
const req = over => plain(K.paletteRequest(C.sanitize(over), DIR, C.TH, HOME));
const COLORS = ['surface', 's1', 's2', 's3', 'on', 'dim', 'pri', 'onpri', 'pric', 'onpric', 'ter', 'onter'];

test('palette_request_uses_the_bundled_wallpaper', () => {
    assert.deepEqual(req({}), {
        cmd: 'palette', path: DIR + 'cordillera.jpg', hue: 302, chroma: 0.14,
        seed: 0, style: 'vibrante', dark: true
    });
    for (const [i, name] of ['cordillera', 'salar', 'quebrada', 'noche'].entries()) {
        assert.equal(req({ fondo: i }).path, `${DIR}${name}.jpg`);
        const file = fileURLToPath(new URL(`../assets/fondos/${name}.jpg`, import.meta.url));
        assert.ok(existsSync(file), file);
    }
});

test('palette_request_prefers_the_own_image', () => {
    assert.equal(req({ fondo: 2, fondoPropio: '/home/a/foto.png' }).path, '/home/a/foto.png');
});

test('wallpaper_path_is_the_own_image_or_the_bundled_one', () => {
    const path = over => K.wallpaperPath(C.sanitize(over), DIR, HOME);
    for (const [i, name] of ['cordillera', 'salar', 'quebrada', 'noche'].entries())
        assert.equal(path({ fondo: i }), `${DIR}${name}.jpg`);
    assert.equal(path({ fondo: 2, fondoPropio: '/home/a/foto.png' }), '/home/a/foto.png');
    // Con tema fijo el fondo se sigue viendo.
    assert.equal(path({ fuente: 'tema', fondo: 3 }), DIR + 'noche.jpg');
});

test('wallpaper_path_expands_the_home_tilde', () => {
    const path = fondoPropio => K.wallpaperPath(C.sanitize({ fondoPropio }), DIR, HOME);
    assert.equal(path('~/Imágenes/fondo.png'), '/home/a/Imágenes/fondo.png');
    assert.equal(req({ fondoPropio: '~/x.jpg' }).path, '/home/a/x.jpg');
    // Solo al principio y seguido de `/`: `~otro/` es la carpeta de otro usuario.
    for (const p of ['~otro/x.png', '/fotos/~/x.png', 'x~/y.png'])
        assert.equal(path(p), p);
});

test('palette_request_for_a_fixed_theme_has_no_path', () => {
    const r = req({ fuente: 'tema', tema: 'ceibo', fondoPropio: '/x.png', modo: 'claro', semilla: 2, estilo: 'intenso' });
    assert.deepEqual(r, { cmd: 'palette', path: null, hue: 22, chroma: 0.15, seed: 2, style: 'intenso', dark: false });
});

test('start_commands_ask_for_workspaces_and_palette', () => {
    const c = C.sanitize({ espacios: 7, fondoPropio: '~/x.jpg' });
    const cmds = plain(K.startCommands(c, DIR, C.TH, HOME));
    assert.deepEqual(cmds, [{ cmd: 'workspace_count', n: 7 }, plain(K.paletteRequest(c, DIR, C.TH, HOME))]);
    assert.equal(cmds[1].path, '/home/a/x.jpg');
});

test('local_path_from_a_file_url', () => {
    assert.equal(K.localPath('file:///home/a/Mis%20cosas/fondos/'), '/home/a/Mis cosas/fondos/');
    assert.equal(K.localPath('/ya/es/ruta/'), '/ya/es/ruta/');
});

test('initial_colors_are_the_prototype_ones', () => {
    const html = readFileSync(new URL('../../docs/prototipo/smooty.html', import.meta.url), 'utf8');
    const s = plain(K.initial());
    assert.deepEqual(Object.keys(s.colors), COLORS);
    for (const k of COLORS) {
        const v = html.match(new RegExp(`@property --${k}\\{[^}]*initial-value:(#[0-9a-f]+)\\}`))[1];
        const full = v.length === 4 ? '#' + [...v.slice(1)].map(d => d + d).join('') : v;
        assert.equal(s.colors[k], full, k);
    }
    assert.deepEqual([s.compositor, s.outputs, s.windowTitle, s.seeds], ['', [], '', []]);
});

test('parse_line_ignores_garbage', () => {
    for (const bad of ['', '{', 'null', '7', '[1]', '{"x":1}']) assert.equal(K.parseLine(bad), null, bad);
    assert.deepEqual(plain(K.parseLine('{"ev":"error","msg":"x"}')), { ev: 'error', msg: 'x' });
});

test('reduce_applies_each_event', () => {
    const outputs = [{ output: 'DP-1', focused: true, workspaces: [{ id: '1', index: 1, name: '1', active: true, occupied: false }] }];
    const colors = Object.fromEntries(COLORS.map(k => [k, '#010203']));
    let s = K.initial();
    for (const ev of [
        { ev: 'compositor', name: 'niri' },
        { ev: 'workspaces', outputs },
        { ev: 'window', app_id: 'foot', title: 'Terminal' },
        { ev: 'palette', seeds: [[302, 0.14]], colors }
    ]) s = K.reduce(s, ev);
    assert.deepEqual(plain(s), { compositor: 'niri', outputs, windowTitle: 'Terminal', seeds: [[302, 0.14]], colors });
});

test('reduce_keeps_the_state_on_errors_and_unknown_events', () => {
    const s = K.reduce(K.initial(), { ev: 'compositor', name: 'sway' });
    for (const ev of [{ ev: 'error', msg: 'socket' }, { ev: 'otro' }]) assert.equal(K.reduce(s, ev), s);
});

test('reduce_does_not_touch_the_previous_state', () => {
    const s = K.initial();
    const next = K.reduce(s, { ev: 'window', app_id: 'a', title: 'b' });
    assert.equal(s.windowTitle, '');
    assert.equal(next.outputs, s.outputs);
    assert.equal(next.colors, s.colors);
});

test('output_for_finds_the_screen', () => {
    const outputs = [{ output: 'DP-1' }, { output: 'HDMI-A-1' }];
    assert.equal(K.outputFor(outputs, 'HDMI-A-1'), outputs[1]);
    assert.equal(K.outputFor(outputs, 'eDP-1'), null);
    assert.equal(K.outputFor([], 'DP-1'), null);
});

test('retry_wait_doubles_up_to_thirty_seconds', () => {
    assert.equal(K.FIRST_RETRY, 1000);
    const waits = [K.FIRST_RETRY];
    while (waits.length < 8) waits.push(K.nextRetry(waits[waits.length - 1]));
    assert.deepEqual(waits, [1000, 2000, 4000, 8000, 16000, 30000, 30000, 30000]);
});
