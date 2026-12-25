import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { load, plain } from './run.mjs';

const F = load(new URL('../core/iaf.js', import.meta.url));
const C = load(new URL('../core/config.js', import.meta.url));
const html = readFileSync(new URL('../../docs/prototipo/smooty.html', import.meta.url), 'utf8');
const proto = src => new Function(`return (${src})`)();

test('clip_actions_are_the_prototype_ones', () => {
    const CBA = proto(html.match(/const CBA=(\[.*?\]);/)[1]);
    assert.deepEqual(plain(F.CLIP).map(a => a.slice(0, 2)), CBA.map(a => a.slice(0, 2)));
    for (const a of F.CLIP) assert.ok(F.CLIP_ORDEN[a[0]], a[0]);
});

test('only_text_goes_to_the_clip_actions', () => {
    assert.equal(F.clipable({ kind: 'text', text: 'hola, te paso el link' }), true);
    assert.equal(F.clipable({ kind: 'text', text: 'https://mangowm.github.io/docs/' }), true);
    // Un color copiado o una imagen, no; tampoco lo vacío.
    assert.equal(F.clipable({ kind: 'text', text: '#7c4dff' }), false);
    assert.equal(F.clipable({ kind: 'image', text: '' }), false);
    assert.equal(F.clipable({ kind: 'text', text: '  \n ' }), false);
    assert.equal(F.clipable(null), false);
});

test('clip_request_has_the_order_and_only_the_text', () => {
    const r = plain(F.clipAsk('tr', 'hola, te paso el link', 'es'));
    assert.match(r.system, /^Si el texto está en castellano, traducilo al inglés; si está en otro idioma, traducilo al castellano\./);
    // Con la shell en otro idioma, va y viene entre ese y el castellano.
    assert.match(F.clipAsk('tr', 'x', 'en').system, /^Si el texto está en inglés, traducilo al castellano; si está en otro idioma, traducilo al inglés\./);
    assert.match(F.clipAsk('tr', 'x', 'pt').system, /^Si el texto está en portugués, traducilo al castellano; si está en otro idioma, traducilo al portugués\./);
    assert.match(F.clipAsk('co', 'x', 'en').system, /^Corregí/);
    assert.match(r.system, /Devolvé solo el texto resultante/);
    assert.deepEqual(r.messages, [{ role: 'user', text: 'hola, te paso el link' }]);
    // Lo muy largo se corta.
    assert.equal(F.clipAsk('re', 'x'.repeat(20000)).messages[0].text.length, F.CLIP_MAX);
    assert.equal(F.clipDone('co'), 'Corregido');
    assert.equal(F.clipDone('fo', s => s.toUpperCase()), 'MÁS FORMAL');
});

test('answers_lose_quotes_and_fences', () => {
    assert.equal(F.clean('  "Hi, I will send it tomorrow."\n'), 'Hi, I will send it tomorrow.');
    assert.equal(F.clean('«Hola»'), 'Hola');
    assert.equal(F.clean('“Hola”'), 'Hola');
    assert.equal(F.clean('```\nls -la\n```'), 'ls -la');
    // Comillas que son parte del texto quedan.
    assert.equal(F.clean('Dijo "hola" y se fue'), 'Dijo "hola" y se fue');
});

const nota = (key, app, title, body, reply) => ({ key, app, title, body, reply: !!reply, time: 0 });

test('summary_from_three_notes_newest_first', () => {
    const list = [nota('a', 'Telegram', 'Chat del equipo', '¿Subís el PR?', true), nota('b', 'Firefox', 'Descarga lista', 'cachyos.iso'), nota('c', '', 'Actualizaciones', '12 paquetes')];
    assert.equal(F.summarizable(list.slice(0, 2)), false);
    assert.equal(F.summarizable(list), true);
    const r = plain(F.summaryAsk(list, 'es'));
    assert.match(r.system, /^Resumí estos avisos/);
    assert.doesNotMatch(r.system, /Respondé en/);
    assert.equal(r.messages.length, 1);
    assert.equal(r.messages[0].role, 'user');
    assert.equal(r.messages[0].text, '1. Telegram: Chat del equipo — ¿Subís el PR? (espera respuesta)\n2. Firefox: Descarga lista — cachyos.iso\n3. Actualizaciones — 12 paquetes');
    assert.match(F.summaryAsk(list, 'en').system, /Respondé en inglés\.$/);
    assert.match(F.summaryAsk(list, 'pt').system, /Respondé en portugués\.$/);
    // Cambia si cambian los avisos, también si uno se actualiza.
    const k = F.summaryKey(list);
    assert.notEqual(F.summaryKey(list.slice(1)), k);
    assert.equal(F.summaryKey(list.map(n => Object.assign({}, n))), k);
    assert.notEqual(F.summaryKey([Object.assign({}, list[0], { body: 'Ya está' })].concat(list.slice(1))), k);
});

test('summary_takes_at_most_twenty_short_notes', () => {
    const list = Array.from({ length: 30 }, (_, i) => nota('k' + i, 'app', 't' + i, 'x'.repeat(900)));
    const lines = F.summaryAsk(list, 'es').messages[0].text.split('\n');
    assert.equal(lines.length, F.RESUMEN_MAX);
    assert.ok(lines[0].length < 400);
    assert.equal(JSON.parse(F.summaryKey(list)).length, F.RESUMEN_MAX);
});

