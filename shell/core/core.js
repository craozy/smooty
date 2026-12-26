.pragma library

// Lógica de la conexión con el núcleo: pedidos, eventos y estado.

// Fondos incluidos, en el orden de la clave `fondo`.
var FONDOS = ['cordillera', 'salar', 'quebrada', 'noche'];

// Espera antes de volver a lanzar el núcleo, en ms: se duplica en cada intento
// fallido, hasta 30 s, y vuelve a la primera cuando arranca.
var FIRST_RETRY = 1000;

function nextRetry(ms) {
    return Math.min(30000, ms * 2);
}

// Cómo se lanza el núcleo `core` (vacío: `smooty-core` del PATH). Al cerrar o recargar la
// shell, Quickshell mata con SIGKILL el proceso que lanzó: así ese es `sh`, el núcleo ve que se
// cerró su entrada y para bien lo suyo (la grabación con INT, el vigía del portapapeles). El
// `exit` de después hace falta: sin él, bash (el `sh` de Arch) se reemplaza por el núcleo.
function coreCommand(core) {
    return ['sh', '-c', '"$0" serve; exit $?', core || 'smooty-core'];
}

// Los colores antes del primer evento: los iniciales del prototipo.
function firstColors() {
    return {
        surface: '#15121a', s1: '#1e1a24', s2: '#2a2531', s3: '#37313f',
        on: '#eeeeee', dim: '#bbbbbb', pri: '#d0bcff', onpri: '#381e72',
        pric: '#4f378b', onpric: '#eaddff', ter: '#efb8c8', onter: '#492532'
    };
}

// Estado antes del primer evento.
function initial() {
    return {
        compositor: '',
        outputs: [],
        windowTitle: '',
        // El app id de la ventana activa (la clase en Hyprland).
        windowApp: '',
        seeds: [],
        colors: firstColors(),
        // Los del modo oscuro, para lo que va sobre negro.
        dark: firstColors(),
        // El radio de las ventanas, en px; -1 si el compositor no lo dice.
        rounding: -1,
        // Los colores de otro fondo ({path, seed, seeds, colors, dark}), el último que se pidió.
        preview: null,
        // Los colores de cada imagen: ruta → semillas (ninguna si no se pudo leer).
        imageSeeds: {},
        sys: null,
        net: { available: false, wifi: false, kind: 'none', ssid: '', signal: 0, networks: [] },
        brightness: { available: false, percent: 0 },
        night: { on: false, tool: '' },
        weather: null,
        clip: null,
        rec: { on: false, path: '', tool: '' },
        // Etapa 4: lo que cada trabajador del núcleo informa para Ajustes.
        greeter: null,
        caps: null,
        display: { outputs: [], pending: '' },
        compositorConfig: null,
        binds: [],
        keyboard: null,
        themes: [],
        zen: { state: '', msg: '' },
        nvim: { state: '', backup: '', msg: '' },
        cursor: { theme: '', size: 24, preview: '', themes: [], busy: false, msg: '' },
        ruido: { available: false, on: false },
        wallpapers: { dir: '', files: [], thumbs: {} },
        // Fondos de la web: lo de cada fuente para la última búsqueda que se le pidió
        // ({id, page, items, more, error, loading}), cada bajada por `fuente:id`
        // ({state, progress, path, msg}) y los bajados en esta sesión.
        web: {},
        webDl: {},
        webNew: [],
        // Inteligencia artificial: el último `ai_status`, cada clave guardada (solo si hay y
        // cómo termina: la clave nunca vuelve entera) y la última prueba de cada motor.
        ai: { ollama: '', models: [], cloud: '', provider: '', images: false },
        aiKeys: {},
        aiTests: {},
        // El ayudante de AUR que hay: 'paru', 'yay' o '' (ninguno).
        pkgHelper: '',
        // Tanda 3: la última lista de actualizaciones (ver `withUpdates`) y la última muestra de
        // la velocidad de internet ({iface, rx, tx, today_rx, today_tx}, en bytes); null hasta que
        // llegan.
        upd: null,
        netSpeed: null,
        // Tanda 4: las ventanas abiertas (ver `withWindows`) y el último `power_profile`
        // ({current, available, error}; null hasta que llega).
        windows: [],
        power: null
    };
}

