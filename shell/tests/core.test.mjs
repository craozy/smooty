import test from 'node:test';
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { closeSync, existsSync, mkdtempSync, openSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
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
        seed: 0, style: 'vibrante', dark: true, engine: 'smooty'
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
    assert.deepEqual(r, { cmd: 'palette', path: null, hue: 22, chroma: 0.15, seed: 2, style: 'intenso', dark: false, engine: 'smooty' });
});

test('palette_request_with_the_ia_theme_uses_its_hue_and_chroma', () => {
    const r = req({ fuente: 'tema', tema: 'ia', iaPal: ['Lavanda', 295, 0.13] });
    assert.equal(r.path, null);
    assert.equal(r.hue, 295);
    assert.equal(r.chroma, 0.13);
    // Sin paleta guardada, la de fábrica.
    const d = req({ fuente: 'tema', tema: 'ia' });
    assert.equal(d.hue, 302);
    assert.equal(d.chroma, 0.14);
});

test('start_commands_ask_for_workspaces_and_palette', () => {
    const c = C.sanitize({ espacios: 7, fondoPropio: '~/x.jpg' });
    const cmds = plain(K.startCommands(c, DIR, C.TH, HOME, 'niri'));
    assert.deepEqual(cmds, [
        { cmd: 'workspace_count', n: 7 },
        plain(K.paletteRequest(c, DIR, C.TH, HOME)),
        plain(K.themesRequest(c)),
        { cmd: 'greeter_sync', look: plain(K.greeterLook(c, 'niri')) },
        { cmd: 'wallpaper_dir', path: '' }
    ]);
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
    assert.deepEqual([s.compositor, s.outputs, s.windowTitle, s.windowApp, s.seeds], ['', [], '', '', []]);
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
    assert.deepEqual(plain(s), { ...plain(K.initial()), compositor: 'niri', outputs, windowTitle: 'Terminal', windowApp: 'foot', seeds: [[302, 0.14]], colors, dark: colors });
    // Los de sobre negro, si vienen aparte; el radio de las ventanas; y los de otros fondos.
    const dark = { ...colors, on: '#ffffff' };
    s = K.reduce(s, { ev: 'palette', seeds: [], colors, dark });
    s = K.reduce(s, { ev: 'rounding', px: 10 });
    s = K.reduce(s, { ev: 'preview', path: '/a.jpg', seed: 0, seeds: [], colors, dark });
    const antes = s;
    s = K.reduce(s, { ev: 'image_seeds', path: '/a.jpg', seeds: [[20, 0.1]] });
    s = K.reduce(s, { ev: 'image_seeds', path: '/b.jpg', seeds: [] });
    assert.deepEqual([plain(s.dark), s.rounding, s.preview.path], [dark, 10, '/a.jpg']);
    assert.deepEqual(plain(s.imageSeeds), { '/a.jpg': [[20, 0.1]], '/b.jpg': [] });
    assert.deepEqual(plain(antes.imageSeeds), {});
});

test('reduce_keeps_the_state_on_errors_and_unknown_events', () => {
    const s = K.reduce(K.initial(), { ev: 'compositor', name: 'sway' });
    for (const ev of [{ ev: 'error', msg: 'socket' }, { ev: 'otro' }]) assert.equal(K.reduce(s, ev), s);
});

