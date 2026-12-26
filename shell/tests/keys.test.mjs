import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { load, plain } from './run.mjs';

const K = load(new URL('../settings/keys.js', import.meta.url));
const Q = K.QT;
const SUPER = Q.MetaModifier, CTRL = Q.ControlModifier, ALT = Q.AltModifier, SHIFT = Q.ShiftModifier;

// Las 22 acciones del evento `binds`, como en core/src/config/binds.rs.
const ACTIONS = [
    ['run', 'Launcher', 'shell', 'Super + Espacio'],
    ['terminal', 'Abrir la terminal', 'shell', 'Super + Enter'],
    ['navegador', 'Abrir el navegador', 'shell', 'Super + Mayús + B'],
    ['archivos', 'Abrir el gestor de archivos', 'shell', 'Super + Mayús + F'],
    ['fondo', 'Elegir fondo de pantalla', 'shell', 'Super + Mayús + W'],
    ['area', 'Capturar área', 'shell', 'Super + Mayús + S'],
    ['pantalla', 'Capturar pantalla', 'shell', 'Mayús + Impr'],
    ['grabar', 'Grabar', 'shell', 'Super + Impr'],
    ['bloquear', 'Bloquear', 'shell', 'Super + L'],
    ['energia', 'Panel de energía', 'shell', 'Super + Esc'],
    ['ctl', 'Centro de control', 'shell', 'Super + D'],
    ['clip', 'Portapapeles', 'shell', 'Super + V'],
    ['notes', 'Notificaciones', 'shell', 'Super + N'],
    ['ajustes', 'Ajustes', 'shell', 'Super + ,'],
    ['cerrar', 'Cerrar la ventana', 'ventanas', 'Super + Q'],
    ['completa', 'Pantalla completa', 'ventanas', 'Super + F'],
    ['flotante', 'Ventana flotante', 'ventanas', 'Super + Mayús + Espacio'],
    ['foco', 'Mover el foco', 'ventanas', 'Super', true],
    ['mover', 'Mover la ventana', 'ventanas', 'Super + Mayús', true],
    ['espacio', 'Ir a un espacio', 'espacios', 'Super', true],
    ['llevar', 'Llevar la ventana a un espacio', 'espacios', 'Super + Mayús', true],
    ['salir', 'Salir de la sesión', 'ventanas', 'Super + Mayús + E']
].map(([id, label, group, keys, modsOnly]) => ({ id, label, group, keys, mods_only: !!modsOnly }));

const row = (rows, id) => rows.find(r => r.id === id);

test('combo_orders_modifiers', () => {
    // Llegan en cualquier orden de bits; salen como Super, Ctrl, Alt, Mayús.
    assert.equal(K.combo(SHIFT | ALT | CTRL | SUPER, Q.Key_D, 0), 'Super + Ctrl + Alt + Mayús + D');
    assert.equal(K.combo(SUPER, Q.Key_D, 0), 'Super + D');
    assert.equal(K.combo(ALT | SUPER, Q.Key_Space, 0), 'Super + Alt + Espacio');
    assert.equal(K.combo(0, Q.Key_Print, 0), 'Impr');
    assert.equal(K.combo(SUPER, Q.Key_Comma, 0), 'Super + ,');
    assert.equal(K.combo(SUPER, Q.Key_Left, 0), 'Super + ←');
    assert.equal(K.combo(CTRL, Q.Key_F12, 0), 'Ctrl + F12');
    assert.equal(K.combo(SUPER, Q.Key_Escape, 0), 'Super + Esc');
    // Mayús + Tab llega como Backtab y Alt + Impr como SysReq.
    assert.equal(K.combo(SUPER | SHIFT, Q.Key_Backtab, 23), 'Super + Mayús + Tab');
    assert.equal(K.combo(ALT, Q.Key_SysReq, 107), 'Alt + Impr');
    // El Enter y los números del teclado numérico no los distingue el compositor: no valen.
    assert.equal(K.combo(SUPER | Q.KeypadModifier, Q.Key_Enter, 104), null);
    assert.equal(K.combo(SUPER, Q.Key_Enter, 104), null);
    assert.equal(K.combo(SUPER | Q.KeypadModifier, Q.Key_1, 87), null);
    // Un modificador solo, o una tecla que no se conoce, no es una combinación.
    assert.equal(K.combo(SUPER, Q.Key_Meta, 0), null);
    assert.equal(K.combo(SUPER | SHIFT, Q.Key_Shift, 0), null);
    assert.equal(K.combo(SUPER, Q.Key_Super_L, 0), null);
    assert.equal(K.combo(SUPER, 0x01000060, 0), null);
});

