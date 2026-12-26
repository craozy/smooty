import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { load, plain } from './run.mjs';

const A = load(new URL('../core/ia.js', import.meta.url));
const C = load(new URL('../core/config.js', import.meta.url));
const I = load(new URL('../i18n/i18n.js', import.meta.url));
const html = readFileSync(new URL('../../docs/prototipo/smooty.html', import.meta.url), 'utf8');
const proto = src => new Function(`return (${src})`)();

const ctx = { brillo: 70, volumen: 50 };
const intent = (s, c) => plain(A.intent(s, c || ctx));

test('models_providers_and_functions_are_the_prototype_ones', () => {
    const LM = proto(html.match(/^const LM=(\[.*?\]);$/m)[1]);
    assert.deepEqual(plain(A.LM), LM.map(m => m.slice(0, 4)));
    // Los proveedores del prototipo, con los modelos de verdad del núcleo (`core/src/ai`): el
    // primero de cada uno es el de fábrica del núcleo, el que se usa con `modeloNube` vacío.
    const PROV = proto(html.match(/^const PROV=(\{.*?\});$/m)[1]);
    assert.deepEqual(plain(A.PROVIDERS), Object.keys(PROV));
    for (const p of Object.keys(PROV))
        assert.deepEqual(plain(A.PROV[p]).slice(0, 2), PROV[p].slice(0, 2), p);
    assert.deepEqual(plain(A.PROVIDERS).map(p => A.PROV[p][2][0][0]), ['claude-sonnet-5-6', 'gpt-6.2-sol', 'gemini-4-neon', 'anthropic/claude-sonnet-5.6']);
    assert.deepEqual(plain(A.PROV.openrouter[2]).map(m => m[0]), ['anthropic/claude-sonnet-5.6', 'openai/gpt-6.2-sol', 'google/gemini-4-neon', 'openrouter/auto']);
    const AIF = proto(html.match(/^const AIF=(\[.*?\]);$/m)[1]);
    // Las funciones son las de la config; "Ordenar ventanas" va con el asistente.
    const keys = { asis: 'asistente', run: 'lanzador', shot: 'captura', clip: 'clip', dict: 'dictado', noti: 'avisos', gen: 'crear', pal: 'paleta', term: 'terminal' };
    // El dictado se toca y se vuelve a tocar (no todos los compositores avisan al soltar).
    const dict = AIF.find(f => f[0] === 'dict');
    dict[2] = 'Tocá Super + H, hablá y volvé a tocar; siempre local';
    assert.deepEqual(plain(A.FUNCS), AIF.filter(f => f[0] in keys).map(f => [keys[f[0]], ...f.slice(1)]));
    assert.deepEqual(plain(A.FUNCS).map(f => f[0]), Object.keys(plain(C.DEF.ia.funciones)));
    const SUG = proto(html.match(/^const SUG=(\[.*?\]);$/m)[1]);
    assert.deepEqual(plain(A.SUG), SUG);
});

// La combinación de la descripción del asistente y del dictado es la que tienen en Atajos; sin
// saberla, la de fábrica.
test('function_descriptions_show_the_current_keys', () => {
    const f = id => plain(A.FUNCS).find(x => x[0] === id);
    assert.equal(A.funcDesc(f('asistente'), []), 'Super + A abre el chat; puede cambiar ajustes y abrir apps');
    assert.equal(A.funcDesc(f('dictado')), 'Tocá Super + H, hablá y volvé a tocar; siempre local');
    const rows = [{ id: 'asistente', keys: 'Super + Mayús + I' }, { id: 'dictado', keys: 'Super + V' }, { id: 'fondo', keys: 'Super + W' }];
    assert.equal(A.funcDesc(f('asistente'), rows), 'Super + Mayús + I abre el chat; puede cambiar ajustes y abrir apps');
    assert.equal(A.funcDesc(f('dictado'), rows), 'Tocá Super + V, hablá y volvé a tocar; siempre local');
    assert.equal(A.funcDesc(f('clip'), rows), 'Traducir, resumir, corregir y más formal');
    // Traducida, con los nombres de las teclas del idioma.
    const en = x => I.message('en', x), keys = k => I.keys('en', k);
    assert.equal(A.funcDesc(f('asistente'), rows, en, keys), 'Super + Shift + I opens the chat; it can change settings and open apps');
    assert.equal(A.funcDesc(f('asistente'), [], en, keys), 'Super + A opens the chat; it can change settings and open apps');
    // Sin combinación (vacía), la de fábrica.
    assert.equal(A.funcDesc(f('dictado'), [{ id: 'dictado', keys: '' }]), 'Tocá Super + H, hablá y volvé a tocar; siempre local');
});

