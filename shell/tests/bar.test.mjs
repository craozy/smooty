import test from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { load, plain } from './run.mjs';

const B = load(new URL('../bar/bar.js', import.meta.url));
const C = load(new URL('../core/config.js', import.meta.url));
const html = readFileSync(new URL('../../docs/prototipo/smooty.html', import.meta.url), 'utf8');

// Evalúa una expresión JS del prototipo.
const proto = src => new Function(`return (${src})`)();
// El asistente es `ai` en el prototipo y `ia` en la config.
const pk = k => k === 'ia' ? 'ai' : k;

test('modules_cover_every_config_key_with_the_prototype_selector', () => {
    const MO = proto(html.match(/const MO=(\{.*?\}),ZN=/)[1]);
    assert.deepEqual(Object.keys(plain(B.MO)), plain(C.MO_KEYS));
    for (const k of C.MO_KEYS)
        assert.equal(B.MO[k][0], MO[pk(k)][2], k);
    assert.deepEqual(plain(C.MO_KEYS).map(pk), Object.keys(MO));
    assert.deepEqual(plain(B.ZONES), plain(C.ZONES));
});

test('labels_match_prototype_mo', () => {
    const MO = proto(html.match(/const MO=(\{.*?\}),ZN=/)[1]);
    assert.deepEqual(Object.keys(plain(B.LABEL)), plain(C.MO_KEYS));
    for (const k of C.MO_KEYS)
        assert.deepEqual(plain(B.LABEL[k]), MO[pk(k)].slice(0, 2), k);
});

test('lang_has_file', () => {
    assert.equal(B.file('lang'), 'Lang.qml');
    assert.ok(existsSync(new URL('../bar/Lang.qml', import.meta.url)));
});

test('module_files_exist', () => {
    const files = {
        run: 'Run', tags: 'Tags', title: 'Title', clock: 'Clock', mus: 'Music', sys: 'Sys', wea: 'Weather',
        tray: 'Tray', lang: 'Lang', ctl: 'Status', bell: 'Bell', set: 'SettingsBtn', pow: 'Power', ia: 'AiBtn',
        upd: 'Updates', net: 'Speed', tim: 'Tempo'
    };
    for (const [k, f] of Object.entries(files)) {
        assert.equal(B.file(k), `${f}.qml`);
        assert.ok(existsSync(new URL(`../bar/${f}.qml`, import.meta.url)), f);
    }
    assert.equal(B.file('nada'), '');
});

test('open_matches_prototype_data_open', () => {
    assert.deepEqual(plain(B.OPEN), { ia: 'ai', upd: 'upd', net: 'net', tim: 'tim', run: 'run', clock: 'dash', sys: 'dash', mus: 'music', wea: 'clima', ctl: 'ctl', bell: 'notes', pow: 'pow' });
    // El del clima abre su panel en otro prototipo.
    const html3 = readFileSync(new URL('../../docs/prototipo/pronostico.html', import.meta.url), 'utf8');
    for (const [k, name] of Object.entries(plain(B.OPEN))) {
        const id = B.MO[k][0].slice(1);
        const tag = (k === 'wea' ? html3 : html).match(new RegExp(`<[^>]*\\bid="${id}"[^>]*>`))[0];
        assert.equal(tag.match(/data-open="([^"]*)"/)[1], name, k);
    }
});

test('fit_order_is_the_prototype_one', () => {
    assert.deepEqual(plain(B.FIT), proto(html.match(/const FIT=(\[.*?\]);/)[1]));
});

test('clock_matches_es_AR_like_the_prototype', () => {
    const opts = (fmt, sec) => Object.assign({ hour: '2-digit', minute: '2-digit', hour12: fmt === '12' }, sec ? { second: '2-digit' } : {});
    for (let h = 0; h < 24; h++) {
        const d = new Date(2026, 11, 23, h, 7, 9);
        for (const formato of ['24', '12']) {
            for (const segundos of ['si', 'no']) {
                const c = C.sanitize({ formato, segundos });
                assert.equal(B.clock(d, c).time, d.toLocaleTimeString('es-AR', opts(formato, segundos === 'si')), `${h} ${formato} ${segundos}`);
            }
        }
    }
});

