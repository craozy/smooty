import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';
import { load, plain } from './run.mjs';

const C = load(new URL('../core/config.js', import.meta.url));
const def = plain(C.DEF);
const clean = raw => plain(C.sanitize(raw));

test('def_has_the_prototype_values', () => {
    assert.equal(def.barra, 'islas');
    assert.equal(def.espacios, 5);
    assert.deepEqual(def.mods, { izq: ['run', 'tags', 'title'], cen: ['clock'], der: ['ia', 'mus', 'tray', 'upd', 'ctl', 'bell', 'set'] });
    assert.deepEqual(plain(C.ZONES), ['izq', 'cen', 'der']);
    assert.equal(C.MO_KEYS.length, 17);
});

test('sanitize_defaults_on_garbage', () => {
    for (const raw of [null, '{', undefined, 7, 'null', '[1]', [1], '"hola"'])
        assert.deepEqual(clean(raw), def, `entrada: ${JSON.stringify(raw)}`);
});

test('sanitize_returns_a_fresh_copy', () => {
    for (const raw of [null, C.DEF]) {
        const c = C.sanitize(raw);
        assert.notEqual(c, C.DEF);
        assert.notEqual(c.mods, C.DEF.mods);
        c.mods.izq.push('pow');
        assert.deepEqual(plain(C.DEF), def);
    }
});

test('sanitize_keeps_valid_values_from_string_or_object', () => {
    const raw = { barra: 'continua', alto: 44, formato: '12', fondo: 3, letra: 'Rubik', espacios: 9 };
    const want = { ...def, ...raw };
    assert.deepEqual(clean(raw), want);
    assert.deepEqual(clean(JSON.stringify(raw)), want);
});

test('sanitize_drops_unknown_and_duplicate_mods', () => {
    const c = clean({ mods: { izq: ['run', 'foo', 'run', 'toString'], cen: ['run'], der: [] } });
    assert.deepEqual(c.mods, { izq: ['run'], cen: [], der: [] });
});

test('sanitize_empty_mods_restores_default', () => {
    for (const mods of [{ izq: [], cen: [], der: [] }, null, 'x', { izq: 'run' }])
        assert.deepEqual(clean({ mods }).mods, def.mods);
});

test('sanitize_bad_types', () => {
    const c = clean({ rebote: 'x', alto: 900, barra: 'otra' });
    assert.equal(c.rebote, 50);
    assert.equal(c.alto, 56);
    assert.equal(c.barra, 'islas');
});

test('sanitize_clips_every_range', () => {
    for (const [k, [min, max]] of Object.entries(plain(C.RANGES))) {
        assert.equal(clean({ [k]: -1000 })[k], min, k);
        assert.equal(clean({ [k]: 1000 })[k], max, k);
        for (const bad of [null, '40', true, {}]) assert.equal(clean({ [k]: bad })[k], def[k], k);
    }
    assert.equal(clean({ espacios: 3.6 }).espacios, 4);
});

test('sanitize_rejects_values_outside_each_enum', () => {
    for (const [k, values] of Object.entries(plain(C.ENUMS))) {
        assert.ok(values.includes(def[k]), k);
        for (const v of values) assert.equal(clean({ [k]: v })[k], v, k);
        for (const bad of ['otro', 4, -1, 1.5, null]) assert.equal(clean({ [k]: bad })[k], def[k], k);
    }
});

test('th_is_the_prototype_theme_table', () => {
    const html = readFileSync(new URL('../../docs/prototipo/smooty.html', import.meta.url), 'utf8');
    const proto = vm.runInNewContext(`(${html.match(/^const TH=(\{.*?\});/m)[1]})`);
    assert.deepEqual(plain(C.TH), plain(proto));
    // Más el de la paleta por descripción.
    assert.deepEqual(plain(C.ENUMS.tema), [...Object.keys(plain(C.TH)), 'ia']);
});

test('ia_palette_is_a_name_a_hue_and_a_chroma', () => {
    assert.deepEqual(def.iaPal, []);
    assert.deepEqual(clean({ iaPal: ['Lavanda', 295, 0.13] }).iaPal, ['Lavanda', 295, 0.13]);
    for (const bad of [null, 'x', ['Lavanda', 295], ['', 295, 0.1], ['x', 400, 0.1], ['x', 10, 0.5], ['x', '10', 0.1], [3, 10, 0.1], ['x'.repeat(41), 10, 0.1]])
        assert.deepEqual(clean({ iaPal: bad }).iaPal, [], JSON.stringify(bad));
});

