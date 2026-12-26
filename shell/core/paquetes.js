.pragma library
.import "../panels/launcher.js" as L
.import "../i18n/i18n.js" as I

// La pestaña Paquetes del lanzador, como `pkFind`, `pkMeta`, `pkCmd`, `pkLn` y `pkRun` del
// prototipo. Buscar e instalar lo hace el núcleo (`pkg_search`, `pkg_install`); acá está lo que se
// muestra y cómo sigue cada evento.

// Las líneas de la salida que se guardan: las más viejas se van.
var MAX_LINES = 2000;

// Las sugerencias sin nada escrito.
var HINTS = ['btop', 'neovim', 'visual-studio-code-bin', 'obsidian', 'spotify'];

// Lo que se ve en cada etapa de la instalación (`phase` de `pkg_state`).
var PHASES = {
    resolviendo: 'Resolviendo',
    descargando: 'Descargando',
    pkgbuild: 'Bajando el PKGBUILD',
    compilando: 'Compilando',
    verificando: 'Verificando',
    instalando: 'Instalando'
};

// El comando que se muestra antes de instalar `item` (sin las opciones que agrega el núcleo).
// Uno de AUR sin `helper` (paru o yay) no se puede instalar: ''.
function command(item, helper) {
    if (item.repo !== 'aur')
        return 'sudo pacman -S --needed --noconfirm ' + item.name;
    return helper ? helper + ' -S --needed --noconfirm ' + item.name : '';
}

// Lo de la derecha de cada resultado: el tamaño instalado (oficiales) o los votos (AUR).
function meta(item, t) {
    const tr = t || I.es;
    if (item.repo === 'aur') {
        const v = Number(item.votes) || 0;
        return v === 1 ? tr('1 voto') : tr('{0} votos', L.fmt(v, t));
    }
    const size = Number(item.size) || 0;
    if (size <= 0)
        return '';
    return tr('{0} MiB', L.fmt(Math.max(.1, Math.round(size / 1048576 * 10) / 10), t));
}

// Cómo se ve una línea de la salida: 'b' (resaltada: `::` y `==>`), 'i' (apagada: `->` y
// `(1/2)`) o '' (normal).
function lineKind(line) {
    if (/^(::|==>)/.test(line))
        return 'b';
    if (/^\s+->|^\(\d+\/\d+\)/.test(line))
        return 'i';
    return '';
}

// La etapa, para mostrar mientras corre.
function phaseText(phase, t) {
    const tr = t || I.es;
    return tr(Object.prototype.hasOwnProperty.call(PHASES, phase) ? PHASES[phase] : 'Empezando') + '…';
}

// Una búsqueda recién pedida. `repo` y `aur` ({items, error}) son los de `prev` (la búsqueda
// anterior) hasta que llegan los nuevos, así la lista no parpadea con cada tecla; sin `prev`, null.
// `pend` son los orígenes que todavía no llegaron.
function searching(q, id, prev) {
    return { id: id, q: q, repo: prev ? prev.repo : null, aur: prev ? prev.aur : null, pend: ['repo', 'aur'] };
}

// Todavía no llegó lo de `origin` para esta búsqueda.
function pending(search, origin) {
    return !!search && search.pend.indexOf(origin) >= 0;
}

// La búsqueda con los resultados de un origen (`pkg_results`); los de otra búsqueda no cuentan.
function withResults(search, ev) {
    if (!search || ev.id !== search.id || (ev.origin !== 'repo' && ev.origin !== 'aur'))
        return search;
    const next = Object.assign({}, search);
    next[ev.origin] = { items: (ev.items || []).slice(0, 5), error: ev.error || '' };
    next.pend = search.pend.filter(o => o !== ev.origin);
    return next;
}

// Los resultados en el orden de la lista: primero los oficiales, después AUR.
function hits(search) {
    if (!search)
        return [];
    return (search.repo ? search.repo.items : []).concat(search.aur ? search.aur.items : []);
}

// Una instalación recién pedida, que todavía prueba la contraseña.
function jobStart(id, item, cmd) {
    return { id: id, item: item, cmd: cmd, state: 'validando', phase: '', pct: 0, error: '', apps: [] };
}

// La instalación (o la actualización del sistema) después de un `pkg_state`. El avance nunca
// baja. `reboot`: se actualizó el kernel (en el último estado de una actualización).
function withState(job, ev) {
    if (!job || ev.id !== job.id)
        return job;
    const pct = Math.max(0, Math.min(100, Number(ev.pct) || 0));
    return Object.assign({}, job, {
        state: ev.state || job.state,
        phase: ev.phase || job.phase,
        pct: Math.max(job.pct, pct),
        error: ev.error || '',
        apps: ev.apps || [],
        reboot: ev.reboot === true
    });
}

// Todavía no terminó (prueba la contraseña o corre).
function busy(job) {
    return !!job && (job.state === 'validando' || job.state === 'corriendo');
}

// El aviso al terminar (o con la contraseña mal) sin la pestaña a la vista. `msg` traduce el error
// del núcleo.
function notice(job, t, msg) {
    const tr = t || I.es, m = msg || (s => s), p = job.item;
    if (job.state === 'ok')
        return { summary: tr('Paquete instalado'), body: p.name + ' ' + p.version + (job.apps.length ? tr(': ya está en Apps') : ''), symbol: 'check_circle' };
    if (job.state === 'mal')
        return { summary: tr('Contraseña incorrecta.'), body: tr('No se instaló {0}.', p.name), symbol: 'error' };
    return { summary: tr('No se pudo instalar'), body: p.name + ': ' + (job.error ? m(job.error) : tr('Falló la instalación')), symbol: 'error' };
}

// Si `path` es un .desktop que se puede abrir con `gio launch`: absoluto, directo en las carpetas
// de apps del sistema o de `home`, y sin `..`.
function launchable(path, home) {
    const m = /^(.*\/)([^/]+)\.desktop$/.exec(String(path));
    if (!m || m[2] === '' || m[2][0] === '.' || path.indexOf('/../') >= 0)
        return false;
    const dirs = ['/usr/share/applications/'].concat(home ? [home.replace(/\/$/, '') + '/.local/share/applications/'] : []);
    return dirs.indexOf(m[1]) >= 0;
}

// El id de una app (`org.kde.krita`) a partir de la ruta de su .desktop.
function desktopId(path) {
    return String(path).replace(/^.*\//, '').replace(/\.desktop$/, '');
}

// Cuántas líneas viejas sobran con `count` en la lista.
function overflow(count) {
    return Math.max(0, count - MAX_LINES);
}
