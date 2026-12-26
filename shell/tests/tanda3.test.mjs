import test from 'node:test';
import assert from 'node:assert/strict';
import { load, plain } from './run.mjs';

// La lógica de los módulos de la tanda 3: actualizaciones, velocidad de internet, temporizador y
// Pomodoro, y auriculares. Los textos y las cuentas son los del prototipo.
const U = load(new URL('../core/actualiz.js', import.meta.url));
const V = load(new URL('../core/velocidad.js', import.meta.url));
const T = load(new URL('../core/tempo.js', import.meta.url));
const A = load(new URL('../core/auris.js', import.meta.url));
const Q = load(new URL('../core/paquetes.js', import.meta.url));
const C = load(new URL('../core/config.js', import.meta.url));
const I = load(new URL('../i18n/i18n.js', import.meta.url));
const en = (s, ...a) => I.tr('en', s, a);

const def = plain(C.DEF);
const pkg = (name, repo) => ({ name: name, old: '1-1', new: '2-1', repo: repo });
const lista = (repo, aur, extra) => Object.assign({ checked: 0, next: 0, repo: repo, aur: aur, download: 0, checking: false, error: '' }, extra || {});

// ---------- actualizaciones ----------

test('updates_count_includes_the_aur_only_if_chosen', () => {
    const l = lista([pkg('linux', 'core'), pkg('mesa', 'extra')], [pkg('paru-bin', 'aur')]);
    assert.equal(U.count(l, def, 'paru'), 3);
    assert.equal(U.count(l, { ...def, incAur: 'no' }, 'paru'), 2);
    assert.equal(U.count(null, def, 'paru'), 0);
    assert.deepEqual(plain(U.aur(l, { ...def, incAur: 'no' }, 'paru')), []);
    assert.deepEqual(plain(U.aur(l, def, 'yay')).map(p => p.name), ['paru-bin']);
    // Sin paru ni yay, lo de AUR no se puede actualizar: no cuenta.
    assert.equal(U.count(l, def, ''), 2);
    assert.deepEqual(plain(U.aur(l, def, '')), []);
});

test('aur_left_out_note', () => {
    const l = lista([pkg('mesa', 'extra')], [pkg('paru-bin', 'aur'), pkg('zen-browser-bin', 'aur')]);
    assert.equal(U.aurNote(l, def, 'paru'), '');
    assert.equal(U.aurNote(l, { ...def, incAur: 'no' }, 'paru'), 'AUR tiene 2 pendientes, pero no se incluye: lo cambiás en Ajustes del módulo.');
    assert.equal(U.aurNote(l, def, ''), 'AUR tiene 2 pendientes, pero hace falta paru o yay para actualizarlos.');
    assert.equal(U.aurNote(lista([], []), def, ''), '');
    assert.equal(U.aurNote(null, def, ''), '');
});

test('kernel_chip_only_for_kernels', () => {
    for (const n of ['linux', 'linux-lts', 'linux-zen', 'linux-hardened', 'linux-cachyos'])
        assert.equal(U.kernel(n), true, n);
    for (const n of ['linux-firmware', 'linux-firmware-whence', 'linux-headers', 'linux-lts-headers', 'linux-api-headers', 'linux-docs', 'linux-zen-docs', 'linuxqq', 'util-linux', 'mesa'])
        assert.equal(U.kernel(n), false, n);
    assert.equal(U.hasKernel(lista([pkg('mesa', 'extra'), pkg('linux-zen', 'extra')], [])), true);
    assert.equal(U.hasKernel(lista([pkg('linux-firmware', 'core')], [])), false);
    assert.equal(U.hasKernel(null), false);
});

test('update_commands_like_the_prototype', () => {
    const l = lista([pkg('linux', 'core')], [pkg('paru-bin', 'aur')]);
    assert.deepEqual(plain(U.commands(l, def, 'paru')), ['sudo pacman -Syu --noconfirm', 'paru -Sua --noconfirm']);
    assert.deepEqual(plain(U.commands(l, def, 'yay')), ['sudo pacman -Syu --noconfirm', 'yay -Sua --noconfirm']);
    // Sin AUR elegido, sin pendientes de AUR o sin ayudante, solo pacman.
    assert.deepEqual(plain(U.commands(l, { ...def, incAur: 'no' }, 'paru')), ['sudo pacman -Syu --noconfirm']);
    assert.deepEqual(plain(U.commands(lista([pkg('linux', 'core')], []), def, 'paru')), ['sudo pacman -Syu --noconfirm']);
    assert.deepEqual(plain(U.commands(l, def, '')), ['sudo pacman -Syu --noconfirm']);
});

