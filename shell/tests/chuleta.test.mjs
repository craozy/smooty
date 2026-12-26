import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { load, plain } from './run.mjs';

const H = load(new URL('../panels/chuleta.js', import.meta.url));
const K = load(new URL('../settings/keys.js', import.meta.url));
const html = readFileSync(new URL('../../docs/prototipo/smooty.html', import.meta.url), 'utf8');
const binds = readFileSync(new URL('../../core/src/config/binds.rs', import.meta.url), 'utf8');

const row = (id, label, keys, extra) => ({ id, label, group: 'shell', keys, mods_only: false, ...extra });
const ROWS = [
    row('alttab', 'Cambiar de ventana', 'Alt + Tab', { group: 'ventanas' }),
    row('cerrar', 'Cerrar la ventana', 'Super + Q', { group: 'ventanas' }),
    row('foco', 'Mover el foco', 'Super', { group: 'ventanas', mods_only: true }),
    row('espacio', 'Ir a un espacio', 'Super', { group: 'espacios', mods_only: true }),
    row('run', 'Launcher', 'Super + Espacio'),
    row('area', 'Capturar área', 'Super + Mayús + S'),
    row('bloquear', 'Bloquear', 'Super + L'),
    row('dictado', 'Dictado', 'Super + H'),
    row('nuevo', 'Algo nuevo', 'Super + J')
];

test('groups_are_the_prototype_ones', () => {
    const KG = new Function(`return ${html.match(/^const KG=(\[.*?\]);/m)[1]}`)();
    assert.deepEqual(plain(H.GROUPS).map(g => [g[0], g[1]]), KG.map(g => [g[0], g[1]]));
    // Y lo que no está en ninguno va a Otros, como `kyG`.
    assert.deepEqual(plain(H.OTHERS), ['Otros', 'more_horiz']);
});

