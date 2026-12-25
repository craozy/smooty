import test from 'node:test';
import assert from 'node:assert/strict';
import { load, plain } from './run.mjs';

const C = load(new URL('../panels/clip.js', import.meta.url));

const text = (id, t) => ({ id, kind: 'text', text: t, image: '', info: '' });
const look = item => plain(C.look(item));

test('look_kinds', () => {
    assert.deepEqual(look({ id: '1', kind: 'image', text: '', image: '/a.png', info: 'png 1920x1080' }),
        { icon: 'image', swatch: '', label: 'Imagen, 1920 × 1080', sub: 'Imagen' });
    // Un fijado solo trae el formato.
    assert.equal(look({ id: 'a.png', kind: 'image', text: '', image: '/a.png', info: 'png' }).label, 'Imagen');
    assert.deepEqual(look(text('2', '#D0BCff')), { icon: '', swatch: '#D0BCff', label: '#D0BCff', sub: 'Color' });
    for (const u of ['https://a.org/x?y=1', 'http://a', 'ftp://b/c'])
        assert.deepEqual(look(text('3', u)), { icon: 'link', swatch: '', label: u, sub: 'Enlace' });
    for (const t of ['hola', '#abc', '#d0bcffaa', 'ver https://a.org'])
        assert.deepEqual(look(text('4', t)), { icon: 'content_copy', swatch: '', label: t, sub: 'Texto' });
    // Se ve en una sola línea.
    assert.equal(look(text('5', ' uno\n\tdos ')).label, 'uno dos');
});

test('rows_pins_first_filter_and_cap', () => {
    const clip = {
        available: true,
        pins: [text('a.txt', 'fijo uno'), text('b.txt', 'un café')],
        items: Array.from({ length: 9 }, (_, i) => text(String(9 - i), 'entrada ' + i))
    };
    const rows = plain(C.rows(clip, ''));
    assert.equal(rows.length, 7);
    assert.deepEqual(rows.map(r => r.pinned), [true, true, false, false, false, false, false]);
    assert.deepEqual(rows.map(r => r.id), ['a.txt', 'b.txt', '9', '8', '7', '6', '5']);
    assert.deepEqual(rows[1], {
        id: 'b.txt', pinned: true, label: 'un café', sub: 'Texto', icon: 'content_copy', swatch: '', image: '',
        // Lo copiado tal cual, para las acciones con IA.
        kind: 'text', text: 'un café'
    });
    assert.deepEqual(plain(C.rows(clip, 'CAFE')).map(r => r.id), ['b.txt']);
    assert.equal(C.rows(clip, 'nada de esto').length, 0);
    assert.equal(C.rows(null, '').length, 0);
});

test('url_encodes', () => {
    assert.equal(C.url('/run/user/1000/smooty/clip/3.png'), 'file:///run/user/1000/smooty/clip/3.png');
    assert.equal(C.url('/home/p/mis cosas/#1?.png'), 'file:///home/p/mis%20cosas/%231%3F.png');
    assert.equal(C.url(''), '');
});
