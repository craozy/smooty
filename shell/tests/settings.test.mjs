import test from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { load, plain } from './run.mjs';

const S = load(new URL('../settings/settings.js', import.meta.url));
const C = load(new URL('../core/config.js', import.meta.url));
const html = readFileSync(new URL('../../docs/prototipo/smooty.html', import.meta.url), 'utf8');

// Evalúa una expresión JS del prototipo.
const proto = src => new Function(`return (${src})`)();
// Lo que el prototipo suma con la tanda 4: la sección Ventanas, al final de Personalización.
const t4sec = proto(html.match(/^SEC\.push\((\[.*?\])\);SG\[0\]\[1\]\.push\('ventanas'\);$/m)[1]);

test('sec_and_files_match_prototype', () => {
    const SEC = proto(html.match(/^const SEC=(\[.*?\]);/m)[1]).concat([t4sec]);
    // Mouse y Terminal no están en el prototipo; Ventanas va en el orden de su grupo.
    const order = plain(S.GROUPS).flatMap(g => g[1]);
    const byGroup = l => l.slice().sort((a, b) => order.indexOf(a[0]) - order.indexOf(b[0]));
    assert.deepEqual(plain(S.SEC).filter(s => !['mouse', 'terminal'].includes(s[0])), byGroup(SEC));
    assert.deepEqual(t4sec, ['ventanas', 'Ventanas', 'select_window']);
    const files = {
        ventanas: 'Ventanas', pantalla: 'Pantalla', sonido: 'Sonido', barra: 'Barra', modulos: 'Modulos', apariencia: 'Apariencia', movimiento: 'Movimiento', red: 'Red',
        bluetooth: 'Bluetooth', avisos: 'Avisos', atajos: 'Atajos', mouse: 'Mouse', energia: 'Energia', ia: 'IA', apps: 'Apps', terminal: 'Terminal', sistema: 'Sistema'
    };
    assert.deepEqual(Object.keys(plain(S.FILES)), Object.keys(files));
    for (const [k, f] of Object.entries(files)) {
        assert.equal(S.FILES[k], `sections/${f}.qml`, k);
        assert.ok(existsSync(new URL(`../settings/sections/${f}.qml`, import.meta.url)), f);
    }
    assert.equal(S.VERSION, '0.4');
});

test('groups_follow_the_prototype_and_cover_every_section', () => {
    assert.deepEqual(plain(S.GROUPS), [
        ['Personalización', ['apariencia', 'barra', 'modulos', 'movimiento', 'ventanas']],
        ['Dispositivos', ['pantalla', 'sonido', 'mouse', 'red', 'bluetooth']],
        ['Sistema', ['avisos', 'atajos', 'energia', 'ia', 'apps', 'terminal', 'sistema']]
    ]);
    const SG = proto(html.match(/^const SG=(\[.*?\]);/m)[1]);
    SG[0][1].push('ventanas');
    // Mouse y Terminal no están en el prototipo.
    assert.deepEqual(plain(S.GROUPS).map(([t, a]) => [t, a.filter(k => !['mouse', 'terminal'].includes(k))]), SG);
    // Las secciones van en el orden de los grupos, cada una en uno solo.
    assert.deepEqual(plain(S.SEC).map(s => s[0]), plain(S.GROUPS).flatMap(g => g[1]));
    assert.equal(new Set(plain(S.SEC).map(s => s[0])).size, plain(S.SEC).length);
});

test('search_still_reaches_every_section', () => {
    for (const [k] of plain(S.SEC))
        assert.ok(plain(S.IDX).some(x => x[1] === k && plain(S.search(x[0])).some(r => r.tab === k)), k);
});