test('motor_texts', () => {
    assert.equal(A.motorText('local'), 'Motor local');
    assert.equal(A.motorText('nube'), 'Motor en la nube');
    assert.equal(A.motorText('auto'), 'Automático: local y nube');
    assert.match(A.motorDesc('nube', 'OpenAI'), /^Todo va a OpenAI/);
});

test('engine_follows_motor_privacy_and_what_is_there', () => {
    const ia = plain(C.DEF.ia);
    const both = { ollama: 'ok', cloud: 'ok', images: true };
    assert.equal(A.engine('rapido', ia, both), 'local');
    assert.equal(A.engine('pesado', ia, both), 'nube');
    assert.equal(A.engine('gen', ia, both), 'nube');
    assert.equal(A.engine('clip', ia, both), 'local');
    assert.equal(A.engine('dict', ia, both), 'local');
    // Lo privado nunca va a la nube, ni de respaldo.
    assert.equal(A.engine('clip', ia, { ollama: 'sin_ollama', cloud: 'ok' }), 'none');
    assert.equal(A.engine('clip', Object.assign({}, ia, { privClip: 0 }), { ollama: 'sin_ollama', cloud: 'ok' }), 'nube');
    // Si el elegido no está, el otro; si ninguno, ninguno.
    assert.equal(A.engine('pesado', ia, { ollama: 'ok', cloud: 'sin_clave' }), 'local');
    assert.equal(A.engine('rapido', ia, { ollama: 'apagado', cloud: 'ok' }), 'nube');
    assert.equal(A.engine('rapido', ia, { ollama: '', cloud: '' }), 'none');
    assert.equal(A.engine('rapido', Object.assign({}, ia, { motor: 'nube' }), both), 'nube');
    // Un motor elegido a mano es el único: sin él, ninguno (el respaldo es solo de Automático).
    // Un modelo de la nube de Ollama no es el motor local, aunque Ollama esté prendido.
    const nubeOllama = Object.assign({}, ia, { modeloLocal: 'gpt-oss:120b-cloud' });
    assert.equal(A.engine('rapido', nubeOllama, both), 'nube');
    assert.equal(A.engine('clip', nubeOllama, both), 'none');
    assert.equal(A.engine('rapido', Object.assign({}, nubeOllama, { modeloLocal: 'gemma4:cloud', motor: 'local' }), both), 'none');
    assert.equal(A.engine('rapido', Object.assign({}, ia, { modeloLocal: 'qwen3-cloud:8b' }), { ollama: 'ok', cloud: '' }), 'none');
    assert.ok(A.isCloudModel(' GEMMA4:Cloud '));
    assert.ok(!A.isCloudModel('llama3.2:3b'));
    const local = Object.assign({}, ia, { motor: 'local' }), nube = Object.assign({}, ia, { motor: 'nube' });
    assert.equal(A.engine('rapido', local, { ollama: 'sin_ollama', cloud: 'ok' }), 'none');
    assert.equal(A.engine('pesado', local, { ollama: 'apagado', cloud: 'ok' }), 'none');
    assert.equal(A.engine('rapido', nube, { ollama: 'ok', cloud: 'sin_clave' }), 'none');
    assert.equal(A.engine('pesado', nube, { ollama: 'ok', cloud: 'error' }), 'none');
    // Lo privado sigue siendo local con el motor Nube.
    assert.equal(A.engine('clip', nube, { ollama: 'ok', cloud: 'ok' }), 'local');
    assert.equal(A.engine('captura', nube, { ollama: 'ok', cloud: 'ok' }), 'local');
    assert.equal(A.engine('pesado', Object.assign({}, ia, { motor: 'local' }), both), 'local');
    // Crear fondos: solo la nube con un proveedor que haga imágenes.
    assert.equal(A.engine('gen', ia, { ollama: 'ok', cloud: 'ok', images: false }), 'none');
    assert.equal(A.engine('gen', Object.assign({}, ia, { motor: 'local' }), both), 'none');
});