test('checked_and_next_texts', () => {
    const now = 10 * 3600e3;
    assert.equal(U.ago(30e3), 'recién');
    assert.equal(U.ago(12 * 6e4), 'hace 12 min');
    assert.equal(U.ago(3 * 3600e3 + 5), 'hace 3 h');
    assert.equal(U.dur(0), '1 min');
    assert.equal(U.dur(48), '48 min');
    assert.equal(U.dur(60), '1 h');
    assert.equal(U.dur(348), '5 h 48 min');
    const l = lista([], [], { checked: now - 12 * 6e4, next: now + 348 * 6e4 });
    assert.equal(U.checkedText(l, now), 'Revisado hace 12 min · la próxima en 5 h 48 min');
    assert.equal(U.checkedText(l, now, en), 'Checked 12 min ago · next in 5 h 48 min');
    // La próxima ya pasó (se está por revisar): en 1 min.
    assert.equal(U.checkedText(lista([], [], { checked: now - 6e4, next: now - 5 }), now), 'Revisado hace 1 min · la próxima en 1 min');
    assert.equal(U.checkedText(lista([], [], { checked: now }), now), 'Revisado recién');
    assert.equal(U.checkedText(null, now), 'Todavía no se revisó');
    assert.equal(U.checkedText(lista([], []), now), 'Todavía no se revisó');
});

test('download_and_summary_texts', () => {
    const l = lista([pkg('linux', 'core'), pkg('mesa', 'extra')], [pkg('paru-bin', 'aur')], { download: 612.4 * 1048576 });
    assert.equal(U.mib(l), '612 MiB');
    assert.equal(U.mib(lista([], [], { download: 1234 * 1048576 })), '1.234 MiB');
    assert.equal(U.mib(lista([], [], { download: 1234 * 1048576 }), en), '1,234 MiB');
    assert.equal(U.downloadText(l, def, 'paru'), '612 MiB para bajar');
    assert.equal(U.downloadText(l, { ...def, incAur: 'no' }, 'paru'), '612 MiB para bajar · sin AUR');
    assert.equal(U.downloadText(l, def, ''), '612 MiB para bajar · sin AUR');
    assert.equal(U.summary(l, def, 'paru'), '2 de los repos oficiales y 1 de AUR · 612 MiB para bajar · incluye el kernel');
    assert.equal(U.summary(l, { ...def, incAur: 'no' }, 'paru'), '2 de los repos oficiales · 612 MiB para bajar · incluye el kernel');
    assert.equal(U.summary(l, def, ''), '2 de los repos oficiales · 612 MiB para bajar · incluye el kernel');
    assert.equal(U.summary(lista([pkg('mesa', 'extra')], [], { download: 0 }), def, 'paru'), '1 de los repos oficiales · 0 MiB para bajar');
});

// Actualizar todo sigue con lo mismo que una instalación de Paquetes (`withState` y `busy` de
// paquetes.js), que además guarda si conviene reiniciar.
test('update_job_keeps_the_reboot_and_never_goes_back', () => {
    let j = Object.assign({ id: 7 }, U.jobFields(5, true, 0));
    assert.deepEqual(plain(j), { id: 7, n: 5, aur: 0, aurRan: false, kernel: true, state: 'validando', phase: '', pct: 0, error: '', apps: [], reboot: false });
    j = Q.withState(j, { ev: 'pkg_state', id: 7, state: 'corriendo', phase: 'descargando', pct: 40 });
    j = Q.withState(j, { ev: 'pkg_state', id: 7, state: 'corriendo', phase: 'instalando', pct: 30 });
    assert.equal(j.pct, 40);
    assert.equal(j.phase, 'instalando');
    assert.equal(Q.busy(j), true);
    // Lo de otro pedido no cuenta.
    assert.equal(Q.withState(j, { ev: 'pkg_state', id: 8, state: 'ok', pct: 100 }), j);
    j = Q.withState(j, { ev: 'pkg_state', id: 7, state: 'ok', phase: '', pct: 100, reboot: true });
    assert.equal(j.reboot, true);
    assert.equal(j.n, 5);
    assert.equal(Q.busy(j), false);
    assert.equal(Q.busy(null), false);
    assert.equal(U.withState, undefined);
});

