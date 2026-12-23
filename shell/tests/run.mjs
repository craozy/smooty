// Carga un .js de QML (`.pragma library`) para probarlo con Node.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import vm from 'node:vm';

// Cada `.import "<ruta>" as <Nombre>` carga ese archivo, relativo a este, en `ctx[Nombre]`.
export function load(path) {
    const url = path instanceof URL ? path : pathToFileURL(String(path));
    const ctx = {};
    const src = readFileSync(url, 'utf8')
        .replace(/^\.pragma library[ \t]*$/m, '')
        .replace(/^\.import[ \t]+"([^"]+)"[ \t]+as[ \t]+(\w+)[ \t]*$/gm, (_, rel, name) => {
            ctx[name] = load(new URL(rel, url));
            return '';
        });
    vm.runInNewContext(src, ctx, { filename: String(path) });
    return ctx;
}

// Pasa un valor del contexto de `vm` a este, para que deepStrictEqual lo compare.
export const plain = x => JSON.parse(JSON.stringify(x));
