import test from 'node:test';
import assert from 'node:assert/strict';
import { load, plain } from './run.mjs';

const C = load(new URL('../settings/chooser.js', import.meta.url));
const cmd = (kind, tool) => plain(C.command(kind, tool, '/home/u/Pictures'));
const FILTRO = '--file-filter=Imágenes | *.jpg *.jpeg *.png *.webp';

test('zenity_commands', () => {
    assert.deepEqual(cmd('imagen', 'zenity'), ['zenity', '--file-selection', '--title=Elegir un fondo', FILTRO]);
    assert.deepEqual(cmd('carpeta', 'zenity'), ['zenity', '--file-selection', '--title=Elegir una carpeta', '--directory']);
    assert.deepEqual(cmd('archivo', 'zenity'), ['zenity', '--file-selection', '--title=Elegir una plantilla']);
});

test('kdialog_commands', () => {
    assert.deepEqual(cmd('imagen', 'kdialog'), ['kdialog', '--getopenfilename', '/home/u/Pictures', 'image/jpeg image/png image/webp']);
    assert.deepEqual(cmd('carpeta', 'kdialog'), ['kdialog', '--getexistingdirectory', '/home/u/Pictures']);
    assert.deepEqual(cmd('archivo', 'kdialog'), ['kdialog', '--getopenfilename', '/home/u/Pictures']);
});

test('copy_command_never_overwrites', () => {
    assert.deepEqual(plain(C.copyCommand('/a/b c.png', '/fondos')),
        ['sh', '-c', 'mkdir -p "$1" && { [ -e "$1/${2##*/}" ] || cp "$2" "$1"/; }', 'sh', '/fondos', '/a/b c.png']);
});
