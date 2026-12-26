import test from 'node:test';
import assert from 'node:assert/strict';
import { load, plain } from './run.mjs';

const at = path => new URL('../' + path, import.meta.url);
const J = load(at('core/juego.js'));
const C = load(at('core/config.js'));

// La config de fábrica con `cambios` encima, saneada como la de verdad.
const cfg = cambios => plain(C.sanitize(Object.assign({}, cambios)));
// Aplica lo que devuelve una función de juego.js, como Config.setAll.
const con = (c, cambios) => plain(C.sanitize(Object.assign({}, c, plain(cambios))));

const ventana = (app, extra) => Object.assign({ id: app, app: app, title: '', workspace: '1', output: 'DP-1', focused: true, fullscreen: true, used: 1 }, extra || {});

test('config_keys_of_the_game_mode_and_emojis', () => {
    const c = cfg({});
    assert.equal(c.jAuto, 'no');
    assert.equal(c.jBarra, 'si');
    assert.equal(c.emoAl, 'escribir');
    assert.equal(c.emoTono, 0);
    assert.deepEqual(c.juegos, []);
    assert.equal(c.gmPrev, null);
    const malo = cfg({ jAuto: 'tal vez', jBarra: 1, emoAl: 'gritar', emoTono: 7, juegos: ['x', 'x', 3, ''], gmPrev: 'si' });
    assert.equal(malo.jAuto, 'no');
    assert.equal(malo.jBarra, 'si');
    assert.equal(malo.emoAl, 'escribir');
    assert.equal(malo.emoTono, 5);
    assert.equal(cfg({ emoTono: 2.4 }).emoTono, 2);
    assert.equal(cfg({ emoTono: 'x' }).emoTono, 0);
    assert.deepEqual(malo.juegos, ['x']);
    assert.equal(malo.gmPrev, null);
    assert.equal(cfg({ emoTono: 5 }).emoTono, 5);
    // La marca: solo lo que sirve.
    assert.deepEqual(cfg({ gmPrev: { dnd: 1, blur: 'si', calma: 'no', auto: 1, perfil: 'balanced', vrr: { 'DP-1': 'no', 'HDMI-A-1': 'raro' }, otra: 3 } }).gmPrev,
        { dnd: 1, blur: 'si', calma: 'no', auto: 1, perfil: 'balanced', vrr: { 'DP-1': 'no' } });
    assert.deepEqual(cfg({ gmPrev: { dnd: 5, blur: 'x', perfil: 'turbo', vrr: [] } }).gmPrev, { auto: 0 });
    assert.deepEqual(cfg({ gmPrev: {} }).gmPrev, { auto: 0 });
});

test('a_game_is_fullscreen_from_steam_gamescope_or_the_list', () => {
    assert.equal(J.esJuego(ventana('steam_app_570'), []), true);
    assert.equal(J.esJuego(ventana('gamescope'), []), true);
    assert.equal(J.esJuego(ventana('org.prismlauncher.PrismLauncher'), ['org.prismlauncher.PrismLauncher']), true);
    // En ventana no cuenta, y una app cualquiera en pantalla completa tampoco.
    assert.equal(J.esJuego(ventana('steam_app_570', { fullscreen: false }), []), false);
    assert.equal(J.esJuego(ventana('firefox'), []), false);
    assert.equal(J.esJuego(ventana('steam'), []), false);
    assert.equal(J.hayJuego([ventana('kitty', { fullscreen: false }), ventana('steam_app_1')], []), true);
    assert.equal(J.hayJuego([ventana('kitty')], []), false);
    assert.equal(J.hayJuego(null, []), false);
});

test('fullscreen_window_in_sight_on_a_monitor', () => {
    const outputs = [
        { output: 'DP-1', focused: true, workspaces: [{ id: '1', index: 1, name: '1', active: true, occupied: true }, { id: '2', index: 2, name: '2', active: false, occupied: true }] },
        { output: 'HDMI-A-1', focused: false, workspaces: [{ id: '7', index: 3, name: 'tres', active: true, occupied: false }] }
    ];
    assert.equal(J.completaEn([ventana('steam_app_1')], outputs, 'DP-1'), true);
    // En otro escritorio, o en otro monitor, no.
    assert.equal(J.completaEn([ventana('steam_app_1', { workspace: '2' })], outputs, 'DP-1'), false);
    assert.equal(J.completaEn([ventana('steam_app_1')], outputs, 'HDMI-A-1'), false);
    // El escritorio viene por su número (o su nombre, en Sway); el id no (en Niri es de todos los
    // monitores y puede coincidir con el número de otro escritorio).
    assert.equal(J.completaEn([ventana('a', { output: 'HDMI-A-1', workspace: '3' })], outputs, 'HDMI-A-1'), true);
    assert.equal(J.completaEn([ventana('a', { output: 'HDMI-A-1', workspace: 'tres' })], outputs, 'HDMI-A-1'), true);
    assert.equal(J.completaEn([ventana('a', { output: 'HDMI-A-1', workspace: '7' })], outputs, 'HDMI-A-1'), false);
    // Sin saber los escritorios del monitor, la que está en él.
    assert.equal(J.completaEn([ventana('a', { output: 'X' })], outputs, 'X'), true);
    assert.equal(J.completaEn([ventana('a', { fullscreen: false })], outputs, 'DP-1'), false);
});