test('idx_is_the_prototype_one_plus_stage_four', () => {
    const IDX = proto(html.match(/^const IDX=(\[.*?\]);/m)[1]);
    // Lo que el prototipo suma después con la tanda 3.
    const [t3, t4] = [...html.matchAll(/^IDX\.push\((.*)\);$/gm)].map(m => proto('[' + m[1] + ']'));
    // De la tanda 4, por ahora lo de Alt + Tab y la chuleta: lo de los emojis (`emo`) y el modo
    // juego (`gm`) llega con sus secciones.
    const mine = t4.filter(x => x[2] !== 'emo' && x[2] !== 'gm');
    assert.deepEqual(mine.map(x => x[0]), ['Alt + Tab, cambiar de ventana', 'Vista previa de las ventanas',
        'Selector de ventanas: íconos o lista', 'Solo las ventanas de este escritorio', 'Chuleta de atajos']);
    const extra = [
        ['Monitor', 'pantalla'], ['Motor de color, matugen', 'apariencia'], ['Carpeta de fondos', 'apariencia'],
        ['Cantidad de espacios', 'barra'], ['Distribución del teclado', 'atajos'], ['Configuración del compositor', 'atajos'],
        ['Terminal predeterminada', 'apps'], ['Neovim', 'apps'], ['Zen Browser', 'apps'], ['Plantilla propia', 'apps'],
        ['Notificaciones por app', 'avisos'], ['Sin suspender', 'energia'], ['Tapas de discos', 'sistema'],
        ['Copiar la configuración', 'sistema'], ['Idioma de la shell', 'sistema'],
        ['Prompt de la terminal', 'terminal'], ['Letra de la terminal', 'terminal'], ['Tamaño de la letra de la terminal', 'terminal'],
        ['Cursor del mouse', 'mouse'], ['Tamaño del cursor', 'mouse'], ['Sombra del cursor', 'mouse'],
        ['Notch', 'barra'], ['Ancho mínimo del notch', 'barra'], ['Selector de fondos', 'apariencia']
    ];
    // El tercer dato del prototipo es la tarjeta de Módulos (o la pestaña Web) a la que salta.
    // Por ahora solo Wallhaven: "Wallhaven y Wallhalla" del prototipo es "Wallhaven".
    const idx = IDX.map(x => x[0] === 'Wallhaven y Wallhalla' ? ['Wallhaven', ...x.slice(1)] : x);
    assert.deepEqual(plain(S.IDX), [...idx, ...extra, ...t3, ...mine]);
    const keys = plain(S.SEC).map(s => s[0]);
    for (const [label, tab, card] of plain(S.IDX)) {
        assert.ok(keys.includes(tab), label);
        // Las partes del fondo van a Apariencia y las de la IA, a su sección.
        if (['web', 'rot', 'esc', 'fav', 'anim', 'gen', 'pal'].includes(card))
            assert.equal(tab, 'apariencia', label);
        else if (['iamotor', 'ialocal', 'ianube', 'iapriv', 'iafun'].includes(card))
            assert.equal(tab, 'ia', label);
        else if (card === 'altab')
            assert.equal(tab, 'ventanas', label);
        else if (card !== undefined) {
            assert.equal(tab, 'modulos', label);
            assert.ok(card in S.ST, label);
        }
    }
});

test('st_is_the_prototype_one', () => {
    const ST = proto(html.match(/^const ST=(\{[\s\S]*?\]\});/m)[1]);
    assert.deepEqual(plain(S.ST), ST);
    // Cada módulo de la barra tiene su tarjeta, menos el asistente, que no tiene estilos.
    assert.deepEqual(Object.keys(S.ST).sort(), plain(C.MO_KEYS).filter(k => k !== 'ia').sort());
    // Los estilos son los de la config, con el de fábrica primero.
    for (const [m, [key, styles]] of Object.entries(plain(S.ST))) {
        if (C.ENUMS[key] === undefined)
            continue;
        assert.deepEqual(styles.map(s => s[0]), plain(C.ENUMS[key]), m);
        assert.equal(C.DEF[key], styles[0][0], m);
    }
});