// Imagen de fondo: la propia, si hay (con `~/` como la carpeta `home`); si no, la incluida.
function wallpaperPath(c, fondosDir, home) {
    if (!c.fondoPropio)
        return fondosDir + FONDOS[c.fondo] + '.jpg';
    return c.fondoPropio.startsWith('~/') ? home + c.fondoPropio.slice(1) : c.fondoPropio;
}

// Pedido de paleta según la configuración. Con tema fijo no va imagen, y el motor es el de Smooty.
function paletteRequest(c, fondosDir, th, home) {
    // El tema `ia` es la paleta que armó la IA; sin ella, el de fábrica.
    const tema = c.tema === 'ia' ? (c.iaPal.length === 3 ? c.iaPal : th.jacaranda) : th[c.tema];
    return {
        cmd: 'palette',
        path: c.fuente === 'tema' ? null : wallpaperPath(c, fondosDir, home),
        hue: tema[1],
        chroma: tema[2],
        seed: c.semilla,
        style: c.estilo,
        dark: c.modo === 'oscuro',
        engine: c.fuente === 'wallpaper' ? c.motor : 'smooty'
    };
}

// Pedido de luz cálida según la configuración. Con `city`, el núcleo la prende solo de noche.
function nightRequest(c) {
    return { cmd: 'night', on: c.night === 1, warm: c.warm, city: c.hor === 'sol' ? c.city.trim() : '' };
}

// Temas para otras apps: las prendidas (los bordes los escribe la configuración del
// compositor), las plantillas propias y lo de Ajustes → Terminal.
function themesRequest(c) {
    return {
        cmd: 'themes',
        apps: Object.keys(c.temas).filter(k => c.temas[k] === 1 && k !== 'bordes'),
        custom: c.plantillas.map(p => ({ input: p.entrada, output: p.salida })),
        terminal: { prompt: c.promptEstilo, font: c.terLetra, size: c.terTam }
    };
}

// El cursor que se eligió en Ajustes → Mouse.
function cursorRequest(c) {
    return { cmd: 'cursor', mode: c.cursor, theme: c.curTema, style: c.curColor, shadow: c.curSombra === 1, size: c.curTam };
}

// Nombre de la sesión del compositor, como el `Name` de su `.desktop`.
var SESSIONS = { hyprland: 'Hyprland', niri: 'Niri', mango: 'MangoWC', sway: 'Sway' };

function sessionName(compositor) {
    return Object.prototype.hasOwnProperty.call(SESSIONS, compositor) ? SESSIONS[compositor] : compositor;
}

// El aspecto que se manda a la pantalla de inicio. `lang` es el idioma que se ve en la shell.
function greeterLook(c, compositor, lang) {
    return {
        same: c.dmw === 1,
        font: c.letra,
        redondez: c.redondez,
        rebote: c.rebote,
        velocidad: c.velocidad,
        calma: c.calma === 'si',
        session: c.ses || sessionName(compositor),
        remember: c.dmu === 1,
        // Vacía: la del sistema.
        layout: c.teclado,
        lang: lang
    };
}

// `pantallas` con el monitor `m` (como lo da el evento `display`) guardado; `vrr` es el pedido,
// que gana al del monitor. Devuelve una copia nueva.
function savedDisplays(pantallas, m, vrr) {
    const next = Object.assign({}, pantallas);
    next[m.name] = {
        w: m.mode.width,
        h: m.mode.height,
        hz: m.mode.hz,
        escala: Math.round(m.scale * 100),
        rot: m.transform,
        vrr: vrr || m.vrr
    };
    return next;
}

// Pedido del clima; null sin ciudad: sin ciudad no se consulta.
function weatherRequest(c) {
    return c.city.trim() ? { cmd: 'weather', city: c.city } : null;
}

// Lo que se le manda al núcleo cada vez que arranca. La luz cálida apagada, el clima sin
// ciudad y la reducción de ruido apagada no se mandan.
function startCommands(c, fondosDir, th, home, compositor, lang) {
    const cmds = [{ cmd: 'workspace_count', n: c.espacios }, paletteRequest(c, fondosDir, th, home)];
    const weather = weatherRequest(c);
    if (weather)
        cmds.push(weather);
    if (c.night === 1)
        cmds.push(nightRequest(c));
    cmds.push(themesRequest(c));
    if (c.ruido === 1)
        cmds.push({ cmd: 'ruido', on: true });
    cmds.push({ cmd: 'greeter_sync', look: greeterLook(c, compositor, lang) });
    cmds.push({ cmd: 'wallpaper_dir', path: c.carpeta });
    return cmds;
}