test('sanitize_fondo_propio_is_a_string', () => {
    assert.equal(def.fondoPropio, '');
    assert.equal(clean({ fondoPropio: '/home/a/foto.png' }).fondoPropio, '/home/a/foto.png');
    for (const bad of [null, 3, true, {}, ['x']]) assert.equal(clean({ fondoPropio: bad }).fondoPropio, '');
});

test('every_key_is_validated', () => {
    const checked = [...Object.keys(C.RANGES), ...Object.keys(C.ENUMS), ...plain(C.STRINGS), ...plain(C.TIMES), ...Object.keys(C.COMPOUND), 'mods', 'grupos'].sort();
    assert.deepEqual(checked, Object.keys(def).sort());
});

test('leer_marks_a_broken_file_without_defaults', () => {
    for (const text of ['{', '', '{"alto": 44,}', 'null', '[1]', '7', '"hola"']) {
        const r = plain(C.leer(text, {}));
        assert.equal(r.roto, true, `texto: ${JSON.stringify(text)}`);
        assert.equal(r.c, undefined, `texto: ${JSON.stringify(text)}`);
        assert.ok(r.error, `texto: ${JSON.stringify(text)}`);
    }
});

test('leer_sanitizes_and_keeps_unsaved_changes', () => {
    assert.deepEqual(plain(C.leer('{"alto": 44, "rebote": 70}', {})), { roto: false, c: { ...def, alto: 44, rebote: 70 }, migrado: true });
    // Lo cambiado con set() y todavía sin guardar le gana a lo del disco.
    const r = plain(C.leer('{"alto": 44, "rebote": 70}', { rebote: 20, escala: 900 }));
    assert.deepEqual(r.c, { ...def, alto: 44, rebote: 20, escala: 130 });
});

test('def_has_the_stage_two_keys', () => {
    const want = { city: '', tapas: 1, dnd: 0, tn: '5', hist: 1, crit: 1, night: 0, warm: 60 };
    for (const [k, v] of Object.entries(want)) assert.equal(def[k], v, k);
    assert.deepEqual(plain(C.ENUMS.tn), ['3', '5', '10']);
    for (const k of ['tapas', 'dnd', 'hist', 'crit', 'night']) assert.deepEqual(plain(C.ENUMS[k]), [0, 1], k);
    assert.deepEqual(plain(C.RANGES.warm), [0, 100]);
    assert.ok(C.STRINGS.indexOf('city') >= 0);
});

test('sanitize_stage_two_keys', () => {
    const c = clean({ tn: '7', dnd: 2, warm: 300, city: 5 });
    assert.equal(c.tn, '5');
    assert.equal(c.dnd, 0);
    assert.equal(c.warm, 100);
    assert.equal(c.city, '');
    const ok = clean({ tn: '10', dnd: 1, warm: 20, city: 'Tucumán', night: 1 });
    assert.deepEqual([ok.tn, ok.dnd, ok.warm, ok.city, ok.night], ['10', 1, 20, 'Tucumán', 1]);
});

test('sanitize_rounds_warm', () => {
    assert.equal(clean({ warm: 33.6 }).warm, 34);
    assert.equal(clean({ warm: 33.4 }).warm, 33);
});

test('stage_four_defaults', () => {
    const want = {
        motor: 'smooty', carpeta: '', hor: 'manual', mas: 0, ruido: 0, mudas: [], lk: '10', so: '12', su: 'nunca',
        nav: '', ter: '', arc: '', ed: '', temas: { kitty: 1, gtk: 1, qt: 0, bordes: 1, nvim: 0, zen: 1, prompt: 0 }, promptEstilo: 'pildoras', terLetra: '', terTam: 0,
        cursor: 'sistema', curTema: '', curColor: 'oscuro', curSombra: 1, curTam: 24,
        sinLinea: [], plantillas: [], atajos: {}, teclado: '', generar: '', pantallas: {}, ses: '', dmw: 1, dmu: 1
    };
    for (const [k, v] of Object.entries(want)) assert.deepEqual(def[k], v, k);
    assert.deepEqual(plain(C.MIN), [['nunca', 'Nunca'], ['1', '1 minuto'], ['5', '5 minutos'], ['10', '10 minutos'],
        ['12', '12 minutos'], ['20', '20 minutos'], ['30', '30 minutos'], ['60', '1 hora']]);
    const html = readFileSync(new URL('../../docs/prototipo/smooty.html', import.meta.url), 'utf8');
    assert.deepEqual(plain(C.MIN), plain(vm.runInNewContext(html.match(/^const min=(\[.*?\]);/m)[1])));
    const minutos = plain(C.MIN).map(m => m[0]);
    const enums = {
        motor: ['smooty', 'matugen'], hor: ['manual', 'sol'], mas: [0, 1], ruido: [0, 1],
        lk: minutos, so: minutos, su: minutos, generar: ['', 'si', 'no'], dmw: [0, 1], dmu: [0, 1]
    };
    for (const [k, v] of Object.entries(enums)) assert.deepEqual(plain(C.ENUMS[k]), v, k);
    for (const k of ['carpeta', 'nav', 'ter', 'arc', 'ed', 'teclado', 'ses']) {
        assert.ok(C.STRINGS.indexOf(k) >= 0, k);
        assert.equal(clean({ [k]: 'x' })[k], 'x', k);
        assert.equal(clean({ [k]: 3 })[k], '', k);
    }
    assert.deepEqual(Object.keys(C.COMPOUND).sort(), ['atajos', 'favoritos', 'fondosEspacio', 'gmPrev', 'ia', 'iaPal', 'juegos', 'mudas', 'pantallas', 'plantillas', 'sinLinea', 'temas']);
});