test('turning_on_and_off_restores_what_nobody_touched', () => {
    let c = cfg({ dnd: 0, blur: 'si', calma: 'no' });
    c = con(c, J.prender(c, false));
    assert.equal(c.dnd, 1);
    assert.equal(c.blur, 'no');
    assert.equal(c.calma, 'si');
    assert.deepEqual(c.gmPrev, { dnd: 0, blur: 'si', calma: 'no', auto: 0 });
    c = con(c, J.apagar(c));
    assert.equal(c.dnd, 0);
    assert.equal(c.blur, 'si');
    assert.equal(c.calma, 'no');
    assert.equal(c.gmPrev, null);
    // Prendido solo: la marca lo dice.
    assert.equal(con(c, J.prender(c, true)).gmPrev.auto, 1);
});

test('what_changed_by_hand_stays', () => {
    let c = cfg({ dnd: 0, blur: 'si', calma: 'no' });
    c = con(c, J.prender(c, false));
    // A mano: vuelve el desenfoque y se apaga No molestar.
    c = con(c, { blur: 'si' });
    c = con(c, J.dndAMano(c, 0));
    assert.equal(c.gmPrev.dnd, 0);
    c = con(c, J.apagar(c));
    assert.equal(c.blur, 'si');
    assert.equal(c.dnd, 0);
    assert.equal(c.calma, 'no');
    // Lo que ya estaba como lo pone el modo juego queda igual.
    c = cfg({ dnd: 1, blur: 'no', calma: 'si' });
    c = con(c, J.apagar(con(c, J.prender(c, false))));
    assert.equal(c.dnd, 1);
    assert.equal(c.blur, 'no');
    assert.equal(c.calma, 'si');
    // Prendido a mano mientras tanto: al apagar el modo juego, No molestar queda prendido.
    c = cfg({ dnd: 0 });
    c = con(c, J.prender(c, false));
    c = con(c, J.dndAMano(c, 1));
    assert.equal(con(c, J.apagar(c)).dnd, 1);
    // Sin el modo juego ni el Pomodoro, a mano es solo No molestar.
    assert.deepEqual(plain(J.dndAMano(cfg({}), 1)), { dnd: 1 });
});

// El Pomodoro y el modo juego quieren No molestar: el que se apaga primero le pasa al otro lo que
// había antes y no lo apaga.
test('pomodoro_and_game_share_do_not_disturb', () => {
    // El juego primero, el Pomodoro después; se apaga primero el juego.
    let c = cfg({ dnd: 0 });
    c = con(c, J.prender(c, false));
    c = con(c, J.pomodoroToma(c));
    assert.equal(c.pdndAntes, 0);
    c = con(c, J.apagar(c));
    assert.equal(c.dnd, 1);
    assert.equal(c.pdndAntes, 0);
    c = con(c, J.pomodoroSuelta(c));
    assert.equal(c.dnd, 0);
    assert.equal(c.pdndAntes, -1);
    // El Pomodoro primero, el juego después; termina primero el Pomodoro.
    c = cfg({ dnd: 0 });
    c = con(c, J.pomodoroToma(c));
    c = con(c, J.prender(c, false));
    assert.equal(c.gmPrev.dnd, 0);
    c = con(c, J.pomodoroSuelta(c));
    assert.equal(c.dnd, 1);
    assert.equal(c.pdndAntes, -1);
    assert.equal(c.gmPrev.dnd, 0);
    c = con(c, J.apagar(c));
    assert.equal(c.dnd, 0);
    // Cambiado a mano con los dos prendidos: al final queda lo elegido.
    c = cfg({ dnd: 0 });
    c = con(c, J.prender(c, false));
    c = con(c, J.pomodoroToma(c));
    c = con(c, J.dndAMano(c, 1));
    assert.equal(c.pdndAntes, 1);
    assert.equal(c.gmPrev.dnd, 1);
    c = con(c, J.pomodoroSuelta(c));
    c = con(c, J.apagar(c));
    assert.equal(c.dnd, 1);
    // Sin el modo juego, el Pomodoro como siempre.
    c = cfg({ dnd: 1 });
    assert.deepEqual(plain(J.pomodoroToma(c)), { pdndAntes: 1, dnd: 1 });
    assert.deepEqual(plain(J.pomodoroSuelta(con(c, { pdndAntes: 0 }))), { dnd: 0, pdndAntes: -1 });
});

