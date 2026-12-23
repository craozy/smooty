import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';
import { load, plain } from './run.mjs';

// morph.js importa panels.js con `.import`: acá se lo pasa ya cargado.
function loadMorph() {
    const url = new URL('../panels/morph.js', import.meta.url);
    const src = readFileSync(url, 'utf8').replace(/^\.(pragma|import) .*$/gm, '');
    const ctx = { P: load(new URL('../panels/panels.js', import.meta.url)) };
    vm.runInNewContext(src, ctx, { filename: String(url) });
    return ctx;
}

const M = loadMorph();
const G = { W: 1920, H: 1080, em: 16, gap: 8, bar: 40, redondez: 100, abajo: false, desprende: false };
const S = { x: 1500, y: 8, w: 120, h: 40 };
const near = (a, b, msg) => assert.ok(Math.abs(a - b) < 1e-9, `${msg}: ${a} != ${b}`);
const same = (got, want) => {
    for (const k of Object.keys(want)) near(got[k], want[k], k);
};
const T = (name, a, src, geo, h) => plain(M.target(name, a, src, geo, h));

test('target_right_panel_from_status_island', () => {
    same(T('ctl', 'r', S, G, 300), { x: 1188, y: 8, w: 432, h: 300, r: 30.4, o: 1 });
});

test('target_center_and_left', () => {
    const d = T('dash', 'c', { x: 900, y: 8, w: 100, h: 40 }, G, 300);
    near(d.x, 608, 'x');
    near(d.w, 704, 'w');
    near(T('music', 'l', { x: 8, y: 8, w: 100, h: 40 }, G, 300).x, 8, 'x');
});

test('target_clamps_to_screen', () => {
    const t = T('ctl', 'r', { x: 300, y: 8, w: 92, h: 40 }, { ...G, W: 400 }, 300);
    near(t.w, 384, 'w');
    near(t.x, 8, 'x');
    // A la izquierda tampoco se sale.
    near(T('ctl', 'r', { x: 8, y: 8, w: 50, h: 40 }, G, 300).x, 8, 'x izq');
});

test('target_desprende_drops_below_the_bar', () => {
    const D = { ...G, desprende: true };
    near(T('ctl', 'r', S, D, 300).y, 56, 'y');
    near(M.maxHeight(D), 1016, 'maxHeight');
    near(T('ctl', 'r', S, D, 5000).h, 1016, 'h desprende');
    near(T('ctl', 'r', S, G, 5000).h, 1064, 'h');
    near(M.maxHeight(G), 1064, 'maxHeight');
});

test('target_bottom_bar', () => {
    const t = T('ctl', 'r', { ...S, y: 1032 }, { ...G, abajo: true }, 300);
    near(t.y, 1072, 'y');
    near(T('ctl', 'r', { ...S, y: 1032 }, { ...G, abajo: true, desprende: true }, 300).y, 1024, 'y desprende');
});

test('target_radius_follows_redondez_and_height', () => {
    near(T('ctl', 'r', S, { ...G, redondez: 50 }, 300).r, 15.2, 'r');
    near(T('ctl', 'r', S, G, 40).r, 20, 'r de un panel bajo');
});

test('rest_is_the_island_pill', () => {
    assert.deepEqual(plain(M.rest(S, G)), { x: 1500, y: 8, w: 120, h: 40, r: 20, o: 0 });
    near(M.rest(S, { ...G, redondez: 50 }).r, 10, 'r');
    near(M.rest(S, { ...G, redondez: 150 }).r, 20, 'r');
    near(M.rest({ ...S, y: 1032 }, { ...G, abajo: true }).y, 1072, 'y abajo');
});

const C = { a: 'r', on: true, old: false, abajo: false, desprende: false, targetW: 432, inW: 432, ghostW: 120 };
const F = (s, ctx) => plain(M.frame({ x: 100, y: 8, w: 300, h: 200, r: 30, o: 1, ...s }, { ...C, ...ctx }));

test('frame_fades_content_after_twenty_percent', () => {
    let f = F({ o: .2 });
    near(f.inOpacity, 0, 'inOpacity');
    near(f.inScale, .92, 'inScale');
    near(f.ghostOpacity, .5, 'ghostOpacity');
    f = F({ o: .55 });
    near(f.inOpacity, .5, 'inOpacity');
    near(f.inScale, .96, 'inScale');
    near(F({ o: .4 }).ghostOpacity, 0, 'ghostOpacity');
    near(F({ o: 1 }).inOpacity, 1, 'inOpacity');
    near(F({ o: 1 }).inScale, 1, 'inScale');
    // Los resortes se pasan un poco: la opacidad no sale de 0 a 1.
    near(F({ o: 1.2 }).inOpacity, 1, 'inOpacity pasada');
    near(F({ o: -.1 }).ghostOpacity, 1, 'ghostOpacity pasada');
    near(F({ o: 0 }, { desprende: true }).ghostOpacity, 0, 'desprende');
    near(F({ o: 0 }, { desprende: true, old: true }).ghostOpacity, 1, 'desprende con viejo');
});