test('per_workspace_wallpaper_keys', () => {
    // De fábrica todos los espacios usan el mismo.
    assert.equal(def.porEspacio, 'no');
    assert.deepEqual(def.fondosEspacio, {});
    assert.deepEqual(plain(C.ENUMS.porEspacio), ['no', 'si']);
    assert.equal(clean({ porEspacio: 'si' }).porEspacio, 'si');
    assert.equal(clean({ porEspacio: true }).porEspacio, 'no');
    // Espacio (de 1 a 99) → fondo de fábrica por su nombre o ruta de una imagen.
    const ok = { 1: 'salar', 2: '/home/x/mar.png', 10: '~/Fondos/a.jpg' };
    assert.deepEqual(clean({ fondosEspacio: ok }).fondosEspacio, { 1: 'salar', 2: '/home/x/mar.png', 10: '~/Fondos/a.jpg' });
    const malos = { 0: 'salar', '-1': 'salar', x: 'salar', '01': 'salar', 100: 'salar', 3: '', 4: 7, 5: null, 6: ['a'] };
    assert.deepEqual(clean({ fondosEspacio: { ...malos, 7: 'noche' } }).fondosEspacio, { 7: 'noche' });
    assert.deepEqual(clean({ fondosEspacio: { 8: 'x'.repeat(4097) } }).fondosEspacio, {});
    for (const bad of [null, 'a', 3, ['salar']]) assert.deepEqual(clean({ fondosEspacio: bad }).fondosEspacio, {}, JSON.stringify(bad));
});

test('animated_wallpaper_pause_key', () => {
    // De fábrica se pausan con una ventana en pantalla completa.
    assert.equal(def.pausaAnimados, 'completa');
    assert.deepEqual(plain(C.ENUMS.pausaAnimados), ['completa', 'ventana', 'nunca']);
    assert.equal(clean({ pausaAnimados: 'nunca' }).pausaAnimados, 'nunca');
    assert.equal(clean({ pausaAnimados: 'siempre' }).pausaAnimados, 'completa');
});

test('web_favourites_key', () => {
    assert.deepEqual(def.favoritos, []);
    const fav = (id, extra) => ({ source: 'wallhaven', id, title: '', query: 'mar', thumb: 'https://th.wallhaven.cc/lg/' + id + '.jpg', full: 'https://w.wallhaven.cc/full/' + id + '.png', w: 3840, h: 2160, ext: 'png', ...extra });
    assert.deepEqual(clean({ favoritos: [fav('a1'), fav('b2')] }).favoritos, [fav('a1'), fav('b2')]);
    // Solo lo conocido; sin título ni búsqueda, vacíos.
    const { title, query, ...sin } = fav('c3');
    assert.deepEqual(clean({ favoritos: [{ ...sin, otra: 1 }] }).favoritos, [fav('c3', { query: '' })]);
    assert.deepEqual(clean({ favoritos: [fav('c3', { title: 3, query: null })] }).favoritos, [fav('c3', { query: '' })]);
    const malos = [
        fav('d', { id: '' }), fav('d', { id: '../x' }), fav('d', { source: '' }), fav('d', { thumb: '' }),
        fav('d', { full: 'file:///etc/passwd' }), fav('d', { w: 0 }), fav('d', { h: 1.5 }), fav('d', { ext: 'exe' }),
        null, 'a1'
    ];
    for (const m of malos) assert.deepEqual(clean({ favoritos: [m] }).favoritos, [], JSON.stringify(m));
    // Sin repetir (el primero gana) y hasta 200.
    assert.deepEqual(clean({ favoritos: [fav('a1'), fav('a1', { w: 1920 })] }).favoritos, [fav('a1')]);
    assert.equal(clean({ favoritos: Array.from({ length: 205 }, (_, i) => fav('f' + i)) }).favoritos.length, 200);
    for (const bad of [null, 'a', { a: 1 }]) assert.deepEqual(clean({ favoritos: bad }).favoritos, [], JSON.stringify(bad));
});

