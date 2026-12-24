.pragma library
.import "../i18n/i18n.js" as I

// La pantalla de inicio, sin Quickshell: usuarios, sesiones, el aspecto de `greeter.json`, lo que
// se recuerda y las formas y resortes. No importa nada de `shell/core` (no puede cargar el núcleo).

// El tema Jacarandá oscuro: la paleta de Smooty con tono 302 y croma .14.
var JACARANDA = {
    surface: '#100c16', s1: '#1b1722', s2: '#272230', s3: '#373140', on: '#ece9f2', dim: '#b3aebc',
    pri: '#d6b4ff', onpri: '#2c1646', pric: '#523874', onpric: '#ede2ff', ter: '#ffa7c4', onter: '#430a21'
};

// Las letras que se pueden elegir en Ajustes; la primera es la de fábrica.
var FONTS = ['Google Sans Flex', 'Nunito', 'Rubik'];

// Los 4 compositores, en su orden: [id del .desktop, nombre que se muestra].
var COMPOSITORS = [['hyprland', 'Hyprland'], ['niri', 'Niri'], ['mango', 'MangoWC'], ['sway', 'Sway']];

// Las personas que pueden entrar: UID de 1000 a 59999 y un shell que no sea `nologin` ni `false`.
// `gecos` es el nombre completo (lo que va antes de la primera coma), o vacío.
function users(passwd) {
    const out = [];
    for (const line of String(passwd).split('\n')) {
        const f = line.split(':');
        if (f.length < 7 || !/^\d+$/.test(f[2]))
            continue;
        const uid = +f[2], shell = f[6].trim();
        if (uid < 1000 || uid > 59999 || f[0] === '' || /(nologin|false)$/.test(shell))
            continue;
        out.push({ name: f[0], uid: uid, gecos: f[4].split(',')[0].trim() });
    }
    return out.sort((a, b) => a.uid - b.uid);
}

// Los escapes de un valor de un .desktop: `\s`, `\n`, `\t`, `\r` y `\\`.
function unescapeValue(v) {
    return v.replace(/\\([sntr\\])/g, (_, c) => ({ s: ' ', n: '\n', t: '\t', r: '\r', '\\': '\\' })[c]);
}

// Las claves de la sección [Desktop Entry] de un .desktop (sin las traducidas).
function entry(text) {
    const out = {};
    let inside = false;
    for (const raw of String(text).split('\n')) {
        const line = raw.trim();
        if (line.startsWith('[')) {
            inside = line === '[Desktop Entry]';
            continue;
        }
        const m = inside && /^([A-Za-z0-9-]+)\s*=\s*(.*)$/.exec(line);
        if (m && !(m[1] in out))
            out[m[1]] = unescapeValue(m[2]);
    }
    return out;
}

// Las sesiones de `[{file, text}]` (los .desktop de wayland-sessions): `{name, exec, id, desktop}`.
// Primero los 4 compositores, con sus nombres; después las demás por nombre.
function sessions(files) {
    const mine = [], rest = [];
    for (const f of files) {
        const id = (/([^/]+)\.desktop$/.exec(f.file) || [])[1];
        const e = entry(f.text);
        if (!id || !e.Name || !e.Exec || argv(e.Exec).length === 0 || e.NoDisplay === 'true' || e.Hidden === 'true')
            continue;
        const known = COMPOSITORS.findIndex(c => c[0] === id);
        const s = { name: known >= 0 ? COMPOSITORS[known][1] : e.Name, exec: e.Exec, id: id, desktop: e.DesktopNames || '' };
        if (known >= 0)
            mine[known] = s;
        else
            rest.push(s);
    }
    rest.sort((a, b) => a.name.localeCompare(b.name));
    return mine.filter(s => s).concat(rest);
}

// Si `a` y `b` son la misma sesión: sin importar mayúsculas, y el id del compositor
// (`hyprland`, `niri`, `mango`, `sway`) vale como su nombre.
function sameSession(a, b) {
    const norm = s => {
        const low = String(s).toLowerCase(), c = COMPOSITORS.find(c => c[0] === low);
        return c ? c[1].toLowerCase() : low;
    };
    return a !== '' && norm(a) === norm(b);
}

// La sesión que se ofrece a `user`: la última que usó (si `state` no es null y sigue instalada);
// si no, `def`; si no, la primera. Devuelve el nombre como está en `list`, o vacío si no hay.
function pickSession(list, state, user, def) {
    const find = name => list.find(s => sameSession(s.name, name || ''));
    const last = state && state.sessions ? state.sessions[user] : '';
    const s = find(last) || find(def) || list[0];
    return s ? s.name : '';
}

