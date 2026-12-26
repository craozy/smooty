import test from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { load, plain } from './run.mjs';

const at = path => new URL('../' + path, import.meta.url);
const I = load(at('i18n/i18n.js'));
const LANGS = Object.keys(I.DICT);

// Los archivos de la shell, sin las pruebas.
const files = ext => readdirSync(at(''), { recursive: true })
    .filter(f => f.endsWith(ext) && !f.startsWith('tests/')).sort();
const read = f => readFileSync(at(f), 'utf8');
const holes = s => (s.match(/\{\d\}/g) || []).sort().join();

// Las claves de cada vez que aparece una en el diccionario de `lang`, leídas del texto del archivo:
// en el objeto ya cargado una repetida no se ve (gana la última, sin aviso).
function keysInSource(lang) {
    const src = read(`i18n/${lang}.js`);
    const body = src.slice(src.indexOf('var T = {') + 'var T = {'.length);
    const keys = [];
    let i = 0, depth = 1, last = null;
    while (i < body.length && depth > 0) {
        const c = body[i];
        if (c === '/' && body[i + 1] === '/') {
            i = body.indexOf('\n', i);
            continue;
        }
        if (c === "'" || c === '"') {
            let j = i + 1, text = '';
            while (body[j] !== c) {
                text += body[j] === '\\' ? body[++j] : body[j];
                j++;
            }
            last = text;
            i = j + 1;
            continue;
        }
        if (c === ':' && depth === 1 && last !== null)
            keys.push(last);
        if (c === '{')
            depth++;
        else if (c === '}')
            depth--;
        if (!/\s/.test(c))
            last = null;
        i++;
    }
    return keys;
}

test('dictionaries_have_no_repeated_keys', () => {
    for (const l of LANGS) {
        const keys = keysInSource(l);
        // Todas las del diccionario cargado se encontraron en el texto.
        assert.equal(new Set(keys).size, Object.keys(I.DICT[l]).length, l);
        assert.deepEqual(keys.filter((k, i) => keys.indexOf(k) !== i), [], l);
    }
});

test('language_from_choice_and_system', () => {
    assert.equal(I.resolve('auto', 'es_AR.UTF-8'), 'es');
    assert.equal(I.resolve('auto', 'pt_BR.UTF-8'), 'pt');
    assert.equal(I.resolve('auto', 'en_US.UTF-8'), 'en');
    // Uno que no está, o ninguno: inglés.
    for (const l of ['de_DE.UTF-8', 'C', '', null, undefined])
        assert.equal(I.resolve('auto', l), 'en');
    // Lo elegido gana.
    assert.equal(I.resolve('es', 'en_US.UTF-8'), 'es');
    assert.equal(I.resolve('raro', 'pt_PT'), 'pt');
});

test('config_offers_every_language', () => {
    const C = load(at('core/config.js'));
    assert.deepEqual(plain(C.ENUMS.lengua), ['auto', ...plain(I.NAMES).map(n => n[0])]);
    assert.deepEqual(['es', ...LANGS].sort(), plain(I.NAMES).map(n => n[0]).sort());
});

test('dictionaries_have_the_same_texts_and_holes', () => {
    const keys = Object.keys(I.DICT.en);
    for (const l of LANGS) {
        assert.deepEqual(Object.keys(I.DICT[l]), keys, l);
        for (const k of keys) {
            assert.equal(holes(I.DICT[l][k]), holes(k), l + ': ' + k);
            assert.notEqual(I.DICT[l][k], '', l + ': ' + k);
        }
    }
});

test('translate', () => {
    assert.equal(I.tr('en', 'Apagar'), 'Power off');
    assert.equal(I.tr('es', 'Apagar'), 'Apagar');
    assert.equal(I.tr('en', 'hace {0} min', [5]), '5 min ago');
    // Lo que no está, en español; lo que viene de afuera no toca los reemplazos.
    assert.equal(I.tr('en', 'Algo de {0}', ['x']), 'Algo de x');
    assert.equal(I.tr('en', 'Iniciando {0}…', ['$& {0}']), 'Starting $& {0}…');
    assert.equal(I.tr('en', 'toString'), 'toString');
    assert.equal(I.es('hace {0} h', 2), 'hace 2 h');
});