test('clock_date_uses_three_letters_and_can_be_off', () => {
    const c = C.sanitize({});
    assert.equal(B.clock(new Date(2026, 11, 23, 10, 0), c).date, 'mié 23 dic');
    assert.equal(B.clock(new Date(2026, 0, 3, 10, 0), c).date, 'sáb 3 ene');
    assert.equal(B.clock(new Date(2026, 8, 6, 10, 0), c).date, 'dom 6 sep');
    assert.equal(B.clock(new Date(2026, 8, 6, 10, 0), C.sanitize({ fecha: 'no' })).date, '');
    // El día solo, para la etiqueta de Insignia.
    assert.equal(B.clock(new Date(2026, 11, 24, 10, 0), c).day, 'jue 24');
    assert.equal(B.clock(new Date(2026, 8, 6, 10, 0), C.sanitize({ fecha: 'no' })).day, '');
});

test('next_tick_waits_for_the_next_second_or_minute', () => {
    const d = new Date(2026, 11, 23, 10, 4, 50, 250);
    assert.equal(B.nextTick(d, true), 750);
    assert.equal(B.nextTick(d, false), 9750);
    assert.equal(B.nextTick(new Date(2026, 11, 23, 10, 4, 0, 0), false), 60000);
});

test('equalizer_level_is_the_prototype_formula', () => {
    const src = html.match(/const lvl=(\(i,n,t(?:,p=R\.play)?\)=>\{.*?\});/)[1];
    const cl = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v));
    for (const play of [true, false]) {
        const lvl = new Function('R', 'cl', `return ${src}`)({ play }, cl);
        for (let t = 0; t < 4000; t += 37)
            for (let i = 0; i < 5; i++)
                assert.equal(B.lvl(i, 5, t, play), lvl(i, 5, t), `${play} ${i} ${t}`);
    }
});

test('volume_icon_and_text', () => {
    assert.equal(B.volIcon(0, false), 'volume_off');
    assert.equal(B.volIcon(39, false), 'volume_down');
    assert.equal(B.volIcon(40, false), 'volume_up');
    assert.equal(B.volIcon(100, false), 'volume_up');
    assert.equal(B.volIcon(80, true), 'volume_off');
    assert.equal(B.volPercent(0.456), 46);
    assert.equal(B.volPercent(1.5), 150);
    assert.equal(B.volText(46), '46 %');
});

test('volume_wheel', () => {
    const w = (p, d) => plain(B.volWheel(p, d));
    // Un paso de un mouse común es un 5 %.
    assert.deepEqual(w(40, 120), { percent: 45, rest: 0 });
    assert.deepEqual(w(40, -120), { percent: 35, rest: 0 });
    // Un panel táctil manda de a poco: se junta.
    assert.deepEqual(w(40, 15), { percent: 40, rest: 15 });
    assert.deepEqual(w(40, 30), { percent: 41, rest: 6 });
    assert.deepEqual(w(40, -30), { percent: 39, rest: -6 });
    assert.equal(w(98, 120).percent, 100);
    assert.equal(w(3, -120).percent, 0);
    // Más de 100, puesto desde afuera: subir no lo baja.
    assert.equal(w(130, 120).percent, 130);
    assert.equal(w(130, -120).percent, 125);
});

test('tag_dots_opacity_and_color', () => {
    assert.deepEqual(plain(B.dot(false, false, 'formas')), { opacity: 0.45, color: 'dim' });
    assert.deepEqual(plain(B.dot(true, false, 'formas')), { opacity: 1, color: 'on' });
    assert.deepEqual(plain(B.dot(true, true, 'formas')), { opacity: 0, color: 'on' });
    assert.deepEqual(plain(B.dot(false, true, 'formas')), { opacity: 0, color: 'dim' });
    // Con números: el activo se ve sobre la forma.
    assert.deepEqual(plain(B.dot(false, false, 'numeros')), { opacity: 0.45, color: 'on' });
    assert.deepEqual(plain(B.dot(true, false, 'numeros')), { opacity: 1, color: 'on' });
    assert.deepEqual(plain(B.dot(false, true, 'numeros')), { opacity: 1, color: 'onpri' });
    // Rastro: sin forma, el activo es un punto del color primario.
    assert.deepEqual(plain(B.dot(false, false, 'rastro')), { opacity: 0.45, color: 'dim' });
    assert.deepEqual(plain(B.dot(true, false, 'rastro')), { opacity: 1, color: 'on' });
    assert.deepEqual(plain(B.dot(false, true, 'rastro')), { opacity: 1, color: 'pri' });
});

