import test from 'node:test';
import assert from 'node:assert/strict';
import { load, plain } from './run.mjs';

const D = load(new URL('../core/dirs.js', import.meta.url));
const HOME = '/home/p';

test('user_dir_parses_home', () => {
    const text = '# comentario\nXDG_DESKTOP_DIR="$HOME/Escritorio"\nXDG_PICTURES_DIR="$HOME/Imágenes"\n';
    assert.equal(D.userDir(text, 'PICTURES', HOME), '/home/p/Imágenes');
    assert.equal(D.userDir('XDG_VIDEOS_DIR="${HOME}/Vídeos"', 'VIDEOS', HOME), '/home/p/Vídeos');
});

test('user_dir_absolute_and_relative', () => {
    assert.equal(D.userDir('XDG_PICTURES_DIR="/media/fotos"', 'PICTURES', HOME), '/media/fotos');
    // Una ruta relativa se toma desde home.
    assert.equal(D.userDir('XDG_PICTURES_DIR="Fotos"', 'PICTURES', HOME), '/home/p/Fotos');
});

test('user_dir_missing_or_disabled_is_empty', () => {
    assert.equal(D.userDir('', 'PICTURES', HOME), '');
    assert.equal(D.userDir('XDG_VIDEOS_DIR="$HOME/Videos"', 'PICTURES', HOME), '');
    // Apuntar a home mismo es tener la carpeta apagada.
    assert.equal(D.userDir('XDG_PICTURES_DIR="$HOME/"', 'PICTURES', HOME), '');
    assert.equal(D.userDir('XDG_PICTURES_DIR="$HOME"', 'PICTURES', HOME), '');
    // Una línea comentada no cuenta.
    assert.equal(D.userDir('# XDG_PICTURES_DIR="$HOME/Fotos"', 'PICTURES', HOME), '');
});

test('fallback_folders', () => {
    assert.deepEqual(plain(D.FALLBACK), { PICTURES: 'Pictures', VIDEOS: 'Videos' });
});

test('stamp_and_file', () => {
    const d = new Date(2026, 11, 23, 14, 5, 9);
    assert.equal(D.stamp(d), '2026-12-23 14-05-09');
    assert.equal(D.stamp(new Date(2027, 0, 2, 3, 4, 5)), '2027-01-02 03-04-05');
    assert.equal(D.file('/home/p/Pictures/Screenshots', 'Screenshot', d, 'png'), '/home/p/Pictures/Screenshots/Screenshot 2026-12-23 14-05-09.png');
});

test('rel_home', () => {
    assert.equal(D.relHome('/home/p/Videos/Recordings', HOME), 'Videos/Recordings');
    // Fuera de home queda igual.
    assert.equal(D.relHome('/media/Videos', HOME), '/media/Videos');
    assert.equal(D.relHome('/home/pepe/Videos', HOME), '/home/pepe/Videos');
});
