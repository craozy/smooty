import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';
import { load, plain } from './run.mjs';

const C = load(new URL('../core/config.js', import.meta.url));
const def = plain(C.DEF);
const clean = raw => plain(C.sanitize(raw));

test('def_has_the_prototype_values', () => {
    assert.equal(def.barra, 'islas');
    assert.equal(def.espacios, 5);
    assert.deepEqual(def.mods, { izq: ['run', 'tags', 'title'], cen: ['clock'], der: ['mus', 'tray', 'ctl', 'bell', 'set'] });
    assert.deepEqual(plain(C.ZONES), ['izq', 'cen', 'der']);
    assert.equal(C.MO_KEYS.length, 13);
});

test('sanitize_defaults_on_garbage', () => {
    for (const raw of [null, '{', undefined, 7, 'null', '[1]', [1], '"hola"'])
        assert.deepEqual(clean(raw), def, `entrada: ${JSON.stringify(raw)}`);
});

test('sanitize_returns_a_fresh_copy', () => {
    for (const raw of [null, C.DEF]) {
        const c = C.sanitize(raw);
        assert.notEqual(c, C.DEF);
        assert.notEqual(c.mods, C.DEF.mods);
        c.mods.izq.push('pow');
        assert.deepEqual(plain(C.DEF), def);
    }
});

test('sanitize_keeps_valid_values_from_string_or_object', () => {
    const raw = { barra: 'continua', alto: 44, formato: '12', fondo: 3, letra: 'Rubik', espacios: 9 };
    const want = { ...def, ...raw };
    assert.deepEqual(clean(raw), want);
    assert.deepEqual(clean(JSON.stringify(raw)), want);
});

test('sanitize_drops_unknown_and_duplicate_mods', () => {
    const c = clean({ mods: { izq: ['run', 'foo', 'run', 'toString'], cen: ['run'], der: [] } });
    assert.deepEqual(c.mods, { izq: ['run'], cen: [], der: [] });
});

test('sanitize_empty_mods_restores_default', () => {
    for (const mods of [{ izq: [], cen: [], der: [] }, null, 'x', { izq: 'run' }])
        assert.deepEqual(clean({ mods }).mods, def.mods);
});

test('sanitize_bad_types', () => {
    const c = clean({ rebote: 'x', alto: 900, barra: 'otra' });
    assert.equal(c.rebote, 50);
    assert.equal(c.alto, 56);
    assert.equal(c.barra, 'islas');
});

test('sanitize_clips_every_range', () => {
    for (const [k, [min, max]] of Object.entries(plain(C.RANGES))) {
        assert.equal(clean({ [k]: -1000 })[k], min, k);
        assert.equal(clean({ [k]: 1000 })[k], max, k);
        for (const bad of [null, '40', true, {}]) assert.equal(clean({ [k]: bad })[k], def[k], k);
    }
    assert.equal(clean({ espacios: 3.6 }).espacios, 4);
});

test('sanitize_rejects_values_outside_each_enum', () => {
    for (const [k, values] of Object.entries(plain(C.ENUMS))) {
        assert.ok(values.includes(def[k]), k);
        for (const v of values) assert.equal(clean({ [k]: v })[k], v, k);
        for (const bad of ['otro', 4, -1, 1.5, null]) assert.equal(clean({ [k]: bad })[k], def[k], k);
    }
});

test('th_is_the_prototype_theme_table', () => {
    const html = readFileSync(new URL('../../docs/prototipo/smooty.html', import.meta.url), 'utf8');
    const proto = vm.runInNewContext(`(${html.match(/^const TH=(\{.*?\});/m)[1]})`);
    assert.deepEqual(plain(C.TH), plain(proto));
    assert.deepEqual(plain(C.ENUMS.tema), Object.keys(plain(C.TH)));
});

test('sanitize_fondo_propio_is_a_string', () => {
    assert.equal(def.fondoPropio, '');
    assert.equal(clean({ fondoPropio: '/home/a/foto.png' }).fondoPropio, '/home/a/foto.png');
    for (const bad of [null, 3, true, {}, ['x']]) assert.equal(clean({ fondoPropio: bad }).fondoPropio, '');
});

test('every_key_is_validated', () => {
    const checked = [...Object.keys(C.RANGES), ...Object.keys(C.ENUMS), ...plain(C.STRINGS), 'mods'].sort();
    assert.deepEqual(checked, Object.keys(def).sort());
});

test('leer_marks_a_broken_file_without_defaults', () => {
    for (const text of ['{', '', '{"alto": 44,}', 'null', '[1]', '7', '"hola"']) {
        const r = plain(C.leer(text, {}));
        assert.equal(r.roto, true, `texto: ${JSON.stringify(text)}`);
        assert.equal(r.c, undefined, `texto: ${JSON.stringify(text)}`);
        assert.ok(r.error, `texto: ${JSON.stringify(text)}`);
    }
});

test('leer_sanitizes_and_keeps_unsaved_changes', () => {
    assert.deepEqual(plain(C.leer('{"alto": 44, "rebote": 70}', {})), { roto: false, c: { ...def, alto: 44, rebote: 70 } });
    // Lo cambiado con set() y todavía sin guardar le gana a lo del disco.
    const r = plain(C.leer('{"alto": 44, "rebote": 70}', { rebote: 20, escala: 900 }));
    assert.deepEqual(r.c, { ...def, alto: 44, rebote: 20, escala: 130 });
});

test('def_has_the_stage_two_keys', () => {
    const want = { city: '', tapas: 1, dnd: 0, tn: '5', hist: 1, crit: 1, night: 0, warm: 60 };
    for (const [k, v] of Object.entries(want)) assert.equal(def[k], v, k);
    assert.deepEqual(plain(C.ENUMS.tn), ['3', '5', '10']);
    for (const k of ['tapas', 'dnd', 'hist', 'crit', 'night']) assert.deepEqual(plain(C.ENUMS[k]), [0, 1], k);
    assert.deepEqual(plain(C.RANGES.warm), [0, 100]);
    assert.ok(C.STRINGS.indexOf('city') >= 0);
});

test('sanitize_stage_two_keys', () => {
    const c = clean({ tn: '7', dnd: 2, warm: 300, city: 5 });
    assert.equal(c.tn, '5');
    assert.equal(c.dnd, 0);
    assert.equal(c.warm, 100);
    assert.equal(c.city, '');
    const ok = clean({ tn: '10', dnd: 1, warm: 20, city: 'Tucumán', night: 1 });
    assert.deepEqual([ok.tn, ok.dnd, ok.warm, ok.city, ok.night], ['10', 1, 20, 'Tucumán', 1]);
});

test('sanitize_rounds_warm', () => {
    assert.equal(clean({ warm: 33.6 }).warm, 34);
    assert.equal(clean({ warm: 33.4 }).warm, 33);
});
