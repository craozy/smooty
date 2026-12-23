import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { load, plain } from './run.mjs';

const P = load(new URL('../panels/panels.js', import.meta.url));
const C = load(new URL('../core/config.js', import.meta.url));
const html = readFileSync(new URL('../../docs/prototipo/smooty.html', import.meta.url), 'utf8');

test('df_matches_prototype', () => {
    // Las `f` del prototipo son funciones: se sacan antes de evaluar.
    const src = html.match(/^const DF=(\{.*?\});$/m)[1].replace(/,f:\w+/g, '');
    const proto = new Function(`return (${src})`)();
    const df = plain(P.DF);
    // `run` y `clip` son de la etapa 3.
    assert.deepEqual(Object.keys(df).sort(), Object.keys(proto).filter(k => k !== 'run' && k !== 'clip').sort());
    for (const [k, d] of Object.entries(df)) {
        for (const f of ['s', 'w', 'a', 'tr'])
            assert.equal(d[f], proto[k][f], `${k}.${f}`);
    }
    assert.deepEqual(Object.fromEntries(Object.entries(df).map(([k, d]) => [k, d.file])), {
        dash: 'Dash.qml', osd: 'Osd.qml', music: 'MusicPanel.qml', ctl: 'Control.qml',
        notes: 'Notes.qml', toast: 'Toast.qml', pow: 'PowerPanel.qml'
    });
});

test('resolve_alias_and_unknown', () => {
    for (const k of Object.keys(plain(P.DF))) assert.equal(P.resolve(k), k);
    assert.deepEqual(plain(P.ALIAS), { energia: 'pow' });
    assert.equal(P.resolve('energia'), 'pow');
    for (const bad of ['nada', '', 'run', 'toString', '__proto__', undefined]) assert.equal(P.resolve(bad), '', String(bad));
});

test('duration_uses_tn', () => {
    assert.equal(P.duration('osd', C.sanitize({})), 1400);
    assert.equal(P.duration('toast', C.sanitize({})), 5000);
    assert.equal(P.duration('toast', C.sanitize({ tn: '10' })), 10000);
    assert.equal(P.duration('toast', C.sanitize({ tn: '3' })), 3000);
    for (const k of ['dash', 'music', 'ctl', 'notes', 'pow', 'nada']) assert.equal(P.duration(k, C.sanitize({})), 0, k);
});
