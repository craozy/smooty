import test from 'node:test';
import assert from 'node:assert/strict';
import { load } from './run.mjs';

const T = load(new URL('../bar/tint.js', import.meta.url));

const tint = pixels => {
    const d = pixels.flat();
    T.tint(d, 10, 20, 30);
    return Array.from({ length: d.length / 4 }, (_, i) => Array.from(d.slice(4 * i, 4 * i + 4)));
};
const WHITE = [255, 255, 255, 255], BLACK = [0, 0, 0, 255], CLEAR = [0, 0, 0, 0];

test('one_tone_icons_take_the_color_whole', () => {
    for (const tone of [WHITE, BLACK, [200, 30, 30, 255]])
        assert.deepEqual(tint([tone, tone, CLEAR]), [[10, 20, 30, 255], [10, 20, 30, 255], [10, 20, 30, 0]]);
    // Los bordes suaves se conservan.
    assert.deepEqual(tint([WHITE, WHITE, [255, 255, 255, 80]])[2], [10, 20, 30, 80]);
});

test('icons_with_several_tones_keep_their_drawing', () => {
    // Un disco azul con una letra blanca: el disco va entero y la letra, apagada.
    const blue = [40, 60, 200, 255], out = tint([blue, blue, blue, WHITE]);
    assert.deepEqual(out[0], [10, 20, 30, 255]);
    assert.deepEqual(out[3].slice(0, 3), [10, 20, 30]);
    assert.ok(out[3][3] > 60 && out[3][3] < 100, String(out[3][3]));
});

test('empty_image', () => {
    assert.deepEqual(tint([CLEAR]), [[10, 20, 30, 0]]);
});
