import QtQuick
import QtTest
import Quickshell
import Quickshell.Io
import Quickshell.Services.SystemTray
import "../core"
import "../bar"
import "../bar/bar.js" as B

// Los estilos de Launcher, Título, Clima, Notificaciones (y la campanita), Apagar, Bandeja,
// Idioma y Ajustes.
TestCase {
    id: caso
    name: "EstilosOtros"
    when: windowShown
    width: 600
    height: 200
    // TestCase es invisible por defecto y así no recibe el mouse.
    visible: true

    Component {
        id: cRun
        Run {}
    }

    Component {
        id: cTitulo
        Title {}
    }

    Component {
        id: cClima
        Weather {}
    }

    Component {
        id: cAvisos
        Bell {}
    }

    Component {
        id: cApagar
        Power {}
    }

    Component {
        id: cBandeja
        Tray {}
    }

    Component {
        id: cIdioma
        Lang {}
    }

    Component {
        id: cAjustes
        SettingsBtn {}
    }

    readonly property real em: Config.em
    readonly property var ventana: ({ title: "Terminal", icon: "terminal" })
    readonly property var clima: ({ icon: "partly_cloudy_day", temp: 26, max: 31, min: 19 })
    readonly property var bandeja: ({ items: ["forum", "sports_esports", "cloud_done"] })

    readonly property bool sinIconos: Qt.createComponent("../bar/Icon.qml").status === Component.Error

    // Con Qt < 6.7 Icon.qml no carga: el aviso de cada ícono que se carga es esperado.
    function iconos(n) {
        if (sinIconos)
            for (let i = 0; i < n; i++)
                ignoreWarning(new RegExp("variableAxes"));
    }

    function hijo(item, nombre) {
        if (item.objectName === nombre)
            return item;
        for (const lista of [item.children || [], item.resources || []]) {
            for (let i = 0; i < lista.length; i++) {
                const r = hijo(lista[i], nombre);
                if (r)
                    return r;
            }
        }
        return null;
    }

    function todos(item, nombre) {
        let out = item.objectName === nombre ? [item] : [];
        for (let i = 0; i < item.children.length; i++)
            out = out.concat(todos(item.children[i], nombre));
        return out;
    }

    // Visible de verdad: el item y todos los de arriba, hasta la isla.
    function seVe(item) {
        for (let i = item; i !== null; i = i.parent) {
            if (!i.visible)
                return false;
        }
        return item !== null;
    }

    function pedidos(cmd) {
        const r = Stub.proceso.escrito.map(l => JSON.parse(l)).filter(c => cmd.indexOf(c.cmd) >= 0);
        Stub.proceso.escrito = [];
        return r;
    }

    function evento(o) {
        Stub.proceso.stdout.read(JSON.stringify(o));
    }

    function initTestCase() {
        verify(Core.net !== null);
    }

    function init() {
        Config.set("campana", "si");
        Config.set("calma", "no");
        Config.set("barra", "islas");
        Config.set("abrir", "transforma");
        // Después de Config.set: cada cambio de la config vuelve a poner `still` según `calma`.
        Motion.still = true;
        Stub.proceso.escrito = [];
    }

    function cleanup() {
        Motion.still = false;
        Notifs.clear();
        SystemTray.items = { values: [] };
    }

    // Launcher.

    function test_launcher_icono_como_antes() {
        iconos(1);
        const r = createTemporaryObject(cRun, caso, { look: "icono", sample: {} });
        const icono = hijo(r, "icono");
        verify(seVe(icono));
        compare(icono.text, "apps");
        verify(!hijo(r, "texto").visible);
        verify(!hijo(r, "puntos").visible);
        compare(r.full, r.natural([icono.width]));
        // Una vista previa no es un botón; en la barra, sí.
        verify(!r.button);
        iconos(1);
        verify(createTemporaryObject(cRun, caso, { look: "icono" }).button);
    }

    function test_launcher_texto_dice_apps() {
        iconos(1);
        const r = createTemporaryObject(cRun, caso, { look: "texto", sample: {} });
        const texto = hijo(r, "texto");
        verify(seVe(texto));
        compare(texto.text, "Apps");
        verify(seVe(hijo(r, "icono")));
        compare(r.full, r.natural([hijo(r, "icono").width, texto.implicitWidth]));
    }

    function test_launcher_puntos_grilla_de_tres_por_tres() {
        const r = createTemporaryObject(cRun, caso, { look: "puntos", sample: {} });
        const grilla = hijo(r, "puntos");
        verify(seVe(grilla));
        compare(grilla.columns, 3);
        const puntos = todos(grilla, "punto");
        compare(puntos.length, 9);
        // El del centro, del color primario; los demás, del color del texto.
        verify(Qt.colorEqual(puntos[4].color, Theme.pri));
        verify(Qt.colorEqual(puntos[0].color, Theme.on));
        verify(!hijo(r, "icono").visible);
        verify(!hijo(r, "texto").visible);
        compare(grilla.width, 3 * .3 * em + 2 * .18 * em);
        compare(r.full, r.natural([grilla.width]));
    }

    function test_launcher_puntos_ondulan_al_pasar_el_mouse() {
        const r = createTemporaryObject(cRun, caso, { look: "puntos" });
        const puntos = todos(r, "punto");
        Motion.still = false;
        mouseMove(r, r.width / 2, r.height / 2);
        // El centro sube primero.
        tryVerify(() => puntos[4].a > .5, 1000);
        tryVerify(() => puntos[0].a > .5, 1000);
        tryVerify(() => puntos.every(p => p.a === 0), 2000);
        mouseMove(caso, caso.width - 1, caso.height - 1);
        // Con movimiento reducido, quietos.
        Motion.still = true;
        mouseMove(r, r.width / 2, r.height / 2);
        wait(100);
        verify(puntos.every(p => p.a === 0));
        mouseMove(caso, caso.width - 1, caso.height - 1);
    }

    function test_launcher_vista_previa_ondula_sola() {
        const r = createTemporaryObject(cRun, caso, { look: "puntos", sample: {} });
        const ola = hijo(r, "ola");
        verify(!ola.running);
        Motion.still = false;
        verify(ola.running);
        compare(ola.interval, 2400);
        tryVerify(() => todos(r, "punto")[4].a > .5, 1000);
        // Solo mientras se ve.
        r.visible = false;
        verify(!ola.running);
        r.visible = true;
        verify(ola.running);
        iconos(1);
        r.look = "icono";
        verify(!ola.running);
    }

    // Título.

    function test_titulo_texto_como_antes() {
        const t = createTemporaryObject(cTitulo, caso, { look: "texto", sample: ventana });
        const texto = hijo(t, "texto");
        compare(texto.text, "Terminal");
        compare(texto.leftPadding, 0);
        compare(texto.rightPadding, 0);
        verify(Qt.colorEqual(texto.color, Theme.dim));
        verify(!hijo(t, "pildora").visible);
        compare(hijo(t, "icono").text, "");
        compare(t.min, 2 * t.pad);
        compare(t.full, 2 * .85 * em + texto.implicitWidth);
    }

    function test_titulo_con_icono_de_la_app() {
        iconos(1);
        const t = createTemporaryObject(cTitulo, caso, { look: "icono", sample: ventana });
        const icono = hijo(t, "icono");
        verify(seVe(icono));
        compare(icono.text, "terminal");
        const texto = hijo(t, "texto");
        compare(texto.leftPadding, 1.1 * em + .45 * em);
        verify(Qt.colorEqual(texto.color, Theme.dim));
        verify(!hijo(t, "pildora").visible);
        compare(t.min, 2 * .85 * em + 1.55 * em);
        compare(t.full, 2 * .85 * em + texto.implicitWidth);
    }

    function test_titulo_pildora() {
        iconos(1);
        const t = createTemporaryObject(cTitulo, caso, { look: "pildora", sample: ventana });
        const fondo = hijo(t, "pildora");
        verify(seVe(fondo));
        verify(Qt.colorEqual(fondo.color, Theme.s3));
        compare(fondo.height, t.height - .6 * em);
        verify(seVe(hijo(t, "icono")));
        const texto = hijo(t, "texto");
        verify(Qt.colorEqual(texto.color, Theme.on));
        compare(texto.leftPadding, .65 * em + .95 * em + .35 * em);
        compare(texto.rightPadding, .85 * em);
        compare(t.pad, .3 * em);
        compare(fondo.width, t.width - 2 * t.pad);
    }

    function test_titulo_se_achica_en_cada_estilo() {
        const largo = { title: "Un título larguísimo que no entra de ninguna manera en la barra", icon: "public" };
        for (const look of ["texto", "icono", "pildora"]) {
            if (look !== "texto")
                iconos(1);
            const t = createTemporaryObject(cTitulo, caso, { look: look, sample: largo });
            compare(t.full, 16 * em, look);
            verify(t.min < t.full, look);
            t.width = t.min + 30;
            const texto = hijo(t, "texto");
            compare(texto.width, t.width - 2 * t.pad, look);
            verify(texto.truncated, look);
        }
    }

    function test_titulo_de_verdad() {
        iconos(1);
        const t = createTemporaryObject(cTitulo, caso, { look: "icono" });
        compare(hijo(t, "texto").text, "Escritorio vacío");
        compare(hijo(t, "icono").text, "desktop_windows");
        // El ícono sale de las categorías de la app de la ventana.
        DesktopEntries.applications = { values: [{ id: "firefox", categories: ["Network", "WebBrowser"] }, { id: "kitty", categories: ["System", "TerminalEmulator"] }] };
        Core.windowApp = "firefox";
        Core.windowTitle = "Navegador";
        compare(hijo(t, "texto").text, "Navegador");
        compare(hijo(t, "icono").text, "public");
        Core.windowApp = "kitty";
        compare(hijo(t, "icono").text, "terminal");
        // Una app que no está instalada, o sin app id: el de ventana.
        Core.windowApp = "rara";
        compare(hijo(t, "icono").text, "web_asset");
        Core.windowApp = "";
        compare(hijo(t, "icono").text, "web_asset");
        // Las apps se cargan después: se vuelve a buscar.
        Core.windowApp = "zed";
        compare(hijo(t, "icono").text, "web_asset");
        DesktopEntries.applications = { values: [{ id: "zed", categories: ["Development"] }] };
        compare(hijo(t, "icono").text, "code");
        // Con muestra no se mira la ventana.
        iconos(1);
        const m = createTemporaryObject(cTitulo, caso, { look: "icono", sample: ventana });
        compare(m.entrada, null);
        compare(hijo(m, "icono").text, "terminal");
        // En Texto no se dibuja el ícono: no se busca la app.
        const texto = createTemporaryObject(cTitulo, caso, { look: "texto" });
        Core.windowApp = "zed";
        compare(texto.entrada, null);
        compare(t.entrada.id, "zed");
        Core.windowTitle = "";
        Core.windowApp = "";
        DesktopEntries.applications = { values: [] };
    }

    // Clima.

    function test_clima_clasico_como_antes() {
        iconos(1);
        const w = createTemporaryObject(cClima, caso, { look: "clasico", sample: clima });
        verify(w.shown);
        const icono = hijo(w, "icono");
        compare(icono.text, "partly_cloudy_day");
        const temp = hijo(w, "temperatura");
        compare(temp.text, "26°");
        verify(Qt.colorEqual(temp.color, Theme.on));
        verify(!hijo(w, "detalle").visible);
        verify(!hijo(w, "pildora").visible);
        compare(w.full, w.natural([icono.width, temp.implicitWidth]));
    }

    function test_clima_detalle_con_maxima_y_minima() {
        iconos(1);
        const w = createTemporaryObject(cClima, caso, { look: "detalle", sample: clima });
        const detalle = hijo(w, "detalle");
        verify(seVe(detalle));
        compare(detalle.text, "máx 31° · mín 19°");
        verify(Qt.colorEqual(detalle.color, Theme.dim));
        iconos(1);
        const clasico = createTemporaryObject(cClima, caso, { look: "clasico", sample: clima });
        compare(w.full, clasico.full + w.gap + detalle.implicitWidth);
    }

    function test_clima_pildora() {
        iconos(1);
        const w = createTemporaryObject(cClima, caso, { look: "pildora", sample: clima });
        const fondo = hijo(w, "pildora");
        verify(seVe(fondo));
        verify(Qt.colorEqual(fondo.color, Theme.ter));
        compare(fondo.height, w.height - .6 * em);
        verify(Qt.colorEqual(hijo(w, "temperatura").color, Theme.onter));
        compare(w.full, 2 * .3 * em + .55 * em + hijo(w, "icono").width + .3 * em + hijo(w, "temperatura").implicitWidth + .8 * em);
    }

    function test_clima_con_muestra_no_consulta() {
        iconos(1);
        const w = createTemporaryObject(cClima, caso, { sample: clima });
        verify(w.shown);
        verify(!w.button);
        verify(!w.reloj.running);
        compare(pedidos(["weather"]), []);
        w.visible = false;
        w.visible = true;
        compare(pedidos(["weather"]), []);
    }

    function test_clima_de_verdad_con_maxima_y_minima() {
        Config.set("city", "Salta");
        Motion.still = true;
        const w = createTemporaryObject(cClima, caso, { look: "detalle" });
        verify(!w.shown);
        iconos(1);
        evento({ ev: "weather", city: "Salta", temp: 20, max: 24, min: 13, icon: "sunny", desc: "x" });
        verify(w.shown);
        verify(w.button);
        compare(hijo(w, "temperatura").text, "20°");
        compare(hijo(w, "detalle").text, "máx 24° · mín 13°");
        Config.set("city", "");
        Motion.still = true;
    }

    // Notificaciones.

    function test_avisos_insignia_como_antes() {
        iconos(1);
        const b = createTemporaryObject(cAvisos, caso, { look: "insignia", sample: { count: 3, arrive: 0 } });
        const insignia = hijo(b, "insignia");
        verify(seVe(insignia));
        verify(Qt.colorEqual(insignia.color, Theme.ter));
        compare(insignia.children[0].text, "3");
        verify(!hijo(b, "punto").visible);
        verify(!hijo(b, "contador").visible);
        const campana = hijo(b, "campana");
        compare(b.full, b.natural([campana.width, insignia.width]));
        b.sample = { count: 0, arrive: 0 };
        verify(!insignia.visible);
        compare(b.full, b.natural([campana.width]));
    }

    function test_avisos_punto_sin_numero() {
        iconos(1);
        const b = createTemporaryObject(cAvisos, caso, { look: "punto", sample: { count: 3, arrive: 0 } });
        const punto = hijo(b, "punto");
        verify(seVe(punto));
        compare(punto.children.length, 1);
        verify(Qt.colorEqual(punto.children[0].color, Theme.ter));
        verify(!hijo(b, "insignia").visible);
        verify(!hijo(b, "contador").visible);
        // Arriba a la derecha de la campana, sin ocupar lugar.
        const campana = hijo(b, "campana");
        compare(punto.x + 2, campana.width / 2 + .22 * em);
        compare(punto.y + 2, campana.height / 2 - .72 * em);
        compare(b.full, b.natural([campana.width]));
        b.sample = { count: 0, arrive: 0 };
        verify(!punto.visible);
    }

    function test_avisos_contador_numero_en_pildora() {
        iconos(1);
        const b = createTemporaryObject(cAvisos, caso, { look: "contador", sample: { count: 12, arrive: 0 } });
        const contador = hijo(b, "contador");
        verify(seVe(contador));
        verify(Qt.colorEqual(contador.color, Theme.pri));
        compare(contador.children[0].text, "12");
        verify(Qt.colorEqual(contador.children[0].color, Theme.onpri));
        compare(contador.height, b.height - .6 * em);
        verify(contador.width >= contador.height);
        verify(!hijo(b, "insignia").visible);
        const campana = hijo(b, "campana");
        compare(b.full, .85 * em + campana.width + b.gap + contador.width + .3 * em);
        b.sample = { count: 0, arrive: 0 };
        verify(!contador.visible);
        compare(b.full, b.natural([campana.width]));
    }

    function test_campanita_se_mece_cuando_llega_un_aviso() {
        iconos(1);
        const b = createTemporaryObject(cAvisos, caso, { sample: { count: 2, arrive: 0 } });
        Motion.still = false;
        verify(!b.swinging);
        // Otro número sin aviso nuevo no la mueve.
        b.sample = { count: 1, arrive: 0 };
        verify(!b.swinging);
        b.sample = { count: 3, arrive: 1 };
        verify(b.swinging);
        verify(!b.soft);
        tryVerify(() => Math.abs(b.angle) > 3, 1000);
        tryVerify(() => !b.swinging, 3000);
        compare(b.angle, 0);
    }

    function test_campanita_con_un_aviso_de_verdad() {
        iconos(1);
        Notifs.push({ id: 1, summary: "Viejo" }, null);
        const b = createTemporaryObject(cAvisos, caso, { look: "insignia" });
        Motion.still = false;
        // Lo que ya estaba no la mueve.
        verify(!b.swinging);
        Notifs.push({ id: 2, summary: "Hola" }, null);
        tryVerify(() => b.swinging, 500);
        tryVerify(() => !b.swinging, 3000);
        // Sacar el más nuevo no es un aviso que llega.
        Notifs.dismiss(Notifs.list[0].key);
        wait(50);
        verify(!b.swinging);
        // Si el globo sale de la campana, se mece cuando vuelve.
        b.morphed = true;
        Notifs.push({ id: 3, summary: "Otro" }, null);
        wait(50);
        verify(!b.swinging);
        b.morphed = false;
        verify(b.swinging);
        tryVerify(() => !b.swinging, 3000);
        // Con un panel abierto desde la campana no sale el globo: se mece enseguida.
        Panels.shown = { name: "notes", screen: "" };
        b.morphed = true;
        Notifs.push({ id: 5, summary: "Con el panel" }, null);
        tryVerify(() => b.swinging, 500);
        tryVerify(() => !b.swinging, 3000);
        b.morphed = false;
        wait(20);
        verify(!b.swinging);
        Panels.close();
        // Con el globo aparte (desprende), se mece enseguida.
        Config.set("abrir", "desprende");
        Motion.still = false;
        b.morphed = true;
        Notifs.push({ id: 4, summary: "Uno más" }, null);
        tryVerify(() => b.swinging, 500);
        b.morphed = false;
    }

    function test_campanita_cada_diez_segundos_mas_suave() {
        iconos(1);
        const b = createTemporaryObject(cAvisos, caso, { sample: { count: 2, arrive: 0 } });
        Motion.still = false;
        const cadaTanto = hijo(b, "cadaTanto");
        verify(cadaTanto.running);
        compare(cadaTanto.interval, 10000);
        cadaTanto.triggered();
        verify(b.swinging);
        verify(b.soft);
        let mayor = 0;
        tryVerify(() => {
            mayor = Math.max(mayor, Math.abs(b.angle));
            return !b.swinging;
        }, 3000);
        // La suave llega a menos de 6 grados.
        verify(mayor > 1 && mayor <= 6);
        // Solo mientras se ve.
        b.visible = false;
        verify(!cadaTanto.running);
        b.visible = true;
        verify(cadaTanto.running);
        // Sin avisos, no.
        b.sample = { count: 0, arrive: 0 };
        verify(!cadaTanto.running);
    }

    function test_campanita_quieta_sin_animar_con_calma_o_movimiento_reducido() {
        iconos(1);
        const b = createTemporaryObject(cAvisos, caso, { sample: { count: 2, arrive: 0 } });
        const cadaTanto = hijo(b, "cadaTanto");
        let n = 0;
        function llega() {
            b.sample = { count: 2, arrive: ++n };
            verify(!b.swinging);
            verify(!cadaTanto.running);
            compare(b.angle, 0);
        }
        Config.set("campana", "no");
        Motion.still = false;
        llega();
        Config.set("campana", "si");
        Config.set("calma", "si");
        verify(Motion.still);
        llega();
        Config.set("calma", "no");
        Motion.still = true;
        llega();
    }

    // Apagar.

    function test_apagar_estilos() {
        iconos(1);
        const p = createTemporaryObject(cApagar, caso, { look: "icono", sample: {} });
        compare(hijo(p, "icono").text, "power_settings_new");
        verify(!hijo(p, "texto").visible);
        verify(Qt.colorEqual(p.tint, Theme.glass));
        compare(p.full, p.natural([hijo(p, "icono").width]));
        // Acento: el fondo de error, también en la barra continua.
        p.look = "acento";
        verify(Qt.colorEqual(p.tint, Theme.err));
        Config.set("barra", "continua");
        verify(Qt.colorEqual(p.tint, Theme.err));
        p.look = "icono";
        verify(Qt.colorEqual(p.tint, "transparent"));
        Config.set("barra", "islas");
        p.look = "texto";
        const texto = hijo(p, "texto");
        verify(seVe(texto));
        compare(texto.text, "Apagar");
        compare(p.full, p.natural([hijo(p, "icono").width, texto.implicitWidth]));
    }

    // Bandeja.

    function test_bandeja_iconos_como_antes() {
        iconos(3);
        const t = createTemporaryObject(cBandeja, caso, { look: "iconos", sample: bandeja });
        verify(t.shown);
        const items = todos(t, "item");
        compare(items.length, 3);
        compare(items.map(i => hijo(i, "simbolo").text), bandeja.items);
        verify(!hijo(items[0], "recuadro").visible);
        verify(!hijo(t, "flecha").visible);
        compare(t.full, 2 * .85 * em + 3 * 1.2 * em + 2 * .5 * em);
    }

    function test_bandeja_recuadros_por_icono() {
        iconos(3);
        const t = createTemporaryObject(cBandeja, caso, { look: "recuadros", sample: bandeja });
        const items = todos(t, "item");
        const lado = t.height - .6 * em;
        for (const i of items) {
            verify(seVe(hijo(i, "recuadro")));
            compare(i.width, lado);
        }
        compare(t.full, 2 * .3 * em + 3 * lado + 2 * .25 * em);
    }

    function test_bandeja_plegada_abre_al_pasar_el_mouse() {
        iconos(4);
        const t = createTemporaryObject(cBandeja, caso, { look: "plegada", sample: bandeja });
        const caja = hijo(t, "iconos"), flecha = hijo(t, "flecha");
        verify(seVe(flecha));
        compare(flecha.text, "chevron_left");
        compare(caja.width, 0);
        compare(caja.opacity, 0);
        const cerrada = t.full;
        compare(cerrada, 2 * .55 * em + flecha.width);
        mouseMove(t, t.width - 2, t.height / 2);
        verify(t.open);
        compare(caja.width, Math.min(6 * em, 3 * 1.2 * em + 2 * .5 * em) + .45 * em);
        compare(caja.opacity, 1);
        compare(flecha.rotation, 180);
        // La isla crece: la barra la vuelve a ubicar.
        compare(t.full, cerrada + caja.width);
        mouseMove(caso, caso.width - 1, caso.height - 1);
        verify(!t.open);
        compare(caja.width, 0);
    }

    function test_bandeja_plegada_vista_previa_se_abre_sola() {
        iconos(4);
        const t = createTemporaryObject(cBandeja, caso, { look: "plegada", sample: bandeja });
        const sola = hijo(t, "abrirSola");
        verify(!sola.running);
        Motion.still = false;
        verify(sola.running);
        compare(sola.interval, 2200);
        sola.triggered();
        verify(t.open);
        sola.triggered();
        verify(!t.open);
        t.visible = false;
        verify(!sola.running);
    }

    function test_bandeja_de_verdad_y_con_muestra() {
        const t = createTemporaryObject(cBandeja, caso, { look: "recuadros" });
        verify(!t.shown);
        SystemTray.items = { values: [{ icon: "", onlyMenu: false, hasMenu: false }] };
        verify(t.shown);
        compare(todos(t, "item").length, 1);
        compare(hijo(todos(t, "item")[0], "simbolo").text, "");
        // El ícono de la app va con el color de los de la barra.
        verify(Qt.colorEqual(hijo(todos(t, "item")[0], "propio").color, Theme.on));
        // La muestra no mira la bandeja de verdad.
        iconos(3);
        const m = createTemporaryObject(cBandeja, caso, { sample: bandeja });
        compare(todos(m, "item").length, 3);
    }

    // Idioma.

    function test_idioma_texto_como_antes() {
        const l = createTemporaryObject(cIdioma, caso, { look: "texto", sample: { text: "ES" } });
        verify(l.shown);
        verify(!l.button);
        const codigo = hijo(l, "codigo");
        compare(codigo.text, "ES");
        verify(Qt.colorEqual(codigo.color, Theme.on));
        compare(codigo.font.weight, 600);
        compare(hijo(l, "icono"), null);
        verify(!hijo(l, "pildora").visible);
        compare(l.full, 2 * .85 * em + codigo.implicitWidth);
    }

    function test_idioma_es_con_icono() {
        iconos(1);
        const l = createTemporaryObject(cIdioma, caso, { look: "icono", sample: { text: "ES" } });
        const icono = hijo(l, "icono");
        verify(seVe(icono));
        compare(icono.text, "keyboard");
        compare(hijo(l, "codigo").text, "ES");
        compare(l.full, 2 * .85 * em + icono.width + .35 * em + hijo(l, "codigo").implicitWidth);
    }

    function test_idioma_pildora() {
        const l = createTemporaryObject(cIdioma, caso, { look: "pildora", sample: { text: "ES" } });
        const fondo = hijo(l, "pildora");
        verify(seVe(fondo));
        verify(Qt.colorEqual(fondo.color, Theme.pric));
        compare(fondo.height, l.height - .6 * em);
        const codigo = hijo(l, "codigo");
        verify(Qt.colorEqual(codigo.color, Theme.onpric));
        compare(codigo.font.weight, 750);
        compare(l.full, 2 * .3 * em + codigo.implicitWidth + 1.5 * em);
    }

    // Ajustes.

    function test_ajustes_icono_y_texto() {
        iconos(1);
        const a = createTemporaryObject(cAjustes, caso, { look: "icono", sample: {} });
        compare(hijo(a, "icono").text, "tune");
        verify(!hijo(a, "texto").visible);
        compare(a.full, a.natural([hijo(a, "icono").width]));
        a.look = "texto";
        const texto = hijo(a, "texto");
        verify(seVe(texto));
        compare(texto.text, "Ajustes");
        compare(hijo(a, "icono").text, "tune");
        compare(a.full, a.natural([hijo(a, "icono").width, texto.implicitWidth]));
    }

    function test_ajustes_el_engranaje_gira_al_pasar_el_mouse() {
        iconos(1);
        const a = createTemporaryObject(cAjustes, caso, { look: "giro" });
        const icono = hijo(a, "icono");
        compare(icono.text, "settings");
        compare(icono.rotation, 0);
        mouseMove(a, a.width / 2, a.height / 2);
        compare(icono.rotation, 90);
        mouseMove(caso, caso.width - 1, caso.height - 1);
        compare(icono.rotation, 0);
        // Con movimiento, gira de a poco hasta 90.
        Motion.still = false;
        mouseMove(a, a.width / 2, a.height / 2);
        verify(icono.rotation < 90);
        tryVerify(() => Math.abs(icono.rotation - 90) < .5, 3000);
        mouseMove(caso, caso.width - 1, caso.height - 1);
        // En los otros estilos no gira.
        Motion.still = true;
        a.look = "icono";
        mouseMove(a, a.width / 2, a.height / 2);
        compare(icono.rotation, 0);
        mouseMove(caso, caso.width - 1, caso.height - 1);
    }

    function test_ajustes_vista_previa_gira_sola() {
        iconos(1);
        const a = createTemporaryObject(cAjustes, caso, { look: "giro", sample: {} });
        const vuelta = hijo(a, "vuelta");
        verify(!vuelta.running);
        Motion.still = false;
        verify(vuelta.running);
        vuelta.triggered();
        tryVerify(() => Math.abs(a.angle - 90) < .5, 3000);
        a.visible = false;
        verify(!vuelta.running);
    }

    // Todos.

    // [componente, clave, estilos, muestra, íconos que carga con cada estilo].
    readonly property var modulos: [
        [cRun, "lanzador", ["icono", "texto", "puntos"], {}, [1, 1, 0]],
        [cTitulo, "titulo", ["texto", "icono", "pildora"], ventana, [0, 1, 1]],
        [cClima, "clima", ["clasico", "pildora", "detalle"], clima, [1, 1, 1]],
        [cAvisos, "avisos", ["insignia", "punto", "contador"], { count: 1, arrive: 0 }, [1, 1, 1]],
        [cApagar, "apagar", ["icono", "acento", "texto"], {}, [1, 1, 1]],
        [cBandeja, "bandeja", ["iconos", "recuadros", "plegada"], bandeja, [3, 3, 4]],
        [cIdioma, "idioma", ["texto", "icono", "pildora"], { text: "ES" }, [0, 1, 0]],
        [cAjustes, "ajustes", ["icono", "giro", "texto"], {}, [1, 1, 1]]
    ]

    function test_estilo_desconocido_es_el_de_fabrica() {
        for (const [c, clave, estilos, muestra, n] of modulos) {
            iconos(n[0]);
            const m = createTemporaryObject(c, caso, { look: "raro", sample: muestra });
            compare(m.style, estilos[0], clave);
        }
    }

    function test_por_defecto_sigue_la_config() {
        for (const [c, clave, estilos, muestra, n] of modulos) {
            iconos(n[0]);
            const m = createTemporaryObject(c, caso, { sample: muestra });
            compare(m.style, estilos[0], clave);
            // Los íconos que el estilo suma, y los que vuelven al volver al de fábrica.
            iconos(Math.max(0, n[2] - n[0]));
            Config.set(clave, estilos[2]);
            compare(m.style, estilos[2], clave);
            iconos(Math.max(0, n[0] - n[2]));
            Config.set(clave, estilos[0]);
            Motion.still = true;
        }
    }

    function test_cada_estilo_mide_lo_que_dibuja() {
        // Lo que ocupa cada estilo: cuenta lo que se ve y nada más, y cambia con el estilo.
        for (const [c, clave, estilos, muestra, n] of modulos) {
            const anchos = [];
            for (let i = 0; i < estilos.length; i++) {
                iconos(n[i]);
                const m = createTemporaryObject(c, caso, { look: estilos[i], sample: muestra });
                verify(m.shown, clave + " " + estilos[i]);
                verify(m.full > 0, clave + " " + estilos[i]);
                compare(m.implicitWidth, m.full, clave + " " + estilos[i]);
                verify(m.min <= m.full, clave + " " + estilos[i]);
                anchos.push(m.full);
            }
            // Acento solo cambia el color.
            if (clave === "apagar")
                compare(anchos[1], anchos[0]);
            else
                verify(anchos[1] !== anchos[0] || anchos[2] !== anchos[0], clave);
        }
    }

    // La barra con `isla` (selector `sel`) en la derecha, entre islas fijas, en un ancho `W`.
    function acomodar(isla, sel, W, conTitulo) {
        const fija = (s, w) => ({ sel: s, w: w, min: w });
        const der = [fija("#p-ctl", 90), { sel: sel, w: isla.full, min: isla.min, parts: isla.parts, cede: isla.cede === true }, fija("#rec", 60)];
        if (conTitulo)
            der.unshift({ sel: "#title", w: 16 * em, min: 2 * .85 * em });
        const z = { izq: [fija("#tags", 120)], cen: [fija("#p-clock", 110)], der: der };
        return B.fit(z, W, .5 * em, .4 * em);
    }

    // Lo que quedó a la vista no se encima ni se sale de la barra.
    function enOrden(r, W) {
        const a = Object.keys(r.x).map(s => [r.x[s], r.w[s]]).filter(e => e[1] > 0).sort((p, q) => p[0] - q[0]);
        return a.every((e, i) => e[0] >= -.01 && e[0] + e[1] <= W + 1 && (i === 0 || e[0] >= a[i - 1][0] + a[i - 1][1] - .01));
    }

    function test_la_barra_acomoda_cada_estilo() {
        const sel = { lanzador: "#p-run", titulo: "#title", clima: "#p-wea", avisos: "#p-bell", apagar: "#p-pow", bandeja: "#p-tray", idioma: "#p-lang", ajustes: "#p-set" };
        for (const [c, clave, estilos, muestra, n] of modulos) {
            for (let i = 0; i < estilos.length; i++) {
                iconos(n[i]);
                const m = createTemporaryObject(c, caso, { look: estilos[i], sample: muestra });
                for (let W = 700; W <= 1400; W += 25) {
                    const r = acomodar(m, sel[clave], W, false);
                    verify(enOrden(r, W), clave + " " + estilos[i] + " " + W);
                    // Si se ve, entre lo mínimo y lo entero.
                    const w = r.w[sel[clave]];
                    if (w !== undefined)
                        verify(w >= m.min - .01 && w <= m.full + .01, clave + " " + estilos[i] + " " + W);
                }
            }
        }
    }

    function test_bandeja_plegada_abierta_no_esconde_nada() {
        iconos(4);
        const t = createTemporaryObject(cBandeja, caso, { look: "plegada", sample: bandeja });
        const cerrada = t.full;
        for (const conTitulo of [false, true]) {
            const antes = [];
            for (let W = 500; W <= 1400; W += 10)
                antes.push(acomodar(t, "#p-tray", W, conTitulo));
            mouseMove(t, t.width - 2, t.height / 2);
            verify(t.open);
            verify(t.full > cerrada);
            compare(t.min, cerrada);
            for (let W = 500, i = 0; W <= 1400; W += 10, i++) {
                const r = acomodar(t, "#p-tray", W, conTitulo);
                // Lo escondido es lo mismo que con la bandeja cerrada.
                compare(r.hidden, antes[i].hidden, W + (conTitulo ? " con título" : ""));
                verify(enOrden(r, W), W);
                verify(r.w["#p-tray"] >= cerrada - .01, W);
            }
            mouseMove(caso, caso.width - 1, caso.height - 1);
            verify(!t.open);
        }
        // Con menos lugar que lo abierto, los íconos se recortan a lo que entra.
        mouseMove(t, t.width - 2, t.height / 2);
        const abierta = t.full;
        t.width = (cerrada + abierta) / 2;
        compare(hijo(t, "iconos").width, t.width - 2 * t.pad - hijo(t, "flecha").width);
        mouseMove(caso, caso.width - 1, caso.height - 1);
    }
}
