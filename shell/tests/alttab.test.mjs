import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { load, plain } from './run.mjs';

const A = load(new URL('../panels/alttab.js', import.meta.url));
const K = load(new URL('../core/core.js', import.meta.url));
const html = readFileSync(new URL('../../docs/prototipo/smooty.html', import.meta.url), 'utf8');

const win = (id, ws, used, extra) => ({ id, app: 'kitty', title: 'Ventana ' + id, workspace: ws, output: 'DP-1', focused: false, fullscreen: false, used, ...extra });
// Los `id` son los del compositor (en Niri no son el número); las ventanas dicen el número.
const outputs = [
    { output: 'DP-1', focused: true, workspaces: [{ id: '11', index: 1, name: '1', active: false, occupied: true }, { id: '12', index: 2, name: '2', active: true, occupied: true }] },
    { output: 'HDMI-A-1', focused: false, workspaces: [{ id: '7', index: 3, name: 'tres', active: true, occupied: true }] }
];

test('styles_are_the_prototype_ones', () => {
    const src = html.match(/VW\.ventanas=.*?\[(\['vista'.*?\])\]\.map/)[1];
    assert.deepEqual(plain(A.STYLES), new Function(`return [${src}]`)());
});

test('this_desktop_first_then_the_others_most_recent_first', () => {
    const l = plain(A.order([win('a', '1', 50), win('b', '2', 10), win('c', '2', 30), win('d', '3', 90, { output: 'HDMI-A-1' }), win('e', '1', 20)], outputs, false));
    assert.deepEqual(l.map(x => x.id), ['c', 'b', 'd', 'a', 'e']);
    assert.deepEqual(l.map(x => x.here), [true, true, false, false, false]);
    // `workspace` es el número del escritorio en su monitor.
    assert.deepEqual(l.map(x => x.num), [2, 2, 3, 1, 1]);
});

test('windows_outside_the_workspaces_are_not_this_desktop', () => {
    // Las del núcleo sin escritorio (un espacio especial de Hyprland, el scratchpad de Sway o
    // MangoWC) no son de este: van con las de los otros y sin número.
    const l = plain(A.order([win('a', '1', 50), win('s', '', 99, { output: '' }), win('b', '2', 10)], outputs, false));
    assert.deepEqual(l.map(x => [x.id, x.here, x.num]), [['b', true, 2], ['s', false, ''], ['a', false, 1]]);
    assert.deepEqual(plain(A.order([win('s', '', 99)], outputs, true)), []);
    // Las de Quickshell (`fromToplevels`) sí, aunque tampoco tengan escritorio.
    const tops = plain(A.order(A.fromToplevels([{ appId: 'kitty', title: 'uno' }]), outputs, false));
    assert.deepEqual(tops.map(x => [x.here, x.num]), [[true, '']]);
});

test('where_a_window_is', () => {
    assert.deepEqual(plain(A.where({ here: true, num: 2 })), ['Este escritorio']);
    assert.deepEqual(plain(A.where({ here: false, num: 3 })), ['Espacio {0}', 3]);
    assert.deepEqual(plain(A.where({ here: false, num: 'web' })), ['Espacio {0}', 'web']);
    assert.deepEqual(plain(A.where({ here: false, num: '' })), ['Fuera de los espacios']);
});

test('this_desktop_is_the_number_on_the_focused_monitor', () => {
    // En Niri y MangoWC cada monitor tiene sus escritorios: el 2 del otro monitor es otro.
    const l = plain(A.order([win('a', '2', 50, { output: 'HDMI-A-1' }), win('b', '2', 10)], outputs, false));
    assert.deepEqual(l.map(x => [x.id, x.here]), [['b', true], ['a', false]]);
});

test('the_focused_window_goes_first_even_without_a_time', () => {
    const l = plain(A.order([win('a', '2', 50), win('b', '2', 0, { focused: true })], outputs, false));
    assert.deepEqual(l.map(x => x.id), ['b', 'a']);
});

test('only_this_desktop', () => {
    const l = plain(A.order([win('a', '1', 50), win('b', '2', 10), win('d', '3', 90, { output: 'HDMI-A-1' })], outputs, true));
    assert.deepEqual(l.map(x => x.id), ['b']);
});

test('without_workspaces_the_focused_window_says_where_you_are', () => {
    const l = plain(A.order([win('a', '4', 50), win('b', '5', 10, { focused: true })], [], false));
    assert.deepEqual(l.map(x => [x.id, x.here]), [['b', true], ['a', false]]);
    assert.deepEqual(l.map(x => x.num), [5, 4]);
    // Un nombre que no es número queda como texto.
    assert.equal(plain(A.order([win('a', 'web', 1)], [], false))[0].num, 'web');
    assert.deepEqual(plain(A.order([], [], false)), []);
});