test('tag_pills_stretch_under_the_mark', () => {
    assert.equal(B.stretch(2, 2), 1);
    assert.equal(B.stretch(1, 2), 0);
    assert.equal(B.stretch(4, 2), 0);
    assert.equal(B.stretch(1, 1.25), 0.75);
    assert.equal(B.stretch(2, 1.25), 0.25);
    // Como `.tg[data-s=pildoras]` del prototipo, en em.
    assert.deepEqual(plain(B.tagPill(0, false)), { box: 1.15, w: 0.5, opacity: 0.4 });
    assert.deepEqual(plain(B.tagPill(0, true)), { box: 1.15, w: 0.5, opacity: 1 });
    assert.deepEqual(plain(B.tagPill(1, false)), { box: 2.75, w: 2.1, opacity: 1 });
    const m = B.tagPill(0.5, false);
    assert.ok(Math.abs(m.opacity - 0.7) < 1e-9);
    assert.ok(Math.abs(m.box - 1.95) < 1e-9);
});

test('tag_trail_stretches_with_speed', () => {
    // Quieta: medio espacio, centrada bajo la marca.
    assert.deepEqual(plain(B.trail(2, 0, 28)), { x: 2 * 28 + 7, w: 14 });
    // Se estira con la velocidad, hasta 1,3 espacios más.
    assert.deepEqual(plain(B.trail(0, 5, 20)), { x: (20 - 26) / 2, w: 26 });
    assert.equal(B.trail(0, 100, 20).w, 10 + 26);
    assert.equal(B.trail(0, -100, 20).w, 10 + 26);
});

test('module_styles_fall_back_to_the_factory_one', () => {
    assert.equal(B.styleOf(C.ENUMS.tags, 'rastro'), 'rastro');
    assert.equal(B.styleOf(C.ENUMS.tags, 'otro'), 'formas');
    assert.equal(B.styleOf(C.ENUMS.reloj, undefined), 'clasico');
    assert.equal(B.styleOf(C.ENUMS.reloj, 'insignia'), 'insignia');
});

test('clock_paddings_follow_the_style', () => {
    // [izquierda, derecha] en em, como `.ck[data-s=...]` del prototipo.
    assert.deepEqual(plain(B.clockPads('clasico', true)), [0.85, 0.85]);
    assert.deepEqual(plain(B.clockPads('clasico', false)), [0.85, 0.85]);
    assert.deepEqual(plain(B.clockPads('pildora', true)), [0.85, 0.3]);
    assert.deepEqual(plain(B.clockPads('pildora', false)), [0.3, 0.3]);
    assert.deepEqual(plain(B.clockPads('insignia', true)), [0.85, 0.45]);
    assert.deepEqual(plain(B.clockPads('insignia', false)), [0.85, 0.85]);
});

// Barra de 1000 px, 8 px entre zonas y 6 px entre islas.
const GZ = 8, GI = 6;
const pill = (sel, w, extra = {}) => Object.assign({ sel, w, min: w, parts: {} }, extra);
const zones = (izq, cen, der) => ({ izq, cen, der });

test('place_follows_the_three_column_grid', () => {
    const z = zones([pill('#p-run', 40), pill('#tags', 100)], [pill('#p-clock', 120)], [pill('#mus', 80), pill('#p-set', 40)]);
    assert.deepEqual(plain(B.place(z, 1000, GZ, GI)), [
        { sel: '#p-run', x: 0, w: 40 }, { sel: '#tags', x: 46, w: 100 },
        { sel: '#p-clock', x: 440, w: 120 },
        { sel: '#mus', x: 874, w: 80 }, { sel: '#p-set', x: 960, w: 40 }
    ]);
});