test('card_options_are_the_prototype_ones', () => {
    const rows = (m, style) => (S.OPTS[m] || []).filter(o => S.optShown(o.key, style)).map(o => [o.key, o.label, S.optDesc(o, style)]);
    assert.deepEqual(plain(rows('clock', 'clasico')), [['fecha', 'Mostrar la fecha', ''], ['segundos', 'Mostrar los segundos', ''], ['formato', 'Formato', '']]);
    assert.equal(S.optDesc(S.OPTS.clock[0], 'insignia'), 'Va en la etiqueta');
    assert.deepEqual(plain(S.OPTS.clock[2].options), [['24', '24 h'], ['12', '12 h']]);
    assert.deepEqual(plain(rows('mus', 'clasico')), [['cancion', 'Mostrar el nombre de la canción', '']]);
    assert.deepEqual(plain(rows('mus', 'mini')), []);
    const auris = ['auris', 'Auriculares', 'Batería de los auriculares Bluetooth, al lado del volumen'];
    assert.deepEqual(plain(rows('ctl', 'iconos')), [['volnum', 'Mostrar el volumen en número', ''], ['bateria', 'Mostrar la batería', ''], auris]);
    assert.deepEqual(plain(rows('ctl', 'texto')), [['bateria', 'Mostrar la batería', ''], auris]);
    assert.deepEqual(plain(rows('bell', 'punto')), [['campana', 'Animar la campanita', 'Se mece un poquito cuando llega un aviso y, mientras haya avisos, cada tanto']]);
    // Tanda 3: los auriculares van en el estado, al final.
    assert.deepEqual(plain(rows('ctl', 'anillo')), [['bateria', 'Mostrar la batería', ''], auris]);
    assert.deepEqual(plain(S.OPTS.ctl[2].options), [['ambos', 'Ícono y porcentaje'], ['icono', 'Solo ícono'], ['ocultar', 'Ocultar']]);
    assert.deepEqual(plain(rows('upd', 'icono')), [
        ['ocultarAct', 'Ocultar si no hay actualizaciones', ''], ['revisar', 'Revisar cada', ''],
        ['incAur', 'Incluir AUR', 'Al actualizar todo también corre paru o yay -Sua --noconfirm'],
        ['deDonde', 'De dónde salen', 'Usa checkupdates (pacman-contrib) y paru o yay']]);
    assert.deepEqual(plain(S.OPTS.upd[1].options), [['1', '1 h'], ['6', '6 h'], ['24', '1 día']]);
    assert.deepEqual(plain(rows('net', 'ambos')), [['unidad', 'Unidad', ''], ['interfaz', 'Interfaz', 'La que tiene la ruta por defecto']]);
    assert.deepEqual(plain(S.OPTS.net[0].options), [['mb', 'MB/s'], ['mbit', 'Mbit/s']]);
    assert.deepEqual(plain(rows('tim', 'anillo')), [
        ['foco', 'Concentración', ''], ['corto', 'Descanso', ''], ['largo', 'Descanso largo', ''],
        ['ciclos', 'Ciclos antes del descanso largo', ''], ['pdnd', 'No molestar durante la concentración', 'Los avisos se guardan sin mostrarse']]);
    // Las de minutos y ciclos son deslizadores con el rango de la config; las de información, sin control.
    assert.deepEqual(plain(S.OPTS.tim.filter(o => o.range).map(o => [o.key, o.unit])), [['foco', ' min'], ['corto', ' min'], ['largo', ' min'], ['ciclos', '']]);
    for (const o of S.OPTS.tim.filter(o => o.range)) assert.ok(o.key in C.RANGES, o.key);
    assert.deepEqual(plain([...S.OPTS.upd, ...S.OPTS.net].filter(o => o.info).map(o => [o.key, o.icon])), [['deDonde', 'info'], ['interfaz', 'router']]);
    for (const m of ['tags', 'sys', 'run', 'title', 'wea', 'pow', 'tray', 'lang', 'set'])
        assert.deepEqual(plain(rows(m, '')), [], m);
});

