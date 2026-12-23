import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { load, plain } from './run.mjs';

const K = load(new URL('../panels/ctl.js', import.meta.url));
const html = readFileSync(new URL('../../docs/prototipo/smooty.html', import.meta.url), 'utf8');

// Pasa una serie de lecturas [sink, listo, volumen] y dice cuáles muestran el OSD.
function run(reads) {
    let st = null;
    return reads.map(([sink, ready, volume]) => {
        const r = K.osdStep(st, sink, ready, volume);
        st = r.st;
        return r.show;
    });
}

test('tiles_match_prototype', () => {
    const ctl = html.match(/^function ctl\(\)\{[\s\S]*?^function osd/m)[0];
    const tiles = [...ctl.matchAll(/\$\{tile\('(\w+)','(\w+)','([^']+)'\)\}/g)].map(m => m.slice(1));
    assert.equal(tiles.length, 6);
    assert.deepEqual(plain(K.TILES), tiles);
});

test('osd_step_ignores_first_value_and_sink_change', () => {
    assert.deepEqual(run([[1, false, 0], [1, true, .4], [2, true, .9]]), [false, false, false]);
    // Con el sink nuevo como base, sus cambios sí se muestran.
    assert.deepEqual(run([[1, true, .4], [2, true, .9], [2, true, .8]]), [false, false, true]);
});

test('osd_step_shows_on_change', () => {
    assert.deepEqual(run([[1, true, .4], [1, true, .4], [1, true, .45], [1, true, .45]]), [false, false, true, false]);
    // Mientras no está listo no se toca la base.
    assert.deepEqual(run([[1, true, .4], [1, false, 0], [1, true, .4]]), [false, false, false]);
});

test('pct_text', () => {
    assert.equal(K.pct(0), '0 %');
    assert.equal(K.pct(64), '64 %');
});

test('slider_icon_shows_mute', () => {
    assert.equal(K.sliderIcon('volume_up', false), 'volume_up');
    assert.equal(K.sliderIcon('volume_up', true), 'volume_off');
    assert.equal(K.sliderIcon('mic', false), 'mic');
    assert.equal(K.sliderIcon('mic', true), 'mic_off');
});
