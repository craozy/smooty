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
    assert.deepEqual(plain(s), { ...plain(K.initial()), compositor: 'niri', outputs, windowTitle: 'Terminal', seeds: [[302, 0.14]], colors });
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
    assert.deepEqual(plain(K.nightRequest(C.sanitize({ night: 1, warm: 30 }))), { cmd: 'night', on: true, warm: 30 });
    assert.deepEqual(plain(K.nightRequest(C.sanitize({}))), { cmd: 'night', on: false, warm: 60 });
});

test('start_commands_resend_night', () => {
    const on = plain(K.startCommands(C.sanitize({ night: 1 }), DIR, C.TH, HOME));
    assert.deepEqual(on[on.length - 1], { cmd: 'night', on: true, warm: 60 });
    assert.equal(on.length, 3);
    const off = plain(K.startCommands(C.sanitize({ night: 0 }), DIR, C.TH, HOME));
    assert.deepEqual(off.map(p => p.cmd), ['workspace_count', 'palette']);
});

test('start_commands_ask_for_the_weather_with_a_city', () => {
    // Si config.json se leyó antes de que arranque el núcleo, la isla no espera al próximo minuto.
    const con = plain(K.startCommands(C.sanitize({ city: 'Tucumán', night: 1 }), DIR, C.TH, HOME));
    assert.deepEqual(con.map(p => p.cmd), ['workspace_count', 'palette', 'weather', 'night']);
    assert.deepEqual(con[2], { cmd: 'weather', city: 'Tucumán' });
    const sin = plain(K.startCommands(C.sanitize({ city: '  ' }), DIR, C.TH, HOME));
    assert.deepEqual(sin.map(p => p.cmd), ['workspace_count', 'palette']);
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