test('starts_on_the_previous_window', () => {
    // Como `atOpen`: la segunda si hay ventanas acá y más de una; si no, la primera.
    const here = id => ({ id, here: true });
    const there = id => ({ id, here: false });
    assert.equal(A.first([here('a'), here('b')]), 1);
    assert.equal(A.first([here('a'), there('b')]), 1);
    assert.equal(A.first([here('a')]), 0);
    assert.equal(A.first([there('a'), there('b')]), 0);
    assert.equal(A.first([]), 0);
});

test('keeps_the_chosen_window_when_the_list_changes', () => {
    const l = [{ id: 'a' }, { id: 'b' }, { id: 'c' }];
    assert.equal(A.keep(l, 'c', 0), 2);
    // Si se cerró, la que quedó en su lugar.
    assert.equal(A.keep(l, 'x', 1), 1);
    assert.equal(A.keep(l, 'x', 7), 2);
    assert.equal(A.keep([], 'x', 3), 0);
    // Las de Quickshell, por su lugar en la lista de Quickshell.
    assert.equal(A.keep([{ id: '', top: 4 }, { id: '', top: 2 }], '#2', 0), 1);
    assert.equal(A.keep([{ id: '', top: 4 }], '', 0), 0);
});

test('width_follows_the_style_and_the_count', () => {
    // Los anchos de `atP`, en rem.
    assert.equal(A.width('lista', 9), 27);
    assert.equal(A.width('iconos', 1), 22);
    assert.ok(Math.abs(A.width('iconos', 4) - 27) < 1e-9);
    assert.ok(Math.abs(A.width('iconos', 20) - (8 * 6.1 + 2.6)) < 1e-9);
    assert.equal(A.width('vista', 1), 17);
    assert.ok(Math.abs(A.width('vista', 3) - 39.2) < 1e-9);
    assert.ok(Math.abs(A.width('vista', 30) - (5 * 12.5 + 1.7)) < 1e-9);
});

test('name_is_the_title_or_the_app', () => {
    assert.equal(A.name({ title: 'Hola', app: 'kitty' }), 'Hola');
    assert.equal(A.name({ title: '', app: 'kitty' }), 'kitty');
    assert.equal(A.name({ title: ' ', app: '' }), '');
});

test('in_hyprland_each_window_finds_its_toplevel_by_address', () => {
    const t = (appId, title) => ({ appId, title });
    const tops = [t('kitty', 'uno'), t('kitty', 'uno'), t('firefox', 'GitHub')];
    // Lo que da Quickshell.Hyprland: la dirección en hexadecimal sin `0x`, y su Toplevel.
    const hypr = [{ address: '55d1a2b0', wayland: tops[1] }, { address: 'abc', wayland: tops[0] }, { address: '', wayland: tops[2] }];
    const l = [{ id: '0x55d1a2b0', app: 'kitty', title: 'uno' }, { id: '0x0abc', app: 'kitty', title: 'uno' }, { id: '0x99', app: 'firefox', title: 'GitHub' }];
    const m = A.match(l, tops, hypr);
    // Las dos iguales, cada una la suya (sin importar el orden ni los ceros de adelante).
    assert.equal(m[0], tops[1]);
    assert.equal(m[1], tops[0]);
    // La que no tiene dirección todavía, por app y título.
    assert.equal(m[2], tops[2]);
});

test('without_address_only_what_is_not_ambiguous', () => {
    const t = (appId, title) => ({ appId, title });
    const tops = [t('kitty', 'uno'), t('firefox', 'GitHub'), t('kitty', 'uno'), t('Code', 'main.rs')];
    const l = [{ id: 'a', app: 'kitty', title: 'uno' }, { id: 'b', app: 'kitty', title: 'uno' }, { id: 'c', app: 'code', title: 'main.rs' }, { id: 'd', app: 'mpv', title: 'x' }];
    const m = A.match(l, tops, []);
    // Dos ventanas iguales: no se sabe cuál es cuál, mejor el ícono que la imagen de la otra.
    assert.equal(m[0], null);
    assert.equal(m[1], null);
    // El app id sin importar mayúsculas.
    assert.equal(m[2], tops[3]);
    assert.equal(m[3], null);
    // Si el título cambió y hay una sola de esa app, es esa.
    assert.equal(A.match([{ id: 'e', app: 'firefox', title: 'Otra' }], tops, [])[0], tops[1]);
    assert.deepEqual(plain(A.match([{ id: 'f', app: 'kitty', title: 'nada' }], tops, [])), [null]);
    // Una de dos ventanas de la misma app con un Toplevel solo de esa app: tampoco.
    assert.deepEqual(plain(A.match([{ id: 'g', app: 'firefox', title: 'x' }, { id: 'h', app: 'firefox', title: 'y' }], tops, [])), [null, null]);
});