// Lo que de verdad se actualizó: lo de AUR cuenta solo si el núcleo lo corrió (manda su comando a
// la salida justo antes).
test('update_counts_what_actually_ran', () => {
    let j = Object.assign({ id: 7 }, U.jobFields(5, false, 2));
    assert.equal(U.done(j), 3);
    j = U.withLine(j, '(1/3) upgrading mesa...');
    assert.equal(U.done(j), 3);
    assert.equal(U.withLine(j, '$ sudo pacman -Syu --noconfirm'), j);
    j = U.withLine(j, '$ paru -Sua --noconfirm');
    assert.equal(j.aurRan, true);
    assert.equal(U.done(j), 5);
    assert.equal(U.done(U.withLine(Object.assign({ id: 7 }, U.jobFields(5, false, 2)), '$ yay -Sua --noconfirm')), 5);
    // Sin AUR en la tarjeta, nada cambia.
    const sin = Object.assign({ id: 8 }, U.jobFields(4, false, 0));
    assert.equal(U.withLine(sin, '$ paru -Sua --noconfirm'), sin);
    assert.equal(U.done(sin), 4);
    // El aviso usa lo que corrió.
    const ok = Object.assign({}, Object.assign({ id: 9 }, U.jobFields(5, false, 2)), { state: 'ok' });
    assert.equal(U.notice(ok).body, '3 paquetes actualizados');
    assert.equal(U.notice(U.withLine(ok, '$ paru -Sua --noconfirm')).body, '5 paquetes actualizados');
    assert.equal(U.notice(Object.assign({}, Object.assign({ id: 9 }, U.jobFields(2, false, 1)), { state: 'ok' })).body, '1 paquete actualizado');
});

test('update_notices', () => {
    const ok = Object.assign({ id: 1 }, U.jobFields(23, false, 0), { state: 'ok' });
    assert.deepEqual(plain(U.notice(ok)), { summary: 'Sistema actualizado', body: '23 paquetes actualizados', symbol: 'system_update_alt' });
    assert.deepEqual(plain(U.notice(Object.assign({}, ok, { n: 1 }))).body, '1 paquete actualizado');
    assert.deepEqual(plain(U.notice(Object.assign({}, ok, { reboot: true }))), { summary: 'Sistema actualizado: conviene reiniciar', body: 'Se actualizó el kernel', symbol: 'system_update_alt' });
    assert.deepEqual(plain(U.notice(Object.assign({}, ok, { state: 'mal' }))), { summary: 'Contraseña incorrecta.', body: 'No se actualizó el sistema.', symbol: 'error' });
    assert.deepEqual(plain(U.notice(Object.assign({}, ok, { state: 'error', error: 'pacman está ocupado' }))), { summary: 'No se pudo actualizar', body: 'pacman está ocupado', symbol: 'error' });
    assert.deepEqual(plain(U.notice(Object.assign({}, ok, { state: 'error', error: '' }))).body, 'Falló la actualización');
    // pacman actualizó el kernel y después falló lo de AUR: también conviene reiniciar.
    assert.equal(U.notice(Object.assign({}, ok, { state: 'error', error: 'Falló paru', reboot: true })).body, 'Falló paru. Conviene reiniciar: se actualizó el kernel');
    assert.equal(U.notice(ok, en).summary, 'System updated');
});

test('updates_island_hides_only_when_asked_and_idle', () => {
    assert.equal(U.hidden(def, 0, false, false), true);
    assert.equal(U.hidden({ ...def, ocultarAct: 'no' }, 0, false, false), false);
    assert.equal(U.hidden(def, 3, false, false), false);
    // Mientras actualiza o con su panel abierto, se ve.
    assert.equal(U.hidden(def, 0, true, false), false);
    assert.equal(U.hidden(def, 0, false, true), false);
});

// ---------- velocidad de internet ----------

test('speeds_in_mb_and_mbit_like_the_prototype', () => {
    assert.equal(V.speed(12.4e6, 'mb'), '12,4 MB/s');
    assert.equal(V.speed(12e6, 'mb'), '12,0 MB/s');
    assert.equal(V.speed(320e3, 'mb'), '320 KB/s');
    assert.equal(V.speed(0, 'mb'), '0 KB/s');
    assert.equal(V.speed(12.4e6, 'mbit'), '99,2 Mbit/s');
    assert.equal(V.speed(40e3, 'mbit'), '320 kbit/s');
    assert.equal(V.speed(12.4e6, 'mb', en), '12.4 MB/s');
    assert.equal(V.total(3.2e9), '3,2 GB');
    assert.equal(V.total(410e6), '410 MB');
    assert.equal(V.total(0), '0 MB');
});

