import test from 'node:test';
import assert from 'node:assert/strict';
import { load, plain } from './run.mjs';

const S = load(new URL('../core/spring.js', import.meta.url));
const near = (a, b, eps = 1e-9) => assert.ok(Math.abs(a - b) <= eps, `${a} no es ≈ ${b}`);

test('kin_follows_rebote_and_velocidad', () => {
    for (const [args, want] of [
        [['sp', 50, 100], [0.7, 380]],
        [['fast', 50, 100], [0.56, 800]],
        [['fx', 0, 200], [1, 6400]],
    ]) {
        const got = S.kin(...args);
        near(got[0], want[0]);
        near(got[1], want[1]);
    }
    near(S.kin('fast', 90, 100)[0], 0.368);
});

test('kin_fast_has_a_damping_floor', () => {
    near(S.kin('fast', 100, 100)[0], 0.32);
    near(S.kin('fast', 120, 100)[0], 0.3);
});

test('adv_reaches_target', () => {
    for (const k of ['sp', 'fast', 'fx']) {
        const s = { x: 0, v: 0, t: 1, k };
        let more = true;
        for (let i = 0; i < 300; i++) more = S.adv(s, 1 / 60, 50, 100, false);
        assert.equal(s.x, 1);
        assert.equal(s.v, 0);
        assert.equal(more, false);
    }
});

test('adv_keeps_velocity_when_retargeted', () => {
    const s = { x: 0, v: 0, t: 1, k: 'sp' };
    // 20 pasos cortos: queda a mitad de camino, antes de pasarse.
    for (let i = 0; i < 20; i++) S.adv(s, 1 / 300, 50, 100, false);
    assert.ok(s.x > 0.2 && s.x < 0.8, `x = ${s.x}`);
    const v = s.v;
    assert.ok(Math.abs(v) > 0.1);
    s.t = -1;
    S.adv(s, 1e-4, 50, 100, false);
    assert.ok(Math.abs(s.v - v) / Math.abs(v) < 0.01, `${s.v} vs ${v}`);
});

test('adv_still_jumps_to_target', () => {
    const s = { x: 0, v: 3, t: 1, k: 'sp' };
    assert.equal(S.adv(s, 1 / 60, 50, 100, true), false);
    assert.equal(s.x, s.t);
    assert.equal(s.v, 0);
});

test('easeCurve_samples_the_spring', () => {
    const e = S.easeCurve('sp', 50, 100, false);
    assert.equal(e.points.length, 37);
    assert.equal(e.points[0], 0);
    assert.equal(e.points[36], 1);
    assert.ok(e.points.some(p => p > 1), 'con rebote se pasa del destino');
    near(e.duration, 5.5 / (0.7 * Math.sqrt(380)) * 1000, 1e-6);
});

test('easeCurve_still_is_flat', () => {
    const e = S.easeCurve('sp', 50, 100, true);
    assert.deepEqual(plain(e.points), [0, ...Array(36).fill(1)]);
});
