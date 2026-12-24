.pragma library
.import "../i18n/i18n.js" as I

// Lo que muestran Ajustes → Red y Ajustes → Bluetooth. `t` traduce (I18n.t); sin él, español.

// Las redes wifi: la conectada primero y después por señal, una fila por nombre.
function wifiRows(net, t) {
    const tr = t || I.es;
    const redes = net && net.networks ? net.networks.filter(r => r.ssid) : [];
    redes.sort((a, b) => (b.active - a.active) || (b.signal - a.signal));
    const vistas = Object.create(null);
    const filas = [];
    for (const r of redes) {
        if (vistas[r.ssid])
            continue;
        vistas[r.ssid] = true;
        filas.push({
            ssid: r.ssid,
            desc: tr(r.active ? "Conectada" : r.secure ? "Con clave" : "Abierta"),
            icon: !r.active && r.secure ? "wifi_lock" : "wifi",
            action: r.active ? "desconectar" : "conectar"
        });
    }
    return filas;
}

function ethernet(net, t) {
    return (t || I.es)(net && net.kind === "ethernet" ? "Conectado" : "Sin cable");
}

// Los aparatos Bluetooth: conectados, vinculados y el resto. Cada fila lleva su `device`.
function btRows(devices, t) {
    const tr = t || I.es;
    const conectados = [], vinculados = [], otros = [];
    for (let i = 0; devices && i < devices.length; i++) {
        const d = devices[i];
        const fila = { name: d.name || d.deviceName || d.address, desc: tr("Disponible"), action: "conectar", device: d };
        if (d.connected) {
            // Quickshell da la batería de 0 a 1.
            fila.desc = d.batteryAvailable ? tr("Conectado, batería al {0} %", Math.round(100 * d.battery)) : tr("Conectado");
            fila.action = "desconectar";
            conectados.push(fila);
        } else if (d.paired) {
            fila.desc = tr("Vinculado");
            vinculados.push(fila);
        } else {
            otros.push(fila);
        }
    }
    return conectados.concat(vinculados, otros);
}

// `icon` es el nombre de ícono del sistema: audio-headset, audio-headphones, input-gaming…
function btIcon(icon) {
    return /head(phone|set)/.test(icon || "") ? "headphones" : "bluetooth";
}

// Deja en `model` (un ListModel con el campo `clave`) las claves de `claves`, en ese orden.
// Las que siguen se mueven sin volver a crearse: la fila conserva el foco y lo escrito.
function sync(model, claves) {
    for (let i = model.count - 1; i >= 0; i--) {
        if (claves.indexOf(model.get(i).clave) < 0)
            model.remove(i);
    }
    for (let i = 0; i < claves.length; i++) {
        let j = i;
        while (j < model.count && model.get(j).clave !== claves[i])
            j++;
        if (j === model.count)
            model.insert(i, { clave: claves[i] });
        else if (j !== i)
            model.move(j, i, 1);
    }
}