test('speed_history_and_graph', () => {
    let h = [];
    for (let i = 0; i < 70; i++)
        h = V.push(h, i, 60);
    assert.equal(h.length, 60);
    assert.equal(h[0], 10);
    assert.equal(h[59], 69);
    // El pico queda a un 87 % del alto, como `nN` del prototipo.
    assert.deepEqual(plain(V.norm([0, 50, 100])).map(v => Math.round(v)), [0, 43, 87]);
    assert.deepEqual(plain(V.norm([0, 0])), [0, 0]);
    assert.equal(V.peak([]), 0);
    assert.equal(V.peak([3, 9, 2]), 9);
});

test('interface_line_of_the_speed_panel', () => {
    const wifi = { available: true, kind: 'wifi', ssid: 'Casa 5G', signal: 74 };
    assert.equal(V.ifaceText('wlan0', wifi), 'wlan0 · Wi-Fi «Casa 5G»');
    assert.equal(V.ifaceText('enp3s0', { available: true, kind: 'ethernet', ssid: '', signal: 0 }), 'enp3s0 · Cable');
    assert.equal(V.ifaceText('', { available: true, kind: 'none', ssid: '', signal: 0 }), 'sin conexión');
    assert.equal(V.ifaceText('wlan0', wifi, en), 'wlan0 · Wi-Fi “Casa 5G”');
});

// ---------- temporizador y Pomodoro ----------

test('pomodoro_cycle_like_the_prototype', () => {
    const c = { ...def, ciclos: 2 };
    let P = T.load('foco', 1, c);
    assert.deepEqual(plain(P), { ph: 'foco', n: 1, run: false, tot: 1500, left: 1500 });
    assert.equal(T.label(P, c), 'Concentración 1 de 2');
    assert.equal(T.after(P, c), 'Después: descanso corto de 5 min');
    // La concentración lleva al descanso corto, que espera en pausa.
    let r = T.next(P, c);
    assert.deepEqual(plain(r), { P: { ph: 'corto', n: 1, run: false, tot: 300, left: 300 }, rest: 5 });
    assert.equal(T.label(r.P, c), 'Descanso corto');
    assert.equal(T.after(r.P, c), 'Después: concentración 2 de 2');
    r = T.next(r.P, c);
    assert.deepEqual(plain(r.P), { ph: 'foco', n: 2, run: false, tot: 1500, left: 1500 });
    assert.equal(T.after(r.P, c), 'Después: descanso largo de 15 min');
    // La última concentración lleva al largo, y el largo vuelve a la primera.
    r = T.next(r.P, c);
    assert.deepEqual(plain(r), { P: { ph: 'largo', n: 2, run: false, tot: 900, left: 900 }, rest: 15 });
    assert.equal(T.label(r.P, c), 'Descanso largo');
    assert.equal(T.after(r.P, c), 'Después: concentración 1 de 2');
    r = T.next(r.P, c);
    assert.deepEqual(plain(r.P), { ph: 'foco', n: 1, run: false, tot: 1500, left: 1500 });
    assert.equal(T.label(P, c, en), 'Focus 1 of 2');
});

test('pomodoro_dots', () => {
    const c = { ...def, ciclos: 4 };
    assert.deepEqual(plain(T.dots(T.load('foco', 1, c), c)), ['at', '', '', '']);
    assert.deepEqual(plain(T.dots(T.load('foco', 3, c), c)), ['on', 'on', 'at', '']);
    assert.deepEqual(plain(T.dots(T.load('corto', 3, c), c)), ['on', 'on', 'on', '']);
});

test('active_clock_for_the_island', () => {
    const P = { ph: 'foco', n: 1, run: false, tot: 1500, left: 1500 }, T0 = { run: false, tot: 0, left: 0, set: 300 };
    assert.equal(T.active(P, T0), '');
    // En pausa a medias también se ve; corriendo gana.
    assert.equal(T.active({ ...P, left: 1200 }, T0), 'P');
    assert.equal(T.active({ ...P, run: true }, T0), 'P');
    assert.equal(T.active({ ...P, left: 1200 }, { ...T0, tot: 300, left: 200, run: true }), 'T');
    assert.equal(T.active(P, { ...T0, tot: 300, left: 300 }), '');
    assert.equal(T.active(P, { ...T0, tot: 300, left: 299 }), 'T');
});

