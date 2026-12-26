.pragma library
.import "tools.js" as T
.import "../i18n/i18n.js" as I

// El lanzador, como `calc`, `run` y `runL` del prototipo.

// La cuenta escrita después del `=`; tira una excepción si no la entiende.
function calc(s) {
    let i = 0;
    s = s.replace(/\s/g, '').replace(/,/g, '.');
    const pk = () => s[i];
    function expr() {
        let v = term();
        while (pk() === '+' || pk() === '-')
            v = s[i++] === '+' ? v + term() : v - term();
        return v;
    }
    function term() {
        let v = factor();
        while (pk() === '*' || pk() === '/' || pk() === '%') {
            const o = s[i++], r = factor();
            v = o === '*' ? v * r : o === '/' ? v / r : v % r;
        }
        return v;
    }
    function factor() {
        const b = unary();
        if (pk() === '^') {
            i++;
            return b ** factor();
        }
        return b;
    }
    function unary() {
        if (pk() === '-') {
            i++;
            return -factor();
        }
        if (pk() === '(') {
            i++;
            const v = expr();
            if (s[i++] !== ')')
                throw 0;
            return v;
        }
        const m = /^\d+(\.\d+)?|^\.\d+/.exec(s.slice(i));
        if (!m)
            throw 0;
        i += m[0].length;
        return +m[0];
    }
    const v = expr();
    if (i < s.length || !isFinite(v))
        throw 0;
    return v;
}

// Los dígitos más cortos de `v` (≥ 0 y < 1e21), sin exponente: String() lo usa bajo 1e-6.
function plainDigits(v) {
    const [mantissa, exp] = String(v).split('e');
    if (exp === undefined)
        return mantissa;
    return '0.' + '0'.repeat(-Number(exp) - 1) + mantissa.replace('.', '');
}

// Suma 1 al último dígito de un número escrito sin coma, llevando hacia la izquierda.
function addOne(digits) {
    let i = digits.length - 1;
    while (i >= 0 && digits[i] === '9')
        i--;
    const head = i < 0 ? '1' : digits.slice(0, i) + (Number(digits[i]) + 1);
    return head + '0'.repeat(digits.length - 1 - i);
}

// Como `toLocaleString('es-AR', {maximumFractionDigits: 8})`, que el de QML no sigue. Los
// separadores son los del idioma de `t` (I18n.t).
// Parte de los dígitos más cortos y redondea sobre el texto: `toFixed` muestra el ruido binario.
function fmt(v, t) {
    if (Math.abs(v) >= 1e21)
        return String(v);
    let [whole, dec = ''] = plainDigits(Math.abs(v)).split('.');
    if (dec.length > 8) {
        let digits = whole + dec.slice(0, 8);
        if (dec[8] >= '5')
            digits = addOne(digits);
        whole = digits.slice(0, -8);
        dec = digits.slice(-8);
    }
    const frac = dec.replace(/0+$/, '');
    // Sin expresión regular de ancho cero: el motor de QML mete puntos de más.
    const sample = (t || I.es)('1.234,5'), thousands = sample[1], comma = sample[5];
    let head = whole, tail = '';
    while (head.length > 3) {
        tail = thousands + head.slice(-3) + tail;
        head = head.slice(0, -3);
    }
    const out = head + tail + (frac ? comma + frac : '');
    return v < 0 && out !== '0' ? '-' + out : out;
}

// Las entradas de DesktopEntries que se muestran, en orden alfabético.
function apps(values) {
    return Array.from(values).filter(e => !e.noDisplay).map(e => ({
        name: e.name,
        generic: e.genericName || '',
        keys: Array.from(e.keywords || []),
        icon: e.icon || '',
        terminal: !!e.runInTerminal,
        entry: e
    })).sort((a, b) => {
        const x = T.nrm(a.name), y = T.nrm(b.name);
        return x < y ? -1 : x > y ? 1 : 0;
    });
}

// Las filas para lo escrito en `q`, y el texto a mostrar si no hay ninguna.
function hits(list, q, t) {
    const tr = t || I.es;
    if (q[0] === '=') {
        try {
            const r = fmt(calc(q.slice(1)), t);
            return { hits: [{ t: r, i: 'calculate', s: tr('Enter copia el resultado'), c: 1, icon: '', entry: null }], empty: '' };
        } catch (e) {
            return { hits: [], empty: tr('Escribí una cuenta, por ejemplo =(12+8)*3') };
        }
    }
    const n = T.nrm(q);
    const found = list.filter(a => T.nrm(a.name + ' ' + a.generic + ' ' + a.keys.join(' ')).includes(n));
    // En dos partes: el `sort` de QML no promete conservar el orden.
    const starts = a => T.nrm(a.name).startsWith(n);
    const sorted = found.filter(starts).concat(found.filter(a => !starts(a)));
    return {
        hits: sorted.slice(0, 6).map(a => ({ t: a.name, i: 'apps', s: a.generic, c: 0, icon: a.icon, entry: a.entry })),
        empty: tr('Ninguna app coincide.')
    };
}

// Las filas de la IA para lo escrito en `q`, como `aiHits` del prototipo: la acción `d` que
// entendieron las reglas (ver ia.js `describe`; `note` va a la derecha) o, con dos palabras o
// más, "Preguntar a la IA". Lo corto y las cuentas no llevan.
function aiRows(q, d, note, t) {
    const tr = t || I.es, s = q.trim();
    if (s.length < 4 || s[0] === '=')
        return [];
    if (d)
        return [{ t: d.l, i: d.i, s: note, c: 0, icon: '', entry: null, ai: 'act', q: s }];
    if (s.split(/\s+/).length < 2)
        return [];
    return [{ t: tr('Preguntar a la IA: «{0}»', s), i: 'auto_awesome', s: '', c: 0, icon: '', entry: null, ai: 'ask', q: s }];
}

// Las filas de las apps con las de la IA: una acción, o todo si no hay apps, va arriba; si no,
// abajo. Quedan seis como mucho.
function withAi(hits, rows) {
    if (!rows.length)
        return hits;
    return rows[0].ai === 'act' || !hits.length ? rows.concat(hits.slice(0, 5)) : hits.slice(0, 5).concat(rows);
}

// El paquete de «instalar btop» (o «instalá», «instala», «install»), o '' si no es eso.
function wanted(q) {
    const m = /^\s*(instal(?:a|á|ar)|install)\s+([a-z0-9@._+-]+)\s*$/i.exec(String(q));
    return m ? m[2] : '';
}

// Con «instalar btop», arriba de todo la fila que lo busca en Paquetes, como `runL` del prototipo.
// Quedan seis como mucho.
function withInstall(hits, q, t) {
    const tr = t || I.es, name = wanted(q);
    if (!name)
        return hits;
    const row = { t: tr('Buscar «{0}» en Paquetes', name), i: 'package_2', s: tr('Repos oficiales y AUR'), c: 0, icon: '', entry: null, pk: name };
    return [row].concat(hits.slice(0, 5));
}

// Cómo abrir una app de terminal en `term`, el comando de la terminal elegida.
function terminalCommand(command, term) {
    return ['sh', '-c', 'exec ' + (term || 'kitty') + ' -e "$@"', 'sh'].concat(Array.from(command));
}
