import test from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { chmodSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { load, plain } from './run.mjs';

const S = load(new URL('../overlays/shot.js', import.meta.url));

test('rect_from_any_corner', () => {
    const want = { x: 100, y: 50, w: 300, h: 200 };
    for (const [a, b] of [
        [{ x: 100, y: 50 }, { x: 400, y: 250 }],
        [{ x: 400, y: 250 }, { x: 100, y: 50 }],
        [{ x: 400, y: 50 }, { x: 100, y: 250 }],
        [{ x: 100, y: 250 }, { x: 400, y: 50 }]
    ])
        assert.deepEqual(plain(S.rect(a, b)), want);
});

test('valid_needs_eight', () => {
    assert.equal(S.valid({ x: 0, y: 0, w: 8, h: 8 }), true);
    assert.equal(S.valid({ x: 0, y: 0, w: 7, h: 100 }), false);
    assert.equal(S.valid({ x: 0, y: 0, w: 100, h: 7 }), false);
});

test('label_rounds', () => {
    assert.equal(S.label({ x: 0, y: 0, w: 300.4, h: 199.6 }), '300 × 200');
});

test('geometry_adds_screen_offset', () => {
    assert.equal(S.geometry({ x: 1920, y: 0 }, { x: 100, y: 50, w: 300, h: 200 }), '2020,50 300x200');
    assert.equal(S.geometry({ x: -1280, y: 360 }, { x: 0.4, y: 9.6, w: 10.5, h: 20.2 }), '-1280,370 11x20');
});

test('command_shape', () => {
    assert.deepEqual(plain(S.command('-g', '0,0 10x10', '/d/a b.png', '/d')),
        ['sh', '-c', S.SCRIPT, 'sh', '/d', '/d/a b.png', '-g', '0,0 10x10']);
    assert.equal(S.DELAY, 150);
    assert.equal(S.DELAY_PANEL, 600);
});

test('fail_body_last_line', () => {
    assert.equal(S.failBody('uno\ngrim: no output\n\n'), 'grim: no output');
    for (const vacio of ['', '\n  \n'])
        assert.equal(S.failBody(vacio), 'Revisá que estén instalados grim y wl-clipboard.');
});

// El script de verdad, con un grim y un wl-copy de mentira.
test('script_tells_saved_from_copied', () => {
    const run = (grim, copy) => {
        const dir = mkdtempSync(join(tmpdir(), 'smooty-shot-'));
        try {
            for (const [name, code] of [['grim', grim], ['wl-copy', copy]]) {
                writeFileSync(join(dir, name), `#!/bin/sh\n[ "$0" = "\${0%grim}" ] || : > "$3"\nexit ${code}\n`);
                chmodSync(join(dir, name), 0o755);
            }
            const [cmd, ...args] = S.command('-g', '0,0 10x10', join(dir, 'a.png'), dir);
            return spawnSync(cmd, args, { env: { PATH: `${dir}:/usr/bin:/bin` } }).status;
        } finally {
            rmSync(dir, { recursive: true, force: true });
        }
    };
    assert.equal(run(0, 0), 0);
    assert.equal(run(3, 0), 1);
    assert.equal(run(0, 1), S.COPY_FAILED);
});

test('card_goes_below_the_area_or_above_and_stays_on_screen', () => {
    // Debajo, centrada en el área.
    assert.deepEqual(plain(S.cardPos({ x: 100, y: 100, w: 400, h: 200 }, 300, 60, 1920, 1080)), { x: 150, y: 312 });
    // Sin lugar abajo: arriba.
    assert.deepEqual(plain(S.cardPos({ x: 100, y: 900, w: 400, h: 150 }, 300, 60, 1920, 1080)), { x: 150, y: 828 });
    // Toda la pantalla: adentro, abajo.
    assert.deepEqual(plain(S.cardPos({ x: 0, y: 0, w: 1920, h: 1080 }, 300, 60, 1920, 1080)), { x: 810, y: 1008 });
    // Pegada a un costado.
    assert.equal(S.cardPos({ x: 1900, y: 10, w: 20, h: 20 }, 300, 60, 1920, 1080).x, 1612);
    assert.equal(S.cardPos({ x: 0, y: 10, w: 20, h: 20 }, 300, 60, 1920, 1080).x, 8);
});