test('the_list_keeps_each_window_in_its_place', () => {
    const apply = (old, keys) => {
        const cur = old.slice();
        for (const op of plain(A.sync(old, keys))) {
            if (op[0] === 'remove')
                cur.splice(op[1], 1);
            else if (op[0] === 'move')
                cur.splice(op[2], 0, cur.splice(op[1], 1)[0]);
            else
                cur.splice(op[1], 0, op[2]);
        }
        return cur;
    };
    for (const [old, keys] of [[[], ['a', 'b']], [['a', 'b', 'c'], ['c', 'a']], [['a', 'b', 'c'], ['b', 'x', 'a', 'c']], [['a'], []], [['a', 'b'], ['a', 'b']]])
        assert.deepEqual(apply(old, keys), keys, JSON.stringify([old, keys]));
    // Si no cambia nada, nada que hacer; si solo cambia el orden, se mueven (no se crean de nuevo).
    assert.deepEqual(plain(A.sync(['a', 'b'], ['a', 'b'])), []);
    assert.ok(plain(A.sync(['a', 'b', 'c'], ['c', 'a', 'b'])).every(op => op[0] === 'move'));
    // La clave: el id, o el lugar en la lista de Quickshell.
    assert.equal(A.key({ id: '0x1' }), '0x1');
    assert.equal(A.key({ id: '', top: 3 }), '#3');
});

test('hint_like_the_prototype', () => {
    const text = kb => plain(A.hint(kb)).map(([k, s]) => k === 'k' ? `<kbd>${s}</kbd>` : s).join(' ');
    assert.equal(text(true), '<kbd>Tab</kbd> siguiente · <kbd>Mayús</kbd> + <kbd>Tab</kbd> anterior · soltá <kbd>Alt</kbd> para ir · <kbd>Esc</kbd> cancela');
    assert.equal(text(false), '<kbd>Tab</kbd> o las flechas para moverte · <kbd>Enter</kbd> para ir · <kbd>Esc</kbd> cancela');
    const proto = html.match(/AT\.kb\?'(.*?)':'(.*?)'\} · (<kbd>Esc<\/kbd> cancela)/);
    assert.equal(text(true), proto[1] + ' · ' + proto[3]);
    assert.equal(text(false), proto[2] + ' · ' + proto[3]);
    // Con la fila cambiada, dice qué soltar.
    const otra = mods => plain(A.hint(true, mods)).map(([k, s]) => k === 'k' ? `<kbd>${s}</kbd>` : s).join(' ');
    assert.equal(otra(['Super']), '<kbd>Tab</kbd> siguiente · <kbd>Mayús</kbd> + <kbd>Tab</kbd> anterior · soltá <kbd>Super</kbd> para ir · <kbd>Esc</kbd> cancela');
    assert.equal(otra(['Ctrl', 'Alt']), '<kbd>Tab</kbd> siguiente · <kbd>Mayús</kbd> + <kbd>Tab</kbd> anterior · soltá <kbd>Ctrl</kbd> + <kbd>Alt</kbd> para ir · <kbd>Esc</kbd> cancela');
});

test('modifiers_come_from_the_row', () => {
    const Q = load(new URL('../settings/keys.js', import.meta.url)).QT;
    assert.deepEqual(plain(A.mods('Alt + Tab')), ['Alt']);
    assert.deepEqual(plain(A.mods('Super + Tab')), ['Super']);
    assert.deepEqual(plain(A.mods('Super + Ctrl + W')), ['Super', 'Ctrl']);
    // Sin modificadores (o algo que no se entiende), Alt, como el de fábrica.
    assert.deepEqual(plain(A.mods('F5')), ['Alt']);
    assert.deepEqual(plain(A.mods('')), ['Alt']);
    assert.deepEqual(plain(A.mods(null)), ['Alt']);
    // Siguen apretados si están todos.
    assert.equal(A.held(['Super'], Q.MetaModifier), true);
    assert.equal(A.held(['Super'], Q.MetaModifier | Q.ShiftModifier), true);
    assert.equal(A.held(['Super'], Q.AltModifier), false);
    assert.equal(A.held(['Alt'], Q.AltModifier), true);
    assert.equal(A.held(['Ctrl', 'Alt'], Q.AltModifier), false);
    assert.equal(A.held(['Ctrl', 'Alt'], Q.AltModifier | Q.ControlModifier), true);
    // Soltar cualquiera de ellos es soltar.
    for (const k of [Q.Key_Meta, Q.Key_Super_L, Q.Key_Super_R])
        assert.equal(A.isRelease(['Super'], k), true, String(k));
    assert.equal(A.isRelease(['Super'], Q.Key_Alt), false);
    assert.equal(A.isRelease(['Alt'], Q.Key_Alt), true);
    assert.equal(A.isRelease(['Alt'], Q.Key_Shift), false);
    assert.equal(A.isRelease(['Ctrl', 'Alt'], Q.Key_Control), true);
    assert.equal(A.isRelease(['Super', 'Mayús'], Q.Key_Shift), true);
});

