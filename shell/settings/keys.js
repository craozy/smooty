.pragma library

// Atajos de Ajustes: las combinaciones en la notación de Smooty (`Super + Mayús + S`), cómo se
// arman con lo que se presiona y qué filas se pisan.

// Los valores de Qt que usan estas cuentas y sus tests (los mismos que `Qt.Key_*` y `Qt.*Modifier`; un test de QML lo
// confirma). Están acá para que las cuentas se prueben también con Node.
var QT = {
    MetaModifier: 0x10000000,
    ControlModifier: 0x04000000,
    AltModifier: 0x08000000,
    ShiftModifier: 0x02000000,
    KeypadModifier: 0x20000000,
    Key_Escape: 0x01000000,
    Key_Tab: 0x01000001,
    Key_Backtab: 0x01000002,
    Key_Backspace: 0x01000003,
    Key_Return: 0x01000004,
    Key_Enter: 0x01000005,
    Key_Delete: 0x01000007,
    Key_Print: 0x01000009,
    Key_SysReq: 0x0100000a,
    Key_Left: 0x01000012,
    Key_Up: 0x01000013,
    Key_Right: 0x01000014,
    Key_Down: 0x01000015,
    Key_Shift: 0x01000020,
    Key_Control: 0x01000021,
    Key_Meta: 0x01000022,
    Key_Alt: 0x01000023,
    Key_CapsLock: 0x01000024,
    Key_NumLock: 0x01000025,
    Key_ScrollLock: 0x01000026,
    Key_F1: 0x01000030,
    Key_F12: 0x0100003b,
    Key_Super_L: 0x01000053,
    Key_Super_R: 0x01000054,
    Key_Hyper_L: 0x01000056,
    Key_Hyper_R: 0x01000057,
    Key_AltGr: 0x01001103,
    Key_Space: 0x20,
    Key_Exclam: 0x21,
    Key_ParenRight: 0x29,
    Key_Comma: 0x2c,
    Key_Period: 0x2e,
    Key_Slash: 0x2f,
    Key_0: 0x30,
    Key_1: 0x31,
    Key_9: 0x39,
    Key_Colon: 0x3a,
    Key_Semicolon: 0x3b,
    Key_Less: 0x3c,
    Key_Greater: 0x3e,
    Key_At: 0x40,
    Key_A: 0x41,
    Key_B: 0x42,
    Key_D: 0x44,
    Key_K: 0x4b,
    Key_M: 0x4d,
    Key_Q: 0x51,
    Key_Z: 0x5a
};

// Los modificadores, en el orden en que se escriben.
var ORDER = ['Super', 'Ctrl', 'Alt', 'Mayús'];
var _BITS = [QT.MetaModifier, QT.ControlModifier, QT.AltModifier, QT.ShiftModifier];

// Las teclas que no se escriben como su letra: las mismas que entiende el núcleo
// (core/tests/fixtures/key-names.json). El Enter del teclado numérico no está: los compositores
// lo ven como otra tecla.
var NAMES = (function () {
    const n = {};
    n[QT.Key_Space] = 'Espacio';
    n[QT.Key_Print] = 'Impr';
    // Alt + Impr.
    n[QT.Key_SysReq] = 'Impr';
    n[QT.Key_Up] = '↑';
    n[QT.Key_Down] = '↓';
    n[QT.Key_Left] = '←';
    n[QT.Key_Right] = '→';
    n[QT.Key_Return] = 'Enter';
    n[QT.Key_Escape] = 'Esc';
    n[QT.Key_Tab] = 'Tab';
    // Mayús + Tab.
    n[QT.Key_Backtab] = 'Tab';
    n[QT.Key_Backspace] = 'Retroceso';
    n[QT.Key_Delete] = 'Supr';
    n[QT.Key_Comma] = ',';
    n[QT.Key_Period] = '.';
    n[QT.Key_Slash] = '/';
    for (let i = 0; i < 12; i++)
        n[QT.Key_F1 + i] = 'F' + (i + 1);
    return n;
})();

// Por `nativeScanCode` (código evdev + 8). Los compositores atan por la letra de la distribución
// activa, así que la tecla física solo manda en la fila de números: con Mayús, Qt da el símbolo
// que pone la distribución (`Key_Exclam`, `Key_At`…) y no el número.
var DIGIT_CODES = (function () {
    const c = {};
    const keys = '1234567890';
    for (let i = 0; i < keys.length; i++)
        c[2 + i + 8] = keys[i];
    return c;
})();

// La posición QWERTY de letras, coma y punto: solo cuando Qt da una tecla de una distribución
// no latina (más allá de Latin-1), Mayús + , o . en US (`Key_Less`, `Key_Greater`), o, con
// Mayús, las teclas de la , y el . (en latinoamericano, español o alemán dan ; y :). Una tecla
// latina que no se conoce (el ; o el ? de AZERTY, el ' de Dvorak) no: su posición QWERTY es otra
// tecla.
var CODES = (function () {
    const c = {};
    const rows = [[16, 'QWERTYUIOP'], [30, 'ASDFGHJKL'], [44, 'ZXCVBNM,.']];
    for (const [first, keys] of rows) {
        for (let i = 0; i < keys.length; i++)
            c[first + i + 8] = keys[i];
    }
    return c;
})();

