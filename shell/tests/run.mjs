// Carga un .js de QML (`.pragma library`) para probarlo con Node (ver tools/qmljs.mjs).
export { load } from '../../tools/qmljs.mjs';

// Pasa un valor del contexto de `vm` a este, para que deepStrictEqual lo compare.
export const plain = x => JSON.parse(JSON.stringify(x));