test('place_shrinks_the_title_to_its_column', () => {
    // Columna lateral: (1000 - 16 - 120) / 2 = 432.
    const z = zones([pill('#tags', 100), pill('#title', 400, { min: 27 })], [pill('#p-clock', 120)], []);
    assert.deepEqual(plain(B.place(z, 1000, GZ, GI)).slice(0, 2), [
        { sel: '#tags', x: 0, w: 100 }, { sel: '#title', x: 106, w: 326 }
    ]);
    // Sin lugar, no baja de su mínimo y se sale de la columna.
    const w = plain(B.place(z, 300, GZ, GI));
    assert.deepEqual(w[1], { sel: '#title', x: 106, w: 27 });
});

test('place_overflows_the_right_column_to_the_left', () => {
    const z = zones([], [pill('#p-clock', 100)], [pill('#mus', 300), pill('#p-set', 100)]);
    assert.deepEqual(plain(B.place(z, 600, GZ, GI)), [
        { sel: '#p-clock', x: 250, w: 100 }, { sel: '#mus', x: 194, w: 300 }, { sel: '#p-set', x: 500, w: 100 }
    ]);
});

test('fit_hides_nothing_when_everything_fits', () => {
    const z = zones([pill('#tags', 100), pill('#title', 200, { min: 27 })], [pill('#p-clock', 120)], [pill('#p-set', 40)]);
    const r = plain(B.fit(z, 1000, GZ, GI));
    assert.deepEqual(r.hidden, []);
    assert.deepEqual(r.x, { '#tags': 0, '#title': 106, '#p-clock': 440, '#p-set': 960 });
    assert.equal(r.w['#title'], 200);
});

test('fit_lets_the_title_shrink_until_64_px', () => {
    // Lado: (500 - 16 - 120) / 2 = 182; el título queda en 182 - 106 = 76.
    const z = zones([pill('#tags', 100), pill('#title', 200, { min: 27 })], [pill('#p-clock', 120)], []);
    let r = plain(B.fit(z, 500, GZ, GI));
    assert.deepEqual(r.hidden, []);
    assert.equal(r.w['#title'], 76);
    // Con 470 px queda en 61: se esconde.
    r = plain(B.fit(z, 470, GZ, GI));
    assert.deepEqual(r.hidden, ['#title']);
    assert.equal(r.x['#title'], undefined);
});

test('fit_hides_parts_before_whole_islands_in_the_prototype_order', () => {
    const music = pill('#mus', 200, { parts: { '#song': 150 } });
    const clock = pill('#p-clock', 150, { parts: { '#cdate': 60 } });
    const ctl = pill('#p-ctl', 120, { parts: { '#volp': 50 } });
    const z = () => zones([pill('#p-run', 40), pill('#title', 200, { min: 27 })], [clock], [music, ctl, pill('#p-tray', 80)]);
    // Cualquier problema esconde primero el título, aunque no sea suyo.
    let r = plain(B.fit(z(), 690, GZ, GI));
    assert.deepEqual(r.hidden, ['#title', '#song']);
    assert.equal(r.w['#mus'], 50);
    r = plain(B.fit(z(), 400, GZ, GI));
    assert.deepEqual(r.hidden, ['#title', '#song', '#p-tray', '#volp', '#cdate']);
    assert.equal(r.w['#p-ctl'], 70);
    assert.equal(r.w['#p-clock'], 90);
    // Sin lugar para nada: se esconde todo lo de la lista que esté en la barra.
    r = plain(B.fit(z(), 100, GZ, GI));
    assert.deepEqual(r.hidden, ['#title', '#song', '#p-tray', '#volp', '#cdate', '#mus', '#p-run']);
});

test('sample_reads_a_curve_like_css_linear', () => {
    const pts = [0, 0.5, 1.2, 1];
    assert.equal(B.sample(pts, 0), 0);
    assert.equal(B.sample(pts, 1 / 3), 0.5);
    assert.ok(Math.abs(B.sample(pts, 0.5) - 0.85) < 1e-12);
    assert.equal(B.sample(pts, 1), 1);
    assert.equal(B.sample(pts, 2), 1);
    assert.equal(B.sample(pts, -1), 0);
});

