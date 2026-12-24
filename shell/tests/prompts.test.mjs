import test from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync } from 'node:fs';
import { load, plain } from './run.mjs';

const P = load(new URL('../settings/prompts.js', import.meta.url));
const C = load(new URL('../core/config.js', import.meta.url));

test('every_style_has_its_template_its_demo_and_its_place_in_the_config', () => {
    const keys = plain(P.STYLES).map(s => s[0]);
    const files = readdirSync(new URL('../../core/templates/prompt', import.meta.url))
        .filter(f => f.endsWith('.toml')).map(f => f.replace('.toml', ''));
    assert.deepEqual([...keys].sort(), files.sort());
    assert.deepEqual(plain(C.ENUMS.promptEstilo), keys);
    assert.equal(C.DEF.promptEstilo, keys[0]);
    for (const k of ['', ...keys]) assert.ok(P.DEMOS[k].length > 0, k);
});

test('size_steps_from_the_kitty_default_and_stops_at_the_ends', () => {
    assert.equal(P.step(0, -1), 10);
    assert.equal(P.step(0, 1), 12);
    assert.equal(P.step(9, -1), 8);
    assert.equal(P.step(7, -1), 7);
    assert.equal(P.step(24, 1), 24);
    // Lo que da la pantalla es siempre un valor que la configuración acepta.
    for (let n = P.MIN; n <= P.MAX; n++) assert.equal(C.sanitize({ terTam: n }).terTam, n);
    assert.equal(C.sanitize({ terTam: 3 }).terTam, P.MIN);
    assert.equal(C.sanitize({ terTam: 90 }).terTam, P.MAX);
    assert.equal(C.sanitize({ terTam: 'x' }).terTam, 0);
});

test('font_options_keep_a_chosen_font_that_is_gone', () => {
    assert.deepEqual(plain(P.fontOptions(['Hack'], '')), [['', 'Automática'], ['Hack', 'Hack']]);
    assert.deepEqual(plain(P.fontOptions(['Hack'], 'Hack')), [['', 'Automática'], ['Hack', 'Hack']]);
    assert.deepEqual(plain(P.fontOptions(['Hack'], 'Iosevka')), [['', 'Automática'], ['Iosevka', 'Iosevka'], ['Hack', 'Hack']]);
});
