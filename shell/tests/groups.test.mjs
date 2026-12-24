import test from 'node:test';
import assert from 'node:assert/strict';
import { load, plain } from './run.mjs';

const G = load(new URL('../core/groups.js', import.meta.url));

// Las zonas de fábrica.
const MODS = { izq: ['run', 'tags', 'title'], cen: ['clock'], der: ['mus', 'tray', 'ctl', 'bell', 'set'] };
const norm = (grupos, mods = MODS) => plain(G.normalize(grupos, mods));

test('normalize_keeps_runs_of_neighbours', () => {
    assert.deepEqual(norm([['ctl', 'bell', 'set']]), [['ctl', 'bell', 'set']]);
    assert.deepEqual(norm([['run', 'tags'], ['bell', 'set']]), [['run', 'tags'], ['bell', 'set']]);
    // Sin grupos, nada.
    assert.deepEqual(norm([]), []);
});

test('normalize_follows_the_zone_order', () => {
    // El orden de la lista no importa: manda el de las zonas.
    assert.deepEqual(norm([['set', 'ctl', 'bell']]), [['ctl', 'bell', 'set']]);
    assert.deepEqual(norm([['bell', 'set'], ['run', 'tags']]), [['run', 'tags'], ['bell', 'set']]);
});

test('normalize_drops_garbage', () => {
    for (const raw of [null, undefined, 7, 'ctl', {}, [null], [7], ['ctl'], [[]], [{ a: 1 }]])
        assert.deepEqual(norm(raw), [], JSON.stringify(raw));
    // Claves desconocidas o que no son texto.
    assert.deepEqual(norm([['ctl', 'nada', 7, null, 'bell']]), [['ctl', 'bell']]);
    assert.deepEqual(norm([['ctl', 'nada']]), []);
});

test('normalize_drops_groups_of_one_and_repeated_keys', () => {
    assert.deepEqual(norm([['ctl']]), []);
    assert.deepEqual(norm([['ctl', 'ctl']]), []);
    // Un módulo repetido queda en el primer grupo que lo nombra.
    assert.deepEqual(norm([['ctl', 'bell'], ['bell', 'set']]), [['ctl', 'bell']]);
    assert.deepEqual(norm([['ctl', 'bell', 'bell', 'set']]), [['ctl', 'bell', 'set']]);
});

test('normalize_only_joins_neighbours_of_the_same_zone', () => {
    // De zonas distintas.
    assert.deepEqual(norm([['clock', 'mus']]), []);
    assert.deepEqual(norm([['title', 'clock', 'mus', 'tray']]), [['mus', 'tray']]);
    // No vecinos: un módulo de otro grupo (o de ninguno) en el medio los corta.
    assert.deepEqual(norm([['mus', 'ctl']]), []);
    assert.deepEqual(norm([['mus', 'tray', 'bell', 'set']]), [['mus', 'tray'], ['bell', 'set']]);
    assert.deepEqual(norm([['mus', 'tray', 'bell', 'set'], ['ctl']]), [['mus', 'tray'], ['bell', 'set']]);
    // Un módulo escondido (fuera de las zonas) sale de su grupo.
    assert.deepEqual(norm([['ctl', 'bell', 'set', 'pow']]), [['ctl', 'bell', 'set']]);
});

test('normalize_with_broken_mods', () => {
    assert.deepEqual(norm([['ctl', 'bell']], null), []);
    assert.deepEqual(norm([['ctl', 'bell']], { der: ['ctl', 'bell'] }), [['ctl', 'bell']]);
    assert.deepEqual(norm([['ctl', 'bell']], { izq: 'ctl', der: ['ctl', 'bell'] }), [['ctl', 'bell']]);
});

test('moving_a_module_to_another_zone_takes_it_out_of_its_group', () => {
    const mods = { izq: ['run', 'tags', 'title', 'bell'], cen: ['clock'], der: ['mus', 'tray', 'ctl', 'set'] };
    // Los que quedan siguen juntos; el que se fue, solo.
    assert.deepEqual(norm([['ctl', 'bell', 'set']], mods), [['ctl', 'set']]);
    assert.equal(G.groupOf(G.normalize([['ctl', 'bell', 'set']], mods), 'bell'), -1);
    // En la zona nueva no se une a nadie que no sea su vecino.
    assert.deepEqual(norm([['tags', 'bell']], mods), []);
    assert.deepEqual(norm([['title', 'bell']], mods), [['title', 'bell']]);
});