var _MODIFIER_KEYS = [QT.Key_Shift, QT.Key_Control, QT.Key_Meta, QT.Key_Alt, QT.Key_AltGr, QT.Key_CapsLock, QT.Key_NumLock, QT.Key_ScrollLock, QT.Key_Super_L, QT.Key_Super_R, QT.Key_Hyper_L, QT.Key_Hyper_R];

// Las filas de los grupos, con su título.
var GROUPS = [['shell', 'Tocá una combinación y presioná la nueva'], ['ventanas', 'Ventanas'], ['espacios', 'Espacios']];

var _DIGITS = ['1', '2', '3', '4', '5', '6', '7', '8', '9'];
var _ARROWS = ['←', '→', '↑', '↓'];

function _has(table, k) {
    return Object.prototype.hasOwnProperty.call(table, k);
}

// Si `key` es un modificador (o Bloq Mayús, AltGr…): con él solo la captura sigue esperando.
function isModifier(key) {
    return _MODIFIER_KEYS.indexOf(key) >= 0;
}

// El nombre de la tecla en la notación de Smooty; null si es un modificador o no se conoce.
// Las del teclado numérico no se usan: los compositores las ven como otras teclas.
function keyName(modifiers, key, code) {
    if (isModifier(key) || (modifiers & QT.KeypadModifier) !== 0)
        return null;
    if (_has(DIGIT_CODES, code))
        return DIGIT_CODES[code];
    if (_has(NAMES, key))
        return NAMES[key];
    if ((key >= QT.Key_A && key <= QT.Key_Z) || (key >= QT.Key_0 && key <= QT.Key_9))
        return String.fromCharCode(key);
    if ((key > 0xff || key === QT.Key_Less || key === QT.Key_Greater) && _has(CODES, code))
        return CODES[code];
    if ((modifiers & QT.ShiftModifier) !== 0 && (code === 59 || code === 60))
        return CODES[code];
    return null;
}

// Si a la tecla `name` le falta Super, Ctrl o Alt para ser un atajo (con `name` vacío, en las
// filas de solo modificadores, si faltan). Las teclas de función e Impr valen solas. AltGr no es
// un modificador para Qt: AltGr + 2 llega como `@` y sería un 2 suelto.
function needsModifier(modifiers, name) {
    const strong = QT.MetaModifier | QT.ControlModifier | QT.AltModifier;
    return (modifiers & strong) === 0 && !/^(F([1-9]|1[0-2])|Impr)$/.test(name);
}

// Los modificadores de `modifiers` en orden; null si no hay ninguno.
function modsOnly(modifiers) {
    const names = ORDER.filter((_, i) => (modifiers & _BITS[i]) !== 0);
    return names.length > 0 ? names.join(' + ') : null;
}

// La combinación de lo presionado: `key` de Qt y `code`, el `nativeScanCode` (0 si no se sabe).
// null si es un modificador o una tecla que no se conoce.
function combo(modifiers, key, code) {
    const name = keyName(modifiers, key, code);
    if (name === null)
        return null;
    const mods = modsOnly(modifiers);
    return mods ? mods + ' + ' + name : name;
}

// Las acciones del evento `binds` con los cambios de la persona (`atajos`) encima. `t` traduce
// los nombres (I18n.t). `also` es otra combinación fija de la fila (Super + F1 de la chuleta),
// que el núcleo escribe solo si ninguna fila la usa; '' si no hay.
function current(actions, atajos, t) {
    const own = atajos || {};
    return actions.map(a => ({
        id: a.id,
        label: t ? t(a.label) : a.label,
        group: a.group,
        keys: own[a.id] ? own[a.id] : a.keys,
        mods_only: !!a.mods_only,
        also: a.also || ''
    }));
}

// Todas las combinaciones que usa una fila.
function expand(row) {
    if (!row.mods_only)
        return [row.keys];
    const keys = row.group === 'espacios' ? _DIGITS : _ARROWS;
    return keys.map(k => row.keys + ' + ' + k);
}

// {id: etiqueta de otra fila} para las filas que usan una combinación que también usa otra.
function dupes(rows) {
    const owners = {};
    for (const r of rows) {
        for (const c of expand(r)) {
            if (!owners[c])
                owners[c] = [];
            owners[c].push(r);
        }
    }
    const out = {};
    for (const r of rows) {
        for (const c of expand(r)) {
            const other = owners[c].find(o => o !== r);
            if (other && !out[r.id])
                out[r.id] = other.label;
        }
    }
    return out;
}

// Lo que dice el botón de la fila.
function shown(row) {
    if (!row.mods_only)
        return row.keys;
    return row.keys + (row.group === 'espacios' ? ' + 1…9' : ' + flechas');
}

// Si `text` es una lista de distribuciones de XKB (`latam`, `us,es`, `de(nodeadkeys)`) o está
// vacío (la del sistema). Las variantes pueden llevar mayúsculas (`de(T3)`).
function validLayout(text) {
    return text === '' || /^[a-z]+(\([A-Za-z0-9_-]+\))?(,[a-z]+(\([A-Za-z0-9_-]+\))?)*$/.test(text);
}