// Cuántos miran cada fuente del núcleo. Se pide `watch` al pasar de 0 a 1 y
// `unwatch` al volver a 0; la cuenta nunca baja de 0.
function watchStep(counts, source, delta) {
    const before = counts[source] || 0, after = Math.max(0, before + delta), next = Object.assign({}, counts);
    next[source] = after;
    let cmd = null;
    if (before === 0 && after > 0)
        cmd = { cmd: 'watch', source: source };
    else if (before > 0 && after === 0)
        cmd = { cmd: 'unwatch', source: source };
    return { counts: next, cmd: cmd };
}

// Al arrancar el núcleo se vuelven a pedir las fuentes que alguien mira.
function watchCommands(counts) {
    return Object.keys(counts).filter(s => counts[s] > 0).map(s => ({ cmd: 'watch', source: s }));
}

// Monitor con el foco; vacío si no se sabe.
function focusedOutput(outputs) {
    const focused = outputs.find(o => o.focused);
    return focused ? focused.output : '';
}

// Una línea del núcleo; null si no es un evento.
function parseLine(line) {
    try {
        const ev = JSON.parse(line);
        return ev && typeof ev.ev === 'string' ? ev : null;
    } catch (e) {
        return null;
    }
}

// Estado nuevo después de un evento. Los errores y lo desconocido no lo cambian.
function reduce(state, event) {
    switch (event.ev) {
    case 'compositor':
        return Object.assign({}, state, { compositor: event.name });
    case 'workspaces':
        return Object.assign({}, state, { outputs: event.outputs });
    case 'window':
        return Object.assign({}, state, { windowTitle: event.title, windowApp: event.app_id || '' });
    case 'palette':
        return Object.assign({}, state, { seeds: event.seeds, colors: event.colors, dark: event.dark || event.colors });
    case 'rounding':
        return Object.assign({}, state, { rounding: event.px });
    case 'image_seeds':
        return Object.assign({}, state, {
            imageSeeds: Object.assign({}, state.imageSeeds, { [event.path]: event.seeds })
        });
    case 'sys':
    case 'brightness':
    case 'night':
    case 'weather':
    case 'clip':
    case 'rec':
    case 'greeter':
    case 'caps':
    case 'display':
    case 'keyboard':
    case 'zen':
    case 'nvim':
    case 'cursor':
    case 'ruido':
    case 'wallpapers':
    case 'preview':
        return withEvent(state, event.ev, event);
    case 'network':
        return withEvent(state, 'net', event);
    case 'compositor_config':
        return withEvent(state, 'compositorConfig', event);
    case 'binds':
        return Object.assign({}, state, { binds: event.actions });
    case 'themes':
        return Object.assign({}, state, { themes: event.apps });
    case 'web_results':
        return withWebResults(state, event);
    case 'web_download':
        return withWebDownload(state, event);
    case 'ai_status':
        return withEvent(state, 'ai', event);
    case 'ai_key': {
        const keys = Object.assign({}, state.aiKeys);
        keys[event.provider] = { saved: !!event.saved, last4: event.last4 || '', error: event.error || '' };
        return Object.assign({}, state, { aiKeys: keys });
    }
    case 'ai_test': {
        const tests = Object.assign({}, state.aiTests);
        tests[event.engine] = { busy: false, ok: !!event.ok, ms: event.ms || 0, error: event.error || '' };
        return Object.assign({}, state, { aiTests: tests });
    }
    case 'upd_list':
        return Object.assign({}, state, { upd: withUpdates(event) });
    case 'net_speed':
        return Object.assign({}, state, { netSpeed: { iface: String(event.iface || ''), rx: num(event.rx), tx: num(event.tx), today_rx: num(event.today_rx), today_tx: num(event.today_tx) } });
    case 'windows':
        return Object.assign({}, state, { windows: withWindows(event.list) });
    case 'power_profile':
        return Object.assign({}, state, { power: withPower(event) });
    case 'pkg_helper':
        return Object.assign({}, state, { pkgHelper: event.aur === 'paru' || event.aur === 'yay' ? event.aur : '' });
    // Las respuestas de cada pedido (`ai_delta`, `ai_done`, `ai_image`, `dictate`) no son
    // estado: Core las avisa con señales.
    // `logind` no es estado: Core lo avisa con una señal.
    default:
        return state;
    }
}

