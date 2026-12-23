.pragma library

// Apps predeterminadas: se reconocen por el primer programa de su `Exec`.

// Por rol: su categoría de escritorio y los programas del instalador, que van primero.
var ROLES = {
    ter: { cat: 'TerminalEmulator', prefer: ['kitty', 'foot'] },
    nav: { cat: 'WebBrowser', prefer: ['zen-browser', 'zen', 'firefox'] },
    arc: { cat: 'FileManager', prefer: ['folio'] },
    ed: { cat: 'TextEditor', prefer: ['nvim'] }
};

// Nombre del programa de una entrada de DesktopEntries, sin la ruta.
function program(entry) {
    const first = Array.from(entry.command)[0] || '';
    return first.slice(first.lastIndexOf('/') + 1);
}

// El comando sin los lugares que llena el lanzador del escritorio.
function clean(command) {
    return Array.from(command).filter(a => !/^%[fFuUick]$/.test(a));
}

// Un argumento listo para una línea de shell.
function quote(arg) {
    return /^[A-Za-z0-9_.\/:=@+-]+$/.test(arg) ? arg : "'" + arg.replace(/'/g, "'\\''") + "'";
}

function item(entry) {
    return { id: entry.id, name: entry.name, icon: entry.icon, command: clean(entry.command).map(quote).join(' ') };
}

// Las apps instaladas que sirven para `role`: primero las del instalador, en su orden, y
// después las demás de la categoría, por nombre. Las ocultas y las sin comando no van.
function candidates(entries, role) {
    const r = ROLES[role], ids = [];
    const rank = e => {
        const i = r.prefer.indexOf(program(e));
        return i < 0 ? r.prefer.length : i;
    };
    return Array.from(entries).filter(e => {
        if (e.noDisplay || !program(e) || ids.indexOf(e.id) >= 0)
            return false;
        if (rank(e) === r.prefer.length && Array.from(e.categories || []).indexOf(r.cat) < 0)
            return false;
        ids.push(e.id);
        return true;
    }).sort((a, b) => rank(a) - rank(b) || a.name.localeCompare(b.name)).map(item);
}

// La app elegida en `c[role]`, si está instalada; si no, la primera candidata, o null.
function chosen(entries, c, role) {
    const own = Array.from(entries).find(e => e.id === c[role] && program(e));
    return own ? item(own) : candidates(entries, role)[0] || null;
}

// Lo que hay que correr para que `id` sea la app predeterminada del sistema. La terminal no
// tiene un estándar: se guarda solo en Smooty. Quickshell da el id sin `.desktop`.
function mimeCommands(role, id) {
    const file = id.endsWith('.desktop') ? id : id + '.desktop';
    const set = types => ['xdg-mime', 'default', file].concat(types);
    switch (role) {
    case 'nav':
        return [['xdg-settings', 'set', 'default-web-browser', file],
            set(['x-scheme-handler/http', 'x-scheme-handler/https', 'text/html'])];
    case 'arc':
        return [set(['inode/directory'])];
    case 'ed':
        return [set(['text/plain'])];
    default:
        return [];
    }
}