test('opsz_follows_the_pixel_size_within_the_font_axis', () => {
    assert.equal(B.opsz(12), 20);
    assert.equal(B.opsz(19.2), 20);
    assert.equal(B.opsz(24), 24);
    assert.equal(B.opsz(96), 48);
});

test('tray_click_opens_the_menu_only_if_there_is_one', () => {
    // [clic derecho, solo menú, tiene menú] → acción
    const cases = [
        [false, false, true, 'activar'],
        [false, false, false, 'activar'],
        [true, false, true, 'menu'],
        [true, false, false, ''],
        // Los que solo tienen menú lo abren también con el clic izquierdo.
        [false, true, true, 'menu'],
        [false, true, false, ''],
        [true, true, true, 'menu']
    ];
    for (const [right, onlyMenu, hasMenu, want] of cases)
        assert.equal(B.trayAction(right, onlyMenu, hasMenu), want, JSON.stringify([right, onlyMenu, hasMenu]));
});

test('zone_index', () => {
    const mods = { izq: ['run', 'tags'], cen: ['clock'], der: ['ctl', 'bell'] };
    assert.equal(B.zoneIndex(mods, 'run'), 0);
    assert.equal(B.zoneIndex(mods, 'tags'), 0);
    assert.equal(B.zoneIndex(mods, 'clock'), 1);
    assert.equal(B.zoneIndex(mods, 'bell'), 2);
    // Una isla que no está en la barra.
    assert.equal(B.zoneIndex(mods, 'mus'), -1);
    assert.equal(B.zoneIndex({ izq: [], cen: [], der: [] }, 'clock'), -1);
});

test('full_mask_only_with_a_real_panel', () => {
    // Sin panel de verdad (nada abierto, o solo OSD y avisos de paso) la pantalla queda libre.
    assert.equal(B.fullMask(''), false);
    for (const name of ['dash', 'music', 'ctl', 'notes', 'pow'])
        assert.equal(B.fullMask(name), true, name);
});

test('mmss_like_the_prototype', () => {
    const mmss = proto(html.match(/const mmss=(s=>[^;]*);/)[1]);
    for (const s of [0, 5.9, 59, 60, 65, 599, 3600, 3725.4])
        assert.equal(B.mmss(s), mmss(s), String(s));
    assert.equal(B.mmss(65), '1:05');
    // Un reloj que se adelanta un poco no da tiempos negativos.
    assert.equal(B.mmss(-0.01), '0:00');
});

test('fit_shrinks_the_island_that_gives_way_first', () => {
    // La bandeja plegada abierta (`cede`) se achica primero, hasta cerrada: el título queda
    // igual que con la bandeja cerrada y no se esconde nada.
    const titulo = () => pill('#title', 200, { min: 27 });
    const cerrada = zones([], [pill('#p-clock', 120)], [titulo(), pill('#p-tray', 40)]);
    const abierta = zones([], [pill('#p-clock', 120)], [titulo(), pill('#p-tray', 120, { min: 40, cede: true })]);
    const antes = plain(B.fit(cerrada, 476, GZ, GI));
    const r = plain(B.fit(abierta, 476, GZ, GI));
    assert.deepEqual(r.hidden, []);
    assert.deepEqual(r.hidden, antes.hidden);
    assert.equal(r.w['#title'], antes.w['#title']);
    assert.equal(r.w['#p-tray'], 40);
    // Con lugar, entera.
    assert.equal(plain(B.fit(abierta, 1000, GZ, GI)).w['#p-tray'], 120);
    // Sin `cede`, el título se achica primero y se esconde.
    const sinCeder = zones([], [pill('#p-clock', 120)], [titulo(), pill('#p-tray', 120, { min: 40 })]);
    assert.deepEqual(plain(B.fit(sinCeder, 476, GZ, GI)).hidden, ['#title']);
});

