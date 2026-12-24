import test from 'node:test';
import assert from 'node:assert/strict';
import { load, plain } from './run.mjs';

const N = load(new URL('../panels/notifs.js', import.meta.url));

const nota = (i, extra = {}) => ({
    key: `${i}:${i}`, app: 'Chat', icon: '', image: '', title: `t${i}`, body: `b${i}`,
    time: i, urgent: false, reply: false, transient: false, symbol: '', ...extra
});

test('make_maps_the_notification', () => {
    const n = { id: 7, appName: 'Chat', appIcon: 'chat', image: '/tmp/a.png', summary: 'Hola', body: 'Qué tal', urgent: true, hasInlineReply: true, transient: true };
    assert.deepEqual(plain(N.make(n, 1000, 3)), {
        key: '7:3', app: 'Chat', icon: 'chat', image: '/tmp/a.png', title: 'Hola', body: 'Qué tal',
        time: 1000, urgent: true, reply: true, transient: true, symbol: ''
    });
    assert.deepEqual(plain(N.make({ id: 1 }, 5, 0)), {
        key: '1:0', app: '', icon: '', image: '', title: '', body: '',
        time: 5, urgent: false, reply: false, transient: false, symbol: ''
    });
});

test('make_keeps_symbol', () => {
    // Los avisos propios traen un ícono de Material Symbols en vez de imagen.
    const nota = N.make({ id: 2, summary: 'Captura copiada', symbol: 'screenshot_region' }, 1, 0);
    assert.equal(nota.symbol, 'screenshot_region');
    assert.equal(nota.image, '');
});

test('add_caps_at_50', () => {
    let list = [];
    for (let i = 0; i < 300; i++) list = N.add(list, nota(i));
    assert.equal(N.MAX, 50);
    assert.equal(list.length, 50);
    assert.equal(list[0].title, 't299');
    assert.equal(list[49].title, 't250');
});

test('update_replaces_in_place', () => {
    const list = [nota(1), nota(2), nota(3)];
    const out = N.update(list, '2:2', { title: 'nuevo', body: 'cuerpo' });
    assert.deepEqual(plain(out.map(n => n.title)), ['t1', 'nuevo', 't3']);
    assert.equal(out[1].body, 'cuerpo');
    assert.equal(out[1].time, 2);
    assert.equal(list[1].title, 't2');
    assert.deepEqual(plain(N.update(list, 'no', { title: 'x' })), list);
});

test('remove_by_key', () => {
    const list = [nota(1), nota(2)];
    assert.deepEqual(plain(N.remove(list, '1:1')), [nota(2)]);
    assert.deepEqual(plain(N.remove(list, 'no')), list);
});

test('ago_steps', () => {
    const s = 1000, m = 60 * s, h = 60 * m, now = 1e12;
    const at = d => N.ago(now, now - d);
    assert.equal(at(30 * s), 'ahora');
    assert.equal(at(2 * m), 'hace 2 min');
    assert.equal(at(90 * m), 'hace 1 h');
    assert.equal(at(49 * h), 'hace 2 d');
    assert.equal(at(m), 'hace 1 min');
    assert.equal(at(h), 'hace 1 h');
    assert.equal(at(24 * h), 'hace 1 d');
});

test('should_toast_urgent_with_crit', () => {
    assert.equal(N.shouldToast(1, 1, true, false), true);
    assert.equal(N.shouldToast(1, 0, true, false), false);
    assert.equal(N.shouldToast(0, 1, false, true), false);
    assert.equal(N.shouldToast(0, 1, false, false), true);
});

test('serialize_skips_transient_and_reply', () => {
    const list = [nota(1, { transient: true }), nota(2, { reply: true }), nota(3, { image: 'image://qsimage/4/1' })];
    const out = JSON.parse(N.serialize(list));
    assert.deepEqual(out.map(n => n.key), ['2:2', '3:3']);
    assert.equal(out[0].reply, false);
    // Las imágenes en memoria no sobreviven a un reinicio.
    assert.equal(out[1].image, '');
    assert.equal(list[1].reply, true);
    const many = Array.from({ length: 80 }, (_, i) => nota(i));
    assert.equal(JSON.parse(N.serialize(many)).length, 50);
});