test('end_notices_like_the_prototype', () => {
    const c = { ...def, ciclos: 4 };
    assert.deepEqual(plain(T.ended('P', T.load('foco', 1, c), c)), { summary: 'Terminó la concentración', body: 'Tomate 5 minutos' });
    assert.deepEqual(plain(T.ended('P', T.load('foco', 4, c), c)), { summary: 'Terminó la concentración', body: 'Tomate 15 minutos' });
    assert.deepEqual(plain(T.ended('P', T.load('foco', 1, { ...c, corto: 1 }), { ...c, corto: 1 })).body, 'Tomate 1 minuto');
    assert.deepEqual(plain(T.ended('P', T.load('corto', 2, c), c)), { summary: 'Terminó el descanso', body: 'A concentrarse: 3 de 4' });
    assert.deepEqual(plain(T.ended('P', T.load('largo', 4, c), c)), { summary: 'Terminó el descanso largo', body: 'Arrancá otra tanda cuando quieras' });
    assert.deepEqual(plain(T.ended('T', null, c, null, 450)), { summary: 'Terminó el temporizador', body: 'Pasaron 7 minutos y 30 segundos' });
    assert.equal(T.durText(60), '1 minuto');
    assert.equal(T.durText(61), '1 minuto y 1 segundo');
    assert.equal(T.durText(45), '45 segundos');
    assert.equal(T.durText(300, en), '5 minutes');
});

test('timer_input_like_the_prototype', () => {
    assert.equal(T.parse('7:30'), 450);
    assert.equal(T.parse(' 45 '), 2700);
    assert.equal(T.parse('0:45'), 45);
    assert.equal(T.parse('999'), 999 * 60);
    for (const bad of ['', 'x', '7:60', '0', '0:00', '1000', '7:3:0', '-5'])
        assert.equal(T.parse(bad), 0, bad);
});

test('wave_ring_path_goes_as_far_as_the_progress', () => {
    assert.equal(T.wave(0), '');
    const full = T.wave(1), half = T.wave(.5);
    assert.ok(full.startsWith('M50.00 6.50'), full.slice(0, 20));
    assert.equal((full.match(/L/g) || []).length, 480);
    assert.equal((half.match(/L/g) || []).length, 240);
});

// ---------- auriculares ----------

test('headphones_that_report_battery', () => {
    const d = (name, icon, extra) => Object.assign({ name: name, icon: icon, connected: true, batteryAvailable: true, battery: .8 }, extra || {});
    const lst = A.list([
        d('Teclado', 'input-keyboard'),
        d('Buds', 'audio-headset', { battery: .4 }),
        d('Viejos', 'audio-headphones', { batteryAvailable: false }),
        d('Desconectados', 'audio-headphones', { connected: false }),
        d('Over-ear', 'audio-headphones', { battery: .76 })
    ]);
    // El de menor batería primero.
    assert.deepEqual(plain(lst).map(h => [h.name, h.level]), [['Buds', 40], ['Over-ear', 76]]);
    assert.deepEqual(plain(A.list(null)), []);
});

// El aviso de poca batería, con histéresis: avisa al llegar a 15 % y se vuelve a armar recién
// pasando el 20 % (también si se desconectan y vuelven cargados).
test('low_battery_notice_rearms_above_twenty', () => {
    assert.equal(A.LOW, 15);
    assert.equal(A.REARM, 20);
    const paso = (armed, level) => plain(A.step(armed, level));
    assert.deepEqual(paso(true, 16), { armed: true, notify: false });
    assert.deepEqual(paso(true, 15), { armed: false, notify: true });
    assert.deepEqual(paso(false, 12), { armed: false, notify: false });
    // Entre 15 y 20 todavía no se arma; sin auriculares, tampoco.
    assert.deepEqual(paso(false, 18), { armed: false, notify: false });
    assert.deepEqual(paso(false, 20), { armed: false, notify: false });
    assert.deepEqual(paso(false, -1), { armed: false, notify: false });
    assert.deepEqual(paso(false, 21), { armed: true, notify: false });
    assert.deepEqual(paso(true, -1), { armed: true, notify: false });
});