test('fit_the_tray_that_gives_way_in_the_center_does_not_hide_the_sides', () => {
    // Plegada en el centro: al abrirse le saca lugar a los costados. Antes de esconder algo de
    // otra zona, se cierra.
    const barra = tray => zones(
        [pill('#p-run', 40), pill('#tags', 100), pill('#title', 200, { min: 27 })],
        [pill('#p-clock', 160, { parts: { '#cdate': 70 } }), tray],
        [pill('#mus', 150, { parts: { '#song': 80 } }), pill('#p-ctl', 110), pill('#p-bell', 60)]);
    const cerrada = barra(pill('#p-tray', 40)), abierta = barra(pill('#p-tray', 120, { min: 40, cede: true }));
    for (const W of [760, 800, 850, 880, 900]) {
        const a = plain(B.fit(abierta, W, GZ, GI)), c = plain(B.fit(cerrada, W, GZ, GI));
        assert.deepEqual(a.hidden, c.hidden, String(W));
        assert.equal(a.w['#title'], c.w['#title'], String(W));
    }
    assert.deepEqual(plain(B.fit(abierta, 900, GZ, GI)).hidden, []);
    assert.equal(plain(B.fit(abierta, 900, GZ, GI)).w['#p-tray'], 40);
    // Con lugar, entera.
    assert.equal(plain(B.fit(abierta, 1200, GZ, GI)).w['#p-tray'], 120);
});

test('looks_are_each_module_style_and_the_options_that_change_its_width', () => {
    const c = plain(C.sanitize(null));
    const l = plain(B.looks(c));
    assert.deepEqual(Object.keys(l).sort(), plain(C.MO_KEYS).sort());
    // El estilo va primero; después, las opciones que cambian el ancho.
    assert.deepEqual(l.clock, ['clasico', 'si', 'no', '24']);
    assert.deepEqual(l.mus, ['clasico', 'si']);
    assert.deepEqual(l.ctl, ['iconos', 'si', 'si', 'ambos']);
    assert.deepEqual(l.upd, ['icono']);
    assert.deepEqual(l.net, ['ambos', 'mb']);
    assert.deepEqual(l.tim, ['anillo']);
    assert.deepEqual(l.tags, ['formas', 5]);
    for (const k of ['sys', 'run', 'title', 'wea', 'bell', 'pow', 'tray', 'lang', 'set'])
        assert.equal(l[k].length, 1, k);
    // El asistente tiene un solo aspecto.
    assert.deepEqual(l.ia, []);
    assert.equal(l.tray[0], 'iconos');
});

test('restyled_says_which_modules_changed_and_which_pop', () => {
    const c = plain(C.sanitize(null));
    const a = plain(B.looks(c));
    assert.deepEqual(plain(B.restyled(a, a)), []);
    // Un estilo nuevo: el módulo hace pop.
    assert.deepEqual(plain(B.restyled(a, plain(B.looks({ ...c, reloj: 'insignia' })))), [{ key: 'clock', pop: true }]);
    // Una opción: se acomoda, sin pop.
    assert.deepEqual(plain(B.restyled(a, plain(B.looks({ ...c, fecha: 'no' })))), [{ key: 'clock', pop: false }]);
    assert.deepEqual(plain(B.restyled(a, plain(B.looks({ ...c, bandeja: 'plegada', volnum: 'no' })))),
        [{ key: 'tray', pop: true }, { key: 'ctl', pop: false }]);
});

test('pop_grows_from_small_and_transparent', () => {
    assert.deepEqual(plain(B.pop(0)), { scale: .72, opacity: .35 });
    assert.deepEqual(plain(B.pop(1)), { scale: 1, opacity: 1 });
    // El resorte se pasa un poco: la escala también, la opacidad no.
    const p = plain(B.pop(1.1));
    assert.ok(p.scale > 1);
    assert.equal(p.opacity, 1);
});

// Islas compartidas: entre módulos de un mismo grupo hay 2 px, como el `margin-left: -.2rem`.
const GJ = 2;