// `state.json`: el último usuario y la última sesión de cada uno. Lo que venga mal se descarta.
function readState(text) {
    let raw = null;
    try {
        raw = JSON.parse(text);
    } catch (e) {}
    const out = { user: '', sessions: {} };
    if (!raw || typeof raw !== 'object' || Array.isArray(raw))
        return out;
    if (typeof raw.user === 'string')
        out.user = raw.user;
    const s = raw.sessions;
    if (s && typeof s === 'object' && !Array.isArray(s))
        for (const k of Object.keys(s))
            if (typeof s[k] === 'string' && s[k] !== '')
                out.sessions[k] = s[k];
    return out;
}

// El estado nuevo después de entrar `user` con `session`.
function remember(state, user, session) {
    const sessions = Object.assign({}, state.sessions);
    sessions[user] = session;
    return { version: 1, user: user, sessions: sessions };
}

// El usuario que se muestra primero: el último (con `state`), o el primero; -1 si no hay.
function firstUser(list, state) {
    if (list.length === 0)
        return -1;
    const i = state ? list.findIndex(u => u.name === state.user) : -1;
    return Math.max(0, i);
}

// `greeter.json`, con Jacarandá oscuro y lo de fábrica para lo que falte o venga mal.
// `locale` es el idioma del sistema (`LANG`).
// Sin colores (`colors: null`), tema Jacarandá oscuro y fondo liso.
function look(json, locale) {
    let raw = null;
    try {
        raw = JSON.parse(json);
    } catch (e) {}
    if (!raw || typeof raw !== 'object')
        raw = {};
    const num = (v, def, lo, hi) => typeof v === 'number' && isFinite(v) ? Math.min(hi, Math.max(lo, Math.round(v))) : def;
    const bool = (v, def) => typeof v === 'boolean' ? v : def;
    const given = raw.colors && typeof raw.colors === 'object';
    const colors = {};
    for (const k of Object.keys(JACARANDA)) {
        const v = given ? raw.colors[k] : null;
        colors[k] = typeof v === 'string' && /^#[0-9a-fA-F]{6}$/.test(v) ? v.toLowerCase() : JACARANDA[k];
    }
    return {
        dark: given ? bool(raw.dark, true) : true,
        colors: colors,
        // Solo el nombre que escribe el núcleo: nunca otra ruta.
        wallpaper: given && raw.wallpaper === 'wallpaper.jpg' ? 'wallpaper.jpg' : '',
        font: FONTS.indexOf(raw.font) >= 0 ? raw.font : FONTS[0],
        redondez: num(raw.redondez, 100, 0, 150),
        rebote: num(raw.rebote, 50, 0, 90),
        velocidad: num(raw.velocidad, 100, 40, 200),
        calma: bool(raw.calma, false),
        session: typeof raw.session === 'string' && raw.session.length <= 100 ? raw.session : '',
        remember: bool(raw.remember, true),
        // Sin uno conocido, el del sistema.
        lang: I.resolve(raw.lang, locale),
        layout: typeof raw.layout === 'string' && /^[A-Za-z0-9_,() -]{0,60}$/.test(raw.layout) ? raw.layout : ''
    };
}

// El `Exec` de un .desktop como lista para `Greetd.launch`: separa por espacios, respeta las
// comillas (con `\"`, `` \` ``, `\$` y `\\` adentro) y saca los `%f`, `%u`… (`%%` es `%`).
function argv(exec) {
    const out = [];
    let cur = null, quoted = false;
    const s = String(exec);
    for (let i = 0; i < s.length; i++) {
        const c = s[i];
        if (quoted) {
            if (c === '\\' && i + 1 < s.length && '"`$\\'.indexOf(s[i + 1]) >= 0)
                cur += s[++i];
            else if (c === '"')
                quoted = false;
            else
                cur += c;
        } else if (c === ' ' || c === '\t') {
            if (cur !== null)
                out.push(cur);
            cur = null;
        } else if (c === '"') {
            quoted = true;
            cur = cur || '';
        } else {
            cur = (cur || '') + c;
        }
    }
    if (cur !== null)
        out.push(cur);
    const codes = /%([fFuUdDnNickvm%])/g;
    return out.filter(a => !/^%[fFuUdDnNickvm]$/.test(a)).map(a => a.replace(codes, (_, c) => c === '%' ? '%' : ''));
}

// Qué se dice cuando PAM hace una segunda pregunta secreta (que no se contesta): si parece una
// contraseña vencida (por la pregunta o por el último error de PAM), cómo seguir; si no, la
// pregunta de PAM; si no hay, el mensaje de siempre. `t` traduce.
function secondPrompt(prompt, pamError, t) {
    const tr = t || I.es;
    if (/expir|venc|caduc|new|nuev|change|cambi/i.test(prompt + ' ' + pamError))
        return tr('Tu contraseña venció: cambiala desde una consola.');
    const p = String(prompt).trim();
    return p !== '' ? p : tr('No se pudo verificar la contraseña.');
}

