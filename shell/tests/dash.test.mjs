import { test } from 'node:test';
import assert from 'node:assert/strict';
import { load, plain } from './run.mjs';

const D = load(new URL('../panels/dash.js', import.meta.url));
const dia = new Date(2026, 11, 23);

test('date_long_is_written_in_spanish', () => {
    assert.equal(D.dateLong(dia), 'miércoles 23 de diciembre');
});

test('month_title_is_capitalized', () => {
    assert.equal(D.monthTitle(dia), 'Diciembre');
});

test('weather_line_has_description_and_max', () => {
    assert.equal(D.weatherLine({ desc: 'Algo nublado', max: 31 }), 'Algo nublado, máxima 31°');
    assert.equal(D.weatherLine(null), '');
});

test('gauges_in_order_with_null_where_unknown', () => {
    assert.deepEqual(plain(D.gauges({ cpu: 18, gpu: null, ram: 41, temp: 52 })),
        [['CPU', 18, '%'], ['GPU', null, '%'], ['RAM', 41, '%'], ['Temp.', 52, '°']]);
    assert.deepEqual(plain(D.gauges(null)),
        [['CPU', null, '%'], ['GPU', null, '%'], ['RAM', null, '%'], ['Temp.', null, '°']]);
});
