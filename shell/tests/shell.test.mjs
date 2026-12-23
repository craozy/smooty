import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

// shell.qml no se puede cargar sin Quickshell: se mira el texto.
const src = readFileSync(new URL('../shell.qml', import.meta.url), 'utf8');

test('shell.qml crea una sola vez, fuera del Variants, los avisos, el IPC, el OSD, la inactividad y la pantalla de inicio', () => {
    const [fuera, dentro] = src.split(/^\s*Variants \{/m);
    assert.ok(dentro, 'falta el Variants');
    for (const tipo of ['NotifServer', 'Ipc', 'VolumeWatch', 'Idle', 'Login']) {
        const veces = s => (s.match(new RegExp(`^\\s*${tipo} \\{`, 'gm')) || []).length;
        assert.equal(veces(fuera), 1, `${tipo} fuera del Variants`);
        assert.equal(veces(dentro), 0, `${tipo} dentro del Variants`);
    }
});

test('shell.qml arranca Gen', () => {
    assert.match(src, /^\s*Component\.onCompleted: Gen\.start\(\)$/m);
    assert.match(src, /^import "core"$/m);
});
