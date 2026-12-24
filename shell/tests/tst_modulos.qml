import QtQuick
import QtTest
import Quickshell.Io
import "../core"
import "../settings/sections"
import "../settings/settings.js" as S
import "../bar/bar.js" as B

// Ajustes → Módulos: una tarjeta por módulo con sus estilos en vistas previas vivas.
TestCase {
    id: caso
    name: "Modulos"
    when: windowShown
    width: 1000
    height: 900
    // TestCase es invisible por defecto y así no recibe el mouse.
    visible: true

    Component {
        id: cModulos

        Modulos {
            width: 900
        }
    }

    readonly property var deFabrica: ({ izq: ["run", "tags", "title"], cen: ["clock"], der: ["mus", "tray", "ctl", "bell", "set"] })
    readonly property bool sinIconos: Qt.createComponent("../bar/Icon.qml").status === Component.Error

    function initTestCase() {
        verify(Config);
        Stub.archivo.loadFailed(FileViewError.FileNotFound);
        verify(Config.leido);
    }

    function init() {
        Config.set("mods", deFabrica);
        Config.set("calma", "no");
        for (const m in S.ST)
            Config.set(S.ST[m][0], S.ST[m][1][0][0]);
        for (const k of ["fecha", "cancion", "volnum", "bateria", "campana"])
            Config.set(k, "si");
        Settings.jump = "";
        Settings.tab = "modulos";
        // Después de Config.set, que lo vuelve a poner según `calma`.
        Motion.still = true;
    }

    function cleanup() {
        Motion.still = false;
        Settings.jump = "";
        Settings.tab = "barra";
    }

    // Íconos que carga cada vista previa de `m`. Icon.qml pide Qt ≥ 6.7: con un Qt más viejo
    // cada uno es un aviso esperado.
    function iconosDe(m) {
        if (m === "ctl")
            return Config.c.bateria === "si" ? 3 : 2;
        if (m === "sys")
            return 2;
        return 0;
    }

    function iconos(n) {
        if (sinIconos)
            for (let i = 0; i < n; i++)
                ignoreWarning(new RegExp("variableAxes"));
    }

    // Si el módulo `m` acepta `look` y `sample` (los de Ajustes → Módulos).
    property var _conMuestra: ({})
    function conMuestra(m) {
        if (["tags", "clock", "mus", "ctl", "sys"].indexOf(m) >= 0)
            return true;
        if (!(m in _conMuestra)) {
            const o = Qt.createComponent("../bar/" + B.file(m)).createObject(caso);
            _conMuestra[m] = "look" in o && "sample" in o;
            o.destroy();
        }
        return _conMuestra[m];
    }

    // Los avisos esperados al crear la sección: los íconos sin Icon.qml, los módulos que no
    // cargan en los tests (salvo por Icon.qml, que no se avisa) y los que todavía no aceptan
    // `look` y `sample` (dos avisos por tile).
    function esperar() {
        let n = 0;
        for (const m in S.ST) {
            const tiles = S.ST[m][1].length;
            const c = Qt.createComponent("../bar/" + B.file(m));
            if (c.status !== Component.Ready) {
                if (!/variableAxes/.test(c.errorString()))
                    ignoreWarning(new RegExp(B.file(m) + ":"));
                continue;
            }
            n += tiles * iconosDe(m);
            if (!conMuestra(m))
                for (let i = 0; i < 2 * tiles; i++)
                    ignoreWarning(new RegExp("Setting initial properties failed"));
        }
        iconos(n);
    }

    function crear() {
        esperar();
        const s = createTemporaryObject(cModulos, caso);
        verify(s);
        return s;
    }

    function pieza(raiz, nombre) {
        const p = findChild(raiz, nombre);
        verify(p, nombre);
        return p;
    }

    function tarjeta(s, m) {
        return pieza(s, "mc-" + m);
    }

    function tile(s, m, v) {
        return pieza(tarjeta(s, m), "tile-" + v);
    }

    // Las tarjetas de arriba abajo.
    function orden(s) {
        return Object.keys(S.ST).map(m => tarjeta(s, m)).sort((a, b) => a.y - b.y).map(t => t.key);
    }

    // Lleva `item` a la vista (la sección es más alta que la ventana) y lo toca.
    function tocar(s, item) {
        s.y = 0;
        const p = item.mapToItem(caso, item.width / 2, item.height / 2);
        s.y = caso.height / 2 - p.y;
        mouseClick(item);
    }

    function test_cabecera() {
        const s = crear();
        compare(pieza(s, "modulos-texto").text, "Tocá un estilo y la barra cambia al instante.");
        const ordenar = pieza(s, "ordenar");
        compare(ordenar.text, "Ordenar en Barra");
        mouseClick(ordenar);
        compare(Settings.tab, "barra");
    }

    function test_tarjetas_en_el_orden_de_la_barra() {
        const s = crear();
        compare(orden(s), ["run", "tags", "title", "clock", "mus", "tray", "ctl", "bell", "set", "sys", "wea", "lang", "pow"]);
        const titulos = {
            run: "Launcher", tags: "Espacios", title: "Título de ventana", clock: "Reloj", mus: "Música",
            tray: "Bandeja", ctl: "Estado: red, volumen y batería", bell: "Notificaciones", set: "Ajustes",
            sys: "Sistema: CPU y GPU", wea: "Clima", lang: "Idioma del teclado", pow: "Apagar"
        };
        for (const m in titulos)
            compare(tarjeta(s, m).title, titulos[m], m);
        // No se superponen.
        const ts = Object.keys(S.ST).map(m => tarjeta(s, m)).sort((a, b) => a.y - b.y);
        for (let i = 1; i < ts.length; i++)
            verify(ts[i].y >= ts[i - 1].y + ts[i - 1].height, ts[i].key);
        verify(s.height >= ts[ts.length - 1].y + ts[ts.length - 1].height);
    }

    function test_cada_tarjeta_tiene_sus_estilos() {
        const s = crear();
        for (const m in S.ST) {
            for (const [v, nombre] of S.ST[m][1]) {
                const t = tile(s, m, v);
                compare(t.name, nombre, m + " " + v);
                compare(t.look, v);
            }
        }
    }

    // Los cinco primeros: la vista previa es el módulo de la barra con ese estilo y datos de muestra.
    function test_tocar_un_tile_cambia_el_estilo() {
        const s = crear();
        for (const m of ["tags", "clock", "mus", "ctl", "sys"]) {
            const clave = S.ST[m][0];
            for (const [v] of S.ST[m][1]) {
                const t = tile(s, m, v);
                verify(t.preview, m + " " + v);
                compare(t.preview.style, v, m);
                verify(t.preview.sample !== null, m);
                tocar(s, t);
                compare(Config.c[clave], v, m);
                verify(t.selected, m + " " + v);
                for (const [w] of S.ST[m][1])
                    compare(tile(s, m, w).selected, w === v, m + " " + w);
            }
            // La vista previa no sigue a la config: cada tile queda en su estilo.
            for (const [v] of S.ST[m][1])
                compare(tile(s, m, v).preview.style, v, m);
            Config.set(clave, S.ST[m][1][0][0]);
        }
    }

    // Los otros ocho: tocar un tile guarda su estilo y lo marca.
    function test_tocar_un_tile_de_los_demas() {
        const s = crear();
        for (const m of ["run", "title", "wea", "bell", "pow", "tray", "lang", "set"]) {
            const clave = S.ST[m][0];
            // Sin la clave en la config, el de fábrica.
            verify(tile(s, m, S.ST[m][1][0][0]).selected, m);
            const [v] = S.ST[m][1][1];
            tocar(s, tile(s, m, v));
            compare(Config.c[clave], v, m);
            verify(tile(s, m, v).selected, m);
            verify(!tile(s, m, S.ST[m][1][0][0]).selected, m);
        }
    }

    function test_reloj_fecha_segundos_y_formato() {
        const s = crear(), c = tarjeta(s, "clock");
        compare(pieza(c, "fila-fecha").label, "Mostrar la fecha");
        compare(pieza(c, "fila-fecha").desc, "");
        compare(pieza(c, "fila-segundos").label, "Mostrar los segundos");
        compare(pieza(c, "fila-formato").label, "Formato");
        pieza(pieza(c, "fila-fecha"), "control").toggled();
        compare(Config.c.fecha, "no");
        pieza(pieza(c, "fila-segundos"), "control").toggled();
        compare(Config.c.segundos, "si");
        pieza(pieza(c, "fila-formato"), "control").picked("12");
        compare(Config.c.formato, "12");
        Config.set("formato", "24");
        Config.set("segundos", "no");
        tocar(s, tile(s, "clock", "insignia"));
        compare(pieza(c, "fila-fecha").desc, "Va en la etiqueta");
    }

    function test_musica_sin_cancion_en_mini() {
        const s = crear(), c = tarjeta(s, "mus");
        compare(pieza(c, "fila-cancion").label, "Mostrar el nombre de la canción");
        verify(pieza(c, "fila-cancion").visible);
        tocar(s, tile(s, "mus", "mini"));
        verify(!pieza(c, "fila-cancion").visible);
        tocar(s, tile(s, "mus", "ambiente"));
        verify(pieza(c, "fila-cancion").visible);
    }

    function test_estado_volumen_solo_en_iconos_y_bateria() {
        const s = crear(), c = tarjeta(s, "ctl");
        compare(pieza(c, "fila-volnum").label, "Mostrar el volumen en número");
        compare(pieza(c, "fila-bateria").label, "Mostrar la batería");
        verify(pieza(c, "fila-volnum").visible);
        tocar(s, tile(s, "ctl", "texto"));
        verify(!pieza(c, "fila-volnum").visible);
        verify(pieza(c, "fila-bateria").visible);
        tocar(s, tile(s, "ctl", "anillo"));
        verify(!pieza(c, "fila-volnum").visible);
        // La batería se apaga y se prende también en las vistas previas.
        pieza(pieza(c, "fila-bateria"), "control").toggled();
        compare(Config.c.bateria, "no");
        verify(!pieza(tile(s, "ctl", "texto").preview, "bateria").visible);
        iconos(3);
        pieza(pieza(c, "fila-bateria"), "control").toggled();
        compare(Config.c.bateria, "si");
        verify(pieza(tile(s, "ctl", "texto").preview, "bateria").visible);
    }

    function test_campanita() {
        const s = crear(), c = tarjeta(s, "bell");
        const fila = pieza(c, "fila-campana");
        compare(fila.label, "Animar la campanita");
        compare(fila.desc, "Se mece un poquito cuando llega un aviso y, mientras haya avisos, cada tanto");
        const sw = pieza(fila, "control");
        verify(sw.checked);
        sw.toggled();
        compare(Config.c.campana, "no");
        verify(!sw.checked);
        sw.toggled();
        compare(Config.c.campana, "si");
    }

    function test_sistema_fuera_de_la_barra_se_suma() {
        const s = crear(), c = tarjeta(s, "sys");
        verify(!pieza(tarjeta(s, "clock"), "fila-sumar").visible);
        const fila = pieza(c, "fila-sumar");
        verify(fila.visible);
        compare(fila.label, "No está en la barra");
        compare(fila.desc, "Se suma a la derecha; después lo movés en Barra");
        const sumar = pieza(fila, "sumar");
        compare(sumar.text, "Sumar");
        tocar(s, sumar);
        compare(Config.c.mods.der, ["mus", "tray", "ctl", "bell", "set", "sys"]);
        verify(!fila.visible);
        // Baja a su tarjeta.
        compare(Settings.jump, "mc-sys");
        // Otro más: su tarjeta pasa con las de la barra, al final de la derecha.
        tocar(s, pieza(pieza(tarjeta(s, "lang"), "fila-sumar"), "sumar"));
        compare(Config.c.mods.der, ["mus", "tray", "ctl", "bell", "set", "sys", "lang"]);
        compare(orden(s), ["run", "tags", "title", "clock", "mus", "tray", "ctl", "bell", "set", "sys", "lang", "wea", "pow"]);
        compare(Settings.jump, "mc-lang");
    }

    function test_las_muestras_se_mueven() {
        Motion.still = false;
        const s = crear();
        const tags = tile(s, "tags", "formas").preview;
        s.t = 0;
        compare(tags.sample.active, 0);
        s.t = 1700;
        compare(tags.sample.active, 1);
        s.t = 2 * 1700;
        compare(tags.sample.active, 3);
        compare(tags.sample.occupied, [0, 1, 3]);
        s.t = 0;
        const llegada = s.muestra("bell").arrive;
        s.t = 3000;
        compare(s.muestra("bell").arrive, llegada + 1);
        const ctl = tile(s, "ctl", "texto").preview;
        s.t = 0;
        const vol = ctl.sample.volume;
        s.t = 1000;
        verify(ctl.sample.volume !== vol);
        compare(tile(s, "sys", "onda").preview.sample.history.length, 14);
        // Corre solo.
        const t0 = s.t;
        tryVerify(() => s.t > t0 + 200, 2000);
    }

    function test_quietas_con_movimiento_reducido() {
        const s = crear();
        const t0 = s.t;
        wait(400);
        compare(s.t, t0);
    }

    function test_sin_timers_ni_vigilancias_al_cerrar() {
        Motion.still = false;
        const antes = JSON.stringify(Core._vistas);
        esperar();
        const s = cModulos.createObject(caso);
        const tic = pieza(s, "pv-tic");
        verify(tic.running);
        // Las vistas previas no vigilan nada del núcleo.
        compare(JSON.stringify(Core._vistas), antes);
        s.destroy();
        wait(50);
        verify(!tic || !tic.running);
        compare(JSON.stringify(Core._vistas), antes);
    }

    function test_la_tarjeta_salta_al_llegar() {
        Motion.still = false;
        const s = crear(), c = tarjeta(s, "clock");
        compare(c.scale, 1);
        Settings.jump = "mc-clock";
        verify(c.scale < 1);
        tryCompare(c, "scale", 1, 3000);
    }

    function test_tile_hace_pop() {
        Motion.still = false;
        const s = crear(), t = tile(s, "clock", "pildora");
        tocar(s, t);
        verify(t.scale < 1);
        tryCompare(t, "scale", 1, 3000);
    }
}
