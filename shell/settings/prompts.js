.pragma library

// Los estilos del prompt de Ajustes → Terminal y cómo se dibuja su muestra. La configuración
// de verdad está en `core/templates/prompt/<clave>.toml`.

// [clave, nombre]. El primero es el de fábrica.
var STYLES = [
    ['pildoras', 'Píldoras'],
    ['simple', 'Texto simple'],
    ['bloques', 'Bloques'],
    ['corchetes', 'Corchetes'],
    ['minimo', 'Mínimo']
];

// Las piezas de la muestra: { t: texto, fg, bg, shape, bold }. Los colores son claves de Theme,
// los mismos que kitty les da a los de la terminal; `shape` es 'pill' o 'arrow';
// `lead`, que viene después de una punta; `join`, sin espacio después.
var DEMOS = {
    '': [
        { t: '[ana@equipo proyecto]$', fg: 'on' }
    ],
    pildoras: [
        { t: '~/proyecto', fg: 'surface', bg: 'pri', shape: 'pill', bold: true },
        { t: 'main ✱2', fg: 'on', bg: 's3', shape: 'pill' },
        { t: '❯', fg: 'pri', bold: true }
    ],
    simple: [
        { t: '~/proyecto', fg: 'pri', bold: true },
        { t: 'main ✱2', fg: 'ter' },
        { t: '❯', fg: 'pri', bold: true }
    ],
    bloques: [
        { t: '~/proyecto', fg: 'surface', bg: 'pri', shape: 'arrow', bold: true },
        { t: 'main ✱2', fg: 'on', bg: 's3', shape: 'arrow', lead: true },
        { t: '❯', fg: 'pri', bold: true, lead: true }
    ],
    corchetes: [
        { t: '[', fg: 'on', join: true },
        { t: '~/proyecto', fg: 'pri', bold: true },
        { t: 'main ✱2', fg: 'ter', join: true },
        { t: ']', fg: 'on', join: true },
        { t: '$', fg: 'pri', bold: true }
    ],
    minimo: [
        { t: 'proyecto', fg: 'pri', bold: true },
        { t: '❯', fg: 'pri', bold: true }
    ]
};

// La letra y el tamaño de kitty mientras no se elija otra cosa.
var FONT = 'JetBrains Mono';
var SIZE = 11;
var MIN = 7;
var MAX = 24;

// El tamaño que sigue a `size` (0 = sin elegir) al tocar − o +.
function step(size, delta) {
    return Math.max(MIN, Math.min(MAX, (size || SIZE) + delta));
}

// Las opciones de la lista de letras. La elegida se muestra aunque ya no esté instalada.
function fontOptions(fonts, current) {
    const list = fonts.map(f => [f, f]);
    if (current !== '' && fonts.indexOf(current) < 0)
        list.unshift([current, current]);
    return [['', 'Automática']].concat(list);
}
