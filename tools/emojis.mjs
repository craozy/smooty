// Genera shell/data/emojis.json: los emojis de Unicode en su orden, con su categoría, si
// aceptan tono de piel y sus nombres y palabras para buscar en castellano, inglés y portugués.
//
// Uso: node tools/emojis.mjs [carpeta]
//
// Baja (o lee de `carpeta`, si ya están ahí) el emoji-test.txt de Unicode y las anotaciones de
// CLDR (cldr-json) de es, es-419, en y pt. Los datos son de Unicode, Inc., con la licencia de
// shell/data/LICENSE-UNICODE.txt. Para cambiar de versión, cambiar EMOJI y CLDR, correrlo de
// nuevo y revisar lo que dice al final.
import { readFile, writeFile } from 'node:fs/promises';
import { existsSync } from 'node:fs';
import { load } from '../shell/tests/run.mjs';

const EMOJI = '17.0.0';
const CLDR = '48.1.0';
const raiz = new URL('../', import.meta.url);
const carpeta = process.argv[2];

const FUENTES = {
    'emoji-test.txt': `https://unicode.org/Public/${EMOJI}/emoji/emoji-test.txt`
};
for (const l of ['es', 'es-419', 'en', 'pt']) {
    const base = `https://raw.githubusercontent.com/unicode-org/cldr-json/${CLDR}/cldr-json`;
    FUENTES[`ann-${l}.json`] = `${base}/cldr-annotations-full/annotations/${l}/annotations.json`;
    FUENTES[`der-${l}.json`] = `${base}/cldr-annotations-derived-full/annotationsDerived/${l}/annotations.json`;
}

async function traer(nombre) {
    if (carpeta && existsSync(`${carpeta}/${nombre}`))
        return readFile(`${carpeta}/${nombre}`, 'utf8');
    const r = await fetch(FUENTES[nombre]);
    if (!r.ok)
        throw new Error(`${FUENTES[nombre]}: ${r.status}`);
    const texto = await r.text();
    if (carpeta)
        await writeFile(`${carpeta}/${nombre}`, texto);
    return texto;
}

// La lógica de los tonos es la de la shell: así se revisa que reproduzca lo de Unicode.
const E = load(new URL('shell/panels/emojis.js', raiz));
const cats = E.CATS.map(c => c[0]).filter(c => c !== 'rec' && c !== 'kao');

// El grupo de Unicode → la categoría del selector. Actividades va con Objetos; Componentes
// (tonos y peinados sueltos) no se muestra.
function categoria(grupo, subgrupo) {
    if (grupo === 'Smileys & Emotion')
        return subgrupo === 'heart' ? 'cor' : 'caras';
    return {
        'People & Body': 'gestos',
        'Animals & Nature': 'ani',
        'Food & Drink': 'com',
        'Travel & Places': 'via',
        'Activities': 'obj',
        'Objects': 'obj',
        'Symbols': 'sim',
        'Flags': 'ban'
    }[grupo] || '';
}

const TONO = /[\u{1F3FB}-\u{1F3FF}]/gu;

// Los emojis completos (fully-qualified), en orden. Los que tienen tono se guardan aparte, para
// saber qué emoji acepta tono y dónde va.
const lineas = (await traer('emoji-test.txt')).split('\n');
let grupo = '', subgrupo = '';
const base = [], tonos = new Map();
for (const linea of lineas) {
    let m;
    if ((m = linea.match(/^# group: (.+)$/))) {
        grupo = m[1].trim();
    } else if ((m = linea.match(/^# subgroup: (.+)$/))) {
        subgrupo = m[1].trim();
    } else if ((m = linea.match(/^([0-9A-F ]+);\s*fully-qualified\s*#/))) {
        const e = String.fromCodePoint(...m[1].trim().split(/\s+/).map(h => parseInt(h, 16)));
        const c = categoria(grupo, subgrupo);
        const t = e.match(TONO);
        if (!c)
            continue;
        if (t) {
            // Solo los de un tono para todos.
            if (t.every(x => x === t[0])) {
                const k = E.clave(e);
                if (!tonos.has(k))
                    tonos.set(k, {});
                tonos.get(k)[E.TONOS.indexOf(t[0])] = e;
            }
        } else {
            base.push({ e, c });
        }
    }
}

// Dónde va el tono: la regla de emojis.js que da los cinco de Unicode.
let sinRegla = [];
for (const x of base) {
    const v = tonos.get(E.clave(x.e));
    x.t = 0;
    if (!v)
        continue;
    x.t = [1, 2].find(t => [1, 2, 3, 4, 5].every(i => v[i] === E.conTono(x.e, t, i))) || 0;
    if (!x.t)
        sinRegla.push(x.e);
}

// Nombre y palabras en cada idioma: las anotaciones (o las derivadas: banderas, tonos,
// profesiones…), con y sin FE0F.
async function anotaciones(l) {
    const a = JSON.parse(await traer(`ann-${l}.json`)).annotations.annotations;
    const d = JSON.parse(await traer(`der-${l}.json`)).annotationsDerived.annotations;
    return e => a[e] || a[e.replace(/\uFE0F/g, '')] || d[e] || d[e.replace(/\uFE0F/g, '')] || null;
}

const es = await anotaciones('es'), es419 = await anotaciones('es-419');
const en = await anotaciones('en'), pt = await anotaciones('pt');
const minus = s => s.toLowerCase();

// "nombre\tpalabras": las palabras sin repetir y sin las del nombre. Sin anotación, el nombre de
// otro idioma (al final, el de Unicode en inglés) para que igual se pueda buscar.
function texto(anots, e) {
    const vistos = anots.map(f => f(e)).filter(Boolean);
    if (!vistos.length)
        return null;
    const tts = vistos.find(v => v.tts && v.tts.length);
    const nombre = tts ? tts.tts[0] : vistos[0].default[0];
    const enNombre = new Set(E.palabras(nombre));
    const extra = [];
    for (const v of vistos) {
        for (const k of v.default || []) {
            for (const w of minus(k).split(/\s+/)) {
                if (w && !E.palabras(w).every(p => enNombre.has(p)) && extra.indexOf(w) < 0)
                    extra.push(w);
            }
        }
    }
    return extra.length ? `${nombre}\t${extra.join(' ')}` : nombre;
}

const faltan = { es: 0, en: 0, pt: 0 };
const datos = { fuente: `Unicode emoji ${EMOJI}, CLDR ${CLDR}`, cats, e: [], c: '', t: '', es: [], en: [], pt: [] };
for (const x of base) {
    const textos = { es: texto([es419, es], x.e), en: texto([en], x.e), pt: texto([pt], x.e) };
    for (const l in textos) {
        if (!textos[l]) {
            faltan[l]++;
            textos[l] = textos.en || textos.es || textos.pt || x.e;
        }
    }
    datos.e.push(x.e);
    datos.c += cats.indexOf(x.c);
    datos.t += x.t;
    for (const l in textos)
        datos[l].push(textos[l]);
}

const salida = new URL('shell/data/emojis.json', raiz);
await writeFile(salida, JSON.stringify(datos) + '\n');
const kb = Math.round(JSON.stringify(datos).length / 1024);
console.log(`${datos.e.length} emojis (${[...datos.t].filter(t => t !== '0').length} con tono), ${kb} KB`);
console.log('Sin anotación (usan otro idioma):', JSON.stringify(faltan));
if (sinRegla.length)
    console.log(`Con tono pero sin regla (quedan sin tono): ${sinRegla.join(' ')}`);