// Las ventanas del evento `windows`: [{id, app, title, workspace, output, focused, fullscreen,
// used (ms del último foco; 0 si nunca)}], con cada campo de su tipo (el id y el escritorio
// también pueden llegar como número). Lo que no es una ventana o no tiene `id` no cuenta.
function withWindows(list) {
    const text = v => typeof v === 'string' ? v : '';
    const txt = v => typeof v === 'number' ? String(v) : text(v);
    return (Array.isArray(list) ? list : []).filter(w => w !== null && typeof w === 'object' && !Array.isArray(w) && txt(w.id) !== '').map(w => ({
        id: txt(w.id), app: text(w.app), title: text(w.title), workspace: txt(w.workspace), output: text(w.output),
        focused: w.focused === true, fullscreen: w.fullscreen === true, used: num(w.used)
    }));
}

// El perfil de energía: el de ahora, los que hay (solo los de power-profiles-daemon) y el error
// (sin el demonio, «Falta power-profiles-daemon.» y ninguno).
function withPower(event) {
    const known = ['power-saver', 'balanced', 'performance'];
    return {
        current: known.indexOf(event.current) >= 0 ? event.current : '',
        available: (Array.isArray(event.available) ? event.available : []).filter(p => known.indexOf(p) >= 0),
        error: typeof event.error === 'string' ? event.error : ''
    };
}

// Un número de 0 en adelante; lo demás, 0.
function num(v) {
    return typeof v === 'number' && isFinite(v) && v > 0 ? v : 0;
}

// La lista de `upd_list`: {checked, next (ms desde 1970; 0 si no se sabe), repo, aur ([{name,
// old, new, repo}]), download (bytes), checking, error}. Lo que no es una lista queda vacío y un
// paquete sin nombre no cuenta.
function withUpdates(event) {
    const pkgs = l => (Array.isArray(l) ? l : []).filter(p => p && typeof p.name === 'string' && p.name !== '')
        .map(p => ({ name: p.name, old: String(p.old || ''), new: String(p.new || ''), repo: String(p.repo || '') }));
    return {
        checked: num(event.checked), next: num(event.next), repo: pkgs(event.repo), aur: pkgs(event.aur),
        download: num(event.download), checking: !!event.checking, error: typeof event.error === 'string' ? event.error : ''
    };
}

// `net_watch` según cuántos miran la velocidad (`count`) y el cambio `delta` (1 o -1): se prende
// con el primero y se apaga con el último. La cuenta nunca baja de 0.
function netWatchStep(count, delta) {
    const after = Math.max(0, count + delta);
    const cmd = count === 0 && after > 0 ? { cmd: 'net_watch', on: true } : count > 0 && after === 0 ? { cmd: 'net_watch', on: false } : null;
    return { count: after, cmd: cmd };
}

// Guarda el evento sin `ev` en la clave `key`.
function withEvent(state, key, event) {
    const v = Object.assign({}, event), next = Object.assign({}, state);
    delete v.ev;
    next[key] = v;
    return next;
}

// `web` con la búsqueda `id` pedida a `sources`: la página 1 empieza de cero, las siguientes
// se suman a lo que ya estaba. Las otras fuentes no se tocan.
function webSearching(web, id, sources, page) {
    const next = Object.assign({}, web);
    for (const s of sources) {
        const old = web[s];
        next[s] = { id: id, page: page, items: page > 1 && old ? old.items : [], more: false, error: '', loading: true };
    }
    return next;
}

// Los resultados de una fuente, solo si son de la última búsqueda que se le pidió.
function withWebResults(state, event) {
    const old = state.web[event.source];
    if (!old || old.id !== event.id)
        return state;
    const items = Array.isArray(event.items) ? event.items : [];
    const error = event.error || '';
    const web = Object.assign({}, state.web);
    web[event.source] = {
        id: event.id,
        page: event.page,
        items: event.page > 1 ? old.items.concat(items) : items,
        more: !!event.more && !error,
        error: error,
        loading: false
    };
    return Object.assign({}, state, { web: web });
}

