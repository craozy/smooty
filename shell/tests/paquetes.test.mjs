import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { load, plain } from './run.mjs';

// La pestaña Paquetes del lanzador, como `pkFind`, `pkMeta`, `pkCmd`, `pkLn` y `pkRun` del prototipo.
const Q = load(new URL('../core/paquetes.js', import.meta.url));
const I = load(new URL('../i18n/i18n.js', import.meta.url));
const en = (s, ...a) => I.tr('en', s, a);
const html = readFileSync(new URL('../../docs/prototipo/smooty.html', import.meta.url), 'utf8');

const btop = { name: 'btop', version: '1.4.5-1', repo: 'extra', desc: 'Monitor', size: 1993216, votes: 0, installed: false, outdated: false };
const code = { name: 'visual-studio-code-bin', version: '1.107.1-1', repo: 'aur', desc: 'Editor', size: 0, votes: 2716, installed: false, outdated: false };

test('command_is_the_one_shown', () => {
    assert.equal(Q.command(btop, 'paru'), 'sudo pacman -S --needed --noconfirm btop');
    assert.equal(Q.command({ ...btop, repo: 'core' }, ''), 'sudo pacman -S --needed --noconfirm btop');
    assert.equal(Q.command(code, 'paru'), 'paru -S --needed --noconfirm visual-studio-code-bin');
    assert.equal(Q.command(code, 'yay'), 'yay -S --needed --noconfirm visual-studio-code-bin');
    // Sin ayudante no hay comando de AUR.
    assert.equal(Q.command(code, ''), '');
});

test('meta_size_or_votes', () => {
    assert.equal(Q.meta(btop), '1,9 MiB');
    assert.equal(Q.meta({ ...btop, size: 412.6 * 1048576 }), '412,6 MiB');
    assert.equal(Q.meta({ ...btop, size: 1500 * 1048576 }), '1.500 MiB');
    // Muy chico no queda en cero; sin tamaño, nada.
    assert.equal(Q.meta({ ...btop, size: 2000 }), '0,1 MiB');
    assert.equal(Q.meta({ ...btop, size: 0 }), '');
    assert.equal(Q.meta(code), '2.716 votos');
    assert.equal(Q.meta({ ...code, votes: 1 }), '1 voto');
    assert.equal(Q.meta({ ...code, votes: 0 }), '0 votos');
    assert.equal(Q.meta(code, en), '2,716 votes');
    assert.equal(Q.meta(btop, en), '1.9 MiB');
});

test('line_kinds_like_the_prototype', () => {
    assert.equal(Q.lineKind(':: Retrieving packages...'), 'b');
    assert.equal(Q.lineKind('==> Making package: x'), 'b');
    assert.equal(Q.lineKind('  -> Downloading x.tar.gz...'), 'i');
    assert.equal(Q.lineKind('(1/2) Arming ConditionNeedsUpdate...'), 'i');
    assert.equal(Q.lineKind('installing btop...'), '');
    assert.equal(Q.lineKind('$ sudo pacman -S --needed --noconfirm btop'), '');
});

test('phase_texts', () => {
    assert.equal(Q.phaseText(''), 'Empezando…');
    assert.equal(Q.phaseText('resolviendo'), 'Resolviendo…');
    assert.equal(Q.phaseText('descargando'), 'Descargando…');
    assert.equal(Q.phaseText('pkgbuild'), 'Bajando el PKGBUILD…');
    assert.equal(Q.phaseText('compilando'), 'Compilando…');
    assert.equal(Q.phaseText('verificando'), 'Verificando…');
    assert.equal(Q.phaseText('instalando'), 'Instalando…');
    assert.equal(Q.phaseText('otra'), 'Empezando…');
    assert.equal(Q.phaseText('compilando', en), 'Building…');
    // Los mismos nombres que el prototipo.
    for (const f of ['Resolviendo', 'Bajando el PKGBUILD', 'Compilando', 'Verificando', 'Instalando', 'Descargando'])
        assert.ok(html.includes(`['${f}',`), f);
});

