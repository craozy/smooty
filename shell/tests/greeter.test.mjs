import test from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { dirname, join, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { load, plain } from './run.mjs';

const G = load(new URL('../greeter/greeter.js', import.meta.url));

const PASSWD = [
    'root:x:0:0:root:/root:/bin/bash',
    'bin:x:1:1::/:/usr/bin/nologin',
    'greeter:x:964:964:greetd greeter user:/var/lib/greeter:/bin/bash',
    'invitado:x:1001:1001:Invitado:/home/invitado:/bin/zsh',
    'sofia:x:1000:1000:Sofía Pérez,,,:/home/sofia:/bin/bash',
    'servicio:x:1002:1002::/home/servicio:/usr/sbin/nologin',
    'cerrado:x:1003:1003::/home/cerrado:/bin/false',
    'nobody:x:65534:65534:Kernel Overflow User:/:/usr/bin/nologin',
    'alto:x:60000:60000::/home/alto:/bin/bash',
    '# comentario',
    'roto:x:abc:1::/:/bin/bash',
    'corto:x:1004',
    ''
].join('\n');

test('users_filters_system_accounts', () => {
    assert.deepEqual(plain(G.users(PASSWD)), [
        { name: 'sofia', uid: 1000, gecos: 'Sofía Pérez' },
        { name: 'invitado', uid: 1001, gecos: 'Invitado' }
    ]);
    assert.deepEqual(plain(G.users('')), []);
});

const desk = (file, text) => ({ file: '/usr/share/wayland-sessions/' + file, text: text });

test('sessions_orders_compositors_first', () => {
    const files = [
        desk('plasma.desktop', '[Desktop Entry]\nName=Plasma (Wayland)\nExec=/usr/lib/plasma-dbus-run-session-if-needed startplasma-wayland\n'),
        desk('sway.desktop', '[Desktop Entry]\nName=Sway\nExec=sway\nDesktopNames=sway\n'),
        desk('mango.desktop', '[Desktop Entry]\nName=Mango\nExec=mango\n'),
        desk('hyprland.desktop', '[Desktop Entry]\nName=Hyprland\nName[es]=Hyprland ES\nExec=Hyprland\nDesktopNames=Hyprland\n'),
        desk('niri.desktop', '[Desktop Entry]\nName=Niri\nExec=niri-session\n'),
        desk('cage.desktop', '[Desktop Entry]\nName=Cage\nExec=cage %U\n'),
        desk('oculta.desktop', '[Desktop Entry]\nName=Oculta\nExec=oculta\nNoDisplay=true\n'),
        desk('borrada.desktop', '[Desktop Entry]\nName=Borrada\nExec=borrada\nHidden=true\n'),
        desk('sin-exec.desktop', '[Desktop Entry]\nName=Sin Exec\n'),
        desk('vacia.desktop', '[Desktop Entry]\nName=Vacía\nExec=%U\n'),
        // Lo que está en otra sección no cuenta.
        desk('acciones.desktop', '[Desktop Entry]\nName=Con acciones\nExec=principal\n[Desktop Action otra]\nName=Otra\nExec=otra\n'),
        { file: '/usr/share/wayland-sessions/leeme.txt', text: '[Desktop Entry]\nName=Leeme\nExec=x\n' }
    ];
    const s = plain(G.sessions(files));
    assert.deepEqual(s.map(x => x.name), ['Hyprland', 'Niri', 'MangoWC', 'Sway', 'Cage', 'Con acciones', 'Plasma (Wayland)']);
    assert.deepEqual(s[0], { name: 'Hyprland', exec: 'Hyprland', id: 'hyprland', desktop: 'Hyprland' });
    assert.deepEqual(s[2], { name: 'MangoWC', exec: 'mango', id: 'mango', desktop: '' });
    assert.equal(s[5].exec, 'principal');
    assert.deepEqual(plain(G.sessions([])), []);
});

test('session_names_match_without_case_and_by_compositor_id', () => {
    assert.ok(G.sameSession('Niri', 'niri'));
    assert.ok(G.sameSession('MangoWC', 'mango'));
    assert.ok(G.sameSession('mango', 'mangowc'));
    assert.ok(G.sameSession('Hyprland', 'HYPRLAND'));
    assert.ok(!G.sameSession('Sway', 'Niri'));
    assert.ok(!G.sameSession('', ''));
    assert.ok(!G.sameSession('Cage', 'cagex'));
});

test('pick_session_remembers_per_user', () => {
    const list = [{ name: 'Hyprland' }, { name: 'Niri' }, { name: 'MangoWC' }, { name: 'Sway' }];
    const state = { user: 'sofia', sessions: { sofia: 'Sway', invitado: 'Plasma' } };
    // La última de esa persona, si sigue instalada.
    assert.equal(G.pickSession(list, state, 'sofia', 'Niri'), 'Sway');
    // Ya no está instalada: la predeterminada (con el id del compositor también vale).
    assert.equal(G.pickSession(list, state, 'invitado', 'mango'), 'MangoWC');
    // Sin recordar (state null) o sin nada guardado de esa persona: la predeterminada.
    assert.equal(G.pickSession(list, null, 'sofia', 'Niri'), 'Niri');
    assert.equal(G.pickSession(list, state, 'otra', 'niri'), 'Niri');
    // Sin predeterminada que esté: la primera.
    assert.equal(G.pickSession(list, state, 'otra', 'Openbox'), 'Hyprland');
    assert.equal(G.pickSession(list, state, 'otra', ''), 'Hyprland');
    assert.equal(G.pickSession([], state, 'sofia', 'Niri'), '');
});

test('state_reads_and_remembers', () => {
    assert.deepEqual(plain(G.readState('')), { user: '', sessions: {} });
    assert.deepEqual(plain(G.readState('{roto')), { user: '', sessions: {} });
    assert.deepEqual(plain(G.readState('[1,2]')), { user: '', sessions: {} });
    assert.deepEqual(plain(G.readState('{"user":3,"sessions":{"a":"Niri","b":4,"c":""}}')),
        { user: '', sessions: { a: 'Niri' } });
    const s = G.remember(G.readState('{"user":"a","sessions":{"a":"Niri"}}'), 'b', 'Sway');
    assert.deepEqual(plain(s), { version: 1, user: 'b', sessions: { a: 'Niri', b: 'Sway' } });
    assert.deepEqual(plain(G.readState(JSON.stringify(s))), { user: 'b', sessions: { a: 'Niri', b: 'Sway' } });
});

test('first_user_is_the_last_one_if_remembered', () => {
    const list = [{ name: 'sofia' }, { name: 'invitado' }];
    assert.equal(G.firstUser(list, { user: 'invitado', sessions: {} }), 1);
    assert.equal(G.firstUser(list, { user: 'otra', sessions: {} }), 0);
    assert.equal(G.firstUser(list, null), 0);
    assert.equal(G.firstUser([], null), -1);
});

const JACARANDA = {
    surface: '#100c16', s1: '#1b1722', s2: '#272230', s3: '#373140', on: '#ece9f2', dim: '#b3aebc',
    pri: '#d6b4ff', onpri: '#2c1646', pric: '#523874', onpric: '#ede2ff', ter: '#ffa7c4', onter: '#430a21'
};
const FABRICA = {
    dark: true, colors: JACARANDA, wallpaper: '', font: 'Google Sans Flex', redondez: 100, rebote: 50,
    velocidad: 100, calma: false, session: '', remember: true, lang: 'en', layout: ''
};

test('look_defaults_when_missing_or_bad', () => {
    assert.deepEqual(plain(G.look('')), FABRICA);
    assert.deepEqual(plain(G.look('{roto')), FABRICA);
    assert.deepEqual(plain(G.look('null')), FABRICA);
    assert.deepEqual(plain(G.look('{"version":1,"colors":null,"dark":false,"wallpaper":"wallpaper.jpg"}')), FABRICA);
    // Todo lo que viene mal vuelve al de fábrica, campo por campo.
    const mal = G.look(JSON.stringify({
        version: 1, dark: 'si', colors: Object.assign({}, JACARANDA, { pri: 'rojo', on: '#FFFFFF', s1: 3 }),
        wallpaper: '../../etc/shadow', font: 'Comic Sans', redondez: 900, rebote: -4, velocidad: 'x',
        calma: 1, session: 7, remember: 'no', layout: 'us;rm -rf'
    }));
    assert.deepEqual(plain(mal), Object.assign({}, FABRICA, {
        colors: Object.assign({}, JACARANDA, { on: '#ffffff' }), redondez: 150, rebote: 0
    }));
});

test('look_reads_a_good_file', () => {
    const colors = Object.assign({}, JACARANDA, { pri: '#112233' });
    assert.deepEqual(plain(G.look(JSON.stringify({
        version: 1, dark: false, colors: colors, wallpaper: 'wallpaper.jpg', font: 'Rubik', redondez: 40.6,
        rebote: 10.2, velocidad: 160, calma: true, session: 'Niri', remember: false, layout: 'latam,us', lang: 'pt'
    }))), {
        dark: false, colors: colors, wallpaper: 'wallpaper.jpg', font: 'Rubik', redondez: 41, rebote: 10,
        velocidad: 160, calma: true, session: 'Niri', remember: false, layout: 'latam,us', lang: 'pt'
    });
});

test('argv_splits_exec_and_drops_field_codes', () => {
    assert.deepEqual(plain(G.argv('Hyprland')), ['Hyprland']);
    assert.deepEqual(plain(G.argv('  niri-session  ')), ['niri-session']);
    assert.deepEqual(plain(G.argv('cage %U -- foot %f')), ['cage', '--', 'foot']);
    assert.deepEqual(plain(G.argv('/usr/lib/plasma-dbus-run-session-if-needed startplasma-wayland')),
        ['/usr/lib/plasma-dbus-run-session-if-needed', 'startplasma-wayland']);
    assert.deepEqual(plain(G.argv('env "A=dos palabras" run --x=%u 100%%')), ['env', 'A=dos palabras', 'run', '--x=', '100%']);
    assert.deepEqual(plain(G.argv('sh -c "echo \\"hola\\" \\\\ \\$HOME"')), ['sh', '-c', 'echo "hola" \\ $HOME']);
    assert.deepEqual(plain(G.argv('')), []);
    assert.deepEqual(plain(G.argv('%f')), []);
});

// greetd no ejecuta la lista: corre `/bin/sh -c "exec " + lista.join(" ")`. Lo que recibe el
// programa tiene que ser exactamente lo que dice el Exec.
test('command_survives_greetd_shell', () => {
    const exec = 'printf "%%s\\n" "A=dos palabras" "\\$HOME" "a;b" \'c\' "x\\"y" `uname` 50%% %U';
    const want = ['A=dos palabras', '$HOME', 'a;b', "'c'", 'x"y', '`uname`', '50%'];
    assert.deepEqual(plain(G.argv(exec)), ['printf', '%s\\n'].concat(want));
    const out = execFileSync('/bin/sh', ['-c', 'exec ' + G.command(exec).join(' ')], { encoding: 'utf8' });
    assert.deepEqual(out.split('\n').slice(0, -1), want);
    assert.deepEqual(plain(G.command('niri-session')), ["'niri-session'"]);
});

test('desktop_values_are_unescaped', () => {
    const s = plain(G.sessions([desk('x.desktop', '[Desktop Entry]\nName=Con\\sespacio\nExec=sh -c "echo \\\\"hola\\\\""\n')]));
    assert.equal(s[0].name, 'Con espacio');
    assert.deepEqual(plain(G.argv(s[0].exec)), ['sh', '-c', 'echo "hola"']);
});

test('second_prompt_message', () => {
    assert.equal(G.secondPrompt('New password: ', ''), 'Tu contraseña venció: cambiala desde una consola.');
    assert.equal(G.secondPrompt('Contraseña actual: ', 'Tu contraseña caducó. Tenés que cambiarla.'), 'Tu contraseña venció: cambiala desde una consola.');
    assert.equal(G.secondPrompt('Código de verificación: ', ''), 'Código de verificación:');
    assert.equal(G.secondPrompt('  ', ''), 'No se pudo verificar la contraseña.');
});

test('env_names_the_session', () => {
    assert.deepEqual(plain(G.env({ name: 'Hyprland', exec: 'Hyprland', id: 'hyprland', desktop: 'Hyprland' })),
        ['XDG_SESSION_TYPE=wayland', 'XDG_SESSION_DESKTOP=hyprland', 'XDG_CURRENT_DESKTOP=Hyprland']);
    assert.deepEqual(plain(G.env({ name: 'Cosmic', exec: 'x', id: 'cosmic', desktop: 'COSMIC;GNOME;' })),
        ['XDG_SESSION_TYPE=wayland', 'XDG_SESSION_DESKTOP=cosmic', 'XDG_CURRENT_DESKTOP=COSMIC:GNOME']);
    assert.deepEqual(plain(G.env({ name: 'Niri', exec: 'niri-session', id: 'niri', desktop: '' })),
        ['XDG_SESSION_TYPE=wayland', 'XDG_SESSION_DESKTOP=niri']);
});

test('layout_label_and_initial', () => {
    assert.equal(G.layoutLabel('latam'), 'LATAM');
    assert.equal(G.layoutLabel('us,es'), 'US · ES');
    assert.equal(G.layoutLabel(' us , , es '), 'US · ES');
    assert.equal(G.layoutLabel(''), '');
    assert.equal(G.initial('sofía'), 'S');
    assert.equal(G.initial('Ñandú'), 'Ñ');
    assert.equal(G.initial('😀x'), '😀');
    assert.equal(G.initial(''), '');
});

test('card_goes_where_the_mouse_was', () => {
    assert.equal(G.cardScreen(['DP-1', 'HDMI-A-1'], ''), 'DP-1');
    assert.equal(G.cardScreen(['DP-1', 'HDMI-A-1'], 'HDMI-A-1'), 'HDMI-A-1');
    // Se desconectó: al primero.
    assert.equal(G.cardScreen(['DP-1'], 'HDMI-A-1'), 'DP-1');
    assert.equal(G.cardScreen([], ''), '');
});

test('split_files_from_the_listing', () => {
    const out = '\x1e/a/x.desktop\n[Desktop Entry]\nName=X\n\x1e/a/y.desktop\n[Desktop Entry]\nName=Y\n';
    assert.deepEqual(plain(G.splitFiles(out)), [
        { file: '/a/x.desktop', text: '[Desktop Entry]\nName=X\n' },
        { file: '/a/y.desktop', text: '[Desktop Entry]\nName=Y\n' }
    ]);
    assert.deepEqual(plain(G.splitFiles('')), []);
});

// La pantalla de inicio no puede cargar las formas ni los resortes de `shell/core`: tiene los
// suyos, y tienen que dar lo mismo que los de la shell.
test('shapes_and_springs_match_the_shell', () => {
    const S = load(new URL('../core/shapes.js', import.meta.url));
    const P = load(new URL('../core/spring.js', import.meta.url));
    for (let n = 0; n < 8; n++)
        assert.equal(G.path(n), S.path(S.SH[n]));
    assert.equal(G.path(9), S.path(S.SH[1]));
    for (const kind of ['sp', 'fast'])
        for (const [rebote, velocidad] of [[50, 100], [0, 40], [90, 200]]) {
            assert.deepEqual(plain(G.easeCurve(kind, rebote, velocidad)), plain(P.easeCurve(kind, rebote, velocidad, false)));
        }
});

// Lo que importa un archivo: `import "x"` de QML y `.import "x" as Y` de JS, relativos a él.
// Con `loads`, también lo que el archivo carga en ejecución (solo para los de la pantalla de
// inicio: en un .js de otra carpeta un nombre de archivo puede ser solo un dato).
function imports(file, loads) {
    const text = readFileSync(file, 'utf8');
    const out = [];
    for (const m of text.matchAll(/^\s*\.?import\s+"([^"]+)"/gm))
        out.push(resolve(dirname(file), m[1]));
    // Lo que se carga en ejecución (`Qt.createComponent`, `Loader.source`…): cualquier texto que
    // sea la ruta de un .qml o un .js.
    for (const m of loads ? text.matchAll(/["'`]([^"'`\s]+\.(?:qml|js))["'`]/g) : [])
        if (!/^[a-z]+:/.test(m[1]))
            out.push(resolve(dirname(file), m[1]));
    return out;
}

// Todos los archivos a los que llega `start`, siguiendo los imports (una carpeta trae sus .qml y .js).
function reach(start) {
    const seen = new Set(), queue = [...start];
    while (queue.length) {
        const f = queue.pop();
        if (seen.has(f) || !existsSync(f))
            continue;
        seen.add(f);
        if (statSync(f).isDirectory()) {
            for (const n of readdirSync(f))
                if (/\.(qml|js)$/.test(n))
                    queue.push(join(f, n));
        } else {
            queue.push(...imports(f, f.startsWith(GREETER)));
        }
    }
    return [...seen];
}

const GREETER = fileURLToPath(new URL('../greeter/', import.meta.url));
const CORE = fileURLToPath(new URL('../core', import.meta.url));
// El archivo que abre `qs -p`: sale del guion que lo arranca.
const SHELL = fileURLToPath(new URL('..', import.meta.url));
const GUION = readFileSync(new URL('../../tools/smooty-greeter', import.meta.url), 'utf8');
const ENTRADA = join(SHELL, GUION.match(/^qml=\$root\/usr\/local\/share\/smooty\/shell\/(\S+)$/m)[1]);

test('greeter_stays_inside_its_quickshell_root', () => {
    // Quickshell toma como raíz la carpeta del archivo que abre y no deja importar nada de
    // afuera (`qrc:/qs-blackhole`): la pantalla no carga y se abre tuigreet.
    assert.ok(existsSync(ENTRADA), ENTRADA);
    const raiz = dirname(ENTRADA) + sep;
    const archivos = reach([ENTRADA, GREETER]);
    for (const f of archivos)
        for (const i of statSync(f).isDirectory() ? [] : imports(f, false))
            assert.ok((i + sep).startsWith(raiz), `${f} importa ${i}, fuera de ${raiz}`);
});

test('greeter_entry_has_no_self_bindings', () => {
    // `st: st` en un objeto que tiene la propiedad `st` se lee a sí mismo, no al id: queda vacío.
    const text = readFileSync(ENTRADA, 'utf8');
    assert.doesNotMatch(text, /^\s*(?:property\s+\w+\s+)?(\w+):\s*\1\s*$/m);
});

test('greeter_never_imports_core', () => {
    const files = readdirSync(GREETER).filter(n => /\.(qml|js)$/.test(n)).map(n => join(GREETER, n));
    assert.ok(files.length >= 5);
    if (!files.includes(ENTRADA))
        files.push(ENTRADA);
    for (const f of files)
        for (const i of imports(f, true))
            assert.ok(i !== CORE && !i.startsWith(CORE + '/'), `${f} importa ${i}`);
    // Tampoco por otro camino (un widget que importe `../core`).
    for (const f of reach(files))
        assert.ok(f !== CORE && !f.startsWith(CORE + '/'), `la pantalla de inicio llega a ${f}`);
    // Ni en ningún texto (un Loader que arme la ruta, un componente que se cree a mano).
    for (const f of files)
        assert.doesNotMatch(readFileSync(f, 'utf8'), /\.\.\/core\b|"core\/|'core\//, f);
});

test('imports_sees_runtime_loads', () => {
    // El test de arriba también mira lo que se carga en ejecución.
    const found = imports(fileURLToPath(new URL('../greeter/Look.qml', import.meta.url)), true);
    assert.ok(found.some(f => f.endsWith('/greeter/Glifo.qml')), found.join(', '));
    assert.ok(found.some(f => f.endsWith('/greeter/Desenfoque.qml')), found.join(', '));
});

test('greeter_never_logs_the_password', () => {
    for (const n of readdirSync(GREETER).filter(n => /\.(qml|js)$/.test(n))) {
        const text = readFileSync(join(GREETER, n), 'utf8');
        // Toda la llamada, con paréntesis adentro o no, hasta el final de la instrucción.
        for (const m of text.matchAll(/console\.\w+[^;\n]*/g))
            assert.ok(!/\bpw\b|text|respond/i.test(m[0]), `${n}: ${m[0]}`);
    }
});

test('ready_mark_waits_for_the_visible_window', () => {
    // `smooty-greeter` espera `ready` para no abrir tuigreet: se anota recién cuando la
    // ventana real se ve, no cuando se completa el objeto (que es antes de que exista).
    const text = readFileSync(join(GREETER, 'Greeter.qml'), 'utf8');
    assert.match(text, /onBackingWindowVisibleChanged:\s*if \(backingWindowVisible\)\s*st\.ready\(\)/);
    for (const m of text.matchAll(/st\.ready\(\)/g)) {
        const linea = text.slice(text.lastIndexOf('\n', m.index) + 1, text.indexOf('\n', m.index));
        assert.match(linea, /backingWindowVisible/, linea);
    }
});

test('look_language', () => {
    // El de la shell; sin `greeter.json` o con uno que no se conoce, el del sistema.
    assert.equal(G.look('{"lang":"pt"}', 'es_AR.UTF-8').lang, 'pt');
    assert.equal(G.look('', 'es_AR.UTF-8').lang, 'es');
    assert.equal(G.look('{"lang":"../x"}', 'es_AR.UTF-8').lang, 'es');
    assert.equal(G.look('', '').lang, 'en');
});
