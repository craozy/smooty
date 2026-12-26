import QtQuick
import QtTest
import Quickshell.Io
import "../core"
import "../settings"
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

    // Una barra de mentira para la ventana de Ajustes.
    Item {
        id: barra
        property var screen: ({ name: "DP-1" })

        function islands() {
            return [];
        }
    }

    SignalSpy {
        id: latidos
        signalName: "triggered"
    }

    Component {
        id: cVentana

        SettingsHost {
            width: 1600
            height: 1000
            bar: barra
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
        for (const k of ["fecha", "cancion", "volnum", "bateria", "campana", "ocultarAct", "incAur", "pdnd"])
            Config.set(k, "si");
        Config.set("revisar", "6");
        Config.set("unidad", "mb");
        Config.set("auris", "ambos");
        Settings.jump = "";
        Settings.tab = "modulos";
        // Después de Config.set, que lo vuelve a poner según `calma`.
        Motion.still = true;
    }

    function cleanup() {
        Settings.close();
        Motion.still = false;
        Settings.jump = "";
        Settings.tab = "barra";
    }

    // Los Loader de Icon.qml que no cargaron debajo de `item`: con Qt < 6.7 cada uno dio un aviso.
    function fallidos(item, lista) {
        if (item.status === Loader.Error && /Icon\.qml$/.test(String(item.source)))
            lista.push(item);
        for (let i = 0; i < item.children.length; i++)
            fallidos(item.children[i], lista);
        return lista;
    }

    // Corre `accion` esperando un aviso por cada ícono que no carga (Icon.qml pide Qt ≥ 6.7). Cuántos
    // son depende de cada módulo y estilo: se esperan `tope`, se cuentan los Loader que fallaron
    // durante `accion` y los avisos que sobran se gastan acá. Así el test no depende de cuántos
    // íconos dibuja cada vista previa.
    function conIconos(accion) {
        if (!sinIconos)
            return accion();
        const tope = 400, antes = fallidos(caso, []);
        for (let i = 0; i < tope; i++)
            ignoreWarning(new RegExp("variableAxes"));
        const r = accion();
        const nuevos = fallidos(caso, []).filter(l => antes.indexOf(l) < 0).length;
        verify(nuevos <= tope, "íconos: " + nuevos);
        for (let i = nuevos; i < tope; i++)
            console.warn("variableAxes: aviso esperado que no hizo falta");
        return r;
    }

    function crear() {
        const s = conIconos(() => createTemporaryObject(cModulos, caso));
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
        compare(orden(s), ["run", "tags", "title", "clock", "mus", "tray", "ctl", "bell", "set", "upd", "net", "tim", "sys", "wea", "lang", "pow"]);
        const titulos = {
            run: "Launcher", tags: "Espacios", title: "Título de ventana", clock: "Reloj", mus: "Música",
            tray: "Bandeja", ctl: "Estado: red, volumen y batería", bell: "Notificaciones", set: "Ajustes",
            sys: "Sistema: CPU y GPU", wea: "Clima", lang: "Idioma del teclado", pow: "Apagar",
            upd: "Actualizaciones", net: "Velocidad de internet", tim: "Temporizador y Pomodoro"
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

    // En las 13 tarjetas: la vista previa es el módulo de la barra con ese estilo y datos de
    // muestra, y tocar un tile cambia la config y el estilo del módulo de la barra de verdad.
    function test_tocar_un_tile_cambia_el_estilo() {
        const s = crear();
        for (const m in S.ST) {
            const clave = S.ST[m][0];
            // Sin la clave elegida, el de fábrica.
            verify(tile(s, m, S.ST[m][1][0][0]).selected, m);
            const real = conIconos(() => Qt.createComponent("../bar/" + B.file(m)).createObject(caso));
            verify(real, m);
            for (const [v] of S.ST[m][1]) {
                const t = tile(s, m, v);
                verify(t.preview, m + " " + v);
                compare(t.preview.style, v, m);
                verify(t.preview.sample !== null, m);
                conIconos(() => tocar(s, t));
                compare(Config.c[clave], v, m);
                compare(real.style, v, m);
                verify(t.selected, m + " " + v);
                for (const [w] of S.ST[m][1])
                    compare(tile(s, m, w).selected, w === v, m + " " + w);
            }
            // La vista previa no sigue a la config: cada tile queda en su estilo.
            for (const [v] of S.ST[m][1])
                compare(tile(s, m, v).preview.style, v, m);
            conIconos(() => real.destroy());
            conIconos(() => Config.set(clave, S.ST[m][1][0][0]));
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
        conIconos(() => pieza(pieza(c, "fila-bateria"), "control").toggled());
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

    // Tanda 3: las opciones de actualizaciones, velocidad, temporizador y auriculares.
    function test_opciones_de_la_tanda_3() {
        const s = crear(), u = tarjeta(s, "upd"), n = tarjeta(s, "net"), t = tarjeta(s, "tim"), e = tarjeta(s, "ctl");
        compare(pieza(u, "fila-ocultarAct").label, "Ocultar si no hay actualizaciones");
        pieza(pieza(u, "fila-ocultarAct"), "control").toggled();
        compare(Config.c.ocultarAct, "no");
        Config.set("ocultarAct", "si");
        pieza(pieza(u, "fila-revisar"), "control").picked("24");
        compare(Config.c.revisar, "24");
        Config.set("revisar", "6");
        // Nombra el ayudante que hay; sin ninguno, los dos.
        Stub.proceso.stdout.read(JSON.stringify({ ev: "pkg_helper", aur: "" }));
        compare(pieza(u, "fila-incAur").desc, "Al actualizar todo también corre paru o yay -Sua --noconfirm");
        Stub.proceso.stdout.read(JSON.stringify({ ev: "pkg_helper", aur: "yay" }));
        compare(pieza(u, "fila-incAur").desc, "Al actualizar todo también corre yay -Sua --noconfirm");
        Stub.proceso.stdout.read(JSON.stringify({ ev: "pkg_helper", aur: "paru" }));
        compare(pieza(u, "fila-incAur").desc, "Al actualizar todo también corre paru -Sua --noconfirm");
        // Las de información no tienen control.
        const deDonde = pieza(u, "fila-deDonde");
        compare(deDonde.desc, "Usa checkupdates (pacman-contrib) y paru o yay");
        compare(findChild(deDonde, "control"), null);
        pieza(pieza(n, "fila-unidad"), "control").picked("mbit");
        compare(Config.c.unidad, "mbit");
        Config.set("unidad", "mb");
        compare(pieza(n, "fila-interfaz").desc, "La que tiene la ruta por defecto");
        Stub.proceso.stdout.read(JSON.stringify({ ev: "net_speed", iface: "wlan0", rx: 0, tx: 0, today_rx: 0, today_tx: 0 }));
        compare(pieza(n, "fila-interfaz").desc, "La que tiene la ruta por defecto: hoy wlan0");
        // Los minutos y los ciclos, con un deslizador.
        for (const [k, v] of [["foco", "25 min"], ["corto", "5 min"], ["largo", "15 min"], ["ciclos", "4"]]) {
            const r = pieza(pieza(t, "fila-" + k), "control");
            compare(r.valueText, v, k);
        }
        compare(pieza(pieza(t, "fila-foco"), "control").label, "Concentración");
        pieza(pieza(t, "fila-pdnd"), "control").toggled();
        compare(Config.c.pdnd, "no");
        Config.set("pdnd", "si");
        compare(pieza(e, "fila-auris").desc, "Batería de los auriculares Bluetooth, al lado del volumen");
        conIconos(() => pieza(pieza(e, "fila-auris"), "control").picked("ocultar"));
        compare(Config.c.auris, "ocultar");
        verify(!pieza(tile(s, "ctl", "iconos").preview, "auriculares").visible);
        conIconos(() => Config.set("auris", "ambos"));
        verify(pieza(tile(s, "ctl", "iconos").preview, "auriculares").visible);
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
        compare(orden(s), ["run", "tags", "title", "clock", "mus", "tray", "ctl", "bell", "set", "sys", "lang", "upd", "net", "tim", "wea", "pow"]);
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
        // Las dos ondas al mismo paso, como `fC`/`fG` del prototipo.
        compare(tile(s, "sys", "onda").preview.sample.history.length, 14);
        compare(tile(s, "sys", "onda").preview.sample.gpuHistory.length, 14);
        compare(Math.round(tile(s, "sys", "onda").preview.sample.gpuHistory[13]), tile(s, "sys", "onda").preview.sample.gpu);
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
        const s = conIconos(() => cModulos.createObject(caso));
        const tic = pieza(s, "pv-tic");
        verify(tic.running);
        latidos.target = tic;
        tryVerify(() => latidos.count > 0, 1000);
        // Las vistas previas no vigilan nada del núcleo.
        compare(JSON.stringify(Core._vistas), antes);
        s.destroy();
        wait(50);
        verify(!findChild(caso, "pv-tic"));
        // El reloj ya no late.
        const n = latidos.count;
        wait(350);
        compare(latidos.count, n);
        compare(JSON.stringify(Core._vistas), antes);
    }

    // La sección vive solo mientras se ve la ventana: al esconderla se va, y con ella el reloj de
    // las muestras.
    function test_al_esconder_la_ventana_se_va_la_seccion() {
        const host = createTemporaryObject(cVentana, caso);
        conIconos(() => Settings.open("modulos", "DP-1"));
        const carga = pieza(host, "seccion");
        verify(String(carga.source).endsWith("sections/Modulos.qml"));
        const tic = pieza(host, "pv-tic");
        verify(tic.running);
        Settings.close();
        compare(carga.item, null);
        wait(50);
        verify(!findChild(host, "pv-tic"));
    }

    function test_la_tarjeta_salta_al_llegar() {
        Motion.still = false;
        const s = crear(), c = tarjeta(s, "clock");
        compare(c.scale, 1);
        Settings.jump = "mc-clock";
        verify(c.scale < 1);
        tryCompare(c, "scale", 1, 3000);
    }

    // "Ver en Módulos" pone `jump` antes de que la sección exista: la tarjeta salta al crearse.
    function test_la_tarjeta_salta_si_el_salto_llega_antes() {
        Motion.still = false;
        Settings.jump = "mc-tray";
        const s = crear(), c = tarjeta(s, "tray");
        verify(c.scale < 1);
        compare(tarjeta(s, "clock").scale, 1);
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
