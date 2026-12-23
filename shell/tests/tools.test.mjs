import test from 'node:test';
import assert from 'node:assert/strict';
import { load } from './run.mjs';

const T = load(new URL('../panels/tools.js', import.meta.url));

test('nrm_like_the_prototype', () => {
    assert.equal(T.nrm('Código'), 'codigo');
    assert.equal(T.nrm('ÁRBOL Ñandú'), 'arbol nandu');
    assert.equal(T.nrm(''), '');
});

test('step_wraps_around', () => {
    assert.equal(T.step(0, 3, -1), 2);
    assert.equal(T.step(2, 3, 1), 0);
    assert.equal(T.step(1, 3, 1), 2);
    // Sin filas no se mueve.
    assert.equal(T.step(0, 0, 1), 0);
});

test('import_loads_relative_library', () => {
    const I = load(new URL('fixtures/importa.js', import.meta.url));
    assert.equal(I.f('Ñandú'), 'nandu');
    assert.equal(typeof I.T.step, 'function');
});