test('kind_of_a_question', () => {
    assert.equal(A.kind('¿Qué es Wayland?'), 'rapido');
    assert.equal(A.kind('Explicame cómo funciona Rust'), 'pesado');
    assert.equal(A.kind('Resumime los avisos'), 'avisos');
    assert.equal(A.kind('x'.repeat(81)), 'pesado');
});

test('rules_understand_the_common_orders', () => {
    assert.deepEqual(intent('Poné el modo claro'), { accion: 'modo', valor: 'claro' });
    assert.deepEqual(intent('tema oscuro'), { accion: 'modo', valor: 'oscuro' });
    assert.deepEqual(intent('Bajá el brillo al 40'), { accion: 'brillo', valor: 40 });
    assert.deepEqual(intent('bajá el brillo'), { accion: 'brillo', valor: 50 });
    assert.deepEqual(intent('subí el brillo', { brillo: 95, volumen: 0 }), { accion: 'brillo', valor: 100 });
    assert.deepEqual(intent('brillo al 1'), { accion: 'brillo', valor: 5 });
    assert.deepEqual(intent('volumen al 30'), { accion: 'volumen', valor: 30 });
    assert.deepEqual(intent('subí el volumen'), { accion: 'volumen', valor: 70 });
    assert.deepEqual(intent('activá no molestar'), { accion: 'no_molestar', valor: true });
    assert.deepEqual(intent('sacá el no molestar'), { accion: 'no_molestar', valor: false });
    assert.deepEqual(intent('prendé la luz cálida'), { accion: 'luz_calida', valor: true });
    assert.deepEqual(intent('apagá la luz calida'), { accion: 'luz_calida', valor: false });
    assert.deepEqual(intent('Cambiá el fondo'), { accion: 'fondo' });
    assert.deepEqual(intent('fondos con montañas'), { accion: 'buscar_fondos', texto: 'montañas' });
    assert.deepEqual(intent('buscá wallpapers de gatos'), { accion: 'buscar_fondos', texto: 'gatos' });
    assert.deepEqual(intent('Armame el escritorio para programar'), { accion: 'escritorio' });
    assert.deepEqual(intent('ordená las ventanas'), { accion: 'escritorio' });
    assert.deepEqual(intent('Apagá en 30 minutos'), { accion: 'apagar', minutos: 30 });
    assert.deepEqual(intent('apagate en 2 horas'), { accion: 'apagar', minutos: 120 });
    assert.deepEqual(intent('cancelá el apagado de 30 min'), { accion: 'cancelar_apagado' });
    assert.deepEqual(intent('Abrí Zen en el escritorio 2'), { accion: 'abrir', app: 'zen', espacio: 2 });
    assert.deepEqual(intent('abrí la terminal'), { accion: 'abrir', app: 'terminal' });
    assert.deepEqual(intent('abrime firefox'), { accion: 'abrir', app: 'firefox' });
    assert.deepEqual(intent('abrí el navegador'), { accion: 'abrir', app: 'navegador' });
    assert.deepEqual(intent('abrí el código en el espacio 3'), { accion: 'abrir', app: 'editor', espacio: 3 });
});

test('rules_leave_the_rest_to_the_model', () => {
    for (const s of ['¿Qué es Wayland?', 'apagá', 'apagá en 3000 minutos', 'abrí la heladera', 'contame un chiste', '', 'brillo'])
        assert.equal(A.intent(s, ctx), null, s);
});

