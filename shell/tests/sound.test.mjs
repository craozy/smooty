import test from 'node:test';
import assert from 'node:assert/strict';
import { load, plain } from './run.mjs';

const S = load(new URL('../settings/sound.js', import.meta.url));

const nodo = (o = {}) => ({ name: 'n', description: '', nickname: '', isSink: true, isStream: false, audio: {}, properties: {}, ...o });
const info = o => plain(S.device(nodo(o)));

test('device_icons_and_desc', () => {
    assert.deepEqual(info({ nickname: 'Parlantes', description: 'Audio interno', name: 'alsa_output.pci' }),
        { label: 'Parlantes', desc: 'Salida analógica', icon: 'speaker' });
    assert.deepEqual(info({ description: 'WH-1000XM4', name: 'bluez_output.00_11.1' }),
        { label: 'WH-1000XM4', desc: 'Bluetooth', icon: 'headphones' });
    assert.deepEqual(info({ description: 'WH-1000XM4', name: 'bluez_input.00_11.0', isSink: false }),
        { label: 'WH-1000XM4', desc: 'Bluetooth', icon: 'headset_mic' });
    assert.deepEqual(info({ name: 'alsa_output.usb-headset' }),
        { label: 'alsa_output.usb-headset', desc: 'Salida analógica', icon: 'headphones' });
    assert.deepEqual(info({ description: 'Auriculares del frente' }),
        { label: 'Auriculares del frente', desc: 'Salida analógica', icon: 'headphones' });
    assert.deepEqual(info({ description: 'Audio (DisplayPort)', name: 'alsa_output.hdmi-stereo' }),
        { label: 'Audio (DisplayPort)', desc: 'DisplayPort', icon: 'desktop_windows' });
    assert.deepEqual(info({ description: 'Audio (HDMI)' }),
        { label: 'Audio (HDMI)', desc: 'HDMI', icon: 'desktop_windows' });
    assert.deepEqual(info({ description: 'Micrófono USB', isSink: false }),
        { label: 'Micrófono USB', desc: 'Entrada', icon: 'mic' });
});

const nodos = [
    nodo({ name: 'parlantes' }),
    nodo({ name: 'micro', isSink: false }),
    // Así marca Quickshell un flujo de reproducción: es un destino y es un flujo.
    nodo({ name: 'firefox', isStream: true, properties: { 'application.name': 'Firefox' } }),
    // Un flujo de captura (una app que graba).
    nodo({ name: 'obs', isSink: false, isStream: true }),
    // Video: sin audio.
    nodo({ name: 'camara', isSink: false, audio: null }),
    nodo({ name: 'pantalla', isStream: true, audio: null })
];
const nombres = l => plain(l.map(n => n.name));

test('outputs_skip_streams', () => {
    assert.deepEqual(nombres(S.outputs(nodos)), ['parlantes']);
    assert.deepEqual(nombres(S.inputs(nodos)), ['micro']);
});

test('streams_use_app_name', () => {
    assert.deepEqual(nombres(S.streams(nodos)), ['firefox']);
    assert.equal(S.appName(S.streams(nodos)[0]), 'Firefox');
    assert.equal(S.appName(nodo({ description: 'Reproductor', name: 'r' })), 'Reproductor');
    // Antes de que PwObjectTracker lo ate no hay propiedades ni descripción.
    assert.equal(S.appName(nodo({ name: 'mpv', properties: undefined })), 'mpv');
});

test('max_volume', () => {
    assert.equal(S.maxVolume(1), 150);
    assert.equal(S.maxVolume(0), 100);
    assert.equal(S.toVolume(150), 1.5);
    assert.equal(S.toPercent(0.654), 65);
});

test('duplex_is_both', () => {
    // Audio | Source | Sink, como `Audio/Duplex` en Quickshell.
    const placa = [nodo({ name: 'placa', type: 25 })];
    assert.deepEqual(nombres(S.outputs(placa)), ['placa']);
    assert.deepEqual(nombres(S.inputs(placa)), ['placa']);
    assert.deepEqual(plain(S.device(placa[0], true)), { label: 'placa', desc: 'Entrada', icon: 'mic' });
    // Un destino común (Audio | Sink) no es una entrada.
    assert.deepEqual(nombres(S.inputs([nodo({ type: 17 })])), []);
});

test('same_app_streams_are_told_apart', () => {
    const flujo = media => nodo({ isStream: true, properties: { 'application.name': 'Firefox', 'media.name': media } });
    const etiquetas = l => l.map(n => S.streamLabel(n, l));
    assert.deepEqual(etiquetas([flujo('Video')]), ['Firefox']);
    assert.deepEqual(etiquetas([flujo('Video'), flujo('Radio')]), ['Firefox · Video', 'Firefox · Radio']);
    assert.deepEqual(etiquetas([flujo('Playback'), flujo('Playback')]), ['Firefox · Playback (1)', 'Firefox · Playback (2)']);
    assert.deepEqual(etiquetas([flujo(''), flujo(undefined)]), ['Firefox (1)', 'Firefox (2)']);
});
