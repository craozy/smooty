import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { load, plain } from './run.mjs';

const R = load(new URL('../core/rotacion.js', import.meta.url));
const I = load(new URL('../i18n/i18n.js', import.meta.url));
const en = (text, ...args) => I.tr('en', text, args);

const MIN = 60000;
const files = ['/f/a.jpg', '/f/b.jpg', '/f/c.jpg', '/f/d.jpg'];
// Un azar que se repite: siempre lo mismo para la misma secuencia de llamadas.
const seeded = seed => () => {
    seed = (seed * 16807) % 2147483647;
    return (seed - 1) / 2147483646;
};

test('options_like_the_prototype', () => {
    assert.deepEqual(plain(R.CADA), [['15', '15 min'], ['30', '30 min'], ['60', '1 h'], ['180', '3 h'], ['dia', 'Una vez por día']]);
    assert.deepEqual(plain(R.ORDEN), [['azar', 'Al azar'], ['orden', 'En orden']]);
});

test('shuffle_bag_shows_all_before_repeating_and_never_the_current', () => {
    for (let s = 1; s < 30; s++) {
        const rand = seeded(s);
        let current = '/f/a.jpg', bag = [];
        const seen = [];
        for (let i = 0; i < 3; i++) {
            const r = R.next(files, current, 'azar', bag, rand);
            assert.notEqual(r.path, current);
            seen.push(r.path);
            current = r.path;
            bag = plain(r.bag);
        }
        // Los otros tres, sin repetir.
        assert.deepEqual([...seen].sort(), ['/f/b.jpg', '/f/c.jpg', '/f/d.jpg']);
        // Con el mazo vacío se arma otro, sin el actual.
        const r = R.next(files, current, 'azar', bag, rand);
        assert.notEqual(r.path, current);
        assert.ok(files.includes(r.path));
        assert.equal(r.bag.length, 2);
    }
});

test('shuffle_bag_drops_the_current_and_what_left_the_folder', () => {
    // Lo elegido a mano (ahora el actual) sale del mazo, y lo que ya no está en la carpeta también.
    const r = R.next(files, '/f/c.jpg', 'azar', ['/f/c.jpg', '/f/z.jpg', '/f/b.jpg'], Math.random);
    assert.equal(r.path, '/f/b.jpg');
    assert.deepEqual(plain(r.bag), []);
    assert.deepEqual(plain(R.without(['/f/a.jpg', '/f/b.jpg'], '/f/a.jpg')), ['/f/b.jpg']);
});

test('shuffle_uses_the_random_number', () => {
    const a = plain(R.shuffle(files, seeded(3)));
    const b = plain(R.shuffle(files, seeded(3)));
    assert.deepEqual(a, b);
    assert.deepEqual([...a].sort(), files);
    assert.deepEqual(plain(R.shuffle(files, () => 0)), ['/f/b.jpg', '/f/c.jpg', '/f/d.jpg', '/f/a.jpg']);
});

test('in_order_goes_to_the_next_and_wraps', () => {
    assert.equal(R.next(files, '/f/a.jpg', 'orden', [], Math.random).path, '/f/b.jpg');
    assert.equal(R.next(files, '/f/d.jpg', 'orden', [], Math.random).path, '/f/a.jpg');
    // Uno que no es de la carpeta (un incluido): empieza por el primero.
    assert.equal(R.next(files, '/smooty/salar.jpg', 'orden', [], Math.random).path, '/f/a.jpg');
});

test('fewer_than_two_does_nothing', () => {
    for (const orden of ['azar', 'orden']) {
        assert.equal(R.next([], '/f/a.jpg', orden, [], Math.random).path, '');
        assert.equal(R.next(['/f/a.jpg'], '/f/a.jpg', orden, [], Math.random).path, '');
    }
    // Aunque el que está puesto no sea de la carpeta.
    assert.equal(R.next(['/f/a.jpg'], '/smooty/salar.jpg', 'azar', [], Math.random).path, '');
});

