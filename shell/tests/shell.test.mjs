import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

// shell.qml no se puede cargar sin Quickshell: se mira el texto.
const src = readFileSync(new URL('../shell.qml', import.meta.url), 'utf8');

const [fuera, dentro] = src.split(/^\s*Variants \{/m);
const veces = (s, tipo) => (s.match(new RegExp(`^\\s*${tipo} \\{`, 'gm')) || []).length;

test('shell.qml crea una sola vez, fuera del Variants, los avisos, el IPC, el bloqueo y el OSD', () => {
    assert.ok(dentro, 'falta el Variants');
    // El bloqueo es uno solo: su WlSessionLock cubre todos los monitores.
    for (const tipo of ['NotifServer', 'Ipc', 'Lock', 'VolumeWatch']) {
        assert.equal(veces(fuera, tipo), 1, `${tipo} fuera del Variants`);
        assert.equal(veces(dentro, tipo), 0, `${tipo} dentro del Variants`);
    }
});

test('shell.qml crea un fondo, una barra y una capa de captura por monitor', () => {
    for (const tipo of ['Wallpaper', 'Bar', 'ShotOverlay']) {
        assert.equal(veces(fuera, tipo), 0, `${tipo} fuera del Variants`);
        assert.equal(veces(dentro, tipo), 1, `${tipo} dentro del Variants`);
    }
});
