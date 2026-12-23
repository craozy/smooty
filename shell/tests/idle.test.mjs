import test from 'node:test';
import assert from 'node:assert/strict';
import { load, plain } from './run.mjs';

const I = load(new URL('../core/idle.js', import.meta.url));
const C = load(new URL('../core/config.js', import.meta.url));

test('seconds_values', () => {
    assert.equal(I.seconds('nunca'), 0);
    assert.equal(I.seconds('1'), 60);
    assert.equal(I.seconds('10'), 600);
    assert.equal(I.seconds('12'), 720);
    assert.equal(I.seconds('60'), 3600);
    // Todas las opciones de la lista dan un número de segundos.
    assert.deepEqual(plain(C.MIN.map(m => I.seconds(m[0]))), [0, 60, 300, 600, 720, 1200, 1800, 3600]);
});