test('core_keeps_the_windows_event', () => {
    assert.deepEqual(plain(K.initial().windows), []);
    const ev = { ev: 'windows', list: [win('a', '2', 5, { focused: true }), { id: 'b', app: 3, title: null, workspace: 2, used: 'x' }, { app: 'sin id' }, null, 'x'] };
    const s = plain(K.reduce(K.initial(), ev));
    assert.deepEqual(s.windows, [
        { id: 'a', app: 'kitty', title: 'Ventana a', workspace: '2', output: 'DP-1', focused: true, fullscreen: false, used: 5 },
        { id: 'b', app: '', title: '', workspace: '2', output: '', focused: false, fullscreen: false, used: 0 }
    ]);
    // Sin lista, ninguna.
    assert.deepEqual(plain(K.reduce(K.initial(), { ev: 'windows' })).windows, []);
});

test('config_keys_like_the_prototype', () => {
    const C = load(new URL('../core/config.js', import.meta.url));
    const DEF = new Function(`return ${html.match(/^const DEF=(\{.*?\});/m)[1]}`)();
    // El estilo y «Solo este escritorio», con las opciones que revisa el prototipo al arrancar.
    const opts = new Function(`return ${html.match(/for\(const\[k,o\]of(\[\['altab'.*?\]\])\)if/)[1]}`)();
    for (const k of ['altab', 'atSolo']) {
        assert.equal(C.DEF[k], DEF[k], k);
        assert.deepEqual([...plain(C.ENUMS[k])].sort(), opts.find(o => o[0] === k)[1].sort(), k);
    }
    assert.deepEqual(plain(C.ENUMS.altab), plain(A.STYLES).map(s => s[0]));
    assert.equal(C.sanitize({ altab: 'lista', atSolo: 'si' }).altab, 'lista');
    assert.equal(C.sanitize({ altab: 'raro', atSolo: true }).altab, 'vista');
    assert.equal(C.sanitize({ altab: 'raro', atSolo: true }).atSolo, 'no');
});

test('texts_are_translated', () => {
    const I = load(new URL('../i18n/i18n.js', import.meta.url));
    const texts = [...plain(A.STYLES).map(s => s[1]), ...[true, false].flatMap(kb => plain(A.hint(kb, ['Super', 'Ctrl', 'Alt'])).map(t => t[1])), 'Espacio {0}', 'Este escritorio', 'Fuera de los espacios', 'Cambiar de ventana'];
    for (const l of Object.keys(I.DICT))
        assert.deepEqual(texts.filter(s => /[a-záéíóúñ]/i.test(s) && !(s in I.DICT[l]) && !['Tab', 'Alt', 'Esc', 'Enter', 'Super', 'Ctrl'].includes(s)), [], l);
});

test('without_the_core_list_the_toplevels_are_the_windows', () => {
    const tops = [{ appId: 'kitty', title: 'uno', activated: false }, { appId: 'firefox', title: 'GitHub', activated: true }];
    const w = plain(A.fromToplevels(tops));
    assert.deepEqual(w, [
        { id: '', app: 'kitty', title: 'uno', workspace: '', output: '', focused: false, fullscreen: false, used: 0, top: 0 },
        { id: '', app: 'firefox', title: 'GitHub', workspace: '', output: '', focused: true, fullscreen: false, used: 0, top: 1 }
    ]);
    // Todas en "este escritorio", la activa primero; cada una encuentra su Toplevel.
    const l = plain(A.order(A.fromToplevels(tops), [], false));
    assert.deepEqual(l.map(x => [x.title, x.here]), [['GitHub', true], ['uno', true]]);
    // Sin saber su escritorio, van como de este, también con «Solo este escritorio».
    assert.deepEqual(plain(A.order(A.fromToplevels(tops), outputs, true)).map(x => [x.title, x.here]), [['GitHub', true], ['uno', true]]);
    // Cada una es su Toplevel, aunque haya dos iguales.
    const dos = [...tops, { appId: 'kitty', title: 'uno', activated: false }];
    const m = A.match(A.order(A.fromToplevels(dos), [], false), dos, []);
    assert.equal(m[0], dos[1]);
    assert.equal(m[1], dos[0]);
    assert.equal(m[2], dos[2]);
});
