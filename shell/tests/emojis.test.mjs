import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, statSync } from 'node:fs';
import { load, plain } from './run.mjs';

const at = path => new URL('../' + path, import.meta.url);
const E = load(at('panels/emojis.js'));
const texto = readFileSync(at('data/emojis.json'), 'utf8');
const D = E.leer(texto);
const es = (cat, q, lang, rec, tono) => plain(E.lista(D, cat, q, lang || 'es', rec || [], tono || 0, s => s));
const deEmoji = e => D.items.find(x => x.e === e);

test('data_is_complete_and_small', () => {
    const d = JSON.parse(texto);
    assert.ok(statSync(at('data/emojis.json')).size < 400 * 1024);
    // Las categorías de los datos son las del medio del selector.
    assert.deepEqual(d.cats, plain(E.CATS).map(c => c[0]).filter(c => c !== 'rec' && c !== 'kao'));
    assert.ok(d.e.length > 1800, String(d.e.length));
    for (const k of ['es', 'en', 'pt'])
        assert.equal(d[k].length, d.e.length, k);
    assert.equal(d.c.length, d.e.length);
    assert.equal(d.t.length, d.e.length);
    assert.match(d.c, /^[0-8]+$/);
    assert.match(d.t, /^[012]+$/);
    // Sin repetir y sin tonos sueltos: el tono lo pone la shell.
    assert.equal(new Set(d.e).size, d.e.length);
    assert.ok(d.e.every(e => e && !/[\u{1F3FB}-\u{1F3FF}]/u.test(e)));
    // Cada categoría tiene emojis, en el orden de Unicode.
    for (let i = 0; i < d.cats.length; i++)
        assert.ok(d.c.includes(String(i)), d.cats[i]);
    assert.ok(d.e.indexOf('😀') < d.e.indexOf('😂'));
    assert.equal(deEmoji('😀').c, 'caras');
    assert.equal(deEmoji('❤️').c, 'cor');
    assert.equal(deEmoji('👍').c, 'gestos');
    assert.equal(deEmoji('🐶').c, 'ani');
    assert.equal(deEmoji('🧉').c, 'com');
    assert.equal(deEmoji('🚌').c, 'via');
    assert.equal(deEmoji('💡').c, 'obj');
    assert.equal(deEmoji('✅').c, 'sim');
    assert.equal(deEmoji('🇦🇷').c, 'ban');
});

test('names_in_three_languages', () => {
    const x = deEmoji('👍');
    assert.equal(E.nombre(x, 'es'), 'Pulgar hacia arriba');
    assert.equal(E.nombre(x, 'en'), 'Thumbs up');
    assert.equal(E.nombre(x, 'pt'), 'Polegar para cima');
    assert.equal(E.nombre(deEmoji('🇦🇷'), 'es'), 'Bandera: Argentina');
    // Un idioma que no está: en castellano.
    assert.equal(E.nombre(x, 'de'), 'Pulgar hacia arriba');
});

test('skin_tones', () => {
    assert.equal(E.conTono('👍', 1, 3), '👍🏽');
    // Sin FE0F delante del tono.
    assert.equal(E.conTono('☝️', 1, 1), '☝🏻');
    // En las secuencias con ZWJ, en la persona: el resto queda igual.
    assert.equal(E.conTono('🧑‍💻', 1, 5), '🧑🏿‍💻');
    assert.equal(E.conTono('🏃‍♀️‍➡️', 1, 2), '🏃🏼‍♀️‍➡️');
    assert.equal(E.conTono('🧑‍🤝‍🧑', 2, 4), '🧑🏾‍🤝‍🧑🏾');
    assert.equal(E.conTono('👩‍❤️‍👨', 2, 2), '👩🏼‍❤️‍👨🏼');
    // Sin tono, o uno que no lleva.
    assert.equal(E.conTono('👍', 1, 0), '👍');
    assert.equal(E.conTono('😀', 0, 3), '😀');
    assert.equal(E.conTono('👍', 1, 9), '👍');
    // Lo que dicen los datos.
    assert.equal(deEmoji('👍').t, 1);
    assert.equal(deEmoji('🧑‍🤝‍🧑').t, 2);
    assert.equal(deEmoji('😀').t, 0);
    assert.equal(deEmoji('👋').t, 1);
    // Con tono, la grilla de gestos lo muestra.
    const g = es('gestos', '', 'es', [], 3);
    assert.ok(g.some(x => x.e === '👍🏽'));
    assert.ok(!g.some(x => x.e === '👍'));
    assert.equal(E.clave('👍🏽'), E.clave('👍'));
    assert.equal(E.clave('❤️'), '❤');
});