test('every_action_of_the_core_has_a_group', () => {
    const ids = [...binds.matchAll(/^ {4}(?:action|mods_only)\(\s*"(\w+)"/gm)].map(m => m[1]);
    assert.ok(ids.length > 15, String(ids.length));
    // Más los nuevos de la tanda 4.
    for (const id of [...ids, 'alttab', 'cerrar', 'completa', 'foco', 'emojis', 'atajos', 'juego'])
        assert.ok(plain(H.GROUPS).some(g => g[2].includes(id)), id);
    const all = plain(H.GROUPS).flatMap(g => g[2]);
    assert.equal(new Set(all).size, all.length);
});

test('sheet_groups_the_rows_in_order', () => {
    const s = plain(H.sheet(ROWS, '', null));
    assert.deepEqual(s.map(g => g.title), ['Ventanas', 'Escritorios', 'Apps', 'Capturas', 'Sistema', 'Inteligencia artificial', 'Otros']);
    assert.deepEqual(s.map(g => g.items.map(i => i.id)), [['alttab', 'cerrar', 'foco'], ['espacio'], ['run'], ['area'], ['bloquear'], ['dictado'], ['nuevo']]);
    // Las teclas, como en Ajustes → Atajos, de a una.
    assert.deepEqual(s[0].items[0].keys, ['Alt', 'Tab']);
    assert.deepEqual(s[0].items[2].keys, ['Super', 'flechas']);
    assert.deepEqual(s[1].items[0].keys, ['Super', '1…9']);
    assert.equal(s[0].items[0].dupe, '');
});

test('empty_groups_do_not_show', () => {
    assert.deepEqual(plain(H.sheet([ROWS[4]], '', null)).map(g => g.title), ['Apps']);
    assert.deepEqual(plain(H.sheet([], '', null)), []);
});

test('search_by_name_keys_or_group_without_accents', () => {
    const ids = q => plain(H.sheet(ROWS, q, null)).flatMap(g => g.items.map(i => i.id));
    assert.deepEqual(ids('captura'), ['area']);
    assert.deepEqual(ids('  AREA '), ['area']);
    assert.deepEqual(ids('super + l'), ['bloquear']);
    assert.deepEqual(ids('escritorios'), ['espacio']);
    assert.deepEqual(ids('nada de nada'), []);
    // Con el idioma de la shell: se busca en lo que se ve.
    const t = s => ({ 'Capturas': 'Screenshots', 'Capturar área': 'Capture area' })[s] || s;
    assert.deepEqual(plain(H.sheet(ROWS, 'screenshots', t)).flatMap(g => g.items.map(i => i.id)), ['area']);
    assert.equal(plain(H.sheet(ROWS, 'screenshots', t))[0].title, 'Screenshots');
});

test('marks_rows_that_share_a_combination', () => {
    const rows = [...ROWS, row('otro', 'Otro', 'Super + Q')];
    const s = plain(H.sheet(rows, '', null));
    const all = s.flatMap(g => g.items);
    assert.equal(all.find(i => i.id === 'cerrar').dupe, 'Otro');
    assert.equal(all.find(i => i.id === 'otro').dupe, 'Cerrar la ventana');
    assert.equal(all.find(i => i.id === 'run').dupe, '');
    // Las de solo modificadores chocan con cada flecha.
    const s2 = plain(H.sheet([...ROWS, row('x', 'X', 'Super + ←')], '', null)).flatMap(g => g.items);
    assert.equal(s2.find(i => i.id === 'foco').dupe, 'X');
    assert.deepEqual(plain(K.dupes(K.current(rows, {}))), { cerrar: 'Otro', otro: 'Cerrar la ventana' });
});

test('notes_per_session', () => {
    // Como `KN` del prototipo, pero con lo que de verdad escribe Smooty: en Niri, ← y → pasan de
    // columna (no de escritorio) y en MangoWC no hay un atajo para sumar etiquetas.
    assert.deepEqual(Object.keys(plain(H.NOTES)).sort(), ['hyprland', 'mango', 'niri', 'sway']);
    // Desde Hyprland 0.57 es hyprland.lua: sin nombrar el archivo.
    assert.match(H.note('hyprland'), /^En Hyprland Smooty guarda estos atajos en la configuración de Hyprland:/);
    assert.match(H.note('sway'), /^En Sway Smooty los escribe en el config de Sway/);
    assert.match(H.note('niri'), /^En Niri los escritorios van uno debajo del otro/);
    assert.match(H.note('mango'), /^En MangoWC los escritorios son etiquetas/);
    assert.equal(H.note('otro'), '');
    assert.equal(H.note(''), '');
    assert.equal(H.note('toString'), '');
});

test('columns_balance_the_groups', () => {
    const g = n => ({ items: Array(n).fill(0) });
    // En orden, como las columnas de CSS: se llenan una después de otra, lo más parejas posible
    // (cada grupo cuenta sus filas y el título).
    assert.deepEqual(plain(H.columns([g(4), g(3), g(6), g(1), g(3)], 3)), [[0, 1], [2, 3], [4]]);
    assert.deepEqual(plain(H.columns([g(4), g(3)], 1)), [[0, 1]]);
    assert.deepEqual(plain(H.columns([g(2)], 3)), [[0], [], []]);
});

test('how_many_columns_fit', () => {
    // `columns: 3 15rem` con 1.2rem entre columnas.
    assert.equal(H.count(60, 1), 3);
    assert.equal(H.count(31.2, 1), 2);
    assert.equal(H.count(31.1, 1), 1);
    assert.equal(H.count(10, 1), 1);
    assert.equal(H.count(600, 10), 3);
});

test('foot_says_how_to_open_and_close_it', () => {
    const text = rows => plain(H.foot(rows)).map(([k, s]) => k === 'k' ? `<kbd>${s}</kbd>` : s).join(' ');
    // Como el pie de `ksP`, con las combinaciones que de verdad tiene la chuleta.
    assert.equal(text([...ROWS, row('atajos', 'Chuleta de atajos', 'Super + /')]),
        '<kbd>Super</kbd> + <kbd>/</kbd> la abre desde cualquier lado · <kbd>Esc</kbd> la cierra');
    // Super + F1 llega con la fila (`also`, como la manda el núcleo).
    const chuleta = row('atajos', 'Chuleta de atajos', 'Super + /', { also: 'Super + F1' });
    assert.equal(text([...ROWS, chuleta]),
        '<kbd>Super</kbd> + <kbd>/</kbd> o <kbd>Super</kbd> + <kbd>F1</kbd> la abren desde cualquier lado · <kbd>Esc</kbd> la cierra');
    assert.match(html, /la abren desde cualquier lado · <kbd>Esc<\/kbd> la cierra/);
    // Como en el núcleo, nunca le gana a una fila: si alguna usa Super + F1 (también la misma), no va.
    assert.equal(text([...ROWS, chuleta, row('otro', 'Otro', 'Super + F1')]),
        '<kbd>Super</kbd> + <kbd>/</kbd> la abre desde cualquier lado · <kbd>Esc</kbd> la cierra');
    assert.equal(text([...ROWS, { ...chuleta, keys: 'Super + F1' }]),
        '<kbd>Super</kbd> + <kbd>F1</kbd> la abre desde cualquier lado · <kbd>Esc</kbd> la cierra');
    // Ni si la tapa una fila de solo modificadores.
    assert.equal(text([row('x', 'X', 'Super', { mods_only: true, group: 'espacios' }), { ...chuleta, also: 'Super + 1' }]),
        '<kbd>Super</kbd> + <kbd>/</kbd> la abre desde cualquier lado · <kbd>Esc</kbd> la cierra');
    // Sin la fila (un núcleo viejo), solo cómo se cierra.
    assert.equal(text(ROWS), '<kbd>Esc</kbd> la cierra');
});

test('foot_uses_the_rows_as_the_core_sends_them', () => {
    // Las acciones del evento `binds` pasan por `keys.js current`, que conserva `also`.
    const actions = [{ id: 'atajos', label: 'Chuleta de atajos', group: 'shell', keys: 'Super + /', mods_only: false, also: 'Super + F1' }];
    assert.deepEqual(plain(H.foot(K.current(actions, {}))).filter(t => t[0] === 'k').map(t => t[1]), ['Super', '/', 'Super', 'F1', 'Esc']);
    // El núcleo la escribe con esa regla y la manda así.
    assert.match(binds, /action\("atajos", "Chuleta de atajos", "shell", "Super \+ \/"\)\s*\.yields\(\)\s*\.also\("Super \+ F1"\)/);
});

test('texts_are_translated', () => {
    const I = load(new URL('../i18n/i18n.js', import.meta.url));
    const foot = [[row('atajos', 'Chuleta de atajos', 'Super + /')], [row('atajos', 'C', 'Super + /', { also: 'Super + F1' })]].flatMap(r => plain(H.foot(r)).filter(t => t[0] === 't').map(t => t[1]));
    const texts = [...plain(H.GROUPS).map(g => g[0]), H.OTHERS[0], ...Object.values(plain(H.NOTES)), ...foot, 'Chuleta de atajos'];
    for (const l of Object.keys(I.DICT))
        assert.deepEqual(texts.filter(s => /[a-záéíóúñ]/i.test(s) && !(s in I.DICT[l])), [], l);
});