test('search_results_by_origin', () => {
    let s = Q.searching('btop', 7);
    assert.deepEqual(plain(s), { id: 7, q: 'btop', repo: null, aur: null, pend: ['repo', 'aur'] });
    assert.equal(Q.pending(s, 'repo'), true);
    assert.deepEqual(plain(Q.hits(s)), []);
    // Lo de otra búsqueda no cuenta.
    assert.equal(Q.withResults(s, { ev: 'pkg_results', id: 6, origin: 'repo', items: [btop], error: '' }), s);
    s = Q.withResults(s, { ev: 'pkg_results', id: 7, origin: 'repo', items: [btop], error: '' });
    assert.deepEqual(plain(s.repo), { items: [btop], error: '' });
    assert.equal(s.aur, null);
    assert.equal(Q.pending(s, 'repo'), false);
    assert.equal(Q.pending(s, 'aur'), true);
    assert.deepEqual(plain(Q.hits(s)).map(p => p.name), ['btop']);
    s = Q.withResults(s, { ev: 'pkg_results', id: 7, origin: 'aur', items: [code], error: '' });
    assert.deepEqual(plain(Q.hits(s)).map(p => p.name), ['btop', 'visual-studio-code-bin']);
    // AUR primero no adelanta a los oficiales.
    let t = Q.withResults(Q.searching('x', 8), { ev: 'pkg_results', id: 8, origin: 'aur', items: [code], error: '' });
    assert.deepEqual(plain(Q.hits(t)).map(p => p.name), ['visual-studio-code-bin']);
    t = Q.withResults(t, { ev: 'pkg_results', id: 8, origin: 'repo', items: [btop], error: '' });
    assert.deepEqual(plain(Q.hits(t)).map(p => p.name), ['btop', 'visual-studio-code-bin']);
    // Sin `items` ni `error`, vacío.
    const u = Q.withResults(Q.searching('x', 9), { ev: 'pkg_results', id: 9, origin: 'aur' });
    assert.deepEqual(plain(u.aur), { items: [], error: '' });
    // Hasta cinco de cada origen.
    const muchos = Array.from({ length: 8 }, (_, i) => ({ ...btop, name: 'p' + i }));
    const v = Q.withResults(Q.searching('p', 10), { ev: 'pkg_results', id: 10, origin: 'repo', items: muchos, error: '' });
    assert.equal(v.repo.items.length, 5);
});

test('job_follows_states_and_never_goes_back', () => {
    let j = Q.jobStart(3, btop, 'sudo pacman -S --needed --noconfirm btop');
    assert.deepEqual(plain(j), { id: 3, item: btop, cmd: 'sudo pacman -S --needed --noconfirm btop', state: 'validando', phase: '', pct: 0, error: '', apps: [] });
    assert.equal(Q.busy(j), true);
    assert.equal(Q.busy(null), false);
    assert.equal(Q.withState(j, { ev: 'pkg_state', id: 2, state: 'ok' }), j);
    j = Q.withState(j, { ev: 'pkg_state', id: 3, state: 'corriendo', phase: 'descargando', pct: 40, error: '', apps: [] });
    assert.equal(j.state, 'corriendo');
    assert.equal(j.phase, 'descargando');
    assert.equal(j.pct, 40);
    // El avance nunca baja, y una etapa vacía no borra la de antes.
    j = Q.withState(j, { ev: 'pkg_state', id: 3, state: 'corriendo', phase: '', pct: 10, error: '', apps: [] });
    assert.equal(j.pct, 40);
    assert.equal(j.phase, 'descargando');
    const apps = [{ name: 'btop++', desktop: '/usr/share/applications/btop.desktop' }];
    j = Q.withState(j, { ev: 'pkg_state', id: 3, state: 'ok', phase: '', pct: 100, error: '', apps });
    assert.equal(j.state, 'ok');
    assert.equal(j.pct, 100);
    assert.deepEqual(plain(j.apps), apps);
    assert.equal(Q.busy(j), false);
    // Raro: fuera de rango.
    assert.equal(Q.withState(Q.jobStart(1, btop, ''), { ev: 'pkg_state', id: 1, state: 'corriendo', pct: 250 }).pct, 100);
});

