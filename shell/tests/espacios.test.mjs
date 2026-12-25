import test from 'node:test';
import assert from 'node:assert/strict';
import { load, plain } from './run.mjs';

const E = load(new URL('../wallpapers/espacios.js', import.meta.url));
const NAMES = ['cordillera', 'salar', 'quebrada'];
const DIR = '/f/';
const HOME = '/home/ana';
const ws = (active, n = 3) => Array.from({ length: n }, (_, i) => ({ id: 'w' + (i + 1), index: i + 1, name: '', active: i + 1 === active, occupied: false }));

test('active_workspace_of_a_monitor_and_of_the_focused_one', () => {
    assert.equal(E.active({ output: 'DP-1', focused: true, workspaces: ws(2) }), 2);
    assert.equal(E.active({ output: 'DP-1', focused: true, workspaces: ws(0) }), 0);
    assert.equal(E.active(null), 0);
    const outputs = [{ output: 'HDMI-A-1', focused: false, workspaces: ws(3) }, { output: 'DP-1', focused: true, workspaces: ws(1) }];
    assert.equal(E.focused(outputs), 1);
    assert.equal(E.focused([{ output: 'DP-1', focused: false, workspaces: ws(1) }]), 0);
    assert.equal(E.focused([]), 0);
});

test('entries_are_included_names_or_paths', () => {
    assert.equal(E.entry('/f/salar.jpg', NAMES, DIR), 'salar');
    assert.equal(E.entry('/w/mar.png', NAMES, DIR), '/w/mar.png');
    assert.equal(E.path('salar', NAMES, DIR, HOME), '/f/salar.jpg');
    assert.equal(E.path('/w/mar.png', NAMES, DIR, HOME), '/w/mar.png');
    assert.equal(E.path('~/Fondos/a.jpg', NAMES, DIR, HOME), '/home/ana/Fondos/a.jpg');
    // Lo que se pone en la configuración para que sea el fondo de ahora.
    assert.deepEqual(plain(E.changes('salar', NAMES)), { fondo: 1, fondoPropio: '', semilla: 0 });
    assert.deepEqual(plain(E.changes('/w/mar.png', NAMES)), { fondoPropio: '/w/mar.png', semilla: 0 });
});

test('each_workspace_shows_its_own_when_turned_on', () => {
    const c = { porEspacio: 'si', fondosEspacio: { 1: 'salar', 2: '/w/mar.png' } };
    const de = n => E.wallOf(c, n, '/f/cordillera.jpg', NAMES, DIR, HOME);
    assert.equal(de(1), '/f/salar.jpg');
    assert.equal(de(2), '/w/mar.png');
    // Sin uno propio, o sin saber el espacio, el de siempre.
    assert.equal(de(3), '/f/cordillera.jpg');
    assert.equal(de(0), '/f/cordillera.jpg');
    // Apagado, todos el mismo.
    assert.equal(E.wallOf({ ...c, porEspacio: 'no' }, 2, '/f/cordillera.jpg', NAMES, DIR, HOME), '/f/cordillera.jpg');
});

test('assign_gives_a_wallpaper_to_one_workspace', () => {
    const map = { 1: 'salar' };
    assert.deepEqual(plain(E.assign(map, 3, '/w/mar.png')), { 1: 'salar', 3: '/w/mar.png' });
    assert.deepEqual(plain(E.assign(map, 1, 'quebrada')), { 1: 'quebrada' });
    // No toca el de antes.
    assert.deepEqual(map, { 1: 'salar' });
});

test('turning_on_fills_the_workspaces_starting_from_the_current_one', () => {
    const pool = ['/f/cordillera.jpg', '/f/salar.jpg', '/f/quebrada.jpg', '/w/mar.png'];
    // Estás en el 2 con salar: el 2 lo conserva y los demás siguen la lista desde ahí.
    assert.deepEqual(plain(E.turnOn({}, pool, '/f/salar.jpg', 2, 5, NAMES, DIR)),
        { 1: 'cordillera', 2: 'salar', 3: 'quebrada', 4: '/w/mar.png', 5: 'cordillera' });
    // Lo que ya tenían se conserva; el actual queda con el de ahora.
    assert.deepEqual(plain(E.turnOn({ 1: '/w/mar.png', 2: 'quebrada' }, pool, '/f/salar.jpg', 2, 3, NAMES, DIR)),
        { 1: '/w/mar.png', 2: 'salar', 3: 'quebrada' });
    // Sin saber el espacio, el de ahora va al 1; uno que no está en la lista también.
    assert.deepEqual(plain(E.turnOn({}, pool, '/otra/x.png', 0, 2, NAMES, DIR)), { 1: '/otra/x.png', 2: 'salar' });
});

test('spaces_of_a_wallpaper', () => {
    const map = { 1: 'salar', 2: '/w/mar.png', 3: 'salar', 7: 'salar' };
    // Solo los de la barra (1 a `n`), en orden.
    assert.deepEqual(plain(E.spacesOf(map, '/f/salar.jpg', 5, NAMES, DIR, HOME)), [1, 3]);
    assert.deepEqual(plain(E.spacesOf(map, '/w/mar.png', 5, NAMES, DIR, HOME)), [2]);
    assert.deepEqual(plain(E.spacesOf(map, '/f/quebrada.jpg', 5, NAMES, DIR, HOME)), []);
});
