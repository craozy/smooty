// Carga un .js de QML (`.pragma library`) para probarlo con Node.
import { readFileSync } from 'node:fs';
import vm from 'node:vm';

export function load(path) {
    const src = readFileSync(path, 'utf8').replace(/^\.pragma library[ \t]*$/m, '');
    const ctx = {};
    vm.runInNewContext(src, ctx, { filename: String(path) });
    return ctx;
}

// Pasa un valor del contexto de `vm` a este, para que deepStrictEqual lo compare.
export const plain = x => JSON.parse(JSON.stringify(x));