test('the_model_can_only_answer_actions_from_the_list', () => {
    assert.deepEqual(plain(A.fromModel('{"accion":"modo","valor":"claro"}')), { action: { accion: 'modo', valor: 'claro' } });
    assert.deepEqual(plain(A.fromModel('```json\n{"accion": "volumen", "valor": 33.6}\n```')), { action: { accion: 'volumen', valor: 34 } });
    assert.deepEqual(plain(A.fromModel(' {"accion":"abrir","app":"Firefox","espacio":2,"extra":"rm -rf /"} ')), { action: { accion: 'abrir', app: 'Firefox', espacio: 2 } });
    // Con texto alrededor, o dentro de una lista: el primer objeto con "accion".
    assert.deepEqual(plain(A.fromModel('Dale, lo pongo: {"accion":"modo","valor":"oscuro"} ¡listo!')), { action: { accion: 'modo', valor: 'oscuro' } });
    assert.deepEqual(plain(A.fromModel('Mirá:\n```json\n{"accion":"no_molestar","valor":true}\n```\nY nada más.')), { action: { accion: 'no_molestar', valor: true } });
    assert.deepEqual(plain(A.fromModel('{"x":{"y":"}"}} y después {"accion":"fondo"}')), { action: { accion: 'fondo' } });
    assert.deepEqual(plain(A.fromModel('[{"accion":"luz_calida","valor":false}]')), { action: { accion: 'luz_calida', valor: false } });
    // Un objeto con "accion" que no es de la lista: no se hace nada.
    for (const t of ['{"accion":"comando","cmd":"rm -rf ~"}', 'Listo: {"accion":"apagar","minutos":0}', '{"accion":"abrir","app":""}',
        '{"accion":"abrir","app":"a\\nb"}', '{"accion":"brillo","valor":"40"}', '{"accion":"modo","valor":"azul"}'])
        assert.deepEqual(plain(A.fromModel(t)), { action: null }, t);
    // Todo lo demás es la respuesta, tal cual: listas, código, JSON sin "accion", llaves sueltas.
    for (const t of ['Wayland es…', 'Usá {llaves} así', '', '[1, 2, 3] son los primeros', '[1]', '{roto',
        '{"nombre":"Smooty"}', 'En JS: `function f() { return 1; }`', '```js\nconst a = { b: 1 };\n```', '"accion" suelto'])
        assert.equal(A.fromModel(t), null, t);
});

test('validate_keeps_only_known_fields_and_ranges', () => {
    assert.deepEqual(plain(A.validate({ accion: 'brillo', valor: 0 })), { accion: 'brillo', valor: 5 });
    assert.deepEqual(plain(A.validate({ accion: 'volumen', valor: 150 })), { accion: 'volumen', valor: 100 });
    assert.deepEqual(plain(A.validate({ accion: 'apagar', minutos: 30.4 })), { accion: 'apagar', minutos: 30 });
    assert.equal(A.validate({ accion: 'apagar', minutos: 2000 }), null);
    assert.deepEqual(plain(A.validate({ accion: 'abrir', app: 'zen', espacio: 99 })), { accion: 'abrir', app: 'zen' });
    assert.deepEqual(plain(A.validate({ accion: 'no_molestar', valor: false })), { accion: 'no_molestar', valor: false });
    assert.equal(A.validate({ accion: 'no_molestar', valor: 'si' }), null);
    assert.equal(A.validate({ accion: 'toString' }), null);
    assert.equal(A.validate(null), null);
    // El esquema que se le da al modelo nombra todas las acciones.
    for (const a of plain(A.ACCIONES))
        assert.ok(A.systemPrompt().indexOf('"accion":"' + a + '"') >= 0, a);
});

