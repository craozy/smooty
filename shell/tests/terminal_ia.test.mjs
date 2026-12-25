import test from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { chmodSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

// La ayuda de la IA en la terminal: `? <lo que querés hacer>` propone un comando con
// `smooty-core ai cmd` y pregunta antes de correrlo; nunca lo corre sin confirmar.
const dir = new URL('../../core/templates/prompt/', import.meta.url);
const SH = new URL('prompt.sh', dir).pathname;
const FISH = readFileSync(new URL('prompt.fish', dir), 'utf8');

// Corre `líneas` en un bash interactivo con prompt.sh cargado, con un smooty-core de mentira
// que propone `propuesta` (o falla si es null) y `respuesta` como lo que se escribe.
function bash(lineas, propuesta, respuesta) {
    const t = mkdtempSync(join(tmpdir(), 'smooty-ia-'));
    try {
        const marca = join(t, 'corrio');
        writeFileSync(join(t, 'smooty-core'), propuesta === null
            ? '#!/bin/sh\necho "No hay ningún motor disponible." >&2\nexit 1\n'
            : `#!/bin/sh\nprintf '%s\\n' "$#|$1|$2|$3|$SHELL" > "${t}/args"\nprintf '%s\\n' '${propuesta.replace('MARCA', marca)}'\n`);
        chmodSync(join(t, 'smooty-core'), 0o755);
        // Un archivo de una letra: `?` no tiene que expandirse a él.
        writeFileSync(join(t, 'a'), '');
        const r = spawnSync('bash', ['--norc', '--noprofile', '-i', '-c', `. '${SH}'\n${lineas}\necho "salida=$?"`], {
            cwd: t, input: respuesta, encoding: 'utf8',
            env: { PATH: t + ':/usr/bin:/bin', HOME: t, TERM: 'dumb', SHELL: '/usr/bin/fish' }
        });
        return {
            out: r.stdout, err: r.stderr, corrio: existsSync(marca),
            args: existsSync(join(t, 'args')) ? readFileSync(join(t, 'args'), 'utf8').trim() : ''
        };
    } finally {
        rmSync(t, { recursive: true, force: true });
    }
}

test('bash_asks_and_does_not_run_without_yes', () => {
    for (const no of ['n\n', '\n', '', 'si no\n', 'nada\n']) {
        const r = bash('? buscar archivos de más de 1 GB', 'touch MARCA', no);
        assert.equal(r.corrio, false, JSON.stringify(no));
        assert.match(r.out, /touch .*corrio/);
        assert.match(r.out, /¿Ejecutar\? \[s\/N\]/);
        assert.match(r.out, /salida=1/);
    }
});

test('bash_runs_only_after_yes', () => {
    for (const si of ['s\n', 'S\n', 'sí\n', 'y\n']) {
        const r = bash('? crear una marca', 'touch MARCA', si);
        assert.equal(r.corrio, true, JSON.stringify(si));
        assert.match(r.out, /salida=0/);
    }
});

test('bash_sends_the_whole_question_as_one_argument', () => {
    const r = bash('? qué ocupa más lugar', 'true', 'n\n');
    // Con la shell que corre, para que el comando sea de bash y no de la shell de inicio.
    assert.equal(r.args, '3|ai|cmd|qué ocupa más lugar|bash');
});

test('bash_without_a_suggestion_says_why_and_asks_nothing', () => {
    const r = bash('? algo', null, 's\n');
    assert.doesNotMatch(r.out, /Ejecutar/);
    assert.match(r.err, /No hay ningún motor disponible\./);
    assert.match(r.out, /salida=1/);
});

test('bash_without_words_explains', () => {
    const r = bash('?', 'touch MARCA', 's\n');
    assert.equal(r.corrio, false);
    assert.match(r.err, /\? <lo que querés hacer>/);
    assert.match(r.out, /salida=2/);
});

test('fish_asks_before_running_and_only_runs_on_yes', () => {
    assert.match(FISH, /env SHELL=fish smooty-core ai cmd "\$argv"/);
    assert.match(FISH, /read -l -P '¿Ejecutar\? \[s\/N\] '/);
    // `?` se expande a la función al escribirlo.
    assert.match(FISH, /abbr -a -- '\?' _smooty_pregunta/);
    // Desde fish 3.6, con la pregunta ya entre comillas y el cursor adentro.
    assert.match(FISH, /abbr -a --set-cursor -- '\?' "_smooty_pregunta '%'"/);
    // El único `eval` es el de la respuesta afirmativa.
    const evals = FISH.split('\n').filter(l => /\beval\b/.test(l));
    assert.equal(evals.length, 1);
    const i = FISH.indexOf(evals[0]);
    assert.match(FISH.slice(FISH.lastIndexOf('case', i), i), /case s S sí Sí si Si y Y/);
    // Se define aunque no esté starship.
    assert.ok(FISH.indexOf('_smooty_pregunta') < FISH.indexOf('type -q starship'));
});