test('sanitize_compound_keys', () => {
    assert.deepEqual(clean({ mudas: ['a', 'a', 3] }).mudas, ['a']);
    assert.deepEqual(clean({ sinLinea: ['kitty', '', null, 'gtk', 'kitty'] }).sinLinea, ['kitty', 'gtk']);
    for (const bad of [null, 'a', 3, { a: 1 }]) {
        assert.deepEqual(clean({ mudas: bad }).mudas, [], JSON.stringify(bad));
        assert.deepEqual(clean({ sinLinea: bad }).sinLinea, [], JSON.stringify(bad));
    }

    assert.deepEqual(clean({ temas: { kitty: 5, otro: 1 } }).temas, def.temas);
    assert.deepEqual(clean({ temas: { qt: 1, zen: 0, gtk: 0 }, zenDef: 1 }).temas, { kitty: 1, gtk: 0, qt: 1, bordes: 1, nvim: 0, zen: 0, prompt: 0 });
    for (const bad of [null, [1], 'x']) assert.deepEqual(clean({ temas: bad }).temas, def.temas);

    assert.deepEqual(clean({ atajos: { run: 7 } }).atajos, {});
    const largo = 'Super + ' + 'x'.repeat(53);
    assert.deepEqual(clean({ atajos: { run: 'Super + D', lock: largo, ctl: 'x'.repeat(60) } }).atajos, { run: 'Super + D', ctl: 'x'.repeat(60) });
    for (const bad of [null, ['Super'], 'x']) assert.deepEqual(clean({ atajos: bad }).atajos, {});

    const dp = { w: 2560, h: 1440, hz: 144, escala: 150, rot: 90, vrr: 'juego' };
    assert.deepEqual(clean({ pantallas: { 'DP-1': dp, 'X': { w: -1 } } }).pantallas, { 'DP-1': dp });
    const malos = [
        { ...dp, w: 0 }, { ...dp, h: 1.5 }, { ...dp, hz: 0 }, { ...dp, hz: '60' }, { ...dp, escala: 49 },
        { ...dp, escala: 301 }, { ...dp, rot: 45 }, { ...dp, vrr: 'a veces' }, null, 'DP-1'
    ];
    for (const m of malos) assert.deepEqual(clean({ pantallas: { 'DP-1': m } }).pantallas, {}, JSON.stringify(m));
    // Solo las claves conocidas.
    assert.deepEqual(clean({ pantallas: { 'DP-1': { ...dp, otra: 1 } } }).pantallas, { 'DP-1': dp });
    for (const bad of [null, [dp], 'x']) assert.deepEqual(clean({ pantallas: bad }).pantallas, {});

    const plantilla = i => ({ entrada: `/t/${i}.txt`, salida: `/o/${i}.txt` });
    const muchas = clean({ plantillas: Array.from({ length: 25 }, (_, i) => plantilla(i)) }).plantillas;
    assert.equal(muchas.length, 20);
    assert.deepEqual(muchas[19], plantilla(19));
    assert.deepEqual(clean({ plantillas: [plantilla(1), { entrada: '', salida: '/o' }, { entrada: '/t' }, 'x', { ...plantilla(2), otra: 1 }] }).plantillas,
        [plantilla(1), plantilla(2)]);
    for (const bad of [null, 'x', { entrada: '/t', salida: '/o' }]) assert.deepEqual(clean({ plantillas: bad }).plantillas, []);
});

test('sanitize_does_not_share_compound_values', () => {
    const raw = { mudas: ['a'], temas: { kitty: 0 }, pantallas: {}, plantillas: [], atajos: {}, sinLinea: [] };
    const c = C.sanitize(raw);
    for (const k of Object.keys(raw)) assert.notEqual(c[k], raw[k], k);
    const d = C.sanitize(null);
    d.temas.kitty = 0;
    d.mudas.push('x');
    assert.deepEqual(plain(C.DEF.temas), def.temas);
    assert.deepEqual(plain(C.DEF.mudas), []);
});

