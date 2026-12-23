import test from 'node:test';
import assert from 'node:assert/strict';
import { load, plain } from './run.mjs';

const D = load(new URL('../settings/display.js', import.meta.url));

const mode = (width, height, hz) => ({ width, height, hz });

// Un monitor como lo da el evento `display`: modos sin repetir y de mayor a menor.
const dell = () => ({
    name: 'DP-1',
    desc: 'Dell U2723QE',
    modes: [
        mode(3840, 2160, 60), mode(3840, 2160, 30),
        mode(2560, 1440, 143.97), mode(2560, 1440, 120), mode(2560, 1440, 59.95),
        mode(1920, 1200, 60),
        mode(1920, 1080, 120), mode(1920, 1080, 60), mode(1920, 1080, 59.94), mode(1920, 1080, 50)
    ],
    mode: mode(2560, 1440, 143.97),
    scale: 1.25,
    transform: 0,
    vrr: 'no',
    x: 0,
    y: 0
});

test('resolutions_sorted_unique', () => {
    assert.deepEqual(plain(D.resolutions(dell())), [
        ['3840x2160', '3840 × 2160'],
        ['2560x1440', '2560 × 1440'],
        ['1920x1200', '1920 × 1200'],
        ['1920x1080', '1920 × 1080']
    ]);
    // De mayor a menor área aunque vengan desordenados, y con el actual aunque falte en la lista.
    const m = Object.assign(dell(), { modes: [mode(1280, 720, 60), mode(1920, 1080, 60), mode(1280, 720, 30)] });
    assert.deepEqual(plain(D.resolutions(m)), [
        ['2560x1440', '2560 × 1440'],
        ['1920x1080', '1920 × 1080'],
        ['1280x720', '1280 × 720']
    ]);
});

test('rates_for_resolution', () => {
    assert.deepEqual(plain(D.rates(dell(), 2560, 1440)), [[59.95, '60 Hz'], [120, '120 Hz'], [143.97, '144 Hz']]);
    // 60 y 59,94 se ven iguales: queda uno solo, el más alto.
    assert.deepEqual(plain(D.rates(dell(), 1920, 1080)), [[50, '50 Hz'], [60, '60 Hz'], [120, '120 Hz']]);
    // Si el actual es uno de los iguales, queda el actual (así se ve elegido).
    const m = Object.assign(dell(), { mode: mode(1920, 1080, 59.94) });
    assert.deepEqual(plain(D.rates(m, 1920, 1080)), [[50, '50 Hz'], [59.94, '60 Hz'], [120, '120 Hz']]);
    assert.deepEqual(plain(D.rates(dell(), 800, 600)), []);
});

test('request_picks_highest_rate', () => {
    // Sin cambio: lo de ahora, con la escala como fracción.
    assert.deepEqual(plain(D.request(dell(), {})),
        { width: 2560, height: 1440, hz: 143.97, scale: 1.25, transform: 0, vrr: 'no' });
    assert.deepEqual(plain(D.request(dell(), { width: 1920, height: 1080 })),
        { width: 1920, height: 1080, hz: 120, scale: 1.25, transform: 0, vrr: 'no' });
    assert.deepEqual(plain(D.request(dell(), { width: 3840, height: 2160 })),
        { width: 3840, height: 2160, hz: 60, scale: 1.25, transform: 0, vrr: 'no' });
    // Lo demás cambia solo lo pedido.
    assert.deepEqual(plain(D.request(dell(), { hz: 120 })),
        { width: 2560, height: 1440, hz: 120, scale: 1.25, transform: 0, vrr: 'no' });
    assert.deepEqual(plain(D.request(dell(), { scale: 2, transform: 90, vrr: 'juego' })),
        { width: 2560, height: 1440, hz: 143.97, scale: 2, transform: 90, vrr: 'juego' });
});

test('options_like_the_prototype', () => {
    assert.deepEqual(plain(D.SCALES), [[100, '100 %'], [125, '125 %'], [150, '150 %'], [200, '200 %']]);
    assert.deepEqual(plain(D.ROTS), [[0, 'Normal'], [90, '90°'], [180, '180°']]);
    assert.deepEqual(plain(D.VRR), [['no', 'Nunca'], ['juego', 'Pantalla completa'], ['si', 'Siempre']]);
});

test('same_reports_only_real_changes', () => {
    const m = dell();
    assert.equal(D.same(m, D.request(m, {})), true);
    assert.equal(D.same(m, D.request(m, { hz: 120 })), false);
    assert.equal(D.same(m, D.request(m, { scale: 1.5 })), false);
    assert.equal(D.same(m, D.request(m, { vrr: 'si' })), false);
});