test('power_profile_goes_to_performance_and_back', () => {
    const power = (current, available) => ({ current: current, available: available || ['power-saver', 'balanced', 'performance'], error: '' });
    assert.equal(J.perfilPrender(power('balanced')), 'performance');
    assert.equal(J.perfilPrender(power('performance')), '');
    // Sin power-profiles-daemon o sin Rendimiento, nada.
    assert.equal(J.perfilPrender({ current: '', available: [], error: 'Falta power-profiles-daemon.' }), '');
    assert.equal(J.perfilPrender(power('balanced', ['power-saver', 'balanced'])), '');
    assert.equal(J.perfilPrender(null), '');
    // Vuelve si sigue en Rendimiento; si se cambió a mano, no.
    assert.equal(J.perfilVuelta({ perfil: 'balanced' }, power('performance')), 'balanced');
    assert.equal(J.perfilVuelta({ perfil: 'balanced' }, power('power-saver')), '');
    assert.equal(J.perfilVuelta({}, power('performance')), '');
    assert.equal(J.perfilVuelta({ perfil: 'balanced' }, null), '');
});

test('variable_refresh_goes_to_always_and_back', () => {
    const m = (name, vrr) => ({ name: name, vrr: vrr, mode: { width: 1920, height: 1080, hz: 60 }, scale: 1, transform: 0 });
    // Los que no están en Siempre, con lo que tenían; los ya pedidos no se repiten.
    assert.deepEqual(plain(J.vrrPrender([m('DP-1', 'no'), m('HDMI-A-1', 'si'), m('eDP-1', 'juego')], {})), { 'DP-1': 'no', 'eDP-1': 'juego' });
    assert.deepEqual(plain(J.vrrPrender([m('DP-1', 'no')], { 'DP-1': 'no' })), {});
    // Vuelven los que siguen en Siempre.
    assert.deepEqual(plain(J.vrrVuelta({ vrr: { 'DP-1': 'no', 'eDP-1': 'juego', 'X': 'no' } }, [m('DP-1', 'si'), m('eDP-1', 'no')])), { 'DP-1': 'no' });
    assert.deepEqual(plain(J.vrrVuelta({}, [m('DP-1', 'si')])), {});
});

// El núcleo: la lista de ventanas y el perfil de energía, como los manda (ver el protocolo).
test('core_keeps_windows_and_power_profile', () => {
    const K = load(at('core/core.js'));
    const s0 = K.initial();
    assert.deepEqual(plain(s0.windows), []);
    assert.equal(s0.power, null);
    const w = { id: '0x1', app: 'steam_app_570', title: 'Dota 2', workspace: '2', output: 'DP-1', focused: true, fullscreen: true, used: 12 };
    let s = K.reduce(s0, { ev: 'windows', list: [w, { id: 3, app: null }, 'x'] });
    assert.deepEqual(plain(s.windows), [w, { id: '3', app: '', title: '', workspace: '', output: '', focused: false, fullscreen: false, used: 0 }]);
    assert.deepEqual(plain(K.reduce(s0, { ev: 'windows' }).windows), []);
    s = K.reduce(s0, { ev: 'power_profile', current: 'balanced', available: ['power-saver', 'balanced', 'performance'], error: '' });
    assert.deepEqual(plain(s.power), { current: 'balanced', available: ['power-saver', 'balanced', 'performance'], error: '' });
    s = K.reduce(s0, { ev: 'power_profile', current: '', available: [], error: 'Falta power-profiles-daemon.' });
    assert.deepEqual(plain(s.power), { current: '', available: [], error: 'Falta power-profiles-daemon.' });
    // Lo que no es un perfil conocido no se ofrece.
    s = K.reduce(s0, { ev: 'power_profile', current: 'balanced', available: ['balanced', 'turbo', 3] });
    assert.deepEqual(plain(s.power), { current: 'balanced', available: ['balanced'], error: '' });
});

test('the_game_pill_goes_in_the_center', () => {
    const B = load(at('bar/bar.js'));
    const mods = plain(C.DEF.mods);
    assert.equal(B.zoneOf(mods, '#p-game'), 1);
    assert.equal(B.zoneOf(mods, '#rec'), 1);
});

test('shortcut_as_in_settings', () => {
    const binds = [{ id: 'juego', label: 'Modo juego', group: 'sistema', keys: 'Super + G' }];
    assert.equal(J.atajo(binds, {}, 'juego', 'x'), 'Super + G');
    assert.equal(J.atajo(binds, { juego: 'Super + Mayús + G' }, 'juego', 'x'), 'Super + Mayús + G');
    assert.equal(J.atajo([], {}, 'emojis', 'Super + .'), 'Super + .');
});