// Lo que se le pasa a `Greetd.launch`. greetd no ejecuta la lista: la une con espacios y la corre
// con `/bin/sh -c "exec …"`. Por eso cada argumento de `argv` va entre comillas simples.
function command(exec) {
    return argv(exec).map(a => "'" + a.replace(/'/g, "'\\''") + "'");
}

// Las variables que se le pasan a la sesión, como hacen los otros greeters de greetd.
function env(session) {
    const out = ['XDG_SESSION_TYPE=wayland', 'XDG_SESSION_DESKTOP=' + session.id];
    const names = session.desktop.split(';').filter(n => n !== '');
    if (names.length)
        out.push('XDG_CURRENT_DESKTOP=' + names.join(':'));
    return out;
}

// La distribución del teclado como se ve abajo: `us,es` → `US · ES`.
function layoutLabel(layout) {
    return layout.split(',').map(l => l.trim().toUpperCase()).filter(l => l !== '').join(' · ');
}

// La inicial del nombre, en mayúscula (un carácter entero, aunque ocupe dos unidades).
function initial(name) {
    const first = Array.from(String(name))[0];
    return first ? first.toUpperCase() : '';
}

// El monitor con la tarjeta: el que vio primero el mouse (`claimed`) si sigue conectado; si no,
// el primero.
function cardScreen(names, claimed) {
    return names.indexOf(claimed) >= 0 ? claimed : names.length ? names[0] : '';
}

// Lo que imprime el listado de sesiones: cada archivo empieza con `\x1e<ruta>\n`.
function splitFiles(text) {
    return String(text).split('\x1e').slice(1).map(part => {
        const nl = part.indexOf('\n');
        return nl < 0 ? { file: part, text: '' } : { file: part.slice(0, nl), text: part.slice(nl + 1) };
    });
}

// Las ocho formas del prototipo (`SH`), en polares: N radios por forma.
var N = 96;

function polar(f) {
    const out = [];
    for (let i = 0; i < N; i++)
        out.push(f(i / N * Math.PI * 2));
    return out;
}

// Una forma de `n` puntas suaves con profundidad `a`.
function wavy(n, a) {
    return polar(t => 1 - a + a * Math.cos(n * t));
}

// Una superelipse de exponente `p`, achatada `ax` y girada `rot`.
function squircle(p, ax, rot) {
    return polar(t => {
        const u = t + rot;
        return Math.pow(Math.pow(Math.abs(Math.cos(u)), p) + Math.pow(Math.abs(Math.sin(u) / ax), p), -1 / p) * (p > 3 ? .86 : 1);
    });
}

var SH = [wavy(9, .07), wavy(4, .13), squircle(5, 1, 0), wavy(12, .09), squircle(2.6, .62, .8), wavy(6, .1), wavy(3, .12), polar(() => .95)];

// El path SVG de la forma `n` en un cuadro de 100 × 100, como el `viewBox` del prototipo.
function path(n) {
    const r = SH[n % 8];
    return 'M' + r.map((q, i) => {
        const t = i / N * Math.PI * 2 - Math.PI / 2;
        return (50 + q * 50 * Math.cos(t)).toFixed(2) + ' ' + (50 + q * 50 * Math.sin(t)).toFixed(2);
    }).join('L') + 'Z';
}

// El resorte de la shell muestreado de 0 a 1 (`points`) y cuánto dura en ms, para `--ds/--es`
// (`sp`) y `--df/--ef` (`fast`): la misma solución exacta que el de la shell.
function easeCurve(kind, rebote, velocidad) {
    const sp = Math.pow(velocidad / 100, 2), zz = 1 - rebote / 100 * .6;
    const z = kind === 'fast' ? Math.max(.3, zz * .8) : zz, k = (kind === 'fast' ? 800 : 380) * sp;
    const w = Math.sqrt(k), T = 5.5 / (z * w), steps = 36, dt = T / steps;
    const points = [0];
    let x = 0, v = 0, done = false;
    for (let i = 1; i <= steps; i++) {
        if (!done) {
            const d = x - 1;
            let n, nv;
            if (z < 1) {
                const a = z * w, b = w * Math.sqrt(1 - z * z), e = Math.exp(-a * dt), c = Math.cos(b * dt), q = Math.sin(b * dt), B = (v + a * d) / b;
                n = e * (d * c + B * q);
                nv = e * ((B * b - a * d) * c - (d * b + a * B) * q);
            } else {
                const B = v + w * d, e = Math.exp(-w * dt);
                n = e * (d + B * dt);
                nv = e * (v - w * B * dt);
            }
            x = 1 + n;
            v = nv;
            if (Math.abs(n) < .002 && Math.abs(v) < .02) {
                x = 1;
                v = 0;
                done = true;
            }
        }
        points.push(+x.toFixed(4));
    }
    points[steps] = 1;
    return { points: points, duration: T * 1000 };
}
