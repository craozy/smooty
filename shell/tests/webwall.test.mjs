import test from 'node:test';
import assert from 'node:assert/strict';
import { load, plain } from './run.mjs';

const W = load(new URL('../settings/webwall.js', import.meta.url));

const item = (source, id, w = 3840, h = 2160) => ({ source, id, title: id, thumb: 'https://x/' + id + '.jpg', full: 'https://x/' + id + '.png', w, h, ext: 'png' });
const src = (items, extra) => Object.assign({ id: 1, page: 1, items, more: false, error: '', loading: false }, extra);
const WH = ['wallhaven'];

test('sources_and_resolutions_like_the_prototype', () => {
    // Por ahora solo Wallhaven.
    assert.deepEqual(plain(W.SOURCES), [['wallhaven', 'Wallhaven']]);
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

test('search_request', () => {
    assert.deepEqual(plain(W.request('  montañas ', WH, '4k', 1)),
        { query: 'montañas', sources: WH, min_w: 3840, min_h: 2160, page: 1 });
    assert.deepEqual(plain(W.request('', WH, '1080p', 3)),
        { query: '', sources: WH, min_w: 1920, min_h: 1080, page: 3 });
    // Una fuente que no está no se pide.
    assert.deepEqual(plain(W.request('', ['otra', 'wallhaven'], '1080p', 1)).sources, WH);
});

test('items_of_the_resolution_without_repeats', () => {
    const web = {
        wallhaven: src([item('wallhaven', 'a'), item('wallhaven', 'b'), item('wallhaven', 'chico', 2560, 1440), item('wallhaven', 'a')]),
        otra: src([item('otra', '1')])
    };
    assert.deepEqual(plain(W.items(web, WH, '4k')).map(x => x.id), ['a', 'b']);
    assert.deepEqual(plain(W.items(web, WH, '1440p')).map(x => x.id), ['a', 'b', 'chico']);
    // Lo de una fuente que no está no se muestra.
    assert.deepEqual(plain(W.items(web, ['wallhaven', 'otra'], '4k')).map(x => x.id), ['a', 'b']);
    assert.deepEqual(plain(W.items({}, WH, '4k')), []);
});

test('state_of_the_search', () => {
    // Recién pedida: buscando.
    let web = { wallhaven: src([], { loading: true }) };
    assert.deepEqual(plain(W.status(web, WH)), { loading: true, loadingMore: false, errors: [], failed: false, more: false });
    web.wallhaven = src([item('wallhaven', 'a')], { more: true });
    assert.deepEqual(plain(W.status(web, WH)), { loading: false, loadingMore: false, errors: [], failed: false, more: true });
    // Falló.
    web.wallhaven = src([], { error: 'Sin conexión.' });
    assert.deepEqual(plain(W.status(web, WH)), {
        loading: false, loadingMore: false, errors: [['wallhaven', 'Wallhaven', 'Sin conexión.']], failed: true, more: false
    });
    // Cargando más.
    web = { wallhaven: src([item('wallhaven', 'a')], { page: 2, loading: true }) };
    assert.deepEqual(plain(W.status(web, WH)), { loading: false, loadingMore: true, errors: [], failed: false, more: false });
    // Sin pedir nada todavía.
    assert.deepEqual(plain(W.status({}, WH)), { loading: false, loadingMore: false, errors: [], failed: false, more: false });
});

test('more_asks_the_next_page', () => {
    const web = { wallhaven: src([item('wallhaven', 'a')], { page: 2, more: true }) };
    assert.deepEqual(plain(W.morePages(web, WH)), [{ page: 3, sources: WH }]);
    web.wallhaven.more = false;
    assert.deepEqual(plain(W.morePages(web, WH)), []);
    assert.deepEqual(plain(W.morePages({}, WH)), []);
});

// La página siguiente que falló se avisa al final de los resultados, no arriba.
test('failed_next_page', () => {
    const web = { wallhaven: src([item('wallhaven', 'a')], { page: 2, error: 'Sin conexión.' }) };
    assert.deepEqual(plain(W.failedMore(web, WH)), WH);
    // Mientras se vuelve a pedir, no.
    web.wallhaven.loading = true;
    assert.deepEqual(plain(W.failedMore(web, WH)), []);
    // La primera página que falla se avisa arriba.
    web.wallhaven = src([], { page: 1, error: 'Sin conexión.' });
    assert.deepEqual(plain(W.failedMore(web, WH)), []);
    web.wallhaven = src([item('wallhaven', 'a')], { page: 2 });
    assert.deepEqual(plain(W.failedMore(web, WH)), []);
    assert.deepEqual(plain(W.failedMore({}, WH)), []);
    assert.deepEqual(plain(W.failedMore(web, [])), []);
});

test('lower_resolution_for_the_empty_state', () => {
    assert.equal(W.lower('4k'), '1440p');
    assert.equal(W.lower('1440p'), '1080p');
    assert.equal(W.lower('1080p'), '');
    assert.equal(W.label('4k'), '4K');
    assert.equal(W.label('1080p'), '1080p');
});

test('already_downloaded_is_in_the_folder', () => {
    const files = ['/f/salar.jpg', '/f/wallhaven-a.png', '/f/otra-77.webp', '/f/wallhaven-ab.jpg'];
    assert.equal(W.downloaded(files, item('wallhaven', 'a')), '/f/wallhaven-a.png');
    assert.equal(W.downloaded(files, item('otra', '77')), '/f/otra-77.webp');
    assert.equal(W.downloaded(files, item('otra', '7')), '');
    assert.equal(W.downloaded([], item('wallhaven', 'a')), '');
    // El núcleo marca lo que ya está, aunque no esté entre los más nuevos de la lista.
    assert.equal(W.downloaded([], Object.assign(item('wallhaven', 'viejo'), { have: '/f/wallhaven-viejo.jpg' })), '/f/wallhaven-viejo.jpg');
    assert.equal(W.downloaded(files, Object.assign(item('wallhaven', 'a'), { have: '' })), '/f/wallhaven-a.png');
    // Para ponerlo sin pedirlo, tiene que estar en la lista de fondos: `have` puede ser viejo.
    assert.equal(W.inFolder([], Object.assign(item('wallhaven', 'viejo'), { have: '/f/wallhaven-viejo.jpg' })), '');
    assert.equal(W.inFolder(files, Object.assign(item('wallhaven', 'a'), { have: '/f/wallhaven-a.png' })), '/f/wallhaven-a.png');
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

test('hearts_keep_a_favourite_without_downloading', () => {
    const a = Object.assign(item('wallhaven', 'a'), { have: '/f/wallhaven-a.png' }), b = item('wallhaven', 'b', 1920, 1080);
    let favs = plain(W.toggleFav([], a, ' montañas '));
    // Lo que hace falta para verlo y bajarlo después, con lo que se buscó; sin `have`.
    assert.deepEqual(favs, [{ source: 'wallhaven', id: 'a', title: 'a', query: 'montañas', thumb: 'https://x/a.jpg', full: 'https://x/a.png', w: 3840, h: 2160, ext: 'png' }]);
    assert.ok(W.isFav(favs, a));
    assert.ok(!W.isFav(favs, b));
    // El último marcado va primero.
    favs = plain(W.toggleFav(favs, b, ''));
    assert.deepEqual(favs.map(W.key), ['wallhaven:b', 'wallhaven:a']);
    // Tocarlo de nuevo lo saca.
    assert.deepEqual(plain(W.toggleFav(favs, item('wallhaven', 'b'), 'x')).map(W.key), ['wallhaven:a']);
});

test('favourites_stop_at_200_without_dropping_the_oldest', () => {
    assert.equal(W.FAV_MAX, 200);
    const favs = plain(Array.from({ length: 200 }, (_, i) => W.toggleFav([], item('wallhaven', 'f' + i), '')[0]));
    // Lleno: no suma uno nuevo (null) ni saca el más viejo.
    assert.equal(W.toggleFav(favs, item('wallhaven', 'nuevo'), ''), null);
    // Sacar uno sigue andando, y entonces hay lugar.
    const menos = plain(W.toggleFav(favs, item('wallhaven', 'f7'), ''));
    assert.equal(menos.length, 199);
    assert.deepEqual(plain(W.toggleFav(menos, item('wallhaven', 'nuevo'), '')).map(W.key).slice(0, 1), ['wallhaven:nuevo']);
});

test('favourites_filter_by_text_and_resolution', () => {
    const f = (id, title, query, w, h) => Object.assign(item('wallhaven', id, w, h), { title, query });
    const favs = [f('a1', '', 'montañas nevadas', 3840, 2160), f('b2', 'Ciudad de noche', '', 1920, 1080), f('c3', '', 'mar', 2560, 1440)];
    const ids = l => plain(l).map(x => x.id);
    // Sin texto, todos los de la resolución o más.
    assert.deepEqual(ids(W.favItems(favs, '', '1080p')), ['a1', 'b2', 'c3']);
    assert.deepEqual(ids(W.favItems(favs, '', '1440p')), ['a1', 'c3']);
    // El texto busca en el nombre, en lo que se buscó y en el id, sin mayúsculas ni tildes.
    assert.deepEqual(ids(W.favItems(favs, 'MONTANAS', '1080p')), ['a1']);
    assert.deepEqual(ids(W.favItems(favs, ' noche ', '1080p')), ['b2']);
    assert.deepEqual(ids(W.favItems(favs, 'c3', '1080p')), ['c3']);
    assert.deepEqual(ids(W.favItems(favs, 'noche', '4k')), []);
    assert.equal(W.favMatches(favs, 'noche'), 1);
    assert.equal(W.favMatches(favs, ''), 3);
    // La resolución más baja en la que hay alguno que coincide, para el aviso sin resultados.
    assert.deepEqual(plain(W.favLower(favs, 'noche', '4k')), ['1080p', 1]);
    assert.deepEqual(plain(W.favLower(favs, '', '4k')), ['1440p', 2]);
    assert.equal(W.favLower(favs, 'nada', '4k'), null);
});