// Los colores de Zen pasaron a venir prendidos: un config.json de antes (sin `zenDef`) los
// prende una vez; después vale lo que elija la persona.
test('zen_turns_on_once_for_older_configs', () => {
    const old = clean({ temas: { kitty: 1, zen: 0 } });
    assert.equal(old.temas.zen, 1);
    assert.equal(old.zenDef, 1);
    assert.equal(old.temas.kitty, 1);
    const chosen = clean({ temas: { zen: 0 }, zenDef: 1 });
    assert.equal(chosen.temas.zen, 0);
    // Lo guardado ya lleva la marca: no se vuelve a prender.
    assert.equal(clean(JSON.parse(JSON.stringify(Object.assign(old, { temas: Object.assign({}, old.temas, { zen: 0 }) })))).temas.zen, 0);
    assert.equal(def.zenDef, 1);
    assert.equal(clean({ zenDef: 'x', temas: { zen: 0 } }).temas.zen, 1);
    const leido = C.leer('{"temas": {"zen": 0}}', {});
    assert.equal(leido.c.temas.zen, 1);
});

// Si la persona apagó Zen antes de que se leyera el archivo (un cambio sin guardar), el
// cambio gana: la marca no lo vuelve a prender.
test('zen_turned_off_before_reading_stays_off', () => {
    const viejo = '{"temas": {"kitty": 1, "zen": 0}}';
    const temas = { kitty: 1, gtk: 1, qt: 0, bordes: 1, nvim: 0, zen: 0, prompt: 0 };
    const leido = C.leer(viejo, { temas: temas });
    assert.equal(leido.c.temas.zen, 0);
    assert.equal(leido.c.zenDef, 1);
    // Otro cambio sin guardar no impide la migración.
    assert.equal(C.leer(viejo, { warm: 30 }).c.temas.zen, 1);
});

test('module_styles_keys', () => {
    const fabrica = { tags: 'formas', reloj: 'clasico', musica: 'clasico', estado: 'iconos', sistema: 'texto', bateria: 'si' };
    const enums = {
        tags: ['formas', 'pildoras', 'numeros', 'rastro'], reloj: ['clasico', 'pildora', 'insignia'],
        musica: ['clasico', 'mini', 'ambiente'], estado: ['iconos', 'texto', 'anillo'],
        sistema: ['texto', 'anillo', 'onda'], bateria: ['si', 'no']
    };
    for (const [k, v] of Object.entries(enums)) assert.deepEqual(plain(C.ENUMS[k]), v, k);
    // Un config.json sin las claves nuevas, o con valores desconocidos, da los de fábrica.
    for (const raw of [{}, { tags: 'raro', reloj: 'x', musica: 3, estado: null, sistema: '', bateria: true }]) {
        const c = clean(raw);
        for (const [k, v] of Object.entries(fabrica)) assert.equal(c[k], v, k);
    }
    assert.equal(clean({ tags: 'numeros' }).tags, 'numeros');
});

test('other_module_styles_keys', () => {
    const enums = {
        lanzador: ['icono', 'texto', 'puntos'], titulo: ['texto', 'icono', 'pildora'],
        clima: ['clasico', 'pildora', 'detalle'], avisos: ['insignia', 'punto', 'contador'],
        apagar: ['icono', 'acento', 'texto'], bandeja: ['iconos', 'recuadros', 'plegada'],
        idioma: ['texto', 'icono', 'pildora'], ajustes: ['icono', 'giro', 'texto'], campana: ['si', 'no']
    };
    for (const [k, v] of Object.entries(enums)) {
        assert.deepEqual(plain(C.ENUMS[k]), v, k);
        // De fábrica, el primero: el aspecto de antes (y la campanita animada).
        assert.equal(C.DEF[k], v[0], k);
    }
    // Un config.json viejo, o con valores desconocidos, da los de fábrica.
    const raro = { lanzador: 'x', titulo: 2, clima: null, avisos: '', apagar: true, bandeja: 'raro', idioma: [], ajustes: {}, campana: 1 };
    for (const raw of [{}, raro]) {
        const c = clean(raw);
        for (const [k, v] of Object.entries(enums)) assert.equal(c[k], v[0], k);
    }
    assert.equal(clean({ bandeja: 'plegada', campana: 'no' }).bandeja, 'plegada');
    assert.equal(clean({ campana: 'no' }).campana, 'no');
});

