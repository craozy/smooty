import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';
import { load, plain } from './run.mjs';

const L = load(new URL('../panels/launcher.js', import.meta.url));

// El `calc` del prototipo, tal cual está en el HTML, para comparar.
const html = readFileSync(new URL('../../docs/prototipo/smooty.html', import.meta.url), 'utf8');
const proto = vm.runInNewContext('(' + /^function calc\(s\).*$/m.exec(html)[0] + ')');

const app = (name, more = {}) => ({
    name, genericName: '', keywords: [], icon: '', noDisplay: false, runInTerminal: false, ...more
});

test('calc_matches_prototype', () => {
    const casos = {
        '(12+8)*3': 60,
        '2^3^2': 512,
        '-2^2': -4,
        '1,5*2': 3,
        '10%4': 2,
        '.5+.5': 1,
        '3 4': 34
    };
    for (const [s, v] of Object.entries(casos)) {
        assert.equal(proto(s), v, s);
        assert.equal(L.calc(s), v, s);
    }
});

test('calc_rejects', () => {
    for (const s of ['', '2+', '(1', '1/0', 'a', '2**3']) {
        assert.throws(() => proto(s), undefined, `prototipo ${s}`);
        assert.throws(() => L.calc(s), undefined, s);
    }
});

test('fmt_matches_intl', () => {
    for (const v of [60, 0.1 + 0.2, 1 / 3, 2 / 3, 1234567.891, -2.5, 1234, 1e15, 123456789.123456789,
        100000000.1, 99999999.99, 0.999999999, -0.999999999, 999.999999995, 5e-7, 1.23e-7, 5e-9])
        assert.equal(L.fmt(v), v.toLocaleString('es-AR', { maximumFractionDigits: 8 }), String(v));
    assert.equal(L.fmt(-1e-9), '0');
    assert.equal(L.fmt(1e21), '1e+21');
});

test('apps_filter_sort_and_hide', () => {
    const list = L.apps([
        app('Zeta'),
        app('Oculta', { noDisplay: true }),
        app('Ánimo'),
        app('beta', { genericName: 'Editor', keywords: ['uno', 'dos'], icon: 'b', runInTerminal: true })
    ]);
    assert.deepEqual(plain(list.map(a => a.name)), ['Ánimo', 'beta', 'Zeta']);
    const b = list[1];
    assert.equal(b.generic, 'Editor');
    assert.deepEqual(plain(b.keys), ['uno', 'dos']);
    assert.equal(b.icon, 'b');
    assert.equal(b.terminal, true);
    assert.equal(b.entry.name, 'beta');
});

test('hits_prefix_first_and_six', () => {
    const ocho = L.apps(['a1', 'a2', 'a3', 'a4', 'a5', 'a6', 'a7', 'a8'].map(n => app(n)));
    assert.equal(L.hits(ocho, 'a').hits.length, 6);
    const dos = L.apps([app('Cámara'), app('Mapas')]);
    assert.deepEqual(plain(L.hits(dos, 'ma').hits.map(h => h.t)), ['Mapas', 'Cámara']);
});

test('hits_accents', () => {
    const list = L.apps([app('Código', { genericName: 'Editor', icon: 'code' }), app('Mapas', { keywords: ['ruta'] })]);
    const [h] = L.hits(list, 'codigo').hits;
    assert.equal(h.t, 'Código');
    assert.equal(h.i, 'apps');
    assert.equal(h.s, 'Editor');
    assert.equal(h.icon, 'code');
    assert.equal(h.c, 0);
    assert.equal(h.entry.name, 'Código');
    // También por nombre genérico y por palabras clave.
    assert.equal(L.hits(list, 'EDITOR').hits[0].t, 'Código');
    assert.equal(L.hits(list, 'ruta').hits[0].t, 'Mapas');
});

test('hits_calc_and_error', () => {
    const ok = L.hits([], '=2+2').hits;
    assert.equal(ok.length, 1);
    assert.equal(ok[0].t, '4');
    assert.equal(ok[0].i, 'calculate');
    assert.equal(ok[0].s, 'Enter copia el resultado');
    assert.equal(ok[0].c, 1);
    const mal = L.hits([], '=2+');
    assert.equal(mal.hits.length, 0);
    assert.equal(mal.empty, 'Escribí una cuenta, por ejemplo =(12+8)*3');
    const nada = L.hits(L.apps([app('Mapas')]), 'zzz');
    assert.equal(nada.hits.length, 0);
    assert.equal(nada.empty, 'Ninguna app coincide.');
});