test('due_time_per_cada', () => {
    const t = 1_000_000;
    for (const [cada, min] of [['15', 15], ['30', 30], ['60', 60], ['180', 180], ['dia', 1440]])
        assert.equal(R.dueAt({ cada, rotado: t }), t + min * MIN, cada);
});

test('turning_on_off_and_changing_cada_restart_the_count', () => {
    assert.deepEqual(plain(R.toggle({ rotar: 'no' }, 42)), { rotar: 'si', rotado: 42 });
    assert.deepEqual(plain(R.toggle({ rotar: 'si' }, 43)), { rotar: 'no', rotado: 43 });
    assert.deepEqual(plain(R.every('15', 44)), { cada: '15', rotado: 44 });
});

test('status_texts', () => {
    const t0 = new Date(2026, 11, 25, 9, 0).getTime();
    const c = (cambios) => Object.assign({ rotar: 'si', cada: '60', rotado: t0, formato: '24' }, cambios);
    assert.equal(R.status(c({ rotar: 'no' }), t0, 4, false), 'Apagada.');
    assert.equal(R.status(c({}), t0, 1, false), 'Hacen falta al menos dos fondos en tu carpeta.');
    assert.equal(R.status(c({}), t0 + 18 * MIN, 4, false), 'Próximo cambio en 42 min.');
    assert.equal(R.status(c({}), t0 + 18 * MIN + 1, 4, false), 'Próximo cambio en 42 min.');
    assert.equal(R.status(c({ cada: '180' }), t0 + 50 * MIN, 4, false), 'Próximo cambio en 2 h 10 min.');
    assert.equal(R.status(c({ cada: '180' }), t0, 4, false), 'Próximo cambio en 3 h.');
    // Ya tocaba: nunca "0 min".
    assert.equal(R.status(c({ cada: '15' }), t0 + 15 * MIN, 4, false), 'Próximo cambio en 1 min.');
    assert.equal(R.status(c({}), t0 + 61 * MIN, 4, true), 'Toca cambiar: cambia apenas desbloquees.');
    assert.equal(R.status(c({ cada: 'dia' }), t0 + 3 * MIN, 4, false), 'Próximo cambio mañana a las 09:00.');
    assert.equal(R.status(c({ cada: 'dia', formato: '12', rotado: t0 + 12 * 60 * MIN }), t0 + 13 * 60 * MIN, 4, false), 'Próximo cambio mañana a las 09:00 p. m.');
    // Del día anterior: hoy.
    assert.equal(R.status(c({ cada: 'dia', rotado: t0 - 10 * 60 * MIN }), t0, 4, false), 'Próximo cambio hoy a las 23:00.');
    assert.equal(R.status(c({}), t0 + 18 * MIN, 4, false, en), 'Next change in 42 min.');
    assert.equal(R.status(c({ cada: 'dia' }), t0, 4, false, en), 'Next change tomorrow at 09:00.');
});

test('chip_and_note_texts', () => {
    assert.equal(R.chip({ rotar: 'no', cada: '15' }), 'Rotación');
    assert.equal(R.chip({ rotar: 'si', cada: '15' }), 'Cada 15 min');
    assert.equal(R.chip({ rotar: 'si', cada: '60' }), 'Cada 1 h');
    assert.equal(R.chip({ rotar: 'si', cada: 'dia' }), 'Una vez por día');
    assert.equal(R.chip({ rotar: 'si', cada: '180' }, en), 'Every 3 h');
    const fin = ' Los que bajes de Wallhaven se suman solos. Mientras la pantalla está bloqueada no cambia, y elegir uno a mano reinicia la cuenta.';
    assert.equal(R.note(5), 'Usa tus 5 fondos.' + fin);
    assert.equal(R.note(5, en), 'It uses your 5 wallpapers. ' + en(fin.slice(1)));
    assert.equal(R.note(1), fin.slice(1));
});

