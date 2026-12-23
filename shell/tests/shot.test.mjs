import test from 'node:test';
import assert from 'node:assert/strict';
import { load, plain } from './run.mjs';

const S = load(new URL('../overlays/shot.js', import.meta.url));

test('rect_from_any_corner', () => {
    const want = { x: 100, y: 50, w: 300, h: 200 };
    for (const [a, b] of [
        [{ x: 100, y: 50 }, { x: 400, y: 250 }],
        [{ x: 400, y: 250 }, { x: 100, y: 50 }],
        [{ x: 400, y: 50 }, { x: 100, y: 250 }],
        [{ x: 100, y: 250 }, { x: 400, y: 50 }]
    ])
        assert.deepEqual(plain(S.rect(a, b)), want);
});

test('valid_needs_eight', () => {
    assert.equal(S.valid({ x: 0, y: 0, w: 8, h: 8 }), true);
    assert.equal(S.valid({ x: 0, y: 0, w: 7, h: 100 }), false);
    assert.equal(S.valid({ x: 0, y: 0, w: 100, h: 7 }), false);
});

test('label_rounds', () => {
    assert.equal(S.label({ x: 0, y: 0, w: 300.4, h: 199.6 }), '300 × 200');
});

test('geometry_adds_screen_offset', () => {
    assert.equal(S.geometry({ x: 1920, y: 0 }, { x: 100, y: 50, w: 300, h: 200 }), '2020,50 300x200');
    assert.equal(S.geometry({ x: -1280, y: 360 }, { x: 0.4, y: 9.6, w: 10.5, h: 20.2 }), '-1280,370 11x20');
});

test('command_shape', () => {
    assert.equal(S.SCRIPT, 'mkdir -p "$1" && grim "$3" "$4" "$2" && wl-copy -t image/png < "$2" >/dev/null 2>&1');
    assert.deepEqual(plain(S.command('-g', '0,0 10x10', '/d/a b.png', '/d')),
        ['sh', '-c', S.SCRIPT, 'sh', '/d', '/d/a b.png', '-g', '0,0 10x10']);
    assert.equal(S.DELAY, 150);
    assert.equal(S.DELAY_PANEL, 600);
});

test('fail_body_last_line', () => {
    assert.equal(S.failBody('uno\ngrim: no output\n\n'), 'grim: no output');
    for (const vacio of ['', '\n  \n'])
        assert.equal(S.failBody(vacio), 'Revisá que estén instalados grim y wl-clipboard.');
});