test('groups_keys', () => {
    // De fábrica no hay grupos y el divisor está prendido, como el prototipo.
    assert.deepEqual(def.grupos, []);
    assert.equal(def.divisor, 'si');
    assert.deepEqual(plain(C.ENUMS.divisor), ['si', 'no']);
    assert.equal(clean({ divisor: 'no' }).divisor, 'no');
    for (const divisor of ['x', 1, null, true])
        assert.equal(clean({ divisor }).divisor, 'si', JSON.stringify(divisor));
    // Un config.json viejo, sin grupos, o con algo que no es una lista.
    for (const grupos of [undefined, null, 'ctl', 7, {}, [null], [['ctl']]])
        assert.deepEqual(clean({ grupos }).grupos, [], JSON.stringify(grupos));
});

test('sanitize_rebuilds_groups_from_the_zones', () => {
    assert.deepEqual(clean({ grupos: [['set', 'bell', 'ctl']] }).grupos, [['ctl', 'bell', 'set']]);
    // Claves desconocidas, repetidas, de zonas distintas o no vecinas.
    assert.deepEqual(clean({ grupos: [['ctl', 'foo', 'bell'], ['bell', 'set'], ['clock', 'mus'], ['run', 'title']] }).grupos, [['ctl', 'bell']]);
    // Con los módulos de ese mismo config.json: el que no está en la barra sale de su grupo.
    const mods = { izq: ['run', 'tags'], cen: ['clock', 'pow'], der: ['ctl', 'set'] };
    assert.deepEqual(clean({ mods, grupos: [['clock', 'pow'], ['ctl', 'bell', 'set']] }).grupos, [['clock', 'pow'], ['ctl', 'set']]);
    assert.deepEqual(clean({ mods, grupos: [['run', 'bell'], ['ctl', 'bell']] }).grupos, []);
    // Si los módulos se rompen y vuelven los de fábrica, los grupos se rehacen con ellos.
    assert.deepEqual(clean({ mods: null, grupos: [['ctl', 'bell']] }).grupos, [['ctl', 'bell']]);
});

test('leer_rebuilds_groups_after_changing_mods', () => {
    const disco = JSON.stringify({ grupos: [['ctl', 'bell', 'set']] });
    // Un módulo que se movió de zona sale de su grupo.
    const mods = { izq: ['run', 'tags', 'title', 'bell'], cen: ['clock'], der: ['mus', 'tray', 'ctl', 'set'] };
    assert.deepEqual(plain(C.leer(disco, { mods })).c.grupos, [['ctl', 'set']]);
});

test('rotation_keys', () => {
    // De fábrica apagada, cada una hora y al azar; nunca cambió.
    assert.equal(def.rotar, 'no');
    assert.equal(def.cada, '60');
    assert.equal(def.orden, 'azar');
    assert.equal(def.rotado, 0);
    assert.deepEqual(plain(C.ENUMS.rotar), ['no', 'si']);
    assert.deepEqual(plain(C.ENUMS.cada), ['15', '30', '60', '180', 'dia']);
    assert.deepEqual(plain(C.ENUMS.orden), ['azar', 'orden']);
    const c = clean({ rotar: 'si', cada: 'dia', orden: 'orden', rotado: 1798000000000 });
    assert.deepEqual([c.rotar, c.cada, c.orden, c.rotado], ['si', 'dia', 'orden', 1798000000000]);
    for (const raw of [{}, { rotar: true, cada: 60, orden: 'x', rotado: -5 }, { rotado: 'ayer' }, { rotado: Infinity }, { rotado: null }]) {
        const r = clean(raw);
        assert.deepEqual([r.rotar, r.cada, r.orden, r.rotado], ['no', '60', 'azar', 0], JSON.stringify(raw));
    }
    assert.equal(clean({ rotado: 1798000000000.7 }).rotado, 1798000000001);
});

// Inteligencia artificial: lo de Ajustes, sin claves.
test('ia_defaults_are_the_plan_ones', () => {
    assert.deepEqual(def.ia, {
        motor: 'auto', modeloLocal: 'llama3.2:3b', proveedor: 'anthropic', modeloNube: '',
        privCaptura: 1, privClip: 1, privAvisos: 1, whisper: 'base',
        funciones: { asistente: 1, lanzador: 1, captura: 1, clip: 1, dictado: 1, avisos: 1, crear: 1, paleta: 1, terminal: 1 }
    });
    assert.equal(def.iaMig, 1);
});