test('place_joins_neighbours_of_the_same_group', () => {
    const z = zones([], [], [pill('#mus', 80), pill('#p-ctl', 100, { g: 0 }), pill('#p-bell', 40, { g: 0 }), pill('#p-set', 40, { g: 0 })]);
    assert.deepEqual(plain(B.place(z, 1000, GZ, GI, GJ)), [
        { sel: '#mus', x: 730, w: 80 }, { sel: '#p-ctl', x: 816, w: 100 },
        { sel: '#p-bell', x: 918, w: 40, join: true }, { sel: '#p-set', x: 960, w: 40, join: true }
    ]);
    // Dos grupos vecinos no se pegan entre sí; sin grupo (-1) tampoco.
    const dos = zones([pill('#p-run', 40, { g: 0 }), pill('#tags', 100, { g: 1 }), pill('#title', 50, { g: -1 }), pill('#p-sys', 50, { g: -1 })], [], []);
    assert.deepEqual(plain(B.place(dos, 1000, GZ, GI, GJ)).map(e => e.x), [0, 46, 152, 208]);
    // Sin `gj`, como antes.
    assert.deepEqual(plain(B.place(z, 1000, GZ, GI)).map(e => e.x), [722, 808, 914, 960]);
});

test('place_centers_a_joined_center_zone', () => {
    const z = zones([], [pill('#p-clock', 100, { g: 0 }), pill('#p-wea', 60, { g: 0 })], []);
    // Ancho del centro: 100 + 2 + 60 = 162.
    assert.deepEqual(plain(B.place(z, 1000, GZ, GI, GJ)).map(e => e.x), [419, 521]);
});

test('fit_joins_across_hidden_modules_and_lets_joined_ones_be_close', () => {
    // El título escondido en el medio no corta la isla compartida.
    const z = zones([pill('#p-run', 40, { g: 0 }), pill('#title', 200, { min: 27, g: 0 }), pill('#tags', 100, { g: 0 })], [pill('#p-clock', 190)], []);
    // Lado: (480 - 16 - 190) / 2 = 137. Con 6 px entre el launcher y los espacios no entraría.
    const r = plain(B.fit(z, 480, GZ, GI, GJ));
    assert.deepEqual(r.hidden, ['#title']);
    assert.deepEqual(r.x, { '#p-run': 0, '#tags': 42, '#p-clock': 145 });
    // 2 px entre los pegados no cuenta como encimados.
    assert.equal(B.bad(plain(B.place(zones([pill('#p-ctl', 50, { g: 0 }), pill('#p-bell', 50, { g: 0 })], [], []), 1000, GZ, GI, GJ)), 1000), false);
    assert.equal(B.bad([{ sel: '#a', x: 0, w: 50 }, { sel: '#b', x: 51, w: 50 }], 1000), true);
    assert.equal(B.bad([{ sel: '#a', x: 0, w: 50 }, { sel: '#b', x: 51, w: 50, join: true }], 1000), false);
});

test('fit_returns_the_order_it_placed_with_each_group', () => {
    // El título escondido no está; el centro y la derecha siguen en su orden.
    const z = zones([pill('#p-run', 40, { g: 0 }), pill('#title', 200, { min: 27, g: 0 }), pill('#tags', 100, { g: 0 })], [pill('#p-clock', 190)], [pill('#p-ctl', 50, { g: 1 }), pill('#p-bell', 50, { g: -1 })]);
    const r = plain(B.fit(z, 560, GZ, GI, GJ));
    assert.deepEqual(r.hidden, ['#title']);
    assert.deepEqual(r.order, [
        { sel: '#p-run', g: 0 }, { sel: '#tags', g: 0 }, { sel: '#p-clock', g: -1 }, { sel: '#p-ctl', g: 1 }, { sel: '#p-bell', g: -1 }
    ]);
});

// Un `lay` como el de `fit()`: [selector, x, w, grupo] en orden.
const lay = (items, hidden = []) => ({
    hidden: hidden,
    x: Object.fromEntries(items.map(e => [e[0], e[1]])),
    w: Object.fromEntries(items.map(e => [e[0], e[2]])),
    order: items.map(e => ({ sel: e[0], g: e[3] }))
});

