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

test('animated_wallpapers_by_extension', () => {
    assert.deepEqual(plain(F.ANIMATED), ['mp4', 'webm', 'mkv', 'gif']);
    for (const p of ['/a/mar.mp4', '/a/b.WebM', '/a/c.mkv', '/a/d.GIF'])
        assert.ok(F.animated(p), p);
    for (const p of ['/a/mar.png', '/a/b.jpg', '/a/mp4', '/a/c.avi', ''])
        assert.ok(!F.animated(p), p);
    assert.ok(F.isGif('/a/d.Gif'));
    assert.ok(!F.isGif('/a/d.mp4'));
});

test('thumb_path_is_the_one_the_core_makes', () => {
    // FNV-1a de 64 bits de la ruta en UTF-8, como `fnv64` del núcleo.
    const fnv = s => {
        let h = 0xcbf29ce484222325n;
        for (const b of Buffer.from(s, 'utf8'))
            h = ((h ^ BigInt(b)) * 0x100000001b3n) & 0xffffffffffffffffn;
        return h.toString(16).padStart(16, '0');
    };
    assert.equal(F.fnv64(''), 'cbf29ce484222325');
    assert.equal(F.fnv64('a'), 'af63dc4c8601ec8c');
    const p = '/home/ana/Imágenes/Wallpapers/mar #1.mp4';
    assert.equal(F.fnv64(p), 'a30c352aba59a9c5');
    for (const s of ['/x/🌊 olas.webm', '/fondos/ñandú.gif', 'z'.repeat(300)])
        assert.equal(F.fnv64(s), fnv(s), s);
    assert.equal(F.thumbOf('/home/ana', p), '/home/ana/.cache/smooty/thumbs/a30c352aba59a9c5.png');
});

test('still_of_a_wallpaper', () => {
    const thumbs = { '/w/mar.mp4': '/t/1.png', '/w/gato.gif': '/t/2.png' };
    assert.equal(F.stillOf('/w/a.png', thumbs), '/w/a.png');
    assert.equal(F.stillOf('/w/mar.mp4', thumbs), '/t/1.png');
    assert.equal(F.stillOf('/w/gato.gif', thumbs), '/t/2.png');
    // Sin miniatura: un GIF se ve en su primer cuadro; un video, nada (la shell muestra un ícono).
    assert.equal(F.stillOf('/w/perro.gif', thumbs), '/w/perro.gif');
    assert.equal(F.stillOf('/w/lluvia.webm', thumbs), '');
    assert.equal(F.stillOf('/w/lluvia.webm', undefined), '');
});

test('when_an_animated_wallpaper_moves', () => {
    assert.deepEqual(plain(F.PAUSA), [['completa', 'Con ventanas en pantalla completa'], ['ventana', 'Siempre que haya una ventana'], ['nunca', 'Nunca']]);
    // (animado, movimiento reducido, pausa, hay ventanas, hay una en pantalla completa)
    assert.equal(F.motion(false, false, 'nunca', false, false), 'fijo');
    assert.equal(F.motion(true, true, 'nunca', false, false), 'calma');
    assert.equal(F.motion(true, false, 'completa', true, true), 'fs');
    assert.equal(F.motion(true, false, 'completa', true, false), 'play');
    assert.equal(F.motion(true, false, 'ventana', true, false), 'win');
    assert.equal(F.motion(true, false, 'ventana', true, true), 'win');
    assert.equal(F.motion(true, false, 'ventana', false, false), 'play');
    assert.equal(F.motion(true, false, 'nunca', true, true), 'play');
});

test('wallpapers_made_by_the_ai', () => {
    // Los guarda el núcleo como `ia-<fecha>-<hora>-<n>.png` en la carpeta de fondos.
    assert.ok(F.byAi('/w/ia-20261225-101500-1.png'));
    assert.ok(F.byAi('/w/ia-20261225-101500-12.png'));
    for (const p of ['/w/ia-foto.png', '/w/mia-20261225-101500-1.png', '/w/ia-20261225-101500-1.jpg', '/ia-20261225-101500-1.png/x.png', '/w/ia-2026122-101500-1.png'])
        assert.ok(!F.byAi(p), p);
});