test('search_in_spanish_and_in_the_shell_language', () => {
    const primero = (q, lang) => es('caras', q, lang)[0];
    assert.equal(primero('pulgar arriba').e, '👍');
    // Sin tildes ni mayúsculas, y con las palabras de Latinoamérica.
    assert.ok(es('', 'CORAZON').some(x => x.e === '❤️'));
    assert.ok(es('', 'frutilla').some(x => x.e === '🍓'));
    assert.ok(es('', 'palta').some(x => x.e === '🥑'));
    assert.ok(es('', 'mate').some(x => x.e === '🧉'));
    assert.ok(es('', 'bandera argentina').some(x => x.e === '🇦🇷'));
    // En inglés también se encuentra en castellano.
    assert.ok(es('', 'heart', 'en').some(x => x.e === '❤️'));
    assert.ok(es('', 'corazón', 'en').some(x => x.e === '❤️'));
    assert.equal(es('', 'heart', 'es').some(x => x.e === '❤️'), false);
    assert.ok(es('', 'coração', 'pt').some(x => x.e === '❤️'));
    // Los nombres van en el idioma de la shell.
    assert.equal(es('', 'pulgar arriba', 'en')[0].n, 'Thumbs up');
    // Primero los que empiezan con lo buscado.
    assert.match(es('', 'fuego')[0].n, /^Fuego/);
    // Los kaomoji también.
    const k = es('', 'mesa');
    assert.ok(k.some(x => x.kao && x.e === '(╯°□°)╯︵ ┻━┻'));
    assert.deepEqual(es('', 'zzzqqq'), []);
});

test('recents_and_categories', () => {
    const r = es('rec', '', 'es', ['👍🏽', '(－‸ლ)', '🫠x']);
    assert.deepEqual(r.map(x => x.e), ['👍🏽', '(－‸ლ)', '🫠x']);
    assert.equal(r[0].n, 'Pulgar hacia arriba');
    assert.equal(r[1].kao, true);
    assert.equal(r[1].n, 'Me tapo la cara');
    assert.equal(r[2].n, 'Reciente');
    assert.equal(es('kao').length, E.KAO.length);
    assert.ok(es('kao').every(x => x.kao));
    assert.equal(E.otraCat('rec', 1), 'caras');
    assert.equal(E.otraCat('rec', -1), 'kao');
    assert.equal(E.otraCat('kao', 1), 'rec');
    // Sin datos (todavía no se leyeron), solo los recientes y los kaomoji.
    assert.equal(plain(E.lista(null, 'caras', '', 'es', [], 0)).length, 0);
    assert.equal(plain(E.lista(null, 'kao', '', 'es', [], 0)).length, E.KAO.length);
    assert.equal(E.leer('{roto'), null);
    assert.equal(E.leer('{"e":[]}'), null);
});

test('recents_are_kept_short', () => {
    assert.deepEqual(plain(E.sumarReciente(['a', 'b', 'c'], 'b')), ['b', 'a', 'c']);
    const muchos = Array.from({ length: 30 }, (_, i) => 'x' + i);
    assert.equal(E.sumarReciente(muchos, 'y').length, 24);
    assert.deepEqual(plain(E.limpiarRecientes(['a', 'a', 3, '', 'x'.repeat(40), 'b'])), ['a', 'b']);
    assert.deepEqual(plain(E.limpiarRecientes(null)), []);
    assert.deepEqual(plain(E.leerRecientes(E.guardar(['😀', '👍🏽']))), ['😀', '👍🏽']);
    // Sin archivo o roto, los de fábrica; vacío a propósito, vacío.
    assert.deepEqual(plain(E.leerRecientes('')), plain(E.DE_FABRICA));
    assert.deepEqual(plain(E.leerRecientes('{"recientes":[]}')), []);
});

test('grid_rows_and_moving_up_and_down', () => {
    const L = [...Array(10).fill({ kao: false }), { kao: true }, { kao: true }, { kao: true }, { kao: false }];
    const rows = plain(E.filas(L));
    assert.deepEqual(rows, [[0, 1, 2, 3, 4, 5, 6, 7], [8, 9, 10], [11, 12], [13]]);
    // De la columna 1 de la primera fila a la misma columna de la segunda.
    assert.equal(E.vertical(L, rows, 1, 1), 9);
    // De la derecha de la fila al kaomoji que está abajo.
    assert.equal(E.vertical(L, rows, 6, 1), 10);
    // A la misma distancia de dos, el de la izquierda.
    assert.equal(E.vertical(L, rows, 10, 1), 11);
    assert.equal(E.vertical(L, rows, 12, -1), 10);
    assert.equal(E.vertical(L, rows, 11, 1), 13);
    assert.equal(E.vertical(L, rows, 13, -1), 11);
    // En los bordes se queda.
    assert.equal(E.vertical(L, rows, 3, -1), 3);
    assert.equal(E.vertical(L, rows, 13, 1), 13);
    assert.deepEqual(plain(E.filas([])), []);
});

// En memoria, solo el castellano y el idioma de la shell (el archivo trae los tres).
test('only_spanish_and_the_shell_language_are_kept', () => {
    const en = E.leer(texto, 'en');
    const x = en.items.find(i => i.e === '👍');
    assert.deepEqual(Object.keys(x.n).sort(), ['en', 'es']);
    assert.deepEqual(Object.keys(x.k).sort(), ['en', 'es']);
    assert.equal(E.nombre(x, 'en'), 'Thumbs up');
    const soloEs = E.leer(texto, 'es');
    assert.deepEqual(Object.keys(soloEs.items[0].n), ['es']);
    // En portugués con los datos del inglés: en castellano.
    assert.equal(E.nombre(x, 'pt'), 'Pulgar hacia arriba');
});