test('terminal_command', () => {
    assert.deepEqual(plain(L.terminalCommand(['btop', '-p', '1'])),
        ['sh', '-c', 'exec kitty -e "$@"', 'sh', 'btop', '-p', '1']);
    assert.deepEqual(plain(L.terminalCommand(['btop'], 'foot')),
        ['sh', '-c', 'exec foot -e "$@"', 'sh', 'btop']);
});

// El lanzador que entiende frases, como `aiHits` del prototipo.
test('ai_rows_action_or_ask', () => {
    const d = { l: 'Apagar en 30 minutos', i: 'power_settings_new' };
    assert.deepEqual(plain(L.aiRows('apagá en 30 minutos', d, 'Pide confirmación')),
        [{ t: 'Apagar en 30 minutos', i: 'power_settings_new', s: 'Pide confirmación', c: 0, icon: '', entry: null, ai: 'act', q: 'apagá en 30 minutos' }]);
    assert.deepEqual(plain(L.aiRows('  qué es wayland ', null, '')),
        [{ t: 'Preguntar a la IA: «qué es wayland»', i: 'auto_awesome', s: '', c: 0, icon: '', entry: null, ai: 'ask', q: 'qué es wayland' }]);
    // Corto, una sola palabra o una cuenta: nada.
    for (const q of ['', 'abc', 'firefox', '=2+2 y algo'])
        assert.deepEqual(plain(L.aiRows(q, null, '')), [], q);
    assert.deepEqual(plain(L.aiRows('zen', d, 'x')), []);
});

test('ai_rows_go_first_for_actions_or_without_apps', () => {
    const apps = ['a', 'b', 'c', 'd', 'e', 'f'].map(t => ({ t }));
    const act = [{ t: 'x', ai: 'act' }], ask = [{ t: 'y', ai: 'ask' }];
    assert.deepEqual(plain(L.withAi(apps, act)).map(h => h.t), ['x', 'a', 'b', 'c', 'd', 'e']);
    assert.deepEqual(plain(L.withAi(apps, ask)).map(h => h.t), ['a', 'b', 'c', 'd', 'e', 'y']);
    assert.deepEqual(plain(L.withAi([], ask)).map(h => h.t), ['y']);
    assert.equal(L.withAi(apps, []), apps);
});

// «instalar btop» ofrece buscarlo en Paquetes, arriba de todo (`runL` del prototipo).
test('install_row_goes_first', () => {
    const apps = ['a', 'b', 'c', 'd', 'e', 'f'].map(t => ({ t }));
    const r = plain(L.withInstall(apps, 'instalar btop'));
    assert.equal(r.length, 6);
    assert.deepEqual(r[0], { t: 'Buscar «btop» en Paquetes', i: 'package_2', s: 'Repos oficiales y AUR', c: 0, icon: '', entry: null, pk: 'btop' });
    assert.deepEqual(r.slice(1).map(h => h.t), ['a', 'b', 'c', 'd', 'e']);
    assert.equal(L.withInstall(apps, 'btop'), apps);
    assert.equal(L.withInstall(apps, 'instalar'), apps);
    assert.deepEqual(plain(L.withInstall([], 'install neovim')).map(h => h.pk), ['neovim']);
});

test('wanted_reads_install_phrases', () => {
    for (const [q, n] of [['instalar btop', 'btop'], ['  instala neovim ', 'neovim'], ['instalá obs-studio', 'obs-studio'],
        ['install visual-studio-code-bin', 'visual-studio-code-bin'], ['INSTALAR Btop', 'Btop'], ['instalar lib32-gcc@x_1.2+', 'lib32-gcc@x_1.2+']])
        assert.equal(L.wanted(q), n, q);
    for (const q of ['', 'instalar', 'instalar ', 'instalar dos cosas', 'desinstalar btop', 'instalar ../x', 'btop', 'instalarbtop'])
        assert.equal(L.wanted(q), '', q);
});

test('wanted_matches_the_prototype_pattern', () => {
    // La misma expresión que `runL` del prototipo.
    assert.ok(html.includes(String.raw`/^\s*(instal(?:a|á|ar)|install)\s+([a-z0-9@._+-]+)\s*$/i`));
});
