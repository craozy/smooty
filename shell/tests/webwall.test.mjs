import test from 'node:test';
import assert from 'node:assert/strict';
import { load, plain } from './run.mjs';

const W = load(new URL('../settings/webwall.js', import.meta.url));

const item = (source, id, w = 3840, h = 2160) => ({ source, id, title: id, thumb: 'https://x/' + id + '.jpg', full: 'https://x/' + id + '.png', w, h, ext: 'png' });
const src = (items, extra) => Object.assign({ id: 1, page: 1, items, more: false, error: '', loading: false }, extra);
const AMBAS = ['wallhaven', 'wallhalla'];

test('sources_and_resolutions_like_the_prototype', () => {
    assert.deepEqual(plain(W.SOURCES), [['wallhaven', 'Wallhaven', 'WH'], ['wallhalla', 'Wallhalla', 'WL']]);
    assert.deepEqual(plain(W.RES), [['4k', 3840, 2160, '4K'], ['1440p', 2560, 1440, '1440p'], ['1080p', 1920, 1080, '1080p']]);
    assert.equal(W.WAIT, 350);
});

test('resolution_of_the_monitor_rounds_down', () => {
    assert.equal(W.forMonitor(3840, 2160), '4k');
    assert.equal(W.forMonitor(5120, 2880), '4k');
    assert.equal(W.forMonitor(3440, 1440), '1440p');
    assert.equal(W.forMonitor(2560, 1440), '1440p');
    // Girado cuenta igual.
    assert.equal(W.forMonitor(1440, 2560), '1440p');
    assert.equal(W.forMonitor(1920, 1200), '1080p');
    // Más chico que 1080p, o sin saber: 1080p.
    assert.equal(W.forMonitor(1366, 768), '1080p');
    assert.equal(W.forMonitor(0, 0), '1080p');
});

test('monitor_of_the_screen', () => {
    const outputs = [
        { name: 'HDMI-A-1', mode: { width: 1920, height: 1080, hz: 60 } },
        { name: 'DP-1', mode: { width: 3840, height: 2160, hz: 144 } }
    ];
    assert.deepEqual(plain(W.monitor(outputs, 'DP-1')), { w: 3840, h: 2160 });
    // Otro nombre: el primero.
    assert.deepEqual(plain(W.monitor(outputs, 'eDP-1')), { w: 1920, h: 1080 });
    assert.equal(W.monitor([], 'DP-1'), null);
    assert.equal(W.monitor([{ name: 'DP-1', mode: null }], 'DP-1'), null);
});

test('the_last_source_cannot_be_turned_off', () => {
    assert.deepEqual(plain(W.toggle(AMBAS, 'wallhaven')), ['wallhalla']);
    assert.deepEqual(plain(W.toggle(['wallhalla'], 'wallhaven')), AMBAS);
    assert.equal(W.toggle(['wallhalla'], 'wallhalla'), null);
});

test('search_request', () => {
    assert.deepEqual(plain(W.request('  montañas ', ['wallhalla', 'wallhaven'], '4k', 1)),
        { query: 'montañas', sources: AMBAS, min_w: 3840, min_h: 2160, page: 1 });
    assert.deepEqual(plain(W.request('', ['wallhalla'], '1080p', 3)),
        { query: '', sources: ['wallhalla'], min_w: 1920, min_h: 1080, page: 3 });
});

test('items_interleave_the_sources_that_are_on', () => {
    const web = {
        wallhaven: src([item('wallhaven', 'a'), item('wallhaven', 'b'), item('wallhaven', 'c')]),
        wallhalla: src([item('wallhalla', '1')])
    };
    assert.deepEqual(plain(W.items(web, AMBAS, '4k')).map(x => x.id), ['a', '1', 'b', 'c']);
    assert.deepEqual(plain(W.items(web, ['wallhalla'], '4k')).map(x => x.id), ['1']);
    // Lo que no llega a la resolución no se muestra, y uno repetido, una sola vez.
    web.wallhaven.items.push(item('wallhaven', 'chico', 2560, 1440), item('wallhaven', 'a'));
    assert.deepEqual(plain(W.items(web, ['wallhaven'], '4k')).map(x => x.id), ['a', 'b', 'c']);
    assert.deepEqual(plain(W.items(web, ['wallhaven'], '1440p')).map(x => x.id), ['a', 'b', 'c', 'chico']);
    assert.deepEqual(plain(W.items({}, AMBAS, '4k')), []);
});