test('describe_says_what_each_action_does_and_which_ask_first', () => {
    const c = { now: new Date(2026, 11, 25, 21, 0), formato: '24', libre: 3 };
    const d = a => plain(A.describe(a, c));
    assert.deepEqual(d({ accion: 'modo', valor: 'claro' }), { l: 'Poner el modo claro', i: 'light_mode', conf: '', ok: '', ask: '', direct: false });
    assert.equal(d({ accion: 'brillo', valor: 40 }).l, 'Brillo al 40 %');
    assert.equal(d({ accion: 'volumen', valor: 40 }).l, 'Volumen al 40 %');
    assert.equal(d({ accion: 'abrir', app: 'zen', espacio: 2 }).l, 'Abrir Zen en el escritorio 2');
    assert.equal(d({ accion: 'abrir', app: 'navegador' }).l, 'Abrir Navegador');
    assert.equal(d({ accion: 'abrir', app: 'obsidian' }).l, 'Abrir Obsidian');
    assert.equal(d({ accion: 'buscar_fondos', texto: 'montañas' }).direct, true);
    const ap = d({ accion: 'apagar', minutos: 30 });
    assert.equal(ap.l, 'Apagar en 30 minutos');
    assert.equal(ap.conf, 'Apagar a las 21:30, en 30 minutos');
    assert.equal(ap.ok, 'Programar');
    assert.equal(ap.ask, 'Necesito que lo confirmes: el equipo se apagaría a las 21:30.');
    assert.equal(d({ accion: 'apagar', minutos: 90 }).l, 'Apagar en 1,5 h');
    const es = d({ accion: 'escritorio' });
    assert.equal(es.conf, 'Código, Terminal y Navegador en el espacio 3');
    assert.equal(es.ok, 'Armar');
    // Solo apagar y armar el escritorio piden confirmación.
    for (const a of [{ accion: 'modo', valor: 'oscuro' }, { accion: 'fondo' }, { accion: 'cancelar_apagado' }, { accion: 'no_molestar', valor: true }])
        assert.equal(d(a).conf, '', a.accion);
    assert.equal(A.needsConfirm({ accion: 'apagar', minutos: 1 }), true);
    assert.equal(A.needsConfirm({ accion: 'escritorio' }), true);
    assert.equal(A.needsConfirm({ accion: 'fondo' }), false);
});

// Un equipo de mentira: anota lo que se le pide.
function fakeEnv() {
    const log = [];
    const env = {
        log, cfg: { modo: 'oscuro', night: 0 }, bright: 70, hasBright: true, vol: 50, hasVol: true, dnd: false, shut: 0,
        get: k => env.cfg[k],
        set: o => { log.push(['set', o]); Object.assign(env.cfg, o); },
        brightness: () => env.hasBright ? env.bright : -1,
        setBrightness: p => { log.push(['brillo', p]); env.bright = p; },
        volume: () => env.hasVol ? env.vol : -1,
        setVolume: p => { log.push(['volumen', p]); env.vol = p; },
        getDnd: () => env.dnd,
        setDnd: on => { log.push(['dnd', on]); env.dnd = on; },
        nextWall: () => ({ name: 'Salar', undo: () => log.push(['fondo atrás']) }),
        open: (app, ws) => app === 'nada' ? null : { name: 'Zen Browser', ws: ws || 1, moved: !!ws },
        shutdown: min => { env.shut = min; log.push(['apagar', min]); return () => { env.shut = 0; log.push(['no apagar']); }; },
        cancelShutdown: () => {
            if (!env.shut)
                return null;
            const m = env.shut;
            env.shut = 0;
            log.push(['cancelar']);
            return () => { env.shut = m; };
        },
        desk: () => { log.push(['escritorio']); return 4; },
        webSearch: q => log.push(['web', q]),
        now: () => new Date(2026, 11, 25, 21, 0),
        formato: () => '24'
    };
    return env;
}

