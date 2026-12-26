import test from 'node:test';
import assert from 'node:assert/strict';
import { load, plain } from './run.mjs';

const E = load(new URL('../settings/editor.js', import.meta.url));
const mods = () => ({ izq: ['run', 'tags'], cen: ['clock'], der: ['mus', 'ctl', 'bell'] });

test('zone_of', () => {
    assert.equal(E.zoneOf(mods(), 'clock'), 'cen');
    assert.equal(E.zoneOf(mods(), 'bell'), 'der');
    assert.equal(E.zoneOf(mods(), 'pow'), '');
});

test('move_between_zones', () => {
    const antes = mods();
    assert.deepEqual(plain(E.move(antes, 'clock', 'der', 1)), { izq: ['run', 'tags'], cen: [], der: ['mus', 'clock', 'ctl', 'bell'] });
    // Sin lugar, va al final; y no toca el original.
    assert.deepEqual(plain(E.move(antes, 'run', 'der')).der, ['mus', 'ctl', 'bell', 'run']);
    assert.deepEqual(antes, mods());
    // Desde "Sin usar" a una zona.
    assert.deepEqual(plain(E.move(antes, 'pow', 'cen', 0)).cen, ['pow', 'clock']);
});

test('move_to_hidden', () => {
    assert.deepEqual(plain(E.move(mods(), 'ctl', '')), { izq: ['run', 'tags'], cen: ['clock'], der: ['mus', 'bell'] });
});

test('step_clamps', () => {
    assert.deepEqual(plain(E.step(mods(), 'ctl', -1)).der, ['ctl', 'mus', 'bell']);
    assert.deepEqual(plain(E.step(mods(), 'ctl', 1)).der, ['mus', 'bell', 'ctl']);
    assert.deepEqual(plain(E.step(mods(), 'mus', -1)), mods());
    assert.deepEqual(plain(E.step(mods(), 'bell', 1)), mods());
    assert.deepEqual(plain(E.step(mods(), 'pow', 1)), mods());
});

test('free_in_mo_order', () => {
    assert.deepEqual(plain(E.free(mods())), ['ia', 'upd', 'net', 'tim', 'title', 'sys', 'wea', 'tray', 'lang', 'set', 'pow']);
});

test('invalid_when_all_empty', () => {
    assert.equal(E.valid(mods()), true);
    assert.equal(E.valid({ izq: [], cen: [], der: ['set'] }), true);
    assert.equal(E.valid({ izq: [], cen: [], der: [] }), false);
});

test('insert_index', () => {
    assert.equal(E.insertIndex([10, 20, 30], 5), 0);
    assert.equal(E.insertIndex([10, 20, 30], 15), 1);
    assert.equal(E.insertIndex([10, 20, 30], 20), 2);
    assert.equal(E.insertIndex([10, 20, 30], 40), 3);
    assert.equal(E.insertIndex([], 40), 0);
});