test('notice_at_the_end', () => {
    const ok = { ...Q.jobStart(1, btop, ''), state: 'ok' };
    assert.deepEqual(plain(Q.notice(ok)), { summary: 'Paquete instalado', body: 'btop 1.4.5-1', symbol: 'check_circle' });
    assert.deepEqual(plain(Q.notice({ ...ok, apps: [{ name: 'btop', desktop: '/x/btop.desktop' }] })),
        { summary: 'Paquete instalado', body: 'btop 1.4.5-1: ya está en Apps', symbol: 'check_circle' });
    const mal = { ...Q.jobStart(1, btop, ''), state: 'error', error: 'Otro programa está instalando: probá en un rato' };
    assert.deepEqual(plain(Q.notice(mal, en, m => '«' + m + '»')),
        { summary: 'Couldn\'t install', body: 'btop: «Otro programa está instalando: probá en un rato»', symbol: 'error' });
});

test('desktop_id_from_its_path', () => {
    assert.equal(Q.desktopId('/usr/share/applications/org.kde.krita.desktop'), 'org.kde.krita');
    assert.equal(Q.desktopId('btop.desktop'), 'btop');
    assert.equal(Q.desktopId(''), '');
});

test('keep_the_last_lines', () => {
    assert.equal(Q.MAX_LINES, 2000);
    assert.equal(Q.overflow(1999), 0);
    assert.equal(Q.overflow(2000), 0);
    assert.equal(Q.overflow(2001), 1);
    assert.equal(Q.overflow(2600), 600);
});

test('hints_like_the_prototype', () => {
    assert.deepEqual(plain(Q.HINTS), ['btop', 'neovim', 'visual-studio-code-bin', 'obsidian', 'spotify']);
    assert.ok(html.includes(`['btop','neovim','visual-studio-code-bin','obsidian','spotify']`));
});

// Mientras llega lo nuevo, queda lo de la búsqueda anterior (sin parpadear): cada origen se
// reemplaza cuando llega el suyo.
test('previous_results_stay_until_the_new_ones_arrive', () => {
    let s = Q.withResults(Q.searching('bt', 1), { ev: 'pkg_results', id: 1, origin: 'repo', items: [btop], error: '' });
    s = Q.withResults(s, { ev: 'pkg_results', id: 1, origin: 'aur', items: [code], error: '' });
    let t = Q.searching('btop', 2, s);
    assert.deepEqual(plain(Q.hits(t)).map(p => p.name), ['btop', 'visual-studio-code-bin']);
    assert.equal(Q.pending(t, 'repo'), true);
    assert.equal(Q.pending(t, 'aur'), true);
    // Lo que llegue de la anterior ya no cuenta.
    assert.equal(Q.withResults(t, { ev: 'pkg_results', id: 1, origin: 'aur', items: [], error: '' }), t);
    t = Q.withResults(t, { ev: 'pkg_results', id: 2, origin: 'repo', items: [], error: '' });
    assert.deepEqual(plain(Q.hits(t)).map(p => p.name), ['visual-studio-code-bin']);
    assert.equal(Q.pending(t, 'repo'), false);
    assert.equal(Q.pending(t, 'aur'), true);
    assert.equal(Q.pending(null, 'aur'), false);
});

test('notice_without_reason_and_wrong_password', () => {
    const j = { ...Q.jobStart(1, btop, ''), state: 'error', error: '' };
    assert.equal(Q.notice(j).body, 'btop: Falló la instalación');
    assert.deepEqual(plain(Q.notice({ ...Q.jobStart(1, btop, ''), state: 'mal' })),
        { summary: 'Contraseña incorrecta.', body: 'No se instaló btop.', symbol: 'error' });
});

// Solo se abre un .desktop de las carpetas de apps, con ruta absoluta y sin vueltas.
test('launchable_desktop_paths', () => {
    for (const p of ['/usr/share/applications/btop.desktop', '/usr/share/applications/org.kde.krita.desktop', '/home/ana/.local/share/applications/x.desktop'])
        assert.equal(Q.launchable(p, '/home/ana'), true, p);
    for (const p of ['', 'btop.desktop', '/tmp/x.desktop', '/usr/share/applications/x.sh', '/usr/share/applications/../../../tmp/x.desktop',
        '-x.desktop', '/usr/share/applications/sub/x.desktop', '/home/otra/.local/share/applications/x.desktop', '/usr/share/applications/.desktop'])
        assert.equal(Q.launchable(p, '/home/ana'), false, p);
    assert.equal(Q.launchable('/.local/share/applications/x.desktop', ''), false);
});