test('palette_request_asks_for_json', () => {
    const r = plain(F.paletteAsk('atardecer en la playa', 'es'));
    assert.match(r.system, /"tono"/);
    // El nombre, en el idioma de la shell.
    assert.match(r.system, /dos o tres palabras en castellano/);
    assert.match(F.paletteAsk('x', 'en').system, /dos o tres palabras en inglés/);
    assert.match(F.paletteAsk('x', 'pt').system, /dos o tres palabras en portugués/);
    assert.match(r.system, /"croma"/);
    assert.deepEqual(r.messages, [{ role: 'user', text: 'atardecer en la playa' }]);
});

test('palette_answer_is_checked', () => {
    assert.deepEqual(plain(F.parsePalette('{"nombre":"Ámbar de atardecer","tono":45,"croma":0.15,"estilo":"vibrante","modo":null}')),
        { name: 'Ámbar de atardecer', h: 45, c: 0.15, estilo: 'vibrante', modo: '' });
    // Con bloque de código, fuera de rango, o con lo que no sirve.
    assert.deepEqual(plain(F.parsePalette('```json\n{"nombre":"","tono":-30.4,"croma":0.9,"estilo":"raro","modo":"oscuro"}\n```')),
        { name: 'Tu paleta', h: 330, c: 0.2, estilo: 'vibrante', modo: 'oscuro' });
    assert.deepEqual(plain(F.parsePalette('Acá va: {"tono":400,"croma":0.0001}')),
        { name: 'Tu paleta', h: 40, c: 0.006, estilo: 'vibrante', modo: '' });
    for (const bad of ['', 'no sé', '{"croma":0.1}', '{"tono":"azul","croma":0.1}', '{roto', '[1,2]'])
        assert.equal(F.parsePalette(bad), null, bad);
});

test('palette_changes_go_to_the_ia_theme', () => {
    const c = plain(C.DEF);
    assert.deepEqual(plain(F.paletteChanges({ name: 'Lavanda', h: 295, c: 0.13, estilo: 'vibrante', modo: '' }, c)),
        { fuente: 'tema', tema: 'ia', estilo: 'vibrante', modo: 'oscuro', iaPal: ['Lavanda', 295, 0.13] });
    assert.equal(F.paletteChanges({ name: 'x', h: 1, c: 0.1, estilo: 'sobrio', modo: 'claro' }, c).modo, 'claro');
    // Lo que se guarda para deshacer.
    assert.deepEqual(plain(F.paletteBefore(c)), { fuente: 'wallpaper', tema: 'jacaranda', estilo: 'vibrante', modo: 'oscuro', iaPal: [] });
    // Cinco muestras de claro a oscuro, como `palSw`.
    const s = plain(F.swatches(295, 0.13));
    assert.equal(s.length, 5);
    for (const x of s) assert.match(x, /^#[0-9a-f]{6}$/);
    assert.notEqual(s[0], s[4]);
});

test('create_explains_why_not', () => {
    const ia = plain(C.DEF.ia), ok = { ollama: 'ok', cloud: 'ok', images: true, provider: 'openai' };
    assert.equal(F.genWhy(ia, ok), '');
    assert.match(F.genWhy(Object.assign({}, ia, { motor: 'local' }), ok), /motor local/);
    assert.match(F.genWhy(ia, Object.assign({}, ok, { cloud: 'sin_clave' })), /^Falta la clave de Anthropic Claude/);
    // Con la clave guardada pero la nube con error, no es la clave lo que falta.
    assert.equal(F.genWhy(ia, Object.assign({}, ok, { cloud: 'error' })), 'Anthropic Claude no responde: revisá la clave y la conexión en Ajustes → Inteligencia artificial.');
    assert.match(F.genWhy(Object.assign({}, ia, { proveedor: 'anthropic' }), Object.assign({}, ok, { images: false })), /^Anthropic Claude no crea imágenes/);
    assert.match(F.genPrompt('un bosque con neblina violeta'), /un bosque con neblina violeta$/);
    assert.match(F.genPrompt('x'), /sin texto/);
});

test('options_title_says_how_many_arrived', () => {
    assert.equal(F.genTitle(4, 'un faro'), 'Cuatro opciones para «un faro»');
    assert.equal(F.genTitle(1, 'un faro'), 'Una opción para «un faro»');
    assert.equal(F.genTitle(3, 'un faro'), '3 opciones para «un faro»');
});

test('dictation_wave_keeps_the_last_levels', () => {
    let l = [];
    for (let i = 0; i < 30; i++) l = F.pushLevel(l, i / 30);
    assert.equal(l.length, F.BARS);
    assert.equal(l[F.BARS - 1], 29 / 30);
    assert.equal(F.pushLevel([], 7)[0], 1);
    assert.equal(F.pushLevel([], -1)[0], 0);
    assert.equal(F.pushLevel([], NaN)[0], 0);
    // Lo dictado se escribe con wtype, sin pasar por un shell y sin caracteres de control.
    // Lo dictado va por la entrada de wtype, nunca en sus argumentos (se verían en /proc).
    assert.deepEqual(plain(F.TYPE), ['wtype', '-']);
    // Texto, sin que wl-copy adivine el tipo.
    assert.deepEqual(plain(F.COPY), ['wl-copy', '--type', 'text/plain']);
    assert.equal(F.dictText(' hola\n\u001b[2Jchau\tlisto\u007f '), 'hola [2Jchau listo');
    assert.equal(F.dictText('\n\t '), '');
    assert.equal(F.dictText(null), '');
});

test('shot_question_is_the_prototype_one', () => {
    assert.equal(F.SHOT_Q, html.match(/aiSend\('([^']+)',\{img:SC\.img/)[1]);
});