test('pool_has_the_included_ones_then_the_folder', () => {
    // Como en Mis fondos: primero los incluidos en Smooty, después los de la carpeta, sin repetir.
    assert.deepEqual(plain(R.pool(['cordillera', 'salar'], '/s/', ['/f/a.jpg', '/s/salar.jpg', '/f/b.jpg'])),
        ['/s/cordillera.jpg', '/s/salar.jpg', '/f/a.jpg', '/f/b.jpg']);
    // Con la carpeta vacía igual hay de dónde elegir.
    assert.equal(R.pool(['cordillera', 'salar'], '/s/', []).length, 2);
    // En orden, del último de la carpeta vuelve al primero incluido.
    const all = R.pool(['cordillera', 'salar'], '/s/', ['/f/a.jpg']);
    assert.equal(R.next(all, '/f/a.jpg', 'orden', [], Math.random).path, '/s/cordillera.jpg');
    assert.equal(R.next(all, '/s/salar.jpg', 'orden', [], Math.random).path, '/f/a.jpg');
});

test('changes_to_put_a_wallpaper', () => {
    const names = ['cordillera', 'salar'];
    assert.deepEqual(plain(R.changes('/s/salar.jpg', names, '/s/', 7)), { fondo: 1, fondoPropio: '', semilla: 0, rotado: 7 });
    assert.deepEqual(plain(R.changes('/f/a.jpg', names, '/s/', 8)), { fondoPropio: '/f/a.jpg', semilla: 0, rotado: 8 });
});

test('due_while_locked', () => {
    const c = { rotar: 'si', cada: '15', rotado: 1000 };
    assert.equal(R.dueNow(c, 1000 + 15 * MIN, 4), true);
    assert.equal(R.dueNow(c, 1000 + 15 * MIN - 1, 4), false);
    assert.equal(R.dueNow(Object.assign({}, c, { rotar: 'no' }), 1000 + 20 * MIN, 4), false);
    assert.equal(R.dueNow(c, 1000 + 20 * MIN, 1), false);
});

test('new_wallpapers_join_the_bag_at_random_places', () => {
    const viejos = ['/f/a.jpg', '/f/b.jpg', '/f/c.jpg'];
    const nuevos = ['/f/n.jpg', ...viejos, '/f/m.jpg'];
    // Con el mazo vacío no hace falta: se rearma con todos.
    assert.deepEqual(plain(R.grow([], viejos, nuevos, Math.random)), []);
    assert.deepEqual(plain(R.grow(['/f/b.jpg', '/f/c.jpg'], viejos, nuevos, () => 0)), ['/f/m.jpg', '/f/n.jpg', '/f/b.jpg', '/f/c.jpg']);
    assert.deepEqual(plain(R.grow(['/f/b.jpg', '/f/c.jpg'], viejos, nuevos, () => .999)), ['/f/b.jpg', '/f/c.jpg', '/f/n.jpg', '/f/m.jpg']);
    for (let s = 1; s < 20; s++) {
        const r = plain(R.grow(['/f/b.jpg', '/f/c.jpg'], viejos, nuevos, seeded(s)));
        assert.deepEqual([...r].sort(), ['/f/b.jpg', '/f/c.jpg', '/f/m.jpg', '/f/n.jpg']);
        // Los que ya estaban siguen en su orden.
        assert.ok(r.indexOf('/f/b.jpg') < r.indexOf('/f/c.jpg'));
    }
    // Lo que ya estaba en el mazo no se repite.
    assert.deepEqual(plain(R.grow(['/f/n.jpg'], viejos, nuevos, () => .999)), ['/f/n.jpg', '/f/m.jpg']);
});

test('count_waits_for_the_folder', () => {
    assert.equal(R.count(['cordillera', 'salar'], '/s/', { dir: '', files: [] }), 0);
    assert.equal(R.count(['cordillera', 'salar'], '/s/', { dir: '/f', files: ['/f/a.jpg'] }), 3);
});

test('rotacion_js_does_not_use_the_bar', () => {
    const src = readFileSync(new URL('../core/rotacion.js', import.meta.url), 'utf8');
    assert.doesNotMatch(src, /bar\.js/);
});
