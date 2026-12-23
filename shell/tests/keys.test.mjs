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
    ['cerrar', 'Cerrar la ventana activa', 'ventanas', 'Super + Q'],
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
    // Un modificador solo, o una tecla que no se conoce, no es una combinación.
    assert.equal(K.combo(SUPER, Q.Key_Meta, 0), null);
    assert.equal(K.combo(SUPER | SHIFT, Q.Key_Shift, 0), null);
    assert.equal(K.combo(SUPER, Q.Key_Super_L, 0), null);
    assert.equal(K.combo(SUPER, 0x01000060, 0), null);
});

test('combo_shift_digit_uses_code', () => {
    assert.equal(K.combo(SHIFT, Q.Key_1, 0), 'Mayús + 1');
    // Con Mayús, Qt da el símbolo de la distribución (Key_Exclam, Key_At…): vale la tecla física.
    assert.equal(K.combo(SHIFT, Q.Key_Exclam, 10), 'Mayús + 1');
    assert.equal(K.combo(SUPER | SHIFT, Q.Key_At, 11), 'Super + Mayús + 2');
    assert.equal(K.combo(SUPER, Q.Key_ParenRight, 19), 'Super + 0');
    // Las letras también, en mayúscula aunque Qt dé otra cosa.
    assert.equal(K.combo(SUPER | SHIFT, Q.Key_B, 56), 'Super + Mayús + B');
    assert.equal(K.combo(CTRL, 0x01001250, 54), 'Ctrl + C');
    assert.equal(K.combo(SUPER, Q.Key_Q, 24), 'Super + Q');
    assert.equal(K.combo(SUPER, Q.Key_M, 58), 'Super + M');
    // Un código que no es letra ni número deja la tecla de Qt.
    assert.equal(K.combo(SUPER, Q.Key_Space, 65), 'Super + Espacio');
});

test('scan_codes_cover_letters_and_digits', () => {
    const names = Object.keys(K.CODES).map(c => K.CODES[c]).sort();
    assert.deepEqual(plain(names), '0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ'.split(''));
    // evdev + 8: KEY_A = 30, KEY_Z = 44, KEY_1 = 2.
    assert.equal(K.CODES[38], 'A');
    assert.equal(K.CODES[52], 'Z');
    assert.equal(K.CODES[10], '1');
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
    assert.deepEqual(plain(row(rows, 'ctl')), { id: 'ctl', label: 'Centro de control', group: 'shell', keys: 'Super + C', mods_only: false });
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