test('parse_garbage_is_empty', () => {
    for (const bad of ['{', '[{"x":1}]', '', 'null', '{"a":1}', '[null,3,"x"]'])
        assert.deepEqual(plain(N.parse(bad)), [], bad);
});

test('broken_only_when_unreadable', () => {
    // Lo que no es JSON o no es una lista está roto: no se guarda encima.
    for (const bad of ['{', 'null', '{"a":1}', '"x"', '[1,'])
        assert.equal(N.broken(bad), true, bad);
    // Vacío es como no tenerlo; una lista con basura adentro se lee igual, sin la basura.
    for (const ok of ['', '  \n', '[]', '[{"x":1}]', '[null,3,"x"]', N.serialize([nota(1)])])
        assert.equal(N.broken(ok), false, ok);
});

test('parse_keeps_the_symbol', () => {
    const list = [nota(1, { symbol: 'screenshot_region' })];
    assert.equal(N.parse(N.serialize(list))[0].symbol, 'screenshot_region');
});

test('parse_keeps_valid_entries', () => {
    const list = [nota(1), nota(2)];
    assert.deepEqual(plain(N.parse(N.serialize(list))), list);
    assert.deepEqual(plain(N.parse('[{"key":"a","title":"T","time":3},{"key":"b","time":3}]')),
        [nota(0, { key: 'a', app: '', title: 'T', body: '', time: 3 })]);
    const many = JSON.stringify(Array.from({ length: 80 }, (_, i) => nota(i)));
    assert.equal(N.parse(many).length, 50);
});

test('swipe_rules', () => {
    assert.equal(N.swipeOpacity(0), 1);
    assert.equal(N.swipeOpacity(130), .5);
    assert.equal(N.swipeOpacity(-130), .5);
    assert.equal(N.swipeOpacity(400), 0);
    assert.equal(N.swipeDismiss(91), true);
    assert.equal(N.swipeDismiss(-91), true);
    assert.equal(N.swipeDismiss(90), false);
});

test('icon_source_prefers_the_image_then_the_app_icon', () => {
    const tema = name => name === 'chat' ? 'image://icon/chat' : '';
    assert.equal(N.iconSource('image://qsimage/1', 'chat', tema), 'image://qsimage/1');
    assert.equal(N.iconSource('/tmp/a #1.png', '', tema), 'file:///tmp/a%20%231.png');
    assert.equal(N.iconSource('', 'file:///x.png', tema), 'file:///x.png');
    assert.equal(N.iconSource('', 'chat', tema), 'image://icon/chat');
    assert.equal(N.iconSource('', 'no-existe', tema), '');
    assert.equal(N.iconSource('', '', tema), '');
});

test('muted_app_no_toast_unless_critical', () => {
    // (dnd, crit, urgente, panel abierto, app silenciada)
    assert.equal(N.shouldToast(0, 1, false, false, true), false);
    assert.equal(N.shouldToast(0, 1, true, false, true), true);
    assert.equal(N.shouldToast(0, 0, true, false, true), false);
    assert.equal(N.shouldToast(1, 1, true, false, true), true);
    assert.equal(N.shouldToast(0, 1, true, true, true), false);
    assert.equal(N.shouldToast(0, 1, false, false, false), true);
});

test('apps_union_sorted', () => {
    const list = [nota(1, { app: 'Correo' }), nota(2, { app: 'Chat' }), nota(3, { app: 'Correo' }), nota(4, { app: '' })];
    assert.deepEqual(plain(N.apps(list, ['Juegos', 'Chat'])), ['Chat', 'Correo', 'Juegos']);
    assert.deepEqual(plain(N.apps([], [])), []);
});
