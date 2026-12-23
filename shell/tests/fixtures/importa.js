.pragma library
.import "../../panels/tools.js" as T

// Para el test de run.mjs: una biblioteca que importa otra con una ruta relativa.
function f(s) {
    return T.nrm(s);
}
