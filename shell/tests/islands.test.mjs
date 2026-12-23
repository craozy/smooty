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
