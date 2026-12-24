.pragma library

// Inactividad: bloquear, apagar la pantalla y suspender.

// Segundos de una opción de la lista de minutos (`MIN` de config.js); 'nunca' es 0.
function seconds(v) {
    return v === 'nunca' ? 0 : Number(v) * 60;
}
