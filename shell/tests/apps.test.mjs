import test from 'node:test';
import assert from 'node:assert/strict';
import { load, plain } from './run.mjs';

const A = load(new URL('../core/apps.js', import.meta.url));

const app = (id, command, categories = [], more = {}) =>
    ({ id, name: id, icon: id, command, categories, noDisplay: false, ...more });

const navegadores = [
    app('chromium', ['/usr/bin/chromium', '%U'], ['Network', 'WebBrowser']),
    app('firefox', ['firefox', '%u'], ['WebBrowser']),
    app('zen', ['/opt/zen/zen-browser', '%u'], ['WebBrowser'])
];

test('roles', () => {
    assert.deepEqual(plain(A.ROLES), {
        ter: { cat: 'TerminalEmulator', prefer: ['kitty', 'foot'] },
        nav: { cat: 'WebBrowser', prefer: ['zen-browser', 'zen', 'firefox'] },
        arc: { cat: 'FileManager', prefer: ['folio'] },
        ed: { cat: 'TextEditor', prefer: ['nvim'] }
    });
});

test('program', () => {
    assert.equal(A.program(app('a', ['/usr/bin/kitty', '-1'])), 'kitty');
    assert.equal(A.program(app('b', ['foot'])), 'foot');
    assert.equal(A.program(app('c', [])), '');
});

test('candidates_prefer_installer_first', () => {
    const c = A.candidates(navegadores, 'nav');
    assert.deepEqual(plain(c.map(a => a.id)), ['zen', 'firefox', 'chromium']);
    assert.deepEqual(plain(c[0]), { id: 'zen', name: 'zen', icon: 'zen', command: '/opt/zen/zen-browser' });
});

test('candidates_by_name_without_repeating_or_hidden', () => {
    const lista = [
        app('zz', ['zz'], ['TerminalEmulator'], { name: 'Álamo' }),
        app('yy', ['yy'], ['TerminalEmulator'], { name: 'Beta' }),
        // La del instalador vale aunque no diga la categoría; la oculta, no.
        app('kitty', ['kitty'], []),
        app('kitty-open', ['kitty', '+open', '%U'], ['TerminalEmulator'], { noDisplay: true }),
        app('nada', [], ['TerminalEmulator']),
        app('yy', ['yy'], ['TerminalEmulator'], { name: 'Beta' })
    ];
    assert.deepEqual(plain(A.candidates(lista, 'ter').map(a => a.id)), ['kitty', 'zz', 'yy']);
});

test('chosen_falls_back', () => {
    assert.equal(A.chosen(navegadores, { nav: 'nada.desktop' }, 'nav').id, 'zen');
    assert.equal(A.chosen(navegadores, { nav: '' }, 'nav').id, 'zen');
    assert.equal(A.chosen(navegadores, { nav: 'chromium' }, 'nav').id, 'chromium');
    assert.equal(A.chosen(navegadores, { ter: '' }, 'ter'), null);
});

test('clean_and_quote', () => {
    assert.deepEqual(plain(A.clean(['zen-browser', '%u'])), ['zen-browser']);
    assert.deepEqual(plain(A.clean(['x', '%f', '%F', '%u', '%U', '%i', '%c', '%k', '--y'])), ['x', '--y']);
    assert.equal(A.quote('--new-window=a_b.c:d@e+f/g-1'), '--new-window=a_b.c:d@e+f/g-1');
    assert.equal(A.quote('Mi carpeta'), "'Mi carpeta'");
    assert.equal(A.quote("d'oro"), "'d'\\''oro'");
    assert.equal(A.quote(''), "''");
    const c = A.candidates([app('f', ['firefox', '-P', 'Mi perfil', '%u'], ['WebBrowser'])], 'nav');
    assert.equal(c[0].command, "firefox -P 'Mi perfil'");
});

test('mime_commands', () => {
    // Quickshell da el id sin `.desktop`; xdg-mime y xdg-settings lo piden con él.
    assert.deepEqual(plain(A.mimeCommands('nav', 'firefox')), [
        ['xdg-settings', 'set', 'default-web-browser', 'firefox.desktop'],
        ['xdg-mime', 'default', 'firefox.desktop', 'x-scheme-handler/http', 'x-scheme-handler/https', 'text/html']
    ]);
    assert.deepEqual(plain(A.mimeCommands('arc', 'folio.desktop')), [['xdg-mime', 'default', 'folio.desktop', 'inode/directory']]);
    assert.deepEqual(plain(A.mimeCommands('ed', 'nvim')), [['xdg-mime', 'default', 'nvim.desktop', 'text/plain']]);
    assert.deepEqual(plain(A.mimeCommands('ter', 'kitty')), []);
});