test('ia_is_cleaned_key_by_key', () => {
    assert.deepEqual(clean({ ia: null }).ia, def.ia);
    assert.deepEqual(clean({ ia: 'x' }).ia, def.ia);
    const c = clean({ ia: { motor: 'nube', modeloLocal: 'mistral:7b', proveedor: 'openai', modeloNube: 'gpt-6.2-sol', privClip: 0, whisper: 'small', funciones: { asistente: 0, raro: 1 }, clave: 'sk-secreta' } });
    assert.deepEqual(c.ia, {
        motor: 'nube', modeloLocal: 'mistral:7b', proveedor: 'openai', modeloNube: 'gpt-6.2-sol',
        privCaptura: 1, privClip: 0, privAvisos: 1, whisper: 'small',
        funciones: { asistente: 0, lanzador: 1, captura: 1, clip: 1, dictado: 1, avisos: 1, crear: 1, paleta: 1, terminal: 1 }
    });
    // Nada de claves ni de valores raros.
    const bad = clean({ ia: { motor: 'x', modeloLocal: 'a b', proveedor: 'yo', modeloNube: 'con espacio', privCaptura: 2, whisper: 'large', funciones: { lanzador: '1' } } }).ia;
    assert.deepEqual(bad, def.ia);
    // Sin modelo de la nube (vacío), el de fábrica del núcleo; los de OpenRouter llevan '/'.
    for (const p of ['openai', 'gemini', 'openrouter'])
        assert.equal(clean({ ia: { proveedor: p } }).ia.modeloNube, '', p);
    assert.equal(clean({ ia: { proveedor: 'openrouter', modeloNube: 'openai/gpt-6.2-sol' } }).ia.modeloNube, 'openai/gpt-6.2-sol');
    assert.equal(clean({ ia: { modeloLocal: 'x'.repeat(101) } }).ia.modeloLocal, 'llama3.2:3b');
});

// El asistente se suma una vez a la barra de quien ya tenía la suya guardada.
test('assistant_joins_an_older_bar_once', () => {
    // Con las actualizaciones ya sumadas (ver la migración de la tanda 3).
    const viejo = JSON.stringify({ t3Mig: 1, mods: { izq: ['run'], cen: ['clock'], der: ['ctl', 'set'] } });
    const r = plain(C.leer(viejo, {}));
    assert.deepEqual(r.c.mods, { izq: ['run'], cen: ['clock'], der: ['ia', 'ctl', 'set'] });
    assert.equal(r.c.iaMig, 1);
    // Recién migrado hay que guardarlo, para que no se repita.
    assert.equal(r.migrado, true);
    assert.equal(plain(C.leer(JSON.stringify(r.c), {})).migrado, false);
    assert.equal(plain(C.leer('{"iaMig": 1, "t3Mig": 1}', {})).migrado, false);
    // Si ya estaba, no se repite; si se sacó después, no vuelve.
    assert.deepEqual(plain(C.leer(JSON.stringify({ t3Mig: 1, mods: { izq: ['ia'], cen: [], der: ['set'] } }), {})).c.mods, { izq: ['ia'], cen: [], der: ['set'] });
    assert.deepEqual(plain(C.leer(JSON.stringify({ iaMig: 1, t3Mig: 1, mods: { izq: [], cen: [], der: ['set'] } }), {})).c.mods, { izq: [], cen: [], der: ['set'] });
    // Los módulos que la persona cambió antes de leer ganan.
    assert.deepEqual(plain(C.leer(viejo, { mods: { izq: [], cen: [], der: ['set'] } })).c.mods, { izq: [], cen: [], der: ['set'] });
    // Un config.json nuevo ya lo trae.
    assert.deepEqual(plain(C.leer('{}', {})).c.mods, def.mods);
});