// El ayudante de AUR que hay (paru, yay o ninguno): llega al arrancar y cuando se pide.
test('reduce_keeps_the_aur_helper', () => {
    const s = K.initial();
    assert.equal(s.pkgHelper, '');
    assert.equal(K.reduce(s, { ev: 'pkg_helper', aur: 'paru' }).pkgHelper, 'paru');
    assert.equal(K.reduce(K.reduce(s, { ev: 'pkg_helper', aur: 'yay' }), { ev: 'pkg_helper', aur: '' }).pkgHelper, '');
    // Algo raro no es un ayudante.
    assert.equal(K.reduce(s, { ev: 'pkg_helper', aur: 'rm -rf' }).pkgHelper, '');
    assert.equal(K.reduce(s, { ev: 'pkg_helper' }).pkgHelper, '');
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

test('initial_has_the_stage_two_state', () => {
    const s = plain(K.initial());
    assert.equal(s.sys, null);
    assert.deepEqual(s.net, { available: false, wifi: false, kind: 'none', ssid: '', signal: 0, networks: [] });
    assert.deepEqual(s.brightness, { available: false, percent: 0 });
    assert.deepEqual(s.night, { on: false, tool: '' });
    assert.equal(s.weather, null);
});

test('reduce_clip_and_rec', () => {
    const s0 = K.initial();
    assert.equal(s0.clip, null);
    assert.deepEqual(plain(s0.rec), { on: false, path: '', tool: '' });
    const clip = { available: true, items: [{ id: '7', kind: 'text', preview: 'hola', pinned: false }] };
    const rec = { on: true, path: '/v/a.mp4', tool: 'wf-recorder' };
    const s1 = K.reduce(s0, { ev: 'clip', ...clip });
    assert.deepEqual(plain(s1.clip), clip);
    assert.equal(s1.rec, s0.rec);
    const s2 = K.reduce(s1, { ev: 'rec', ...rec });
    assert.deepEqual(plain(s2.rec), rec);
    assert.equal(s2.clip, s1.clip);
    assert.equal(s0.clip, null);
});

test('reduce_new_events', () => {
    const net = { available: true, wifi: true, kind: 'wifi', ssid: 'Casa', signal: 70, networks: [{ ssid: 'Casa', signal: 70, secure: true, active: true }] };
    const sys = { cpu: 18, gpu: null, ram: 41, temp: 52 };
    const brightness = { available: true, percent: 85 };
    const night = { on: true, tool: 'wlsunset' };
    const weather = { city: 'Tucumán', temp: 24, max: 29, icon: 'sunny', desc: 'Despejado' };
    const s0 = K.initial();
    assert.equal(K.reduce(s0, { ev: 'network', ...net }).net.wifi, true);
    assert.deepEqual(plain(K.reduce(s0, { ev: 'network', ...net }).net), net);
    assert.deepEqual(plain(K.reduce(s0, { ev: 'sys', ...sys }).sys), sys);
    assert.deepEqual(plain(K.reduce(s0, { ev: 'brightness', ...brightness }).brightness), brightness);
    assert.deepEqual(plain(K.reduce(s0, { ev: 'night', ...night }).night), night);
    assert.deepEqual(plain(K.reduce(s0, { ev: 'weather', ...weather }).weather), weather);
    // Solo cambia la clave del evento.
    const s1 = K.reduce(s0, { ev: 'sys', ...sys });
    assert.equal(s1.net, s0.net);
    assert.equal(s1.colors, s0.colors);
    assert.equal(s0.sys, null);
});

test('watch_step_counts', () => {
    let r = K.watchStep({}, 'sys', 1);
    assert.deepEqual(plain(r), { counts: { sys: 1 }, cmd: { cmd: 'watch', source: 'sys' } });
    r = K.watchStep(r.counts, 'sys', 1);
    assert.deepEqual(plain(r), { counts: { sys: 2 }, cmd: null });
    r = K.watchStep(r.counts, 'sys', -1);
    assert.deepEqual(plain(r), { counts: { sys: 1 }, cmd: null });
    r = K.watchStep(r.counts, 'sys', -1);
    assert.deepEqual(plain(r), { counts: { sys: 0 }, cmd: { cmd: 'unwatch', source: 'sys' } });
    // Uno de más no baja de 0 ni vuelve a mandar nada.
    const before = r.counts;
    r = K.watchStep(r.counts, 'sys', -1);
    assert.deepEqual(plain(r), { counts: { sys: 0 }, cmd: null });
    assert.deepEqual(plain(before), { sys: 0 });
    assert.deepEqual(plain(K.watchStep({}, 'net', -1)), { counts: { net: 0 }, cmd: null });
});

test('watch_commands_only_positive', () => {
    assert.deepEqual(plain(K.watchCommands({ sys: 1, net: 0 })), [{ cmd: 'watch', source: 'sys' }]);
    assert.deepEqual(plain(K.watchCommands({ sys: 2, brightness: 1 })), [{ cmd: 'watch', source: 'sys' }, { cmd: 'watch', source: 'brightness' }]);
    assert.deepEqual(plain(K.watchCommands({})), []);
});

test('night_request_from_config', () => {
    assert.deepEqual(plain(K.nightRequest(C.sanitize({ night: 1, warm: 30 }))), { cmd: 'night', on: true, warm: 30, city: '' });
    assert.deepEqual(plain(K.nightRequest(C.sanitize({}))), { cmd: 'night', on: false, warm: 60, city: '' });
});

test('start_commands_resend_night', () => {
    const on = plain(K.startCommands(C.sanitize({ night: 1 }), DIR, C.TH, HOME, ''));
    assert.deepEqual(on.filter(p => p.cmd === 'night'), [{ cmd: 'night', on: true, warm: 60, city: '' }]);
    const off = plain(K.startCommands(C.sanitize({ night: 0 }), DIR, C.TH, HOME, ''));
    assert.deepEqual(off.map(p => p.cmd), ['workspace_count', 'palette', 'themes', 'greeter_sync', 'wallpaper_dir']);
});

test('start_commands_ask_for_the_weather_with_a_city', () => {
    // Si config.json se leyó antes de que arranque el núcleo, la isla no espera al próximo minuto.
    const con = plain(K.startCommands(C.sanitize({ city: 'Tucumán', night: 1 }), DIR, C.TH, HOME, ''));
    assert.deepEqual(con.map(p => p.cmd), ['workspace_count', 'palette', 'weather', 'night', 'themes', 'greeter_sync', 'wallpaper_dir']);
    assert.deepEqual(con[2], { cmd: 'weather', city: 'Tucumán' });
    const sin = plain(K.startCommands(C.sanitize({ city: '  ' }), DIR, C.TH, HOME, ''));
    assert.deepEqual(sin.map(p => p.cmd), ['workspace_count', 'palette', 'themes', 'greeter_sync', 'wallpaper_dir']);
});

test('focused_output', () => {
    assert.equal(K.focusedOutput([{ output: 'DP-1', focused: false }, { output: 'HDMI-A-1', focused: true }]), 'HDMI-A-1');
    assert.equal(K.focusedOutput([{ output: 'DP-1', focused: false }]), '');
    assert.equal(K.focusedOutput([]), '');
});

test('weather_request_only_with_city', () => {
    assert.deepEqual(plain(K.weatherRequest(C.sanitize({ city: 'Tucumán' }))), { cmd: 'weather', city: 'Tucumán' });
    assert.equal(K.weatherRequest(C.sanitize({})), null);
    assert.equal(K.weatherRequest(C.sanitize({ city: '   ' })), null);
});

test('initial_has_the_stage_four_state', () => {
    const s = plain(K.initial());
    assert.equal(s.greeter, null);
    assert.equal(s.caps, null);
    assert.deepEqual(s.display, { outputs: [], pending: '' });
    assert.equal(s.compositorConfig, null);
    assert.deepEqual(s.binds, []);
    assert.equal(s.keyboard, null);
    assert.deepEqual(s.themes, []);
    assert.deepEqual(s.zen, { state: '', msg: '' });
    assert.deepEqual(s.nvim, { state: '', backup: '', msg: '' });
    assert.deepEqual(s.ruido, { available: false, on: false });
    assert.deepEqual(s.wallpapers, { dir: '', files: [], thumbs: {} });
});

test('reduce_stage_four_events', () => {
    const monitor = { name: 'DP-1', desc: 'Dell', modes: [], mode: { width: 2560, height: 1440, hz: 144 }, scale: 1, transform: 0, vrr: 'no', x: 0, y: 0 };
    const action = { id: 'run', label: 'Launcher', group: 'Smooty', keys: 'Super + Espacio', mods_only: false };
    const app = { id: 'kitty', on: true, linked: false, file: '/h/.config/kitty/kitty.conf', msg: '' };
    const events = {
        greeter: [{ installed: true, writable: true, auto_user: '', msg: '', sessions: ['Hyprland'] }, 'greeter'],
        caps: [{ os: 'Arch Linux', matugen: true, rnnoise: false, nvim: true, zen: 'nativo', others: [], chooser: 'zenity' }, 'caps'],
        display: [{ outputs: [monitor], pending: 'DP-1' }, 'display'],
        compositor_config: [{ state: 'escrito', path: '/h/.config/niri/config.kdl', backup: '', msg: '' }, 'compositorConfig'],
        keyboard: [{ layouts: ['latam', 'us'], current: 1, short: 'US' }, 'keyboard'],
        zen: [{ state: 'listo', msg: '' }, 'zen'],
        nvim: [{ state: 'preguntar', backup: '', msg: '' }, 'nvim'],
        cursor: [{ theme: 'Smooty-1', size: 24, preview: '/x', themes: ['Adwaita'], busy: false, msg: '' }, 'cursor'],
        ruido: [{ available: true, on: true }, 'ruido'],
        wallpapers: [{ dir: '/h/Pictures/Wallpapers', files: ['a.jpg', 'b.mp4'], thumbs: { 'b.mp4': '/t/1.png' } }, 'wallpapers']
    };
    const s0 = K.initial();
    for (const [ev, [body, key]] of Object.entries(events)) {
        const s1 = K.reduce(s0, { ev, ...body });
        assert.deepEqual(plain(s1[key]), body, ev);
        // Solo cambia su clave.
        for (const k of Object.keys(s0)) if (k !== key) assert.equal(s1[k], s0[k], `${ev}: ${k}`);
    }
    assert.deepEqual(plain(K.reduce(s0, { ev: 'binds', actions: [action] }).binds), [action]);
    assert.deepEqual(plain(K.reduce(s0, { ev: 'themes', apps: [app] }).themes), [app]);
    assert.equal(K.reduce(s0, { ev: 'logind', event: 'lock' }), s0);
});

test('palette_request_engine', () => {
    assert.equal(req({ motor: 'matugen', fuente: 'tema' }).engine, 'smooty');
    assert.equal(req({ motor: 'matugen', fuente: 'wallpaper' }).engine, 'matugen');
    assert.equal(req({ motor: 'smooty', fuente: 'wallpaper' }).engine, 'smooty');
});

test('night_request_city', () => {
    assert.equal(K.nightRequest(C.sanitize({ hor: 'sol', city: ' Salta ' })).city, 'Salta');
    assert.equal(K.nightRequest(C.sanitize({ hor: 'manual', city: ' Salta ' })).city, '');
});

test('themes_request', () => {
    assert.deepEqual(plain(K.themesRequest(C.sanitize({}))), { cmd: 'themes', apps: ['kitty', 'gtk', 'zen'], custom: [], terminal: { prompt: 'pildoras', font: '', size: 0 } });
    const t = C.sanitize({ promptEstilo: 'simple', terLetra: 'Hack', terTam: 9 });
    assert.deepEqual(plain(K.themesRequest(t)).terminal, { prompt: 'simple', font: 'Hack', size: 9 });
    const c = C.sanitize({
        temas: { kitty: 0, gtk: 1, qt: 1, bordes: 1, nvim: 1, zen: 1 },
        plantillas: [{ entrada: '/t/a.txt', salida: '/o/a.txt' }]
    });
    assert.deepEqual(plain(K.themesRequest(c)), {
        cmd: 'themes', apps: ['gtk', 'qt', 'nvim', 'zen'], custom: [{ input: '/t/a.txt', output: '/o/a.txt' }], terminal: { prompt: 'pildoras', font: '', size: 0 }
    });
});

test('start_commands_stage_four', () => {
    const c = C.sanitize({ ruido: 1, carpeta: '~/Fondos', ses: 'Sway' });
    const cmds = plain(K.startCommands(c, DIR, C.TH, HOME, 'hyprland'));
    assert.deepEqual(cmds.filter(p => p.cmd === 'ruido'), [{ cmd: 'ruido', on: true }]);
    assert.deepEqual(cmds.filter(p => p.cmd === 'wallpaper_dir'), [{ cmd: 'wallpaper_dir', path: '~/Fondos' }]);
    assert.deepEqual(cmds.filter(p => p.cmd === 'themes'), [plain(K.themesRequest(c))]);
    assert.deepEqual(cmds.find(p => p.cmd === 'greeter_sync').look.session, 'Sway');
    const sin = plain(K.startCommands(C.sanitize({}), DIR, C.TH, HOME, 'hyprland'));
    assert.equal(sin.filter(p => p.cmd === 'ruido').length, 0);
});

test('cursor_request', () => {
    assert.deepEqual(plain(K.cursorRequest(C.sanitize({}))), { cmd: 'cursor', mode: 'sistema', theme: '', style: 'oscuro', shadow: true, size: 24 });
    const c = C.sanitize({ cursor: 'tema', curTema: 'Adwaita', curColor: 'otro', curSombra: 0, curTam: 99.4 });
    assert.deepEqual(plain(K.cursorRequest(c)), { cmd: 'cursor', mode: 'tema', theme: 'Adwaita', style: 'oscuro', shadow: false, size: 64 });
});

test('session_name', () => {
    assert.equal(K.sessionName('hyprland'), 'Hyprland');
    assert.equal(K.sessionName('niri'), 'Niri');
    assert.equal(K.sessionName('mango'), 'MangoWC');
    assert.equal(K.sessionName('sway'), 'Sway');
    assert.equal(K.sessionName(''), '');
    assert.equal(K.sessionName('otro'), 'otro');
    assert.equal(K.sessionName('toString'), 'toString');
});

test('greeter_look', () => {
    assert.deepEqual(plain(K.greeterLook(C.sanitize({}), 'mango')), {
        same: true, font: 'Google Sans Flex', redondez: 100, rebote: 50, velocidad: 100, calma: false, session: 'MangoWC', remember: true, layout: ''
    });
    const c = C.sanitize({ dmw: 0, dmu: 0, letra: 'Rubik', redondez: 40, rebote: 10, velocidad: 150, calma: 'si', ses: 'Niri', teclado: 'latam' });
    assert.deepEqual(plain(K.greeterLook(c, 'hyprland', 'pt')), {
        same: false, font: 'Rubik', redondez: 40, rebote: 10, velocidad: 150, calma: true, session: 'Niri', remember: false, layout: 'latam', lang: 'pt'
    });
});

test('saved_displays', () => {
    const m = { name: 'DP-1', mode: { width: 2560, height: 1440, hz: 143.9 }, scale: 1.25, transform: 0, vrr: 'si' };
    const otro = { w: 1920, h: 1080, hz: 60, escala: 100, rot: 0, vrr: 'no' };
    const antes = { 'HDMI-A-1': otro };
    const r = plain(K.savedDisplays(antes, m, 'juego'));
    assert.deepEqual(r, { 'HDMI-A-1': otro, 'DP-1': { w: 2560, h: 1440, hz: 143.9, escala: 125, rot: 0, vrr: 'juego' } });
    // Copia nueva: no toca lo que recibe.
    assert.deepEqual(plain(antes), { 'HDMI-A-1': otro });
    // Sin VRR pedido, el del monitor.
    assert.equal(K.savedDisplays({}, m, '')['DP-1'].vrr, 'si');
});

test('core_command_goes_through_sh', () => {
    assert.deepEqual(plain(K.coreCommand('')), ['sh', '-c', '"$0" serve; exit $?', 'smooty-core']);
    assert.deepEqual(plain(K.coreCommand('/opt/a b/smooty-core')), ['sh', '-c', '"$0" serve; exit $?', '/opt/a b/smooty-core']);
});

// Quickshell mata con SIGKILL el proceso que lanzó al cerrar o recargar la shell. Tiene que
// ser `sh` y no el núcleo: así el núcleo ve que se cerró su entrada y para lo suyo. Con bash
// como `sh` (Arch), sin el `exit` de después, bash se reemplazaría por el núcleo.
for (const shell of ['sh', 'bash']) {
    test(`core_sees_eof_when_${shell}_is_killed`, async () => {
        const dir = mkdtempSync(join(tmpdir(), 'smooty-core-'));
        const fin = join(dir, 'fin');
        const nucleo = join(dir, 'smooty-core');
        writeFileSync(nucleo, `#!/bin/sh\n[ "$1" = serve ] || exit 9\ncat > /dev/null\necho eof > "${fin}"\n`, { mode: 0o755 });
        // La entrada es una FIFO: así este proceso guarda la punta de escritura, como QProcess
        // (Node cierra sola la tubería de un hijo cuando este termina).
        const fifo = join(dir, 'entrada');
        assert.equal(spawnSync('mkfifo', [fifo]).status, 0);
        const escribe = openSync(fifo, 'r+');
        const lee = openSync(fifo, 'r');
        const [, ...rest] = plain(K.coreCommand(nucleo));
        const p = spawn(shell, rest, { stdio: [lee, 'ignore', 'ignore'] });
        closeSync(lee);
        await new Promise(r => setTimeout(r, 200));
        p.kill('SIGKILL');
        await new Promise(r => p.once('exit', r));
        // El núcleo sigue vivo mientras Quickshell tenga la tubería abierta…
        await new Promise(r => setTimeout(r, 100));
        assert.ok(!existsSync(fin), 'el núcleo murió con sh');
        // …y al soltarla ve el final de su entrada.
        closeSync(escribe);
        for (let i = 0; i < 100 && !existsSync(fin); i++)
            await new Promise(r => setTimeout(r, 20));
        assert.equal(readFileSync(fin, 'utf8'), 'eof\n');
        rmSync(dir, { recursive: true, force: true });
    });
}

test('error_source_names_what_each_request_can_fail', () => {
    // El pedido nuevo de un tipo borra el error anterior de su fuente.
    assert.equal(K.errorSource('capture_binds'), 'config');
    assert.equal(K.errorSource('switch_layout'), 'config');
    for (const cmd of ['set_display', 'confirm_display', 'revert_display', 'screen_power'])
        assert.equal(K.errorSource(cmd), 'display', cmd);
    assert.equal(K.errorSource('palette'), 'palette');
    assert.equal(K.errorSource('wallpaper_dir'), 'wallpapers');
    assert.equal(K.errorSource('ruido'), 'ruido');
    assert.equal(K.errorSource('greeter_auto'), 'greeter');
    assert.equal(K.errorSource('greeter_sync'), 'greeter');
    // Consultar no borra: Pantalla pide la pantalla al abrirse y tiene que mostrar el error.
    assert.equal(K.errorSource('display_query'), '');
    // La escritura automática de la configuración no borra un error de la captura.
    assert.equal(K.errorSource('write_config'), '');
    // logind no tiene pedidos que lo arreglen: se borra al cerrar el aviso.
    assert.equal(K.errorSource('sleep_ready'), '');
    assert.equal(K.errorSource('watch'), '');
});

test('errors_map_keeps_the_last_one_per_source', () => {
    const a = K.withError({}, 'display', 'no se pudo aplicar');
    assert.deepEqual(plain(a), { display: 'no se pudo aplicar' });
    const b = K.withError(a, 'logind', 'sin inhibidor');
    const c = K.withError(b, 'display', 'otro');
    assert.deepEqual(plain(c), { display: 'otro', logind: 'sin inhibidor' });
    // Sin fuente no hay dónde mostrarlo.
    assert.equal(K.withError(c, '', 'x'), c);
    assert.deepEqual(plain(a), { display: 'no se pudo aplicar' }, 'no cambia el de antes');
    const d = K.withoutError(c, 'display');
    assert.deepEqual(plain(d), { logind: 'sin inhibidor' });
    // Sin ese error, el mismo objeto (no se redibuja de más).
    assert.equal(K.withoutError(d, 'display'), d);
});

test('initial_has_no_web_wallpapers', () => {
    const s = plain(K.initial());
    assert.deepEqual(s.web, {});
    assert.deepEqual(s.webDl, {});
    assert.deepEqual(s.webNew, []);
});

const item = (source, id, w = 3840, h = 2160) => ({ source, id, title: id, thumb: 'https://x/' + id + '.jpg', full: 'https://x/' + id + '.png', w, h, ext: 'png' });
const results = (id, source, page, items, more = false, error = '') => ({ ev: 'web_results', id, source, page, items, more, error });

test('web_searching_marks_each_source', () => {
    const web = plain(K.webSearching({}, 4, ['wallhaven', 'otra'], 1));
    assert.deepEqual(web, {
        wallhaven: { id: 4, page: 1, items: [], more: false, error: '', loading: true },
        otra: { id: 4, page: 1, items: [], more: false, error: '', loading: true }
    });
    // Una página más conserva lo que ya estaba; las otras fuentes no se tocan.
    const antes = { wallhaven: { id: 4, page: 1, items: [item('wallhaven', 'a')], more: true, error: '', loading: false }, otra: web.otra };
    const despues = plain(K.webSearching(antes, 5, ['wallhaven'], 2));
    assert.deepEqual(despues.wallhaven, { id: 5, page: 2, items: [item('wallhaven', 'a')], more: false, error: '', loading: true });
    assert.deepEqual(despues.otra, web.otra);
});

test('reduce_web_results_only_of_the_last_search', () => {
    let s = Object.assign(K.initial(), { web: K.webSearching({}, 2, ['wallhaven', 'otra'], 1) });
    // Una búsqueda vieja no pisa la nueva.
    const viejo = K.reduce(s, results(1, 'wallhaven', 1, [item('wallhaven', 'v')]));
    assert.equal(viejo, s);
    // Ni una fuente que no se pidió.
    assert.equal(K.reduce(s, results(2, 'inventada', 1, [item('inventada', 'o')])), s);
    s = K.reduce(s, results(2, 'wallhaven', 1, [item('wallhaven', 'a')], true));
    assert.deepEqual(plain(s.web.wallhaven), { id: 2, page: 1, items: [item('wallhaven', 'a')], more: true, error: '', loading: false });
    assert.equal(s.web.otra.loading, true);
    // El error de una fuente no borra la otra.
    s = K.reduce(s, results(2, 'otra', 1, [], true, 'El sitio no respondió.'));
    assert.deepEqual(plain(s.web.otra), { id: 2, page: 1, items: [], more: false, error: 'El sitio no respondió.', loading: false });
    assert.equal(s.web.wallhaven.items.length, 1);
    // La página 2 se suma a la 1.
    s = Object.assign({}, s, { web: K.webSearching(s.web, 3, ['wallhaven'], 2) });
    s = K.reduce(s, results(3, 'wallhaven', 2, [item('wallhaven', 'b')]));
    assert.deepEqual(plain(s.web.wallhaven.items).map(x => x.id), ['a', 'b']);
    assert.equal(s.web.wallhaven.page, 2);
});

test('reduce_web_download_marks_the_new_ones', () => {
    let s = Object.assign(K.initial(), { webDl: K.webDownloading({}, item('wallhaven', 'a')) });
    assert.deepEqual(plain(s.webDl), { 'wallhaven:a': { state: 'bajando', progress: 0, path: '', msg: '' } });
    s = K.reduce(s, { ev: 'web_download', source: 'wallhaven', id: 'a', state: 'bajando', progress: 0.5, path: '', msg: '' });
    assert.deepEqual(plain(s.webDl['wallhaven:a']), { state: 'bajando', progress: 0.5, path: '', msg: '' });
    assert.deepEqual(plain(s.webNew), []);
    s = K.reduce(s, { ev: 'web_download', source: 'wallhaven', id: 'a', state: 'listo', progress: 1, path: '/f/wallhaven-a.png', msg: '' });
    assert.deepEqual(plain(s.webNew), ['/f/wallhaven-a.png']);
    // El mismo dos veces, una sola vez.
    s = K.reduce(s, { ev: 'web_download', source: 'wallhaven', id: 'a', state: 'listo', progress: 1, path: '/f/wallhaven-a.png', msg: '' });
    assert.deepEqual(plain(s.webNew), ['/f/wallhaven-a.png']);
    s = K.reduce(s, { ev: 'web_download', source: 'otra', id: '7', state: 'error', progress: 0, path: '', msg: 'se cortó' });
    assert.deepEqual(plain(s.webDl['otra:7']), { state: 'error', progress: 0, path: '', msg: 'se cortó' });
    assert.deepEqual(plain(s.webNew), ['/f/wallhaven-a.png']);
});

test('web_abort_turns_pending_into_errors', () => {
    const listo = { id: 1, page: 1, items: [item('wallhaven', 'a')], more: true, error: '', loading: false };
    let s = Object.assign(K.initial(), {
        web: Object.assign(K.webSearching({}, 2, ['otra'], 1), { wallhaven: listo }),
        webDl: Object.assign(K.webDownloading({}, item('wallhaven', 'b')), { 'wallhaven:c': { state: 'listo', progress: 1, path: '/f/c.png', msg: '' } })
    });
    s = K.webAbort(s, 'se cortó');
    assert.deepEqual(plain(s.web.otra), { id: 2, page: 1, items: [], more: false, error: 'se cortó', loading: false });
    assert.deepEqual(plain(s.web.wallhaven), listo);
    assert.deepEqual(plain(s.webDl['wallhaven:b']), { state: 'error', progress: 0, path: '', msg: 'se cortó' });
    assert.deepEqual(plain(s.webDl['wallhaven:c']), { state: 'listo', progress: 1, path: '/f/c.png', msg: '' });
    // Sin nada pendiente, el mismo estado.
    assert.equal(K.webAbort(s, 'x'), s);
});

// Ctl usa a Core: si Core usara a Ctl, los dos singletons quedarían en un ciclo. El fondo de la
// web lo pone Ctl cuando Core avisa con `webChosen`.
test('core_does_not_use_ctl', () => {
    const src = readFileSync(new URL('../core/Core.qml', import.meta.url), 'utf8');
    assert.doesNotMatch(src, /\bCtl\./);
    assert.match(src, /signal webChosen\(string screen, var point, string path\)/);
    const ctl = readFileSync(new URL('../core/Ctl.qml', import.meta.url), 'utf8');
    assert.match(ctl, /function onWebChosen\(screen, point, path\)/);
});

// Inteligencia artificial: el estado de los motores, las claves (solo si hay y cómo terminan) y
// las pruebas.
test('initial_has_no_ai_engines', () => {
    const s = plain(K.initial());
    assert.deepEqual(s.ai, { ollama: '', models: [], cloud: '', provider: '', images: false });
    assert.deepEqual(s.aiKeys, {});
    assert.deepEqual(s.aiTests, {});
});

test('reduce_ai_status_keys_and_tests', () => {
    let s = K.initial();
    s = K.reduce(s, { ev: 'ai_status', ollama: 'ok', models: ['llama3.2:3b'], cloud: 'sin_clave', provider: 'anthropic', images: false });
    assert.deepEqual(plain(s.ai), { ollama: 'ok', models: ['llama3.2:3b'], cloud: 'sin_clave', provider: 'anthropic', images: false });
    // De la clave solo queda si se guardó y cómo termina, aunque el evento trajera algo más.
    s = K.reduce(s, { ev: 'ai_key', provider: 'openai', saved: true, last4: 'x9Qz', error: '', key: 'sk-entera' });
    assert.deepEqual(plain(s.aiKeys), { openai: { saved: true, last4: 'x9Qz', error: '' } });
    assert.doesNotMatch(JSON.stringify(s), /sk-entera/);
    s = K.reduce(s, { ev: 'ai_key', provider: 'openai', saved: false, last4: '', error: '' });
    assert.deepEqual(plain(s.aiKeys.openai), { saved: false, last4: '', error: '' });
    s = Object.assign({}, s, { aiTests: K.aiTesting(s.aiTests, 'local') });
    assert.deepEqual(plain(s.aiTests), { local: { busy: true, ok: false, ms: 0, error: '' } });
    s = K.reduce(s, { ev: 'ai_test', engine: 'local', ok: true, ms: 840, error: '' });
    assert.deepEqual(plain(s.aiTests.local), { busy: false, ok: true, ms: 840, error: '' });
    // Lo que va y viene de cada pedido no es estado.
    for (const ev of ['ai_delta', 'ai_done', 'ai_image', 'dictate'])
        assert.equal(K.reduce(s, { ev, id: 1 }), s, ev);
});

test('ai_ask_request_drops_empty_images', () => {
    assert.deepEqual(plain(K.aiAskRequest(3, 'chat', [{ role: 'user', text: 'hola', image: '' }, { role: 'assistant', text: 'buenas' }, { role: 'user', text: '¿y esto?', image: '/tmp/c.png' }], 'sistema', false)), {
        cmd: 'ai_ask', id: 3, task: 'chat',
        messages: [{ role: 'user', text: 'hola' }, { role: 'assistant', text: 'buenas' }, { role: 'user', text: '¿y esto?', image: '/tmp/c.png' }],
        system: 'sistema', json: false
    });
    assert.deepEqual(plain(K.aiAskRequest(4, 'cmd', [{ role: 'user', text: 'x' }], '', true)), { cmd: 'ai_ask', id: 4, task: 'cmd', messages: [{ role: 'user', text: 'x' }], json: true });
});

// Tanda 3: la lista de actualizaciones y la velocidad de internet.
test('reduce_keeps_the_updates_list_and_the_net_speed', () => {
    const s = K.initial();
    assert.equal(s.upd, null);
    assert.equal(s.netSpeed, null);
    const linux = { name: 'linux', old: '6.18.1.arch1-1', new: '6.18.2.arch1-1', repo: 'core' };
    const zen = { name: 'zen-browser-bin', old: '1.18.2b-1', new: '1.18.3b-1', repo: 'aur' };
    const u = K.reduce(s, { ev: 'upd_list', checked: 1000, next: 2000, repo: [linux], aur: [zen], download: 5, checking: false, error: '' }).upd;
    assert.deepEqual(plain(u), { checked: 1000, next: 2000, repo: [linux], aur: [zen], download: 5, checking: false, error: '' });
    // Lo que falta o no sirve queda vacío; un paquete sin nombre no cuenta.
    const raro = K.reduce(s, { ev: 'upd_list', repo: 'x', aur: [null, { name: '' }, { name: 'paru-bin', old: 1, new: '2', repo: 'aur' }], checking: 1 }).upd;
    assert.deepEqual(plain(raro), { checked: 0, next: 0, repo: [], aur: [{ name: 'paru-bin', old: '1', new: '2', repo: 'aur' }], download: 0, checking: true, error: '' });
    const n = K.reduce(s, { ev: 'net_speed', iface: 'wlan0', rx: 1200, tx: 300, today_rx: 9, today_tx: 3 }).netSpeed;
    assert.deepEqual(plain(n), { iface: 'wlan0', rx: 1200, tx: 300, today_rx: 9, today_tx: 3 });
});

// `net_watch` se prende con el primero que mira y se apaga cuando no queda ninguno.
test('net_watch_step_counts', () => {
    let r = K.netWatchStep(0, 1);
    assert.deepEqual(plain(r), { count: 1, cmd: { cmd: 'net_watch', on: true } });
    r = K.netWatchStep(r.count, 1);
    assert.deepEqual(plain(r), { count: 2, cmd: null });
    r = K.netWatchStep(r.count, -1);
    assert.deepEqual(plain(r), { count: 1, cmd: null });
    r = K.netWatchStep(r.count, -1);
    assert.deepEqual(plain(r), { count: 0, cmd: { cmd: 'net_watch', on: false } });
    assert.deepEqual(plain(K.netWatchStep(0, -1)), { count: 0, cmd: null });
});
