.pragma library

// Los auriculares Bluetooth del estado. La batería sale del módulo Bluetooth de Quickshell
// (`battery`, de 0 a 1, solo si `batteryAvailable`): BlueZ da un solo porcentaje, sin el de cada
// lado ni el del estuche.

// Con poca batería, se avisa.
var LOW = 15;

// Un aparato de audio para la cabeza, según el ícono que le da el sistema.
function headphones(d) {
    return /head(phone|set)/.test(d.icon || '');
}

// Los auriculares conectados que informan batería: [{name, level (0 a 100), device}], el de
// menor batería primero.
function list(devices) {
    const out = [];
    for (let i = 0; devices && i < devices.length; i++) {
        const d = devices[i];
        if (d && d.connected && d.batteryAvailable && headphones(d))
            out.push({ name: d.name || d.deviceName || d.address || '', level: Math.round(100 * d.battery), device: d });
    }
    return out.sort((a, b) => a.level - b.level);
}

// Bajó a LOW o menos desde arriba (`before` -1: no había ninguno).
function lowCrossed(before, now) {
    return now >= 0 && now <= LOW && (before < 0 || before > LOW);
}