test('combo_shift_digit_uses_code', () => {
    assert.equal(K.combo(SHIFT, Q.Key_1, 0), 'Mayús + 1');
    // Con Mayús, Qt da el símbolo de la distribución (Key_Exclam, Key_At…): la fila de números
    // va por la tecla física.
    assert.equal(K.combo(SHIFT, Q.Key_Exclam, 10), 'Mayús + 1');
    assert.equal(K.combo(SUPER | SHIFT, Q.Key_At, 11), 'Super + Mayús + 2');
    assert.equal(K.combo(SUPER, Q.Key_ParenRight, 19), 'Super + 0');
    // Un código que no es de la fila de números deja la tecla de Qt.
    assert.equal(K.combo(SUPER, Q.Key_Space, 65), 'Super + Espacio');
});

test('letters_follow_the_layout', () => {
    // El compositor ata por la letra de la distribución activa, no por la posición.
    // QWERTZ: la Z está donde la Y de QWERTY.
    assert.equal(K.combo(SUPER, Q.Key_Z, 29), 'Super + Z');
    // AZERTY: la A está donde la Q, y con Mayús Qt sigue dando Key_A.
    assert.equal(K.combo(SUPER | SHIFT, Q.Key_A, 24), 'Super + Mayús + A');
    // Una distribución no latina (la С cirílica): solo ahí vale la posición QWERTY.
    assert.equal(K.combo(SUPER, 0x421, 54), 'Super + C');
    // Mayús + , da Key_Less: también por la posición.
    assert.equal(K.combo(SUPER | SHIFT, Q.Key_Less, 59), 'Super + Mayús + ,');
});

test('latin_punctuation_is_not_bound_by_position', () => {
    // Una tecla latina que no se conoce no se ata por su posición QWERTY: sería otra tecla.
    // AZERTY: el ; está donde la , de QWERTY, y Mayús + , (?) donde la M.
    assert.equal(K.combo(SUPER, 0x3b, 59), null);
    assert.equal(K.combo(SUPER | SHIFT, 0x3f, 58), null);
    // Dvorak: el ' está donde la Q de QWERTY.
    assert.equal(K.combo(SUPER, 0x27, 24), null);
});

test('shift_comma_and_period_keep_the_key', () => {
    // Con Mayús, la , y el . dan otro símbolo; la tecla es la de la , o el .
    // US: Mayús + . da Key_Greater.
    assert.equal(K.combo(SUPER | SHIFT, Q.Key_Greater, 60), 'Super + Mayús + .');
    // Latinoamericano, español, alemán: Mayús + , da ; (Key_Semicolon) y Mayús + . da :.
    assert.equal(K.combo(SUPER | SHIFT, Q.Key_Semicolon, 59), 'Super + Mayús + ,');
    assert.equal(K.combo(SUPER | SHIFT, Q.Key_Colon, 60), 'Super + Mayús + .');
    // Sin Mayús, el ; suelto (AZERTY) sigue sin atarse por posición.
    assert.equal(K.combo(SUPER, Q.Key_Semicolon, 59), null);
});

test('scan_code_tables', () => {
    assert.deepEqual(plain(Object.keys(K.DIGIT_CODES).map(c => K.DIGIT_CODES[c])), '1234567890'.split(''));
    // evdev + 8: KEY_1 = 2, KEY_0 = 11.
    assert.equal(K.DIGIT_CODES[10], '1');
    assert.equal(K.DIGIT_CODES[19], '0');
    const names = Object.keys(K.CODES).map(c => K.CODES[c]).sort();
    assert.deepEqual(plain(names), ',.ABCDEFGHIJKLMNOPQRSTUVWXYZ'.split(''));
    // KEY_A = 30, KEY_Z = 44, KEY_COMMA = 51.
    assert.equal(K.CODES[38], 'A');
    assert.equal(K.CODES[52], 'Z');
    assert.equal(K.CODES[59], ',');
});

test('names_match_core', () => {
    // Las teclas con nombre son las que entiende el núcleo (key_name en keys.rs).
    const core = JSON.parse(readFileSync(new URL('../../core/tests/fixtures/key-names.json', import.meta.url), 'utf8'));
    const shell = [...new Set(Object.keys(K.NAMES).map(k => K.NAMES[k]))];
    assert.deepEqual(plain(shell).sort(), [...core].sort());
});

test('needs_a_real_modifier', () => {
    // Sin Super, Ctrl ni Alt una tecla de escribir no vale (AltGr + 2 sería un 2 suelto).
    assert.equal(K.needsModifier(0, '2'), true);
    assert.equal(K.needsModifier(SHIFT, 'A'), true);
    assert.equal(K.needsModifier(0, 'Espacio'), true);
    assert.equal(K.needsModifier(SHIFT, ''), true);
    assert.equal(K.needsModifier(CTRL, 'A'), false);
    assert.equal(K.needsModifier(ALT | SHIFT, '2'), false);
    assert.equal(K.needsModifier(SUPER, ''), false);
    // Las teclas de función e Impr valen solas.
    assert.equal(K.needsModifier(0, 'F5'), false);
    assert.equal(K.needsModifier(SHIFT, 'Impr'), false);
    assert.equal(K.needsModifier(0, 'F12'), false);
});