test('state_of_the_search', () => {
    // Recién pedida: buscando.
    let web = { wallhaven: src([], { loading: true }), wallhalla: src([], { loading: true }) };
    assert.deepEqual(plain(W.status(web, AMBAS)), { loading: true, loadingMore: false, errors: [], failed: false, more: false });
    // Llegó una fuente.
    web.wallhaven = src([item('wallhaven', 'a')], { more: true });
    assert.equal(W.status(web, AMBAS).loading, true);
    assert.equal(W.status(web, ['wallhaven']).loading, false);
    assert.equal(W.status(web, ['wallhaven']).more, true);
    // La otra falló.
    web.wallhalla = src([], { error: 'El sitio no respondió.' });
    assert.deepEqual(plain(W.status(web, AMBAS)), {
        loading: false, loadingMore: false, errors: [['wallhalla', 'Wallhalla', 'El sitio no respondió.']], failed: false, more: true
    });
    // Las dos.
    web.wallhaven = src([], { error: 'Sin conexión.' });
    assert.equal(W.status(web, AMBAS).failed, true);
    assert.equal(W.status(web, AMBAS).errors.length, 2);
    // Cargando más.
    web = { wallhaven: src([item('wallhaven', 'a')], { page: 2, loading: true }) };
    assert.deepEqual(plain(W.status(web, ['wallhaven'])), { loading: false, loadingMore: true, errors: [], failed: false, more: false });
    // Sin pedir nada todavía.
    assert.deepEqual(plain(W.status({}, AMBAS)), { loading: false, loadingMore: false, errors: [], failed: false, more: false });
});

test('more_asks_the_next_page_of_each_source', () => {
    const web = {
        wallhaven: src([item('wallhaven', 'a')], { page: 2, more: true }),
        wallhalla: src([item('wallhalla', '1')], { page: 2, more: true })
    };
    assert.deepEqual(plain(W.morePages(web, AMBAS)), [{ page: 3, sources: AMBAS }]);
    web.wallhalla.more = false;
    assert.deepEqual(plain(W.morePages(web, AMBAS)), [{ page: 3, sources: ['wallhaven'] }]);
    web.wallhalla = src([item('wallhalla', '1')], { page: 1, more: true });
    assert.deepEqual(plain(W.morePages(web, AMBAS)), [{ page: 3, sources: ['wallhaven'] }, { page: 2, sources: ['wallhalla'] }]);
    assert.deepEqual(plain(W.morePages(web, ['wallhalla'])), [{ page: 2, sources: ['wallhalla'] }]);
    assert.deepEqual(plain(W.morePages({}, AMBAS)), []);
});

test('lower_resolution_for_the_empty_state', () => {
    assert.equal(W.lower('4k'), '1440p');
    assert.equal(W.lower('1440p'), '1080p');
    assert.equal(W.lower('1080p'), '');
    assert.equal(W.label('4k'), '4K');
    assert.equal(W.label('1080p'), '1080p');
});

test('already_downloaded_is_in_the_folder', () => {
    const files = ['/f/salar.jpg', '/f/wallhaven-a.png', '/f/wallhalla-77.webp', '/f/wallhaven-ab.jpg'];
    assert.equal(W.downloaded(files, item('wallhaven', 'a')), '/f/wallhaven-a.png');
    assert.equal(W.downloaded(files, item('wallhalla', '77')), '/f/wallhalla-77.webp');
    assert.equal(W.downloaded(files, item('wallhalla', '7')), '');
    assert.equal(W.downloaded([], item('wallhaven', 'a')), '');
    assert.equal(W.key(item('wallhaven', 'a')), 'wallhaven:a');
    assert.equal(W.size(item('wallhaven', 'a')), '3840×2160');
});

test('grid_columns_like_auto_fill', () => {
    // minmax(min(10rem, 40%), 1fr) con .4rem entre columnas.
    assert.equal(W.columns(800, 16), Math.floor((800 + 6.4) / (160 + 6.4)));
    // Angosta: al menos dos.
    assert.equal(W.columns(200, 16), 2);
    assert.equal(W.columns(0, 16), 1);
});
