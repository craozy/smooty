import test from 'node:test';
import assert from 'node:assert/strict';
import { load, plain } from './run.mjs';

const F = load(new URL('../wallpapers/wallpapers.js', import.meta.url));
const NAMES = ['cordillera', 'salar'];
const S = {
    '/f/cordillera.jpg': [[300, .1], [20, .1]],
    '/f/salar.jpg': [[10, .1]],
    '/w/mar.png': [[200, .1]],
    '/w/gris.png': [[200, .01]],
    '/w/rota.png': []
};
const all = () => plain(F.list(NAMES, '/f/', ['/w/mar.png', '/w/gris.png', '/w/rota.png'], '/f/salar.jpg'));

test('list_included_then_own', () => {
    assert.deepEqual(all().map(e => [e.path, e.own, e.index]), [
        ['/f/cordillera.jpg', false, 0], ['/f/salar.jpg', false, 1],
        ['/w/mar.png', true, -1], ['/w/gris.png', true, -1], ['/w/rota.png', true, -1]
    ]);
});

test('list_adds_current_from_another_folder', () => {
    const l = plain(F.list(NAMES, '/f/', ['/w/mar.png'], '/otra/x.jpg'));
    assert.deepEqual(l.map(e => e.path), ['/f/cordillera.jpg', '/f/salar.jpg', '/otra/x.jpg', '/w/mar.png']);
    assert.equal(l[2].own, true);
    // Una de la carpeta no se repite.
    assert.equal(F.list(NAMES, '/f/', ['/w/mar.png'], '/w/mar.png').length, 3);
});

test('label_from_file_name', () => {
    assert.equal(F.label('/w/salar-de-noche.jpg'), 'Salar de noche');
    assert.equal(F.label('/w/v1.2 final.PNG'), 'V1.2 final');
    assert.equal(F.label('/w/.jpg'), '.jpg');
    assert.equal(F.label('/w/ñandú.webp'), 'Ñandú');
});

test('hue_groups', () => {
    const h = x => F.hueOf([[x, .1]]);
    assert.deepEqual([20, 70, 140, 205, 265, 320].map(h), [0, 1, 2, 3, 4, 5]);
    // El círculo da la vuelta: 359 está más cerca de 20 que de 320.
    assert.equal(h(359), 0);
    assert.equal(h(345), 5);
    assert.equal(F.hueOf([[200, .019]]), -1);
    for (const nada of [[], undefined, null]) assert.equal(F.hueOf(nada), -1);
    assert.deepEqual(plain(F.hues(all(), S)), [0, 3, 5]);
    assert.deepEqual(plain(F.hues(all(), {})), []);
});

test('filter_by_origin_and_color', () => {
    const f = (from, hue) => plain(F.filter(all(), from, hue, S)).map(e => e.path);
    assert.equal(f('todos', -1).length, 5);
    assert.deepEqual(f('incl', -1), ['/f/cordillera.jpg', '/f/salar.jpg']);
    assert.deepEqual(f('mios', -1), ['/w/mar.png', '/w/gris.png', '/w/rota.png']);
    assert.deepEqual(f('todos', 3), ['/w/mar.png']);
    assert.deepEqual(f('incl', 3), []);
});

test('step_and_random', () => {
    const l = all();
    assert.equal(F.step(l, '/f/salar.jpg', 1), '/w/mar.png');
    assert.equal(F.step(l, '/f/cordillera.jpg', -1), '/f/cordillera.jpg');
    assert.equal(F.step(l, '/f/salar.jpg', 99), '/w/rota.png');
    assert.equal(F.step([], '/f/salar.jpg', 1), '');
    assert.equal(F.other(l, '/f/cordillera.jpg', 0), '/f/salar.jpg');
    assert.equal(F.other(l, '/f/cordillera.jpg', .999), '/w/rota.png');
    assert.equal(F.other(l, '/f/cordillera.jpg', 1), '/w/rota.png');
    assert.equal(F.other(l.slice(0, 1), '/f/cordillera.jpg', .5), '');
});

test('choice_for_config', () => {
    const l = all();
    assert.deepEqual(plain(F.choice(l[1], 2)), { fondo: 1, fondoPropio: '', semilla: 2 });
    assert.deepEqual(plain(F.choice(l[2], 0)), { fondoPropio: '/w/mar.png', semilla: 0 });
});

test('strip_centers_without_gaps_at_the_ends', () => {
    // Pocos: entran todos y van en el medio.
    assert.equal(F.offset(1000, 3, 1, 50, 10, 400), (1000 - 520) / 2);
    // Muchos: el elegido en el medio, salvo cerca de las puntas.
    const x = k => F.offset(1000, 30, k, 50, 10, 400);
    assert.equal(x(0), 0);
    assert.equal(x(15), 300 - 15 * 60);
    assert.equal(x(29), 1000 - (29 * 60 + 400));
    for (let k = 1; k < 30; k++) assert.ok(x(k) <= x(k - 1));
});

test('grid_columns', () => {
    assert.equal(F.columns(1000, 176, 10), 5);
    assert.equal(F.columns(50, 176, 10), 1);
    assert.equal(F.columns(0, 176, 10), 1);
});