test('messages_from_the_core', () => {
    assert.equal(I.message('en', 'no está instalado cliphist'), 'cliphist is not installed');
    assert.equal(I.message('es', 'no está instalado cliphist'), 'no está instalado cliphist');
    // Un error adentro de otro.
    assert.equal(I.message('en', 'falló la grabación: no está instalado wf-recorder'),
        'the recording failed: wf-recorder is not installed');
    // Varios juntos, y uno que no se conoce.
    assert.equal(I.message('en', 'no está instalado grim; vaya a saber\nno está instalado slurp'),
        'grim is not installed; vaya a saber\nslurp is not installed');
    assert.equal(I.message('en', ''), '');
});

test('shortcuts', () => {
    assert.equal(I.keys('en', 'Super + Mayús + Espacio'), 'Super + Shift + Space');
    assert.equal(I.keys('es', 'Super + Mayús + Espacio'), 'Super + Mayús + Espacio');
    assert.equal(I.keys('en', 'Super + Q'), 'Super + Q');
});

// Todo lo que se traduce está en los diccionarios.
test('every_text_is_in_the_dictionaries', () => {
    const missing = new Set();
    const need = (s, from) => {
        if (/[a-záéíóúñ]/i.test(s) && !(s in I.DICT.en))
            missing.add(from + ': ' + s);
    };
    for (const f of files('.qml')) {
        for (const m of read(f).matchAll(/(?:I18n|Look)\.t\("((?:[^"\\]|\\.)*)"/g))
            need(m[1], f);
    }
    for (const f of files('.js')) {
        for (const m of read(f).matchAll(/(?:\btr|I\.es\))\('((?:[^'\\]|\\.)*)'/g))
            need(m[1], f);
        for (const m of read(f).matchAll(/\btr\([^()'"]*\? '([^']*)' : '([^']*)'\)/g))
            m.slice(1).forEach(s => need(s, f));
        for (const m of read(f).matchAll(/\btr\("((?:[^"\\]|\\.)*)"/g))
            need(m[1], f);
    }
    const S = load(at('settings/settings.js')), B = load(at('bar/bar.js')), C = load(at('core/config.js'));
    const P = load(at('settings/prompts.js')), W = load(at('wallpapers/wallpapers.js'));
    const D = load(at('settings/display.js')), T = load(at('panels/ctl.js')), F = load(at('panels/dash.js'));
    const R = load(at('core/rotacion.js'));
    for (const g of S.GROUPS) need(g[0], 'GROUPS');
    for (const s of S.SEC) need(s[1], 'SEC');
    for (const s of S.IDX) need(s[0], 'IDX');
    for (const [, styles, title] of Object.values(S.ST)) {
        need(title, 'ST');
        for (const s of styles) need(s[1], 'ST');
    }
    for (const list of Object.values(S.OPTS)) {
        for (const o of list) {
            [o.label, o.desc || '', S.optDesc(o, 'insignia'), ...(o.options || []).map(x => x[1])].forEach(s => need(s, 'OPTS'));
        }
    }
    for (const l of Object.values(B.LABEL)) need(l[0], 'LABEL');
    for (const m of C.MIN) need(m[1], 'MIN');
    for (const t of Object.values(C.TH)) need(t[0], 'TH');
    for (const p of P.STYLES) need(p[1], 'STYLES');
    for (const w of [...W.FROM, ...W.HU]) need(w[1], 'fondos');
    for (const o of [...D.VRR, ...D.ROTS]) need(o[1], 'display');
    for (const t of T.TILES) need(t[2], 'TILES');
    for (const o of [...R.CADA, ...R.ORDEN]) need(o[1], 'rotación');
    for (const d of [...F.DD, ...F.M3]) need(d, 'fechas');
    for (const d of ['Mayús', 'Espacio', 'Impr', 'Retroceso', 'Supr', 'flechas', 'Automática']) need(d, 'teclas');
    const Q = load(at('core/paquetes.js'));
    for (const f of [...Object.values(Q.PHASES), 'Empezando']) need(f, 'PHASES');
    const IF = load(at('core/iaf.js'));
    for (const a of IF.CLIP) [a[1], a[2]].forEach(x => need(x, 'CLIP'));
    need(IF.SHOT_Q, 'SHOT_Q');
    const A = load(at('core/ia.js'));
    for (const f of A.FUNCS) [f[1], f[2]].forEach(x => need(x, 'FUNCS'));
    for (const p of A.PRIV) [p[1], p[2], p[4]].forEach(x => need(x, 'PRIV'));
    for (const r of A.ROUTE) need(r[1], 'ROUTE');
    for (const o of [...A.MOTORES, ...A.WHISPER]) need(o[1], 'motores');
    for (const s of A.SUG) need(s, 'SUG');
    for (const a of A.APPS) need(a[1], 'APPS');
    need(A.PROV.openrouter[2].find(m => m[0] === 'openrouter/auto')[1], 'PROV');
    // Los nombres de los atajos los manda el núcleo.
    const binds = [...read('../core/src/config/binds.rs').matchAll(/^ {4}(?:action|mods_only)\(\s*"\w+",\s*"([^"]+)"/gm)];
    assert.ok(binds.length > 15, String(binds.length));
    for (const b of binds) need(b[1], 'binds.rs');
    assert.deepEqual([...missing], []);
});

// Los mensajes de los fondos de la web que manda el núcleo también se traducen.
test('web_wallpaper_messages_from_the_core', () => {
    const src = read('../core/src/sys/webwall.rs').split('#[cfg(test)]')[0];
    const msgs = [...src.matchAll(/"((?:[^"\\]|\\.)*)"/g)].map(m => m[1])
        .filter(t => /^[A-ZÁÉÍÓÚ]/.test(t) && t.includes(' ') && !t.includes('://'))
        .map(t => t.replace(/\{[^}]*\}/g, '{0}'));
    assert.ok(msgs.length > 15, String(msgs.length));
    const missing = msgs.filter(t => !(t in I.DICT.en));
    assert.deepEqual(missing, []);
    assert.equal(I.message('en', 'El sitio contestó con un error (503).'), 'The site answered with an error (503).');
    assert.equal(I.message('en', 'El sitio no respondió.'), 'The site did not respond.');
});

// Los mensajes de los paquetes que manda el núcleo también se traducen; lo que el núcleo lee
// de pacman y de AUR (en inglés) no es un mensaje.
test('package_messages_from_the_core', () => {
    // También los de las actualizaciones y la velocidad de internet, que usan lo mismo.
    const src = ['pkg.rs', 'upd.rs', 'netspeed.rs'].map(f => read('../core/src/sys/' + f).split('#[cfg(test)]')[0]).join('\n');
    const NO = [/^(Installed|Download) Size$/, /^Could not resolve host$/, /^Timeout was reached$/, /^Too many package results\.$/, /^Query arg too small\.$/, /^Downloaded PKGBUILD$/, /^Sorry, try again\.$/, / -Sua --noconfirm$/];
    const msgs = new Set();
    for (const m of src.matchAll(/"((?:[^"\\]|\\.)*)"/g)) {
        const s = m[1];
        if (/^[A-ZÁÉÍÓÚ¿{]/.test(s) && s.includes(' ') && /[a-záéíóúñ]{2}/.test(s) && !s.includes('://') && !NO.some(r => r.test(s))) {
            let n = 0;
            msgs.add(s.replace(/\{[^}]*\}/g, () => '{' + n++ + '}'));
        }
    }
    assert.ok(msgs.size > 20, String(msgs.size));
    assert.deepEqual([...msgs].filter(m => !(m in I.DICT.en)), []);
    assert.equal(I.message('en', 'Para AUR hace falta paru o yay.'), 'The AUR needs paru or yay.');
    assert.equal(I.message('pt', 'El instalador terminó con el código 1.'), 'O instalador terminou com o código 1.');
    assert.equal(I.message('en', 'Falta pacman-contrib para revisar actualizaciones.'), 'pacman-contrib is missing to check for updates.');
    assert.equal(I.message('pt', 'No se pudieron revisar las actualizaciones: la carpeta temporal no es segura'),
        'Não foi possível verificar as atualizações: a pasta temporária não é segura');
    // Los motivos que van adentro de otro mensaje ("No se pudo preparar la instalación: {0}"),
    // en minúscula: los errores que arma pkg.rs y los de la carpeta privada (files.rs).
    const inner = [...src.matchAll(/io::Error::(?:other\(|new\(\s*[\w:]+,\s*)"([^"]+)"/g)].map(m => m[1]);
    const files = read('../core/src/sys/files.rs').split('#[cfg(test)]')[0];
    inner.push(...[...files.matchAll(/const \w+: &str = "([a-záéíóú][^"]*)";/g)].map(m => m[1]));
    assert.ok(inner.length >= 4, String(inner));
    assert.deepEqual(inner.filter(m => !(m in I.DICT.en)), []);
    assert.equal(I.message('en', 'No se pudo preparar la instalación: la carpeta temporal no es segura'),
        'Couldn\'t prepare the installation: the temporary folder isn\'t safe');
    assert.equal(I.message('pt', 'Falló pacman: tardó demasiado'), 'O pacman falhou: demorou demais');
});

// Los mensajes de la IA que manda el núcleo (lo que dice "Sin motor" y los errores) también se
// traducen. Se sacan de `core/src/ai` como los de los fondos de la web; lo que no es un mensaje
// (encabezados, instrucciones para el modelo, nombres) no cuenta.
test('ai_messages_from_the_core', t => {
    assert.equal(I.message('en', 'Sin motor: elegiste el motor Local.'), 'No engine: you chose the Local engine.');
    assert.equal(I.message('en', 'Falta la clave de OpenAI: guardala en Ajustes → Inteligencia artificial.'),
        'The OpenAI key is missing: save it in Settings → Artificial intelligence.');
    assert.equal(I.message('pt', 'No se pudo hablar con OpenRouter: se cortó'), 'Não foi possível falar com OpenRouter: se cortó');
    // `SMOOTY_CORE_AI` permite probar contra la carpeta del núcleo de otra rama.
    const dir = process.env.SMOOTY_CORE_AI ? new URL('file://' + process.env.SMOOTY_CORE_AI.replace(/\/?$/, '/')) : at('../core/src/ai/');
    if (!existsSync(dir)) {
        t.diagnostic('core/src/ai todavía no está en esta rama: solo se revisan los ejemplos');
        return;
    }
    const NO = [/^(Content-Type|Authorization):/, /^Respondé /, /^Smooty \{/, /^Google Gemini$/, /^Ajustes → Inteligencia artificial$/,
        // Lo que muestra `Debug` de un pedido, no un mensaje.
        /^\{\} (ocultos|bytes)$/];
    const msgs = new Set();
    for (const f of readdirSync(dir).filter(f => f.endsWith('.rs') && !/^(tests|testing)\.rs$/.test(f))) {
        const src = readFileSync(new URL(f, dir), 'utf8').split('#[cfg(test)]')[0];
        for (const m of src.matchAll(/"((?:[^"\\]|\\.)*)"/g)) {
            // Las colas que se pegan a otro mensaje empiezan con un espacio.
            const s = m[1].replace(/^\s+/, '');
            // También los que empiezan con lo que cambia ("{who} no respondió a tiempo.").
            if (/^[A-ZÁÉÍÓÚ¿{]/.test(s) && s.includes(' ') && /[a-záéíóúñ]{2}/.test(s) && !s.includes('://') && !NO.some(r => r.test(s))) {
                let n = 0;
                msgs.add(s.replace(/\{[^}]*\}/g, () => '{' + n++ + '}'));
            }
        }
    }
    assert.ok(msgs.size > 20, String(msgs.size));
    assert.deepEqual([...msgs].filter(m => !(m in I.DICT.en)), []);
});

// "Sin motor" llega armado: la cabeza, el motivo de cada motor y la cola, unidos con espacios.
// Cada oración se traduce.
test('composed_no_engine_message_is_fully_translated', () => {
    const msg = 'Sin motor: elegiste el motor Local. Ollama no está prendido: prendelo con «sudo systemctl enable --now ollama». ' +
        'O cambiá el motor a Automático o Nube en Ajustes → Inteligencia artificial.';
    assert.equal(I.message('en', msg), 'No engine: you chose the Local engine. Ollama isn\'t running: start it with “sudo systemctl enable --now ollama”. ' +
        'Or switch the engine to Automatic or Cloud in Settings → Artificial intelligence.');
    assert.equal(I.message('pt', msg), 'Sem motor: você escolheu o motor Local. O Ollama não está ligado: ligue com “sudo systemctl enable --now ollama”. ' +
        'Ou mude o motor para Automático ou Nuvem em Configurações → Inteligência artificial.');
    const priv = 'Sin motor: esta función es privada y usa solo la IA local. Falta Ollama: instalalo con «sudo pacman -S ollama» y bajá un modelo con «ollama pull llama3.2:3b». ' +
        'Para usar la nube, apagá su privacidad en Ajustes → Inteligencia artificial.';
    assert.equal(I.message('en', priv), 'No engine: this feature is private and only uses the local AI. Ollama is missing: install it with “sudo pacman -S ollama” and pull a model with “ollama pull llama3.2:3b”. ' +
        'To use the cloud, turn off its privacy in Settings → Artificial intelligence.');
    // Un error con su motivo (": " y mayúscula) también.
    assert.equal(I.message('en', 'Sin motor. No se pudo hablar con Ollama: Connection refused'), 'No engine. Couldn\'t talk to Ollama: Connection refused');
    // Los motivos de la nube (429 y 401, de dos oraciones cada uno) con la cola.
    const r429 = 'Sin motor: elegiste el motor Nube. Anthropic pidió esperar (límite de uso). Probá en un rato. ' +
        'O cambiá el motor a Automático o Local en Ajustes → Inteligencia artificial.';
    assert.equal(I.message('en', r429), 'No engine: you chose the Cloud engine. Anthropic asked to wait (usage limit). Try again in a while. ' +
        'Or switch the engine to Automatic or Local in Settings → Artificial intelligence.');
    assert.equal(I.message('pt', r429), 'Sem motor: você escolheu o motor Nuvem. Anthropic pediu para esperar (limite de uso). Tente de novo daqui a pouco. ' +
        'Ou mude o motor para Automático ou Local em Configurações → Inteligência artificial.');
    const r401 = 'Sin motor: elegiste el motor Nube. La clave de OpenAI no es válida o no tiene permiso. Revisala en Ajustes → Inteligencia artificial. ' +
        'O cambiá el motor a Automático o Local en Ajustes → Inteligencia artificial.';
    assert.equal(I.message('en', r401), 'No engine: you chose the Cloud engine. The OpenAI key isn\'t valid or isn\'t allowed. Check it in Settings → Artificial intelligence. ' +
        'Or switch the engine to Automatic or Local in Settings → Artificial intelligence.');
    assert.equal(I.message('pt', r401), 'Sem motor: você escolheu o motor Nuvem. A chave da OpenAI não é válida ou não tem permissão. Confira em Configurações → Inteligência artificial. ' +
        'Ou mude o motor para Automático ou Local em Configurações → Inteligência artificial.');
    // La cola se reconoce aunque el motivo de antes no termine en punto (un error de la nube).
    const sinPunto = 'Sin motor: elegiste el motor Nube. OpenAI contestó con un error: Overloaded O cambiá el motor a Automático o Local en Ajustes → Inteligencia artificial.';
    assert.equal(I.message('en', sinPunto), 'No engine: you chose the Cloud engine. OpenAI answered with an error: Overloaded ' +
        'Or switch the engine to Automatic or Local in Settings → Artificial intelligence.');
    assert.equal(I.message('en', 'Ollama: Connection refused Para usar la nube, apagá su privacidad en Ajustes → Inteligencia artificial.'),
        'Ollama: Connection refused To use the cloud, turn off its privacy in Settings → Artificial intelligence.');
    // Un motivo que empieza con lo que cambia no se traga la oración de antes.
    assert.equal(I.message('en', 'Sin motor. Ollama no respondió a tiempo.'), 'No engine. Ollama didn\'t answer in time.');
    assert.equal(I.message('en', 'Sin motor. OpenRouter no respondió a tiempo.'), 'No engine. OpenRouter didn\'t answer in time.');
    // Lo que no se conoce queda como está, y una oración sola sigue igual.
    assert.equal(I.message('en', 'Algo raro. Otra cosa.'), 'Algo raro. Otra cosa.');
    assert.equal(I.message('en', 'Sin motor.'), 'No engine.');
});

// Los textos de las propiedades que se ven pasan por I18n.
test('no_visible_text_left_out', () => {
    const NAMES = ['Smooty', 'Matugen', 'Linux', 'latam', 'const suma', 'Ollama'];
    const loose = [];
    for (const f of files('.qml')) {
        read(f).split('\n').forEach((line, i) => {
            const m = /^\s*(?:(?:readonly )?property string )?(?:text|label|desc|title|placeholder|summary|body|name)\s*:(.*)$/.exec(line);
            if (!m || /objectName/.test(line))
                return;
            const rest = m[1].replace(/(?:I18n|Look)\.t\("(?:[^"\\]|\\.)*"/g, '');
            for (const s of rest.matchAll(/"((?:[^"\\]|\\.)*)"/g)) {
                if (/^[A-ZÁÉÍÓÚ¿¡]?[a-záéíóúñ]+.* |^[A-ZÁÉÍÓÚ][a-záéíóúñ]+/.test(s[1]) && !NAMES.some(n => s[1].startsWith(n)))
                    loose.push(f + ':' + (i + 1) + ': ' + s[1]);
            }
        });
    }
    assert.deepEqual(loose, []);
});