test('execute_does_it_and_undo_puts_it_back', () => {
    const env = fakeEnv();
    let r = A.execute({ accion: 'modo', valor: 'claro' }, env);
    assert.equal(env.cfg.modo, 'claro');
    assert.equal(r.t, 'modo claro');
    assert.equal(r.say, 'Listo, puse el modo claro. Los colores siguen saliendo del fondo.');
    r.undo();
    assert.equal(env.cfg.modo, 'oscuro');

    r = A.execute({ accion: 'brillo', valor: 40 }, env);
    assert.equal(env.bright, 40);
    assert.equal(r.say, 'Bajé el brillo del monitor al 40 %.');
    r.undo();
    assert.equal(env.bright, 70);

    r = A.execute({ accion: 'volumen', valor: 80 }, env);
    assert.equal(r.say, 'Subí el volumen al 80 %.');
    r.undo();
    assert.equal(env.vol, 50);

    r = A.execute({ accion: 'no_molestar', valor: true }, env);
    assert.equal(env.dnd, true);
    assert.equal(r.t, 'No molestar activado');
    r.undo();
    assert.equal(env.dnd, false);

    r = A.execute({ accion: 'luz_calida', valor: true }, env);
    assert.equal(env.cfg.night, 1);
    r.undo();
    assert.equal(env.cfg.night, 0);

    r = A.execute({ accion: 'fondo' }, env);
    assert.equal(r.say, 'Puse «Salar». Los colores de la shell ya siguen al fondo nuevo.');
    r.undo();
    assert.deepEqual(env.log.at(-1), ['fondo atrás']);
});

test('execute_without_undo_or_when_it_cannot', () => {
    const env = fakeEnv();
    env.hasBright = false;
    let r = A.execute({ accion: 'brillo', valor: 40 }, env);
    assert.equal(r.undo, null);
    assert.equal(r.t, '');
    assert.equal(r.say, 'No encontré un brillo que se pueda cambiar en esta pantalla.');
    assert.ok(!env.log.some(l => l[0] === 'brillo'));

    r = A.execute({ accion: 'abrir', app: 'zen', espacio: 2 }, env);
    assert.equal(r.say, 'Abrí Zen Browser en el escritorio 2 y te llevé ahí.');
    assert.equal(r.t, 'Zen Browser en el escritorio 2');
    assert.equal(r.undo, null);
    r = A.execute({ accion: 'abrir', app: 'nada' }, env);
    assert.equal(r.say, 'No encontré «nada» entre tus apps.');

    r = A.execute({ accion: 'cancelar_apagado' }, env);
    assert.equal(r.say, 'No había ningún apagado programado.');
    assert.equal(r.undo, null);

    r = A.execute({ accion: 'apagar', minutos: 30 }, env);
    assert.equal(env.shut, 30);
    assert.equal(r.t, 'apagado a las 21:30');
    r.undo();
    assert.equal(env.shut, 0);

    A.execute({ accion: 'apagar', minutos: 10 }, env);
    r = A.execute({ accion: 'cancelar_apagado' }, env);
    assert.equal(r.say, 'Listo, no se apaga.');
    assert.equal(env.shut, 0);
    r.undo();
    assert.equal(env.shut, 10);

    r = A.execute({ accion: 'escritorio' }, env);
    assert.equal(r.t, 'escritorio para programar');
    assert.equal(r.say, 'Abrí Código, Terminal y Navegador en el espacio 4.');

    r = A.execute({ accion: 'buscar_fondos', texto: 'montañas' }, env);
    assert.deepEqual(env.log.at(-1), ['web', 'montañas']);
    assert.equal(r.say, 'Abrí Fondos → Web con «montañas».');
});

test('history_goes_to_the_model_without_cards_or_pending_answers', () => {
    const msgs = [
        { r: 'yo', t: 'hola' },
        { r: 'ia', st: 'done', out: '¡Hola!' },
        { r: 'yo', t: 'poné el modo claro' },
        { r: 'ia', st: 'done', out: 'Listo.' },
        { r: 'yo', t: '¿qué es Wayland?' },
        { r: 'ia', st: 'think', out: '' }
    ];
    assert.deepEqual(plain(A.history(msgs)), [
        { role: 'user', text: 'hola' }, { role: 'assistant', text: '¡Hola!' },
        { role: 'user', text: 'poné el modo claro' }, { role: 'assistant', text: 'Listo.' },
        { role: 'user', text: '¿qué es Wayland?' }
    ]);
    const long = [];
    for (let i = 0; i < 30; i++)
        long.push({ r: i % 2 ? 'ia' : 'yo', t: 'm' + i, out: 'm' + i, st: 'done' });
    const h = plain(A.history(long));
    assert.equal(h.length, A.HISTORY);
    assert.equal(h[0].role, 'user');
});