test('frame_offsets_and_bottom', () => {
    near(F({}).inLeft, 300 - 432, 'r abierto');
    near(F({}, { on: false, inW: 400 }).inLeft, 300 - 400, 'r cerrándose');
    near(F({}, { a: 'c' }).inLeft, (300 - 432) / 2, 'c abierto');
    near(F({}, { a: 'c', on: false, inW: 400 }).inLeft, (300 - 400) / 2, 'c cerrándose');
    near(F({}, { a: 'l' }).inLeft, 0, 'l');
    near(F({}, { a: 'l', on: false }).inLeft, 0, 'l cerrándose');
    near(F({}).ghostLeft, 300 - 120, 'fantasma r');
    near(F({}, { a: 'c' }).ghostLeft, 90, 'fantasma c');
    near(F({}, { a: 'l' }).ghostLeft, 0, 'fantasma l');
    let f = F({});
    near(f.x, 100, 'x');
    near(f.y, 8, 'y');
    near(f.w, 300, 'w');
    near(f.h, 200, 'h');
    near(f.radius, 30, 'radius');
    near(F({ y: 1072 }, { abajo: true }).y, 872, 'abajo');
    f = F({ w: 3, h: -2 });
    near(f.w, 8, 'w mínimo');
    near(f.h, 8, 'h mínimo');
    near(F({ w: 20, h: 30, r: 50 }).radius, 10, 'radio tope');
    near(F({ r: -4 }).radius, 0, 'radio negativo');
});

test('anchor_uses_the_zone_or_the_panel', () => {
    assert.equal(M.anchor('ctl', 0), 'l');
    assert.equal(M.anchor('ctl', 1), 'c');
    assert.equal(M.anchor('dash', 2), 'r');
    assert.equal(M.anchor('dash', undefined), 'c');
    assert.equal(M.anchor('ctl', -1), 'r');
});

test('source_falls_back_center_then_any_then_null', () => {
    const isl = (...a) => a.map(([sel, zone]) => ({ sel, zone }));
    assert.equal(M.source('music', isl(['#tags', 0], ['#p-clock', 1], ['#p-bell', 2])).sel, '#p-clock');
    assert.equal(M.source('toast', isl(['#tags', 0], ['#p-clock', 1], ['#p-ctl', 2])).sel, '#p-ctl');
    assert.equal(M.source('notes', isl(['#tags', 0])).sel, '#tags');
    assert.equal(M.source('dash', []), null);
    // La propia gana aunque esté en otra zona.
    assert.equal(M.source('ctl', isl(['#p-clock', 1], ['#p-ctl', 0])).sel, '#p-ctl');
    // Devuelve la entrada entera.
    const e = { sel: '#p-bell', zone: 2, island: 'x' };
    assert.equal(M.source('notes', [e]), e);
});

test('virtual_source_when_no_island', () => {
    assert.deepEqual(plain(M.virtualSource(G)), { x: 960, y: 8, w: 0, h: 40 });
    assert.deepEqual(plain(M.virtualSource({ ...G, abajo: true })), { x: 960, y: 1032, w: 0, h: 40 });
});

test('done_when_settled_or_nearly_gone', () => {
    const t = { x: 1500, y: 8, w: 120, h: 40 };
    assert.equal(M.done({ x: 1300, w: 400, h: 300, o: .5 }, t, false), true);
    assert.equal(M.done({ x: 1300, w: 400, h: 300, o: .5 }, t, true), false);
    assert.equal(M.done({ x: 1501, w: 121, h: 41, o: .01 }, t, true), true);
    assert.equal(M.done({ x: 1501, w: 121, h: 41, o: .03 }, t, true), false);
    assert.equal(M.done({ x: 1503, w: 121, h: 41, o: .01 }, t, true), false);
    assert.equal(M.done({ x: 1501, w: 123, h: 41, o: .01 }, t, true), false);
    assert.equal(M.done({ x: 1501, w: 121, h: 43, o: .01 }, t, true), false);
});