test('shared_islands_cover_the_visible_modules_of_each_group', () => {
    const l = lay([
        ['#p-run', 0, 40, 0], ['#tags', 46, 100, 0], ['#title', 152, 200, -1], ['#p-clock', 440, 120, -1], ['#mus', 700, 80, -1],
        ['#p-tray', 786, 60, -1], ['#p-ctl', 852, 60, 1], ['#p-bell', 914, 42, 1], ['#p-set', 958, 42, 1]
    ]);
    const s = plain(B.shared(l));
    assert.deepEqual(s.runs, [
        { keys: ['run', 'tags'], x: 0, w: 146, w0: 40 },
        { keys: ['ctl', 'bell', 'set'], x: 852, w: 148, w0: 60 }
    ]);
    assert.deepEqual(s.edge, { run: 'first', tags: 'last', ctl: 'first', bell: 'middle', set: 'last' });
    assert.deepEqual(s.grouped, ['run', 'tags', 'ctl', 'bell', 'set']);
    // Sin grupos, nada.
    const sin = lay([['#p-run', 0, 40, -1], ['#tags', 46, 100, -1]]);
    assert.deepEqual(plain(B.shared(sin)), { runs: [], edge: {}, grouped: [] });
    // Uno que no es un módulo (la grabación) corta el tramo.
    const rec = lay([['#p-clock', 400, 100, 0], ['#rec', 502, 30], ['#p-wea', 534, 60, 0]]);
    assert.deepEqual(plain(B.shared(rec)).runs, [
        { keys: ['clock'], x: 400, w: 100, w0: 100 }, { keys: ['wea'], x: 534, w: 60, w0: 60 }
    ]);
});

test('shared_islands_skip_hidden_modules', () => {
    // La bandeja y la campanita escondidas por falta de lugar (o porque no se muestran): no
    // están en el orden de `fit()`.
    const s = plain(B.shared(lay([['#p-ctl', 800, 100, 0], ['#p-set', 902, 98, 0]], ['#p-tray'])));
    assert.deepEqual(s.runs, [{ keys: ['ctl', 'set'], x: 800, w: 200, w0: 100 }]);
    assert.deepEqual(s.edge, { ctl: 'first', set: 'last' });
    // Uno solo a la vista: su isla es la compartida, sin divisores.
    const t = plain(B.shared(lay([['#p-ctl', 800, 100, 0]])));
    assert.deepEqual(t.runs, [{ keys: ['ctl'], x: 800, w: 100, w0: 100 }]);
    assert.deepEqual(t.edge, { ctl: 'solo' });
    assert.deepEqual(t.grouped, ['ctl']);
    // Ninguno a la vista, o un `lay` todavía sin orden: ningún fondo.
    assert.deepEqual(plain(B.shared(lay([]))).runs, []);
    assert.deepEqual(plain(B.shared({ hidden: [], x: {}, w: {} })).runs, []);
});

// Con el notch, el centro tiene un ancho mínimo.
test('notch_center_has_a_minimum_width', () => {
    const z = () => zones([pill('#p-run', 50)], [pill('#p-clock', 100)], [pill('#p-bell', 50)]);
    const r = plain(B.fit(z(), 1000, 20, GI, GJ, 280));
    assert.deepEqual(r.cen, [360, 280]);
    // En el medio del notch.
    assert.equal(r.x['#p-clock'], 450);
    assert.deepEqual([r.x['#p-run'], r.x['#p-bell']], [0, 950]);
    // Si lo del centro mide más, el notch es de ese ancho.
    assert.deepEqual(plain(B.fit(z(), 1000, 20, GI, GJ, 60)).cen, [450, 100]);
    // Sin notch, como siempre.
    assert.equal('cen' in plain(B.fit(z(), 1000, 20, GI, GJ)), false);
});

test('notch_hides_what_would_go_under_it', () => {
    const z = zones([], [pill('#p-clock', 100)], [pill('#p-wea', 200), pill('#p-bell', 150)]);
    // Entran sin tocar el reloj, pero no sin meterse abajo del notch.
    assert.deepEqual(plain(B.fit(z, 860, 20, GI, GJ)).hidden, []);
    const r = plain(B.fit(z, 860, 20, GI, GJ, 300));
    assert.deepEqual(r.hidden, ['#p-wea']);
    assert.ok(r.x['#p-bell'] >= r.cen[0] + r.cen[1]);
});

test('zone_of_a_selector', () => {
    const mods = { izq: ['run'], cen: ['clock'], der: ['bell'] };
    assert.deepEqual(['#p-run', '#p-clock', '#rec', '#p-bell', '#mus'].map(s => B.zoneOf(mods, s)), [0, 1, 1, 2, -1]);
});