test('is_modifier', () => {
    assert.equal(K.isModifier(Q.Key_Meta), true);
    assert.equal(K.isModifier(Q.Key_AltGr), true);
    assert.equal(K.isModifier(Q.Key_A), false);
});

test('mods_only_requires_modifier', () => {
    assert.equal(K.modsOnly(0), null);
    assert.equal(K.modsOnly(SUPER), 'Super');
    assert.equal(K.modsOnly(ALT | SUPER), 'Super + Alt');
    assert.equal(K.modsOnly(SHIFT | SUPER), 'Super + Mayús');
    // Otros bits (el teclado numérico) no cuentan.
    assert.equal(K.modsOnly(Q.KeypadModifier), null);
});

test('current_applies_overrides', () => {
    const rows = K.current(ACTIONS, { ctl: 'Super + C', espacio: 'Super + Alt' });
    assert.equal(rows.length, 22);
    assert.deepEqual(plain(row(rows, 'ctl')), { id: 'ctl', label: 'Centro de control', group: 'shell', keys: 'Super + C', mods_only: false, also: '' });
    // La otra combinación fija de la fila, como la manda el núcleo.
    assert.equal(K.current([{ ...ACTIONS[0], also: 'Super + F1' }], {})[0].also, 'Super + F1');
    assert.equal(row(rows, 'espacio').keys, 'Super + Alt');
    assert.equal(row(rows, 'run').keys, 'Super + Espacio');
    // Sin cambios, ni con un valor vacío.
    assert.equal(K.current(ACTIONS, { run: '' })[0].keys, 'Super + Espacio');
    assert.equal(K.current(ACTIONS, null)[0].keys, 'Super + Espacio');
});

test('expand_matches_core_fixture', () => {
    const fixture = JSON.parse(readFileSync(new URL('../../core/tests/fixtures/binds-expand.json', import.meta.url), 'utf8'));
    const rows = K.current(ACTIONS, {});
    assert.equal(fixture.length, 4);
    for (const f of fixture) {
        const r = row(rows, f.id);
        assert.equal(r.keys, f.keys);
        assert.deepEqual(plain(K.expand(r)), f.combos, f.id);
    }
    assert.deepEqual(plain(K.expand(row(rows, 'run'))), ['Super + Espacio']);
});

test('dupes_expand_mods_rows', () => {
    assert.deepEqual(plain(K.dupes(K.current(ACTIONS, {}))), {});
    // "Super + 1" ya es de "Ir a un espacio": las dos filas lo dicen.
    const d = K.dupes(K.current(ACTIONS, { run: 'Super + 1' }));
    assert.deepEqual(plain(d), { run: 'Ir a un espacio', espacio: 'Launcher' });
    // Dos filas de solo modificadores que se pisan.
    const m = K.dupes(K.current(ACTIONS, { mover: 'Super' }));
    assert.deepEqual(plain(m), { foco: 'Mover la ventana', mover: 'Mover el foco' });
    // La misma combinación en dos filas comunes.
    assert.deepEqual(plain(K.dupes(K.current(ACTIONS, { ctl: 'Super + Espacio' }))), { run: 'Centro de control', ctl: 'Launcher' });
});

test('shown_texts', () => {
    const rows = K.current(ACTIONS, {});
    assert.equal(K.shown(row(rows, 'espacio')), 'Super + 1…9');
    assert.equal(K.shown(row(rows, 'llevar')), 'Super + Mayús + 1…9');
    assert.equal(K.shown(row(rows, 'foco')), 'Super + flechas');
    assert.equal(K.shown(row(rows, 'mover')), 'Super + Mayús + flechas');
    assert.equal(K.shown(row(rows, 'ajustes')), 'Super + ,');
});

test('groups', () => {
    assert.deepEqual(plain(K.GROUPS), [['shell', 'Tocá una combinación y presioná la nueva'], ['ventanas', 'Ventanas'], ['espacios', 'Espacios']]);
    assert.deepEqual(plain(K.ORDER), ['Super', 'Ctrl', 'Alt', 'Mayús']);
});

test('valid_layout', () => {
    // Las variantes de XKB pueden llevar mayúsculas: de(T3), jp(OADG109A).
    for (const ok of ['', 'latam', 'us,es', 'de(nodeadkeys)', 'us,us(intl)', 'de(T3)', 'jp(OADG109A)', 'us,de(T3)'])
        assert.equal(K.validLayout(ok), true, ok);
    for (const bad of ['US', 'us, es', 'us;rm', 'us,', '(intl)', 'es(Ñ)'])
        assert.equal(K.validLayout(bad), false, bad);
});

test('slash_for_the_cheat_sheet', () => {
    // Super + / abre la chuleta: también se puede elegir a mano en Atajos.
    assert.equal(K.combo(K.QT.MetaModifier, K.QT.Key_Slash, 61), 'Super + /');
    assert.equal(K.needsModifier(0, '/'), true);
});