test('suggestions_skip_what_was_asked_and_hide_while_answering', () => {
    assert.deepEqual(plain(A.suggestions([])), plain(A.SUG).slice(0, 6));
    const asked = [{ r: 'yo', t: 'Poné el modo claro' }, { r: 'ia', st: 'done' }];
    assert.deepEqual(plain(A.suggestions(asked)), plain(A.SUG).filter(s => s !== 'Poné el modo claro').slice(0, 3));
    assert.deepEqual(plain(A.suggestions([{ r: 'yo', t: 'x' }, { r: 'ia', st: 'stream' }])), []);
    // En otro idioma se compara con lo que se ve.
    const en = s => s === 'Cambiá el fondo' ? 'Change the wallpaper' : s;
    assert.ok(!plain(A.suggestions([{ r: 'yo', t: 'change the wallpaper' }, { r: 'ia', st: 'done' }], en)).includes('Cambiá el fondo'));
});

test('ollama_commands_use_the_chosen_model', () => {
    assert.equal(A.ollamaCommands('gemma3:4b', 'sin_ollama'), 'sudo pacman -S ollama\nsudo systemctl enable --now ollama\nollama pull gemma3:4b');
    assert.equal(A.ollamaCommands('gemma3:4b', 'apagado'), 'sudo systemctl enable --now ollama\nollama pull gemma3:4b');
});

test('config_local_default_is_the_first_model', () => {
    assert.equal(C.DEF.ia.modeloLocal, A.LM[0][0]);
    // Vacío: el de fábrica del núcleo.
    assert.equal(C.DEF.ia.modeloNube, '');
});

test('cloud_model_shown_and_stored', () => {
    const ia = plain(C.DEF.ia);
    // Vacío se ve como el de fábrica del proveedor; elegir ese guarda vacío.
    assert.equal(A.cloudModel(ia), 'claude-sonnet-5-6');
    assert.equal(A.cloudModel(Object.assign({}, ia, { proveedor: 'openrouter' })), 'anthropic/claude-sonnet-5.6');
    assert.equal(A.cloudModel(Object.assign({}, ia, { modeloNube: 'claude-opus-5-6' })), 'claude-opus-5-6');
    assert.equal(A.storedModel('anthropic', 'claude-sonnet-5-6'), '');
    assert.equal(A.storedModel('anthropic', 'claude-opus-5-6'), 'claude-opus-5-6');
    assert.equal(A.storedModel('openrouter', 'openrouter/auto'), 'openrouter/auto');
});

test('engine_name_next_to_the_chip', () => {
    const ia = plain(C.DEF.ia);
    assert.equal(A.engineName('local', ia), 'Llama 3.2 3B, en tu equipo');
    assert.equal(A.engineName('local', Object.assign({}, ia, { modeloLocal: 'mistral:7b' })), 'mistral:7b, en tu equipo');
    assert.equal(A.engineName('nube', ia), 'Claude Sonnet 5.6');
    assert.equal(A.engineName('nube', Object.assign({}, ia, { proveedor: 'gemini' })), 'Gemini 4 Neon');
    assert.equal(A.engineName('nube', Object.assign({}, ia, { proveedor: 'openrouter', modeloNube: 'x/y' })), 'x/y');
    assert.equal(A.engineName('reglas', ia), 'En tu equipo, sin modelo');
    assert.equal(A.engineName('none', ia), '');
});

// El apagado que ya tenía programado logind (`busctl get-property … ScheduledShutdown`).
test('scheduled_shutdown_from_logind', () => {
    const now = 1767000000000;
    assert.equal(A.scheduled('(st) "poweroff" 1767001800000000\n', now), 1767001800000);
    assert.equal(A.scheduled('(st) "dry-poweroff" 1767001800000000', now), 1767001800000);
    // Nada programado, uno pasado, un reinicio o algo que no se entiende: nada.
    for (const t of ['(st) "" 0', '(st) "poweroff" 1766999000000000', '(st) "reboot" 1767001800000000', 'roto', ''])
        assert.equal(A.scheduled(t, now), 0, t);
});