// `webDl` con la bajada de `item` recién pedida.
function webDownloading(webDl, item) {
    const next = Object.assign({}, webDl);
    next[item.source + ':' + item.id] = { state: 'bajando', progress: 0, path: '', msg: '' };
    return next;
}

// Cómo va una bajada; la que terminó queda entre las nuevas de la sesión.
function withWebDownload(state, event) {
    const webDl = Object.assign({}, state.webDl);
    webDl[event.source + ':' + event.id] = { state: event.state, progress: event.progress || 0, path: event.path || '', msg: event.msg || '' };
    const nuevo = event.state === 'listo' && !!event.path && state.webNew.indexOf(event.path) < 0;
    return Object.assign({}, state, { webDl: webDl, webNew: nuevo ? state.webNew.concat([event.path]) : state.webNew });
}

// `aiTests` con la prueba del motor `engine` recién pedida.
function aiTesting(tests, engine) {
    const next = Object.assign({}, tests);
    next[engine] = { busy: true, ok: false, ms: 0, error: '' };
    return next;
}

// Un pedido a la IA (ver el protocolo en ia.js): los mensajes sin imagen no la llevan, ni el
// pedido sin instrucciones de sistema.
function aiAskRequest(id, task, messages, system, json) {
    const r = {
        cmd: 'ai_ask', id: id, task: task,
        messages: Array.from(messages).map(m => m.image ? { role: m.role, text: m.text, image: m.image } : { role: m.role, text: m.text })
    };
    if (system)
        r.system = system;
    r.json = !!json;
    return r;
}

// Las búsquedas y bajadas que esperaban respuesta, con el error `msg` (el núcleo se reinició y
// no las va a contestar). Sin nada pendiente, el mismo estado.
function webAbort(state, msg) {
    let web = state.web, webDl = state.webDl;
    for (const s in state.web) {
        if (state.web[s].loading) {
            web = web === state.web ? Object.assign({}, web) : web;
            web[s] = Object.assign({}, state.web[s], { loading: false, more: false, error: msg });
        }
    }
    for (const k in state.webDl) {
        if (state.webDl[k].state === 'bajando') {
            webDl = webDl === state.webDl ? Object.assign({}, webDl) : webDl;
            webDl[k] = { state: 'error', progress: 0, path: '', msg: msg };
        }
    }
    return web === state.web && webDl === state.webDl ? state : Object.assign({}, state, { web: web, webDl: webDl });
}

function outputFor(outputs, screenName) {
    return outputs.find(o => o.output === screenName) || null;
}

// Ruta local de una URL `file://`.
function localPath(url) {
    return decodeURIComponent(String(url).replace(/^file:\/\//, ''));
}

// La fuente de los errores que puede traer cada pedido (`source` del evento `error`): un
// pedido nuevo de ese tipo borra el error anterior. Las consultas no están (Pantalla pide la
// pantalla al abrirse y tiene que mostrar el error), ni la escritura automática de la
// configuración (no arregla una captura que falló), ni logind (nada lo arregla: se borra al
// cerrar el aviso).
var ERROR_SOURCES = {
    capture_binds: 'config',
    switch_layout: 'config',
    set_display: 'display',
    confirm_display: 'display',
    revert_display: 'display',
    screen_power: 'display',
    palette: 'palette',
    wallpaper_dir: 'wallpapers',
    ruido: 'ruido',
    greeter_sync: 'greeter',
    greeter_auto: 'greeter'
};

function errorSource(cmd) {
    return Object.prototype.hasOwnProperty.call(ERROR_SOURCES, cmd) ? ERROR_SOURCES[cmd] : '';
}

// El último error de cada fuente, en un objeto nuevo. Sin fuente no hay dónde mostrarlo.
function withError(errors, source, msg) {
    if (!source)
        return errors;
    const next = Object.assign({}, errors);
    next[source] = msg;
    return next;
}

// Sin el error de `source`; si no había, el mismo objeto.
function withoutError(errors, source) {
    if (!Object.prototype.hasOwnProperty.call(errors, source))
        return errors;
    const next = Object.assign({}, errors);
    delete next[source];
    return next;
}
