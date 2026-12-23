.pragma library

// Carpetas de capturas y grabaciones, a partir de ~/.config/user-dirs.dirs.

// Si user-dirs.dirs no dice nada, relativas a home.
var FALLBACK = { PICTURES: 'Pictures', VIDEOS: 'Videos' };

// La carpeta `XDG_<key>_DIR` del texto de user-dirs.dirs, con `$HOME` cambiado por `home`.
// '' si no está o si apunta a home mismo, que es como se apaga una carpeta.
function userDir(text, key, home) {
    const m = new RegExp('^\\s*XDG_' + key + '_DIR\\s*=\\s*"([^"]*)"', 'm').exec(text);
    if (!m)
        return '';
    let p = m[1].replace(/^\$(HOME\b|\{HOME\})/, home);
    if (p.charAt(0) !== '/')
        p = home + '/' + p;
    p = p.replace(/\/+$/, '');
    return p === home.replace(/\/+$/, '') || p === '' ? '' : p;
}

function two(n) {
    return (n < 10 ? '0' : '') + n;
}

// Fecha y hora para el nombre de un archivo: "2026-12-23 14-05-09".
function stamp(d) {
    return d.getFullYear() + '-' + two(d.getMonth() + 1) + '-' + two(d.getDate()) + ' ' +
        two(d.getHours()) + '-' + two(d.getMinutes()) + '-' + two(d.getSeconds());
}

function file(dir, prefix, d, ext) {
    return dir + '/' + prefix + ' ' + stamp(d) + '.' + ext;
}

// La ruta relativa a home, para mostrarla; si no está dentro de home, entera.
function relHome(path, home) {
    const pre = home + '/';
    return path.indexOf(pre) === 0 ? path.slice(pre.length) : path;
}
