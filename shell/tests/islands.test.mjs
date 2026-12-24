import test from 'node:test';
import assert from 'node:assert/strict';
import { load, plain } from './run.mjs';

const I = load(new URL('../bar/islands.js', import.meta.url));

const red = o => Object.assign({ available: true, kind: 'none' }, o);

test('net_icon', () => {
    assert.equal(I.netIcon(red({ available: false, kind: 'wifi' })), '');
    assert.equal(I.netIcon(red({ kind: 'ethernet' })), 'lan');
    assert.equal(I.netIcon(red({ kind: 'wifi' })), 'wifi');
    assert.equal(I.netIcon(red({ kind: 'none' })), 'wifi_off');
});

test('weather_retry_doubles_up_to_the_refresh', () => {
    const esperas = [I.FIRST_RETRY];
    while (esperas.length < 7)
        esperas.push(I.nextRetry(esperas.at(-1)));
    assert.deepEqual(esperas.map(ms => ms / 60000), [1, 2, 4, 8, 16, 30, 30]);
    assert.equal(I.REFRESH, 30 * 60000);
});

test('badge_text', () => {
    assert.equal(I.badge(0), '');
    assert.equal(I.badge(3), '3');
    assert.equal(I.badge(50), '50');
});

test('bell_icon_follows_do_not_disturb', () => {
    assert.equal(I.bellIcon(true), 'notifications_paused');
    assert.equal(I.bellIcon(false), 'notifications');
});

test('sys_parts_without_gpu', () => {
    assert.deepEqual(plain(I.sysParts({ cpu: 18, gpu: 34 })), [['memory', '18 %'], ['developer_board', '34 %']]);
    assert.deepEqual(plain(I.sysParts({ cpu: 0, gpu: 0 })), [['memory', '0 %'], ['developer_board', '0 %']]);
    assert.deepEqual(plain(I.sysParts({ cpu: 18, gpu: null })), [['memory', '18 %']]);
});

test('weather_shown_needs_same_city', () => {
    const w = { city: 'Salta' };
    assert.equal(I.weatherShown({ city: 'Salta' }, w), true);
    assert.equal(I.weatherShown({ city: 'Jujuy' }, w), false);
    assert.equal(I.weatherShown({ city: '' }, { city: '' }), false);
    assert.equal(I.weatherShown({ city: 'Salta' }, null), false);
});

test('battery_icon_in_six_bars', () => {
    assert.equal(I.batIcon(78), 'battery_5_bar');
    assert.equal(I.batIcon(100), 'battery_6_bar');
    assert.equal(I.batIcon(0), 'battery_0_bar');
    assert.equal(I.batIcon(7), 'battery_0_bar');
    assert.equal(I.batIcon(150), 'battery_6_bar');
});

test('net_level_and_text', () => {
    assert.equal(I.netLevel('wifi', 70), 70);
    assert.equal(I.netLevel('lan', 0), 100);
    assert.equal(I.netLevel('wifi_off', 50), 0);
    assert.equal(I.netText('wifi', 70), '70 %');
    assert.equal(I.netText('lan', 0), '–');
    assert.equal(I.netText('wifi_off', 0), '–');
});

test('spark_draws_the_history_like_skp', () => {
    // Como `skp()` del prototipo en su cuadro de 40 × 16.
    assert.deepEqual(plain(I.spark([0, 50, 100], 40, 16)), {
        area: 'M0 15L20 8L40 1L40 16L0 16Z',
        line: 'M0 15L20 8L40 1'
    });
    // Escala al tamaño pedido y recorta los valores fuera de 0 a 100.
    assert.deepEqual(plain(I.spark([-10, 200], 20, 32)), {
        area: 'M0 30L20 2L20 32L0 32Z',
        line: 'M0 30L20 2'
    });
    // Con menos de dos valores no hay línea.
    assert.deepEqual(plain(I.spark([40], 40, 16)), { area: '', line: '' });
    assert.deepEqual(plain(I.spark([], 40, 16)), { area: '', line: '' });
});

const W = load(new URL('../widgets/widgets.js', import.meta.url));
const rgb = hex => ({ r: parseInt(hex.slice(1, 3), 16) / 255, g: parseInt(hex.slice(3, 5), 16) / 255, b: parseInt(hex.slice(5, 7), 16) / 255 });

test('vivid_hue_takes_the_most_colorful', () => {
    // De vuelta del OKLCH que arma la tapa: el mismo tono.
    for (const h of [20, 150, 300])
        assert.ok(Math.abs(I.vividHue([rgb(W.oklch(.6, .14, h))]) - h) < 1.5, String(h));
    // Entre un gris y un color, el color.
    assert.ok(Math.abs(I.vividHue([rgb('#808080'), rgb(W.oklch(.6, .14, 150)), rgb('#7a7d80')]) - 150) < 1.5);
    const h = I.vividHue([rgb('#ff0000')]);
    assert.ok(h >= 0 && h < 360);
    assert.equal(I.vividHue([]), null);
});

test('nearest_turn_goes_the_short_way', () => {
    assert.equal(I.nearestTurn(350, 10), 370);
    assert.equal(I.nearestTurn(10, 350), -10);
    assert.equal(I.nearestTurn(370, 20), 380);
    assert.equal(I.nearestTurn(100, 200), 200);
});

test('app_symbol_from_the_desktop_categories', () => {
    const casos = [
        [['System', 'TerminalEmulator'], 'terminal'],
        [['Network', 'WebBrowser'], 'public'],
        [['Development', 'IDE'], 'code'],
        [['Utility', 'TextEditor'], 'code'],
        [['System', 'FileManager'], 'folder'],
        [['AudioVideo', 'Audio', 'Player'], 'music_note'],
        [['Music'], 'music_note'],
        // Un reproductor de video también dice Audio: gana Video.
        [['AudioVideo', 'Audio', 'Video', 'Player'], 'movie'],
        [['Network', 'FileTransfer', 'Game'], 'sports_esports'],
        [['Graphics', '2DGraphics'], 'palette'],
        [['Network', 'InstantMessaging'], 'forum'],
        [['Chat'], 'forum'],
        [['Network', 'Email'], 'mail'],
        [['Office', 'WordProcessor'], 'description'],
        [['Settings', 'DesktopSettings'], 'settings'],
        [['Utility'], 'web_asset'],
        [[], 'web_asset']
    ];
    for (const [cats, simbolo] of casos) assert.equal(I.appSymbol(cats), simbolo, cats.join(';'));
    // Sin entrada (o sin categorías), el ícono de ventana.
    assert.equal(I.appSymbol(null), 'web_asset');
    assert.equal(I.appSymbol(undefined), 'web_asset');
});