test('cards_follow_the_bar_then_the_rest', () => {
    const mods = { izq: ['run', 'tags', 'title'], cen: ['clock'], der: ['mus', 'tray', 'ctl', 'bell', 'set'] };
    assert.deepEqual(plain(S.cards(mods)), ['run', 'tags', 'title', 'clock', 'mus', 'tray', 'ctl', 'bell', 'set', 'upd', 'net', 'tim', 'sys', 'wea', 'lang', 'pow']);
    assert.deepEqual(plain(S.cards({ izq: [], cen: ['pow'], der: ['sys'] })),
        ['pow', 'sys', 'upd', 'net', 'tim', 'run', 'tags', 'title', 'clock', 'mus', 'wea', 'tray', 'lang', 'ctl', 'bell', 'set']);
});

test('resolve_aliases', () => {
    for (const [k] of plain(S.SEC)) assert.deepEqual(plain(S.resolve(k)), { tab: k, jump: '' }, k);
    assert.deepEqual(plain(S.resolve('fondo')), { tab: 'apariencia', jump: 'fondo' });
    for (const bad of ['', 'Pantalla', 'otra', 'toString', undefined]) assert.equal(S.resolve(bad), null, String(bad));
});

// Cada salto de la búsqueda (`mc-<x>`) tiene dónde caer: un `objectName` en el archivo de su
// sección o en un componente de la carpeta de Ajustes que la sección usa (`WebWalls {`); en
// Módulos, las tarjetas de `ST` (ModuleCard es `"mc-" + key`). Atrapa lo que se pierde al unir ramas.
test('every_search_jump_lands_on_an_anchor', () => {
    const dir = new URL('../settings/', import.meta.url);
    const read = f => readFileSync(new URL(f, dir), 'utf8');
    const parts = readdirSync(dir).filter(f => f.endsWith('.qml'));
    const missing = [];
    for (const [label, tab, jump] of plain(S.IDX)) {
        if (!jump || (tab === 'modulos' && jump in S.ST))
            continue;
        const file = read(S.FILES[tab]);
        const used = parts.filter(f => new RegExp('^\\s*' + f.slice(0, -4) + ' \\{', 'm').test(file)).map(read);
        if (![file].concat(used).some(t => t.includes(`objectName: "mc-${jump}"`)))
            missing.push(`${label} → ${tab}/mc-${jump}`);
    }
    assert.deepEqual(missing, []);
});

// Una función de IA apagada no tiene dónde caer en Apariencia (no se ve): la búsqueda lleva a
// IA → Funciones, donde se prende.
test('search_sends_turned_off_functions_to_ia', () => {
    const fn = plain(C.DEF.ia.funciones);
    assert.deepEqual(plain(S.search('paleta por desc', null, fn)),
        [{ label: 'Paleta por descripción', tab: 'apariencia', icon: 'palette', short: 'Apariencia', jump: 'mc-pal' }]);
    const off = Object.assign({}, fn, { paleta: 0, crear: 0 });
    assert.deepEqual(plain(S.search('paleta por desc', null, off)),
        [{ label: 'Paleta por descripción', tab: 'ia', icon: 'auto_awesome', short: 'Inteligencia', jump: 'mc-iafun' }]);
    assert.deepEqual(plain(S.search('fondos generados', null, off)).map(r => [r.tab, r.jump]), [['ia', 'mc-iafun']]);
    assert.deepEqual(plain(S.search('crear un fondo', null, off)).map(r => [r.tab, r.jump]), [['ia', 'mc-iafun']]);
    // Las demás no cambian.
    assert.deepEqual(plain(S.search('fondos de la web', null, off)).map(r => [r.tab, r.jump]), [['apariencia', 'mc-web']]);
});

test('search_finds_accents_and_caps_twelve', () => {
    assert.deepEqual(plain(S.search('resolucion')), [{ label: 'Resolución', tab: 'pantalla', icon: 'desktop_windows', short: 'Pantalla', jump: '' }]);
    assert.deepEqual(plain(S.search('  ZEN ')), [{ label: 'Zen Browser', tab: 'apps', icon: 'apps', short: 'Apps', jump: '' }]);
    // La primera palabra del título de la sección.
    assert.equal(S.search('bloqueo automático')[0].short, 'Energía');
    assert.equal(S.search('alto de la barra')[0].short, 'Barra');
    assert.equal(S.search('a').length, 12);
    assert.deepEqual(plain(S.search('a')).map(r => r.label), plain(S.IDX).filter(x => x[0].toLowerCase().normalize('NFD').includes('a')).slice(0, 12).map(x => x[0]));
    assert.deepEqual(plain(S.search('xyz')), []);
});

