import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';
import { load, plain } from './run.mjs';

// music.js importa bar.js con `.import`: acá se lo pasa ya cargado.
const B = load(new URL('../bar/bar.js', import.meta.url));
const url = new URL('../panels/music.js', import.meta.url);
const M = { B };
vm.runInNewContext(readFileSync(url, 'utf8').replace(/^\.(pragma|import) .*$/gm, ''), M, { filename: String(url) });

test('pick_player', () => {
    const a = { isPlaying: false }, b = { isPlaying: true };
    assert.equal(M.pickPlayer([a, b]), b);
    assert.equal(M.pickPlayer([a, { isPlaying: false }]), a);
    assert.equal(M.pickPlayer([]), null);
});

test('mmss_214', () => {
    assert.equal(M.mmss(214), '3:34');
    assert.equal(M.mmss(5.9), '0:05');
    assert.equal(M.mmss(-1), '0:00');
});

test('wave_path_prototype_values', () => {
    const p = M.wavePath(300, .31, 1, 0, 1);
    assert.ok(p.played.startsWith('M3 17.66L5 '), p.played);
    assert.ok(Math.abs(p.hx - 92.4) < 1e-9, String(p.hx));
    assert.equal(p.rest, 'M104.9 16L297 16');
    // Los puntos van cada 3 hasta `x − 9` (85.9).
    assert.match(p.played, /L83 [\d.]+$/);
    assert.equal(M.wavePath(300, 0, 1, 0, 1).played, '');
    assert.equal(M.wavePath(300, 1, 1, 0, 1).rest, '');
});

test('wave_path_scales_with_em', () => {
    const p = M.wavePath(600, .31, 1, 0, 2);
    assert.ok(p.played.startsWith('M6 35.32L10 '), p.played);
    assert.equal(p.rest, 'M209.8 32L594 32');
    assert.ok(Math.abs(p.hx - 184.8) < 1e-9, String(p.hx));
});

test('wave_path_without_amplitude_is_flat', () => {
    for (const pt of M.wavePath(300, .5, 0, 1234, 1).played.slice(1).split('L'))
        assert.equal(pt.split(' ')[1], '16.00');
});

test('parse_cava', () => {
    assert.deepEqual(plain(M.parseCava('0;500;1000;', 3)), [0, .5, 1]);
    assert.deepEqual(plain(M.parseCava('-5;2000', 2)), [0, 1]);
    assert.equal(M.parseCava('0;500;1000;', 4), null);
    assert.equal(M.parseCava('0;x;1000;', 3), null);
    assert.equal(M.parseCava('', 3), null);
});

test('cava_config_is_raw_ascii', () => {
    assert.equal(M.cavaConfig(32), '[general]\nbars = 32\nframerate = 60\n\n[output]\nmethod = raw\n' +
        'raw_target = /dev/stdout\ndata_format = ascii\nascii_max_range = 1000\n');
});

test('loop_icon_and_cycle', () => {
    assert.equal(M.loopIcon('Track'), 'repeat_one');
    assert.equal(M.loopIcon('Playlist'), 'repeat');
    assert.equal(M.loopIcon('None'), 'repeat');
    assert.equal(M.nextLoop('None'), 'Playlist');
    assert.equal(M.nextLoop('Playlist'), 'Track');
    assert.equal(M.nextLoop('Track'), 'None');
});

test('cava_fallback_when_missing', () => {
    const want = [0, 1, 2, 3].map(i => B.lvl(i, 4, 700, true));
    assert.deepEqual(plain(M.vizLevels(null, 700, true, 4)), want);
    assert.deepEqual(plain(M.vizLevels(null, 700, false, 2)), [.05, .05]);
    assert.deepEqual(plain(M.vizLevels([.2, .4], 700, true, 2)), [.2, .4]);
});