// Tanda 3: actualizaciones, velocidad de internet, temporizador y auriculares, con los valores del
// prototipo.
test('stage_three_defaults_are_the_prototype_ones', () => {
    const want = {
        actualiz: 'icono', ocultarAct: 'si', revisar: '6', incAur: 'si', trafico: 'ambos', unidad: 'mb', tempo: 'anillo',
        foco: 25, corto: 5, largo: 15, ciclos: 4, pdnd: 'si', auris: 'ambos', t3Mig: 1
    };
    for (const [k, v] of Object.entries(want)) assert.equal(def[k], v, k);
    const enums = {
        actualiz: ['icono', 'numero', 'punto'], ocultarAct: ['si', 'no'], revisar: ['1', '6', '24'], incAur: ['si', 'no'],
        trafico: ['ambos', 'bajada', 'grafico'], unidad: ['mb', 'mbit'], tempo: ['anillo', 'texto', 'pildora'], pdnd: ['si', 'no'],
        auris: ['ambos', 'icono', 'ocultar']
    };
    for (const [k, v] of Object.entries(enums)) assert.deepEqual(plain(C.ENUMS[k]), v, k);
    assert.deepEqual(plain(C.MO_KEYS).slice(0, 4), ['ia', 'upd', 'net', 'tim']);
    // Lo desconocido vuelve al de fábrica; los minutos y los ciclos, enteros y en su rango.
    const c = clean({ actualiz: 'x', revisar: 6, unidad: 'kb', tempo: '', auris: 'oculto', foco: 90, corto: 0, largo: 'x', ciclos: 4.6 });
    assert.deepEqual([c.actualiz, c.revisar, c.unidad, c.tempo, c.auris], ['icono', '6', 'mb', 'anillo', 'ambos']);
    assert.deepEqual([c.foco, c.corto, c.largo, c.ciclos], [60, 1, 15, 5]);
    assert.deepEqual(plain(C.RANGES.foco), [5, 60]);
    assert.deepEqual(plain(C.RANGES.corto), [1, 15]);
    assert.deepEqual(plain(C.RANGES.largo), [5, 30]);
    assert.deepEqual(plain(C.RANGES.ciclos), [2, 8]);
});

// Las actualizaciones se suman una vez, antes del estado (o de la isla que comparte), a la barra
// de quien ya tenía la suya guardada.
test('updates_join_an_older_bar_once_before_the_status', () => {
    const viejo = JSON.stringify({ iaMig: 1, mods: { izq: ['run'], cen: ['clock'], der: ['ia', 'ctl', 'set'] } });
    const r = plain(C.leer(viejo, {}));
    assert.deepEqual(r.c.mods, { izq: ['run'], cen: ['clock'], der: ['ia', 'upd', 'ctl', 'set'] });
    assert.equal(r.c.t3Mig, 1);
    assert.equal(r.migrado, true);
    assert.equal(plain(C.leer(JSON.stringify(r.c), {})).migrado, false);
    // Con el estado en una isla compartida, antes de la isla.
    const grupo = JSON.stringify({ iaMig: 1, mods: { izq: [], cen: [], der: ['mus', 'tray', 'ctl', 'bell'] }, grupos: [['tray', 'ctl', 'bell']] });
    const g = plain(C.leer(grupo, {})).c;
    assert.deepEqual(g.mods.der, ['mus', 'upd', 'tray', 'ctl', 'bell']);
    assert.deepEqual(g.grupos, [['tray', 'ctl', 'bell']]);
    // Sin el estado, al final de la derecha; si ya estaba, no se repite; si se sacó, no vuelve.
    assert.deepEqual(plain(C.leer(JSON.stringify({ iaMig: 1, mods: { izq: ['ctl'], cen: [], der: ['set'] } }), {})).c.mods.der, ['set', 'upd']);
    assert.deepEqual(plain(C.leer(JSON.stringify({ iaMig: 1, mods: { izq: ['upd'], cen: [], der: ['ctl'] } }), {})).c.mods, { izq: ['upd'], cen: [], der: ['ctl'] });
    assert.deepEqual(plain(C.leer(JSON.stringify({ iaMig: 1, t3Mig: 1, mods: { izq: [], cen: [], der: ['ctl'] } }), {})).c.mods.der, ['ctl']);
    // Las dos migraciones juntas, en una barra de antes del asistente.
    assert.deepEqual(plain(C.leer(JSON.stringify({ mods: { izq: [], cen: [], der: ['ctl'] } }), {})).c.mods.der, ['ia', 'upd', 'ctl']);
    // Los módulos que la persona cambió antes de leer ganan.
    assert.deepEqual(plain(C.leer(viejo, { mods: { izq: [], cen: [], der: ['set'] } })).c.mods, { izq: [], cen: [], der: ['set'] });
});

// La marca de No molestar del Pomodoro: -1 (nada que devolver), 0 o 1 (lo que había antes).
test('dnd_before_focus_marker', () => {
    assert.equal(def.pdndAntes, -1);
    assert.deepEqual(plain(C.ENUMS.pdndAntes), [-1, 0, 1]);
    assert.equal(clean({ pdndAntes: 1 }).pdndAntes, 1);
    assert.equal(clean({ pdndAntes: '0' }).pdndAntes, -1);
});
