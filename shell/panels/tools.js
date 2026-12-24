.pragma library

// Lo que comparten el lanzador y el portapapeles.

// Para buscar sin mayúsculas ni tildes, como `nrm` del prototipo.
function nrm(s) {
    return s.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '');
}

// La fila elegida después de moverse `dir` (1 o -1) entre `n`; da la vuelta en los bordes.
function step(sel, n, dir) {
    return (sel + dir + n) % Math.max(1, n);
}
