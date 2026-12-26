.pragma library

// El modo juego, como `GM` del prototipo: prende No molestar, apaga el desenfoque y las
// animaciones, pone el perfil Rendimiento y la frecuencia variable en Siempre; al apagarse
// devuelve lo que nadie cambió mientras tanto. Lo de antes queda en `gmPrev` de la config (la
// marca): si la shell se cierra con el modo prendido, al volver a arrancar se devuelve.
//
// No molestar lo quieren también el Pomodoro (`pdndAntes`) y el modo juego: el que se apaga
// primero le pasa al otro lo que había antes y no lo apaga, y lo cambiado a mano pasa a ser lo de
// antes de los dos.

// Los perfiles de energía de power-profiles-daemon: [valor, nombre].
var PERFILES = [['power-saver', 'Ahorro'], ['balanced', 'Equilibrado'], ['performance', 'Rendimiento']];

// La frecuencia variable de cada monitor, como `VRRN` del prototipo.
var VRR = { no: 'Nunca', juego: 'En pantalla completa', si: 'Siempre' };

// Un juego: una ventana en pantalla completa de Steam (`steam_app_…`), de gamescope o de una app
// marcada como juego (`juegos` de la config).
function esJuego(w, lista) {
    if (!w || w.fullscreen !== true)
        return false;
    const app = String(w.app || '');
    return app.indexOf('steam_app_') === 0 || app === 'gamescope' || (lista || []).indexOf(app) >= 0;
}

function hayJuego(windows, lista) {
    return (windows || []).some(w => esJuego(w, lista));
}

// Si hay una ventana en pantalla completa a la vista en el monitor `screen`: en él y en su
// escritorio activo. El núcleo nombra el escritorio de la ventana por su número (o su nombre, en
// Sway); el id no sirve: en Niri es de todos los monitores.
function completaEn(windows, outputs, screen) {
    const o = (outputs || []).find(x => x.output === screen);
    const ws = o && o.workspaces ? o.workspaces.find(x => x.active) : null;
    return (windows || []).some(w => w.fullscreen === true && w.output === screen &&
        (!ws || [String(ws.index), ws.name].indexOf(String(w.workspace)) >= 0));
}

// Hay una marca con No molestar: el modo juego lo tiene.
function _juegoTiene(c) {
    return !!c.gmPrev && 'dnd' in c.gmPrev;
}

// No molestar como estaba antes de que lo prendiera el que ya lo tiene, o como está.
function _dndAntes(c) {
    if (c.pdndAntes >= 0)
        return c.pdndAntes;
    return _juegoTiene(c) ? c.gmPrev.dnd : c.dnd;
}

// Lo que cambia en la config al prender el modo juego (para Config.setAll). `auto`: se prendió
// solo, con un juego.
function prender(c, auto) {
    return {
        gmPrev: { dnd: _dndAntes(c), blur: c.blur, calma: c.calma, auto: auto ? 1 : 0 },
        dnd: 1,
        blur: 'no',
        calma: 'si'
    };
}

// Lo que cambia al apagarlo: vuelve lo que sigue como lo puso. Si el Pomodoro también tiene No
// molestar, le pasa lo de antes y No molestar sigue.
function apagar(c) {
    const p = c.gmPrev || {}, out = { gmPrev: null };
    if ('dnd' in p) {
        if (c.pdndAntes >= 0)
            out.pdndAntes = p.dnd;
        else
            out.dnd = p.dnd;
    }
    if ('blur' in p && c.blur === 'no')
        out.blur = p.blur;
    if ('calma' in p && c.calma === 'si')
        out.calma = p.calma;
    return out;
}

// El Pomodoro prende No molestar al empezar una concentración (ver Temporizador).
function pomodoroToma(c) {
    return { pdndAntes: _juegoTiene(c) ? c.gmPrev.dnd : c.dnd, dnd: 1 };
}

// Y lo devuelve al terminar; con el modo juego prendido, se lo pasa.
function pomodoroSuelta(c) {
    if (_juegoTiene(c))
        return { gmPrev: Object.assign({}, c.gmPrev, { dnd: c.pdndAntes }), pdndAntes: -1 };
    return { dnd: c.pdndAntes, pdndAntes: -1 };
}

// No molestar a mano: lo elegido es también lo que queda al terminar (ver `setDnd` en Notifs).
function dndAMano(c, v) {
    const out = { dnd: v };
    if (c.pdndAntes >= 0)
        out.pdndAntes = v;
    if (_juegoTiene(c))
        out.gmPrev = Object.assign({}, c.gmPrev, { dnd: v });
    return out;
}

// El perfil que pide el modo juego ('performance'), o '' si ya está, no está o no hay
// power-profiles-daemon. `power` es el último evento `power_profile` (null si no llegó).
function perfilPrender(power) {
    if (!power || power.current === 'performance' || (power.available || []).indexOf('performance') < 0)
        return '';
    return 'performance';
}

// El perfil que vuelve al apagar, o '' si se cambió a mano (o no se sabe todavía).
function perfilVuelta(prev, power) {
    if (!prev || !prev.perfil || !power || power.current !== 'performance')
        return '';
    return prev.perfil;
}

// Los monitores (del evento `display`) que pasan a frecuencia variable Siempre, con la que
// tenían; `hechos` son los ya pedidos.
function vrrPrender(outputs, hechos) {
    const out = {};
    for (const m of outputs || []) {
        if (m.vrr !== 'si' && !(m.name in (hechos || {})))
            out[m.name] = m.vrr;
    }
    return out;
}

// Los que vuelven a la de antes: los que siguen en Siempre.
function vrrVuelta(prev, outputs) {
    const out = {}, antes = prev && prev.vrr ? prev.vrr : {};
    for (const name in antes) {
        const m = (outputs || []).find(o => o.name === name);
        if (m && m.vrr === 'si')
            out[name] = antes[name];
    }
    return out;
}

// La combinación del atajo `id` como está en Ajustes → Atajos (`binds` del núcleo con los
// cambios de la persona), o `def` si el núcleo todavía no la mandó.
function atajo(binds, atajos, id, def) {
    const a = (binds || []).find(b => b.id === id);
    if (!a)
        return def;
    return atajos && typeof atajos[id] === 'string' ? atajos[id] : a.keys;
}
