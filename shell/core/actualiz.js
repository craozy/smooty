.pragma library
.import "../panels/launcher.js" as L
.import "../i18n/i18n.js" as I

// Las actualizaciones del sistema, como `upN`, `upCmd`, `agoT`, `durT` y `upConf` del prototipo.
// Revisar y actualizar lo hace el núcleo (`upd_check`, `upd_run`); la lista llega con `upd_list`
// (ver `withUpdates` en core.js) y Actualizar todo sigue con los `pkg_state` y `pkg_out` de Paquetes.

// Lo de AUR cuenta solo si se incluye (Ajustes → Módulos → Actualizaciones) y hay con qué
// actualizarlo (`helper`: 'paru', 'yay' o '').
function aur(list, c, helper) {
    return list && c.incAur === 'si' && helper ? list.aur : [];
}

// Cuántas actualizaciones hay pendientes.
function count(list, c, helper) {
    return list ? list.repo.length + aur(list, c, helper).length : 0;
}

// Por qué lo de AUR quedó afuera, si hay pendientes; '' si se incluye o no hay.
function aurNote(list, c, helper, t) {
    const tr = t || I.es;
    if (!list || !list.aur.length || aur(list, c, helper).length)
        return '';
    return c.incAur !== 'si' ? tr('AUR tiene {0} pendientes, pero no se incluye: lo cambiás en Ajustes del módulo.', list.aur.length)
        : tr('AUR tiene {0} pendientes, pero hace falta paru o yay para actualizarlos.', list.aur.length);
}

// Las etapas de paru o yay: con la primera, la salida muestra su comando.
function aurPhase(phase) {
    return phase === 'pkgbuild' || phase === 'compilando';
}

// Un kernel, con la misma regla que el núcleo: `linux` o `linux-<variante>` (lts, zen, hardened…),
// sin el firmware ni sus headers o su documentación.
function kernel(name) {
    return name === 'linux' || (name.indexOf('linux-') === 0 && name.indexOf('linux-firmware') !== 0 && !/-(headers|docs)$/.test(name));
}

function hasKernel(list) {
    return !!list && list.repo.some(p => kernel(p.name));
}

// El comando que se muestra antes de actualizar (sin las opciones que agrega el núcleo): pacman y,
// con AUR incluido, pendientes y un ayudante, paru o yay.
function commands(list, c, helper) {
    const out = ['sudo pacman -Syu --noconfirm'];
    if (aur(list, c, helper).length)
        out.push(helper + ' -Sua --noconfirm');
    return out;
}

// Hace cuánto (ms).
function ago(ms, t) {
    const tr = t || I.es, m = Math.floor(ms / 6e4);
    return m < 1 ? tr('recién') : m < 60 ? tr('hace {0} min', m) : tr('hace {0} h', Math.floor(m / 60));
}

// Cuánto falta (minutos); por lo menos 1.
function dur(m, t) {
    const tr = t || I.es, n = Math.max(1, Math.ceil(m));
    if (n < 60)
        return tr('{0} min', n);
    return n % 60 ? tr('{0} h {1} min', Math.floor(n / 60), n % 60) : tr('{0} h', n / 60);
}

// «Revisado hace … · la próxima en …», con la hora `now` (ms).
function checkedText(list, now, t) {
    const tr = t || I.es;
    if (!list || !list.checked)
        return tr('Todavía no se revisó');
    const a = ago(now - list.checked, t);
    return list.next ? tr('Revisado {0} · la próxima en {1}', a, dur((list.next - now) / 6e4, t)) : tr('Revisado {0}', a);
}

// Lo que hay que bajar.
function mib(list, t) {
    return (t || I.es)('{0} MiB', L.fmt(Math.round((list ? list.download : 0) / 1048576), t));
}

function downloadText(list, c, helper, t) {
    const tr = t || I.es;
    return tr('{0} para bajar', mib(list, t)) + (c.incAur === 'si' && helper ? '' : tr(' · sin AUR'));
}

// Lo de la tarjeta de Actualizar todo.
function summary(list, c, helper, t) {
    const tr = t || I.es, a = aur(list, c, helper).length;
    return tr('{0} de los repos oficiales', list.repo.length) + (a ? tr(' y {0} de AUR', a) : '') + ' · ' +
        tr('{0} para bajar', mib(list, t)) + (hasKernel(list) ? tr(' · incluye el kernel') : '');
}

// Una actualización recién pedida, que todavía prueba la contraseña: `n` paquetes, `kernel` si
// está entre ellos.
function jobStart(id, n, kernel) {
    return { id: id, n: n, kernel: kernel, state: 'validando', phase: '', pct: 0, error: '', reboot: false };
}

// Después de un `pkg_state`, como en Paquetes; el `ok` dice si conviene reiniciar (`reboot`).
function withState(job, ev) {
    if (!job || ev.id !== job.id)
        return job;
    const pct = Math.max(0, Math.min(100, Number(ev.pct) || 0));
    return Object.assign({}, job, {
        state: ev.state || job.state,
        phase: ev.phase || job.phase,
        pct: Math.max(job.pct, pct),
        error: ev.error || '',
        reboot: ev.reboot === true
    });
}

function busy(job) {
    return !!job && (job.state === 'validando' || job.state === 'corriendo');
}

// El aviso al terminar. `msg` traduce el error del núcleo.
function notice(job, t, msg) {
    const tr = t || I.es, m = msg || (s => s);
    if (job.state === 'ok')
        return {
            summary: tr(job.reboot ? 'Sistema actualizado: conviene reiniciar' : 'Sistema actualizado'),
            body: job.reboot ? tr('Se actualizó el kernel') : job.n === 1 ? tr('1 paquete actualizado') : tr('{0} paquetes actualizados', job.n),
            symbol: 'system_update_alt'
        };
    if (job.state === 'mal')
        return { summary: tr('Contraseña incorrecta.'), body: tr('No se actualizó el sistema.'), symbol: 'error' };
    // Si pacman ya actualizó el kernel y falló después (lo de AUR), también conviene reiniciar.
    return {
        summary: tr('No se pudo actualizar'),
        body: (job.error ? m(job.error) : tr('Falló la actualización')) + (job.reboot ? tr('. Conviene reiniciar: se actualizó el kernel') : ''),
        symbol: 'error'
    };
}

// La isla se esconde sin pendientes si así se eligió, salvo mientras actualiza o con su panel
// abierto.
function hidden(c, n, running, open) {
    return c.ocultarAct === 'si' && n === 0 && !running && !open;
}
