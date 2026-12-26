import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { load, plain } from './run.mjs';

const P = load(new URL('../panels/panels.js', import.meta.url));
const C = load(new URL('../core/config.js', import.meta.url));
const html = readFileSync(new URL('../../docs/prototipo/smooty.html', import.meta.url), 'utf8');
const html3 = readFileSync(new URL('../../docs/prototipo/pronostico.html', import.meta.url), 'utf8');
const html2 = readFileSync(new URL('../../docs/prototipo/notch-y-fondos.html', import.meta.url), 'utf8');

test('df_matches_prototype', () => {
    // Las `f` del prototipo son funciones: se sacan antes de evaluar.
    const src = html.match(/^const DF=(\{.*?\});$/m)[1].replace(/,f:\w+/g, '').replace(/,after:\w+/g, '');
    const proto = new Function(`return (${src})`)();
    // El selector de fondos es de otro prototipo.
    const fondos = html2.match(/fondos:(\{s:[^}]*\})/)[1].replace(/,f:\w+/g, '').replace(/,after:.*(?=\})/, '');
    proto.fondos = new Function(`return (${fondos})`)();
    // El del tiempo, también.
    proto.clima = new Function(`return (${html3.match(/clima:(\{s:[^}]*\})/)[1].replace(/,f:\w+/g, '')})`)();
    // Los de la tanda 3 se suman después, con `Object.assign(DF, …)`.
    const [t3, t4] = [...html.matchAll(/^Object\.assign\(DF,(\{.*\})\);$/gm)]
        .map(m => new Function(`return (${m[1].replace(/,f:\w+/g, '').replace(/,after:\w+/g, '')})`)());
    Object.assign(proto, t3);
    // Los de la tanda 4 (Alt + Tab, la chuleta y el modo juego); y fuera de `DF`, la isla de los
    // emojis (`emPlace`: 25rem, de la isla central) y el aviso corto (`tip`, 1,9 s).
    assert.deepEqual(Object.keys(t4), ['alt', 'keys', 'game']);
    Object.assign(proto, t4);
    const df = plain(P.DF);
    Object.assign(proto, { emoji: { s: '#p-clock', w: 25, a: 'c' }, tip: { s: '#p-clock', w: 20, a: 'c', tr: 1900 } });
    assert.deepEqual(Object.keys(df).sort(), Object.keys(proto).sort());
    for (const [k, d] of Object.entries(df)) {
        for (const f of ['s', 'w', 'a', 'tr', 'mid'])
            assert.equal(d[f], proto[k][f], `${k}.${f}`);
    }
    assert.deepEqual(Object.fromEntries(Object.entries(df).map(([k, d]) => [k, d.file])), {
        dash: 'Dash.qml', run: 'Launcher.qml', clip: 'Clip.qml', osd: 'Osd.qml', music: 'MusicPanel.qml', ctl: 'Control.qml',
        notes: 'Notes.qml', toast: 'Toast.qml', pow: 'PowerPanel.qml', fondos: '../wallpapers/Selector.qml', clima: 'WeatherPanel.qml',
        ai: 'Asistente.qml', upd: 'UpdatesPanel.qml', net: 'SpeedPanel.qml', tim: 'TempoPanel.qml',
        alt: 'CambiarVentana.qml', keys: 'Chuleta.qml', game: 'JuegoPanel.qml', emoji: 'EmojiPanel.qml', tip: 'Tip.qml'
    });
});

test('over_fullscreen_only_the_ones_that_take_the_keyboard', () => {
    // Alt + Tab, la chuleta y los emojis toman el teclado al abrirse por atajo: tienen que verse
    // sobre una ventana en pantalla completa.
    assert.deepEqual(Object.keys(plain(P.DF)).filter(k => P.over(k)).sort(), ['alt', 'emoji', 'keys']);
    assert.equal(P.over(''), false);
    assert.equal(P.over('ventanas'), true);
    assert.equal(P.over('toString'), false);
    // La barra, que los aloja, sube a Overlay solo con uno de ellos y vuelve a Top.
    const bar = readFileSync(new URL('../bar/Bar.qml', import.meta.url), 'utf8');
    assert.match(bar, /WlrLayershell\.layer: capa\.encima \? WlrLayer\.Overlay : WlrLayer\.Top/);
});

test('resolve_alias_and_unknown', () => {
    for (const k of Object.keys(plain(P.DF))) assert.equal(P.resolve(k), k);
    assert.deepEqual(plain(P.ALIAS), { energia: 'pow', lanzador: 'run', portapapeles: 'clip', asistente: 'ai', ia: 'ai', ventanas: 'alt', chuleta: 'keys', atajos: 'keys', emojis: 'emoji', juego: 'game' });
    assert.equal(P.resolve('chuleta'), 'keys');
    assert.equal(P.resolve('ventanas'), 'alt');
    assert.equal(P.resolve('emojis'), 'emoji');
    assert.equal(P.resolve('juego'), 'game');
    assert.equal(P.resolve('asistente'), 'ai');
    assert.equal(P.resolve('energia'), 'pow');
    assert.equal(P.resolve('lanzador'), 'run');
    assert.equal(P.resolve('portapapeles'), 'clip');
    for (const bad of ['nada', '', 'launcher', 'toString', '__proto__', undefined]) assert.equal(P.resolve(bad), '', String(bad));
});

test('duration_uses_tn', () => {
    assert.equal(P.duration('osd', C.sanitize({})), 1400);
    assert.equal(P.duration('toast', C.sanitize({})), 5000);
    assert.equal(P.duration('toast', C.sanitize({ tn: '10' })), 10000);
    assert.equal(P.duration('toast', C.sanitize({ tn: '3' })), 3000);
    assert.equal(P.duration('tip', C.sanitize({})), 1900);
    for (const k of ['dash', 'run', 'clip', 'music', 'ctl', 'notes', 'pow', 'fondos', 'clima', 'nada']) assert.equal(P.duration(k, C.sanitize({})), 0, k);
});

test('typing_only_run_clip_and_the_assistant', () => {
    // Solo los paneles donde se escribe enseguida piden el teclado entero.
    assert.equal(P.typing('emoji'), true);
    assert.equal(P.typing('game'), false);
    assert.equal(P.typing('run'), true);
    assert.equal(P.typing('clip'), true);
    assert.equal(P.typing('ai'), true);
    for (const k of ['dash', 'osd', 'music', 'ctl', 'notes', 'toast', 'pow', 'fondos', 'clima', 'lanzador', '', 'nada']) assert.equal(P.typing(k), false, k);
});