test('normalize_returns_a_fresh_list', () => {
    const raw = [['ctl', 'bell']];
    const out = G.normalize(raw, MODS);
    out[0].push('set');
    assert.deepEqual(raw, [['ctl', 'bell']]);
});

test('group_of', () => {
    const grupos = [['run', 'tags'], ['ctl', 'bell', 'set']];
    assert.equal(G.groupOf(grupos, 'run'), 0);
    assert.equal(G.groupOf(grupos, 'bell'), 1);
    assert.equal(G.groupOf(grupos, 'clock'), -1);
    assert.equal(G.groupOf([], 'clock'), -1);
    assert.equal(G.groupOf(null, 'clock'), -1);
});

test('join_two_loose_neighbours', () => {
    assert.deepEqual(plain(G.join([], MODS, 'ctl', 'bell')), [['ctl', 'bell']]);
    // En los bordes de la zona, en cualquier orden.
    assert.deepEqual(plain(G.join([], MODS, 'set', 'bell')), [['bell', 'set']]);
    assert.deepEqual(plain(G.join([], MODS, 'run', 'tags')), [['run', 'tags']]);
});

test('join_adds_to_a_group_and_merges_groups', () => {
    // Al final, al principio y en el medio.
    assert.deepEqual(plain(G.join([['ctl', 'bell']], MODS, 'bell', 'set')), [['ctl', 'bell', 'set']]);
    assert.deepEqual(plain(G.join([['ctl', 'bell']], MODS, 'tray', 'ctl')), [['tray', 'ctl', 'bell']]);
    assert.deepEqual(plain(G.join([['mus', 'tray'], ['bell', 'set']], MODS, 'tray', 'ctl')), [['mus', 'tray', 'ctl'], ['bell', 'set']]);
    // Dos grupos se funden.
    assert.deepEqual(plain(G.join([['mus', 'tray'], ['ctl', 'bell', 'set']], MODS, 'ctl', 'tray')), [['mus', 'tray', 'ctl', 'bell', 'set']]);
});

test('join_ignores_modules_that_are_not_neighbours', () => {
    assert.deepEqual(plain(G.join([], MODS, 'mus', 'ctl')), []);
    assert.deepEqual(plain(G.join([], MODS, 'clock', 'mus')), []);
    assert.deepEqual(plain(G.join([], MODS, 'ctl', 'ctl')), []);
    assert.deepEqual(plain(G.join([['ctl', 'bell']], MODS, 'ctl', 'pow')), [['ctl', 'bell']]);
});

test('split_between_neighbours', () => {
    const g = [['mus', 'tray', 'ctl', 'bell', 'set']];
    // En el medio quedan dos grupos.
    assert.deepEqual(plain(G.split(g, MODS, 'ctl', 'bell')), [['mus', 'tray', 'ctl'], ['bell', 'set']]);
    // En cualquier orden.
    assert.deepEqual(plain(G.split(g, MODS, 'bell', 'ctl')), [['mus', 'tray', 'ctl'], ['bell', 'set']]);
    // En un borde, el de la punta queda solo y sale.
    assert.deepEqual(plain(G.split(g, MODS, 'mus', 'tray')), [['tray', 'ctl', 'bell', 'set']]);
    assert.deepEqual(plain(G.split(g, MODS, 'bell', 'set')), [['mus', 'tray', 'ctl', 'bell']]);
    // De a dos, desaparece.
    assert.deepEqual(plain(G.split([['ctl', 'bell']], MODS, 'ctl', 'bell')), []);
});

test('split_ignores_what_is_not_joined', () => {
    const g = [['ctl', 'bell'], ['run', 'tags']];
    assert.deepEqual(plain(G.split(g, MODS, 'bell', 'set')), [['run', 'tags'], ['ctl', 'bell']]);
    assert.deepEqual(plain(G.split(g, MODS, 'tags', 'ctl')), [['run', 'tags'], ['ctl', 'bell']]);
    assert.deepEqual(plain(G.split([['mus', 'tray', 'ctl']], MODS, 'mus', 'ctl')), [['mus', 'tray', 'ctl']]);
});
