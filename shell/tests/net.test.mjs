import test from 'node:test';
import assert from 'node:assert/strict';
import { load, plain } from './run.mjs';

const N = load(new URL('../settings/net.js', import.meta.url));
const ap = (ssid, signal, secure, active = false) => ({ ssid, signal, secure, active });

test('wifi_rows_order_and_dedup', () => {
    const net = { networks: [ap('Café', 30, false), ap('Vecino', 80, true), ap('', 99, false), ap('Casa 5G', 40, true, true), ap('Vecino', 20, true), ap('Casa 5G', 90, true)] };
    assert.deepEqual(plain(N.wifiRows(net)), [
        { ssid: 'Casa 5G', desc: 'Conectada', icon: 'wifi', action: 'desconectar' },
        { ssid: 'Vecino', desc: 'Con clave', icon: 'wifi_lock', action: 'conectar' },
        { ssid: 'Café', desc: 'Abierta', icon: 'wifi', action: 'conectar' },
    ]);
    assert.deepEqual(plain(N.wifiRows({ networks: [] })), []);
    assert.deepEqual(plain(N.wifiRows(null)), []);
});

test('ethernet_text', () => {
    assert.equal(N.ethernet({ kind: 'ethernet' }), 'Conectado');
    assert.equal(N.ethernet({ kind: 'wifi' }), 'Sin cable');
    assert.equal(N.ethernet(null), 'Sin cable');
});

test('bt_rows_battery_text', () => {
    const devices = [
        { address: '1', name: 'Parlante', connected: false, paired: false },
        { address: '2', name: 'Joystick', connected: false, paired: true },
        { address: '3', name: 'Auriculares', connected: true, paired: true, batteryAvailable: true, battery: 0.8 },
        { address: '4', name: 'Teclado', connected: true, paired: true, batteryAvailable: false, battery: 0 },
        { address: '5', name: '', connected: false, paired: false },
    ];
    const rows = N.btRows(devices);
    assert.deepEqual(plain(rows.map(r => [r.name, r.desc, r.action])), [
        ['Auriculares', 'Conectado, batería al 80 %', 'desconectar'],
        ['Teclado', 'Conectado', 'desconectar'],
        ['Joystick', 'Vinculado', 'conectar'],
        ['Parlante', 'Disponible', 'conectar'],
        ['5', 'Disponible', 'conectar'],
    ]);
    assert.equal(rows[0].device, devices[2]);
    assert.deepEqual(plain(N.btRows(undefined)), []);
});

test('bt_icon', () => {
    assert.equal(N.btIcon('audio-headphones'), 'headphones');
    assert.equal(N.btIcon('audio-headset'), 'headphones');
    assert.equal(N.btIcon('input-gaming'), 'bluetooth');
    assert.equal(N.btIcon(undefined), 'bluetooth');
});

// Un ListModel de mentira que anota lo que se le hace.
function modelo(claves) {
    const m = {
        claves: [...claves],
        hecho: [],
        get count() { return this.claves.length; },
        get(i) { return { clave: this.claves[i] }; },
        insert(i, o) { this.hecho.push('insert ' + o.clave); this.claves.splice(i, 0, o.clave); },
        move(a, b) { this.hecho.push('move ' + this.claves[a]); this.claves.splice(b, 0, ...this.claves.splice(a, 1)); },
        remove(i) { this.hecho.push('remove ' + this.claves[i]); this.claves.splice(i, 1); },
    };
    return m;
}

test('sync_keeps_the_entries_that_stay', () => {
    const m = modelo(['a', 'b', 'c']);
    N.sync(m, ['c', 'a', 'd']);
    assert.deepEqual(m.claves, ['c', 'a', 'd']);
    // 'a' y 'c' siguen: se mueven, no se vuelven a crear.
    assert.deepEqual(m.hecho, ['remove b', 'move c', 'insert d']);
    m.hecho = [];
    N.sync(m, ['c', 'a', 'd']);
    assert.deepEqual(m.hecho, []);
});