test('search_takes_the_module_styles_to_modulos', () => {
    for (const q of ['reloj', 'espacios, números', 'módulos y estilos'])
        assert.equal(S.search(q)[0].tab, 'modulos', q);
    assert.equal(S.search('reloj')[0].short, 'Módulos');
    // Las que nombran un módulo bajan hasta su tarjeta.
    assert.equal(S.search('estilo del reloj')[0].jump, 'mc-clock');
    assert.equal(S.search('campanita')[0].jump, 'mc-bell');
    assert.equal(S.search('estilo de la bandeja')[0].jump, 'mc-tray');
    assert.equal(S.search('módulos y estilos')[0].jump, '');
});

test('search_takes_web_wallpapers_to_the_web_tab', () => {
    for (const q of ['fondos de la web', 'wallhaven']) {
        const r = plain(S.search(q));
        assert.deepEqual(r[0], { label: r[0].label, tab: 'apariencia', icon: 'palette', short: 'Apariencia', jump: 'mc-web' }, q);
    }
    // Por ahora solo Wallhaven.
    assert.equal(S.search('wallhaven')[0].label, 'Wallhaven');
    assert.deepEqual(plain(S.search('wallhalla')), []);
    assert.equal(S.search('fondo de pantalla')[0].jump, '');
});

test('size_max_clamp_center', () => {
    const c = plain(C.sanitize(null));
    assert.deepEqual(plain(S.size(2560, 1440, 16, c)), { w: 1056, h: 736 });
    // En un monitor chico, lo que entra.
    assert.deepEqual(plain(S.size(1000, 600, 16, c)), { w: 1000 - 16, h: 600 - 40 - 24 - 67.2 });
    assert.deepEqual(plain(S.maxRect(2560, 1440, 16, c)), { x: 8, y: 56, w: 2544, h: 1440 - 40 - 24 });
    assert.equal(S.maxRect(2560, 1440, 16, { ...c, lugar: 'abajo' }).y, 8);
    assert.deepEqual(plain(S.clampPos(-5000, -10, 1056, 2560, 1440, 8)), { x: -888, y: 8 });
    assert.deepEqual(plain(S.clampPos(5000, 5000, 1056, 2560, 1440, 8)), { x: 2440, y: 1350 });
    assert.deepEqual(plain(S.clampPos(300, 200, 1056, 2560, 1440, 8)), { x: 300, y: 200 });
    // Un monitor más bajo que 90 px deja la ventana en `g`.
    assert.equal(S.clampPos(0, 50, 1056, 2560, 60, 8).y, 8);
    const p = plain(S.centerPos(2560, 1440, 1056, 736, 16, c));
    assert.equal(p.x, 752);
    assert.equal(p.y, 56 + Math.max(0, (1440 - 40 - 24 - 67.2 - 736) / 2));
    assert.equal(S.centerPos(2560, 1440, 1056, 736, 16, { ...c, lugar: 'abajo' }).y, 4.2 * 16);
    // Sin lugar sobrante, pegada debajo de la barra.
    assert.equal(S.centerPos(1000, 600, 984, 900, 16, c).y, 56);
    // El notch va pegado al borde: no hay separación arriba de la barra.
    const n = { ...c, barra: 'notch' };
    assert.deepEqual(plain(S.maxRect(2560, 1440, 16, n)), { x: 8, y: 48, w: 2544, h: 1440 - 40 - 16 });
    assert.equal(S.maxRect(2560, 1440, 16, { ...n, lugar: 'abajo' }).h, 1440 - 40 - 16);
    assert.equal(S.size(1000, 600, 16, n).h, 600 - 40 - 16 - 67.2);
    assert.equal(S.centerPos(1000, 600, 984, 900, 16, n).y, 48);
});
