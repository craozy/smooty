import test from 'node:test';
import assert from 'node:assert/strict';
import { load, plain } from './run.mjs';

const L = load(new URL('../overlays/lock.js', import.meta.url));

test('grow_matches_prototype', () => {
    // Tipeando de a uno: (i·3 + largo) % 7, y lo que ya estaba no cambia.
    let s = [];
    for (let len = 1; len <= 4; len++)
        s = L.grow(s, len);
    assert.deepEqual(plain(s), [1, 5, 2, 6]);
    assert.deepEqual(plain(L.grow([1, 5, 2, 6], 2)), [1, 5]);
    // De una vez, todas con el largo final.
    assert.deepEqual(plain(L.grow([], 3)), [3, 6, 2]);
    assert.deepEqual(plain(L.grow([1, 5], 0)), []);
});

test('grow_does_not_touch_its_input', () => {
    const s = [1, 5, 2];
    L.grow(s, 1);
    L.grow(s, 5);
    assert.deepEqual(s, [1, 5, 2]);
});

test('tone_every_third', () => {
    assert.deepEqual([0, 1, 2, 3, 4, 5, 6, 7].map(L.tone), ['pri', 'ter', 'pri', 'pri', 'ter', 'pri', 'pri', 'ter']);
});

test('big_size_clamps', () => {
    assert.equal(L.bigSize(400, 16), 80);
    assert.equal(L.bigSize(1000, 16), 160);
    assert.equal(L.bigSize(2000, 16), 176);
});

test('shake_like_the_no_keyframes', () => {
    assert.equal(L.MAX, 24);
    assert.deepEqual(plain(L.SHAKE), [-1.2, 1, -.5, 0]);
});

test('edit_keeps_long_passphrases_and_drops_controls', () => {
    // Una frase larga entra entera: MAX limita solo las formas.
    let pw = '';
    for (let i = 0; i < 30; i++)
        pw = L.edit(pw, 'text', 'a');
    assert.equal(pw.length, 30);
    assert.equal(L.edit('ab', 'text', '\u0007'), 'ab');
    assert.equal(L.edit('ab', 'text', 'c\rd\u007f\te'), 'abcde');
});

test('edit_caps_at_pam_max', () => {
    assert.equal(L.PW_MAX, 512);
    assert.equal(L.edit('', 'text', 'x'.repeat(600)).length, 512);
    assert.equal(L.edit('x'.repeat(512), 'text', 'y'), 'x'.repeat(512));
});

test('edit_back_and_clear', () => {
    assert.equal(L.edit('abc', 'back'), 'ab');
    assert.equal(L.edit('', 'back'), '');
    assert.equal(L.edit('abc', 'clear'), '');
    // Un carácter fuera del plano básico se borra entero.
    assert.equal(L.edit('a\u{1F600}', 'back'), 'a');
});

test('edit_never_cuts_a_character_in_half', () => {
    const pw = L.edit('a'.repeat(511), 'text', '\u{1F600}');
    assert.equal(pw, 'a'.repeat(511));
});
