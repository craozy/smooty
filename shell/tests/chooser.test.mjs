import test from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, readlinkSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { load, plain } from './run.mjs';

const C = load(new URL('../settings/chooser.js', import.meta.url));
const cmd = (kind, tool) => plain(C.command(kind, tool, '/home/u/Pictures'));
// También videos cortos y GIF: los fondos animados.
const FILTRO = '--file-filter=Imágenes y videos | *.jpg *.jpeg *.png *.webp *.gif *.mp4 *.webm *.mkv';

test('zenity_commands', () => {
    assert.deepEqual(cmd('imagen', 'zenity'), ['zenity', '--file-selection', '--title=Elegir un fondo', FILTRO]);
    assert.deepEqual(cmd('carpeta', 'zenity'), ['zenity', '--file-selection', '--title=Elegir una carpeta', '--directory']);
    assert.deepEqual(cmd('archivo', 'zenity'), ['zenity', '--file-selection', '--title=Elegir una plantilla']);
});

test('kdialog_commands', () => {
    assert.deepEqual(cmd('imagen', 'kdialog'), ['kdialog', '--getopenfilename', '/home/u/Pictures', 'image/jpeg image/png image/webp image/gif video/mp4 video/webm video/x-matroska']);
    assert.deepEqual(cmd('carpeta', 'kdialog'), ['kdialog', '--getexistingdirectory', '/home/u/Pictures']);
    assert.deepEqual(cmd('archivo', 'kdialog'), ['kdialog', '--getopenfilename', '/home/u/Pictures']);
});

// Corre de verdad, con `sh`, el comando que copia `src` a `dir`: lo que imprime y el código.
function copy(src, dir) {
    const [prog, ...args] = plain(C.copyCommand(src, dir));
    const r = spawnSync(prog, args, { encoding: 'utf8' });
    return { code: r.status, out: r.stdout, err: r.stderr };
}

function tmp() {
    return mkdtempSync(join(tmpdir(), 'smooty-copia-'));
}

test('copy_command_is_the_one_add_runs', () => {
    const cmd = plain(C.copyCommand('/a/b c.png', '/fondos'));
    assert.deepEqual(cmd.slice(0, 2), ['sh', '-c']);
    // El nombre (para que se lo reconozca en la lista de procesos) y los argumentos.
    assert.deepEqual(cmd.slice(3), ['copiar-fondo', '/fondos', '/a/b c.png']);
    const add = readFileSync(new URL('../wallpapers/Add.qml', import.meta.url), 'utf8');
    assert.match(add, /Ch\.copyCommand\(src, carpeta\)/);
    assert.doesNotMatch(add, /copiar-fondo/);
});

test('copy_command_copies_into_a_new_folder', () => {
    const base = tmp();
    const src = join(base, 'mi foto.png');
    writeFileSync(src, 'uno');
    const dir = join(base, 'Wallpapers');
    const r = copy(src, dir);
    assert.equal(r.code, 0, r.err);
    assert.equal(r.out, join(dir, 'mi foto.png'));
    assert.equal(readFileSync(r.out, 'utf8'), 'uno');
    // No quedan temporales.
    assert.deepEqual(readdirSync(dir), ['mi foto.png']);
    rmSync(base, { recursive: true });
});

test('copy_command_never_overwrites', () => {
    const base = tmp();
    const dir = join(base, 'Wallpapers');
    mkdirSync(dir);
    const src = join(base, 'a.jpg');
    writeFileSync(src, 'nueva');
    // La misma imagen ya está: no se copia de nuevo, se elige esa.
    writeFileSync(join(dir, 'a.jpg'), 'nueva');
    let r = copy(src, dir);
    assert.equal(r.code, 0, r.err);
    assert.equal(r.out, join(dir, 'a.jpg'));
    assert.deepEqual(readdirSync(dir).sort(), ['a.jpg']);
    // Otra con el mismo nombre: va como a-2, y si también está, a-3.
    writeFileSync(join(dir, 'a.jpg'), 'otra');
    writeFileSync(join(dir, 'a-2.jpg'), 'otra más');
    r = copy(src, dir);
    assert.equal(r.code, 0, r.err);
    assert.equal(r.out, join(dir, 'a-3.jpg'));
    assert.equal(readFileSync(join(dir, 'a.jpg'), 'utf8'), 'otra');
    assert.equal(readFileSync(join(dir, 'a-2.jpg'), 'utf8'), 'otra más');
    assert.equal(readFileSync(join(dir, 'a-3.jpg'), 'utf8'), 'nueva');
    rmSync(base, { recursive: true });
});

test('copy_command_keeps_broken_links', () => {
    // Un enlace a un disco que no está montado: no existe para `[ -e ]`, pero no se pisa.
    const base = tmp();
    const dir = join(base, 'Wallpapers');
    mkdirSync(dir);
    const src = join(base, 'a.jpg');
    writeFileSync(src, 'nueva');
    symlinkSync('/no/montado/a.jpg', join(dir, 'a.jpg'));
    const r = copy(src, dir);
    assert.equal(r.code, 0, r.err);
    assert.equal(r.out, join(dir, 'a-2.jpg'));
    assert.equal(readlinkSync(join(dir, 'a.jpg')), '/no/montado/a.jpg');
    assert.equal(readFileSync(join(dir, 'a-2.jpg'), 'utf8'), 'nueva');
    rmSync(base, { recursive: true });
});

test('copy_command_fails_without_the_image', () => {
    const base = tmp();
    const dir = join(base, 'Wallpapers');
    const r = copy(join(base, 'no-está.png'), dir);
    assert.notEqual(r.code, 0);
    assert.equal(r.out, '');
    assert.deepEqual(readdirSync(dir), []);
    rmSync(base, { recursive: true });
});