test('rules_leave_questions_to_the_model', () => {
    for (const s of ['¿cómo bajo el brillo?', '¿Qué es el modo oscuro?', 'cómo pongo el modo claro', 'qué hace no molestar',
        'explicame la luz cálida', '¿por qué se apaga en 30 minutos?', 'decime cómo cambiar el fondo', '¿cuál es el volumen?'])
        assert.equal(A.intent(s, ctx), null, s);
});

test('rules_un_n_is_relative', () => {
    assert.deepEqual(intent('bajá el brillo un 10'), { accion: 'brillo', valor: 60 });
    assert.deepEqual(intent('subí el volumen un 20 %'), { accion: 'volumen', valor: 70 });
    assert.deepEqual(intent('subí el brillo un 50', { brillo: 70, volumen: 0 }), { accion: 'brillo', valor: 100 });
    // Sin "un", el número es a cuánto.
    assert.deepEqual(intent('bajá el brillo al 10'), { accion: 'brillo', valor: 10 });
});

test('rules_a_un_n_is_absolute', () => {
    // "a un", "al", "en un": a cuánto; "un" solo: cuánto más o menos.
    assert.deepEqual(intent('bajá el brillo a un 30'), { accion: 'brillo', valor: 30 });
    assert.deepEqual(intent('poné el brillo en un 40'), { accion: 'brillo', valor: 40 });
    assert.deepEqual(intent('subí el volumen a un 50'), { accion: 'volumen', valor: 50 });
    assert.deepEqual(intent('subí el volumen un 10'), { accion: 'volumen', valor: 60 });
    assert.deepEqual(intent('bajá el volumen al un 5'), { accion: 'volumen', valor: 5 });
});

test('rules_en_un_n_depends_on_the_verb', () => {
    // Subir o bajar "en un N": cuánto más o menos; poner o dejar "en un N": a cuánto.
    assert.deepEqual(intent('subí el volumen en un 10'), { accion: 'volumen', valor: 60 });
    assert.deepEqual(intent('bajale el brillo en un 20'), { accion: 'brillo', valor: 50 });
    assert.deepEqual(intent('aumentá el volumen en un 5'), { accion: 'volumen', valor: 55 });
    assert.deepEqual(intent('dejá el volumen en un 15'), { accion: 'volumen', valor: 15 });
    assert.deepEqual(intent('ponelo el brillo en un 30'), { accion: 'brillo', valor: 30 });
    assert.deepEqual(intent('subí el brillo a un 90'), { accion: 'brillo', valor: 90 });
    assert.deepEqual(intent('bajá el brillo un 5'), { accion: 'brillo', valor: 65 });
    // "en un N" es cuánto más o menos solo con subir, bajar o aumentar; con cualquier otro
    // verbo (o sin verbo), a cuánto.
    for (const [t, accion] of [['poneme el brillo en un 30', 'brillo'], ['ponele el volumen en un 30', 'volumen'],
        ['dejame el brillo en un 30', 'brillo'], ['ponga el brillo en un 30', 'brillo'], ['el brillo en un 30', 'brillo'],
        ['quiero el volumen en un 30', 'volumen']])
        assert.deepEqual(intent(t), { accion: accion, valor: 30 }, t);
    assert.deepEqual(intent('subime el brillo en un 10'), { accion: 'brillo', valor: 80 });
    // "bajo" o "alto" como adjetivo no son verbos; con poné o dejá, gana eso.
    assert.deepEqual(intent('el brillo está bajo, ponelo en un 60'), { accion: 'brillo', valor: 60 });
    assert.deepEqual(intent('el brillo está bajo, subilo un 10'), { accion: 'brillo', valor: 80 });
    assert.deepEqual(intent('subí el volumen, dejalo en un 30'), { accion: 'volumen', valor: 30 });
    assert.deepEqual(intent('bajá el volumen en un 10'), { accion: 'volumen', valor: 40 });
});
