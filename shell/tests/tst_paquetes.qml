import QtQuick
import QtTest
import Quickshell
import Quickshell.Io
import "../core"
import "../panels"

// La pestaña Paquetes del lanzador: buscar en los repos oficiales y en AUR, la tarjeta con el
// comando, la contraseña de sudo y la salida de la instalación, que sigue con el lanzador cerrado.
// El núcleo se simula con eventos armados a mano (el protocolo de `pkg_*`).
TestCase {
    id: caso
    name: "Paquetes"
    when: windowShown
    width: 700
    height: 900
    visible: true

    property Item lanzador: null
    property int cierres: 0
    property var lanzadas: []
    // Con Qt < 6.7 Icon.qml no carga: cada ícono que se crea avisa, y el aviso es esperado.
    property bool sinIconos: false

    Component {
        id: panelLanzador

        Launcher {
            width: 600
        }
    }

    readonly property var btop: ({ name: "btop", version: "1.4.5-1", repo: "extra", desc: "Monitor de recursos", size: 1993216, votes: 0, installed: false, outdated: false })
    readonly property var bat: ({ name: "bat", version: "0.26.0-1", repo: "extra", desc: "cat con colores", size: 5 * 1048576, votes: 0, installed: true, outdated: false })
    readonly property var btopGit: ({ name: "btop-git", version: "r1820-1", repo: "aur", desc: "btop, versión de desarrollo", size: 0, votes: 12, installed: false, outdated: false })

    function app(nombre, extra) {
        return Object.assign({
            id: nombre, name: nombre, genericName: "", keywords: [], icon: "", noDisplay: false,
            runInTerminal: false, command: [nombre], workingDirectory: "", execute: () => caso.lanzadas.push(nombre)
        }, extra || {});
    }

    function evento(o) {
        Stub.proceso.stdout.read(JSON.stringify(o));
    }

    function mandados(cmd) {
        return Stub.proceso.escrito.map(l => JSON.parse(l)).filter(p => p.cmd === cmd);
    }

    function todos(nombre, item, lista) {
        const r = lista || [];
        const it = item || lanzador;
        if (it.objectName === nombre && it.visible)
            r.push(it);
        for (let i = 0; i < it.children.length; i++)
            todos(nombre, it.children[i], r);
        return r;
    }

    function uno(nombre) {
        const r = todos(nombre);
        compare(r.length, 1, nombre);
        return r[0];
    }

    // Un clic en lo que se ve con ese nombre, ya acomodado en su lugar.
    function tocar(nombre) {
        const it = uno(nombre);
        waitForItemPolished(it.parent);
        mouseClick(it);
    }

    function hay(nombre) {
        return todos(nombre).length > 0;
    }

    function filas() {
        return todos("pk-fila");
    }

    function iconos(n) {
        if (sinIconos)
            for (let i = 0; i < n; i++)
                ignoreWarning(new RegExp("Icon\\.qml.*variableAxes"));
    }

    // El ícono del campo de Apps y el de cada app (las de Paquetes van sin ícono si no cargan).
    function abrir() {
        iconos(4);
        lanzador = panelLanzador.createObject(caso);
        lanzador.panel = { name: "run", transient: false, close: () => caso.cierres++ };
    }

    // Busca `q` en Paquetes y devuelve el `id` del pedido.
    function buscar(q) {
        const antes = mandados("pkg_search").length;
        uno("pq").text = q;
        tryVerify(() => mandados("pkg_search").length === antes + 1);
        const p = mandados("pkg_search")[antes];
        compare(p.q, q);
        return p.id;
    }

    function resultados(id, origin, items, error) {
        evento({ ev: "pkg_results", id: id, origin: origin, items: items, error: error || "" });
    }

    // Busca "bt" y llegan btop y bat de los oficiales y btop-git de AUR.
    function conResultados() {
        keyClick(Qt.Key_Tab);
        const id = buscar("bt");
        resultados(id, "repo", [btop, bat]);
        resultados(id, "aur", [btopGit]);
        return id;
    }

    // Elige `item` en la lista.
    function elegir(nombre) {
        const f = filas().find(x => x.pkg.name === nombre);
        verify(f, nombre);
        waitForItemPolished(f.parent);
        mouseClick(f);
        verify(hay("pk-tarjeta") || hay("pk-salida"));
    }

    function escribirClave(texto) {
        for (const c of texto)
            keyClick(c);
    }

    // Instala btop con una contraseña buena; devuelve el `id`.
    function instalarBtop() {
        conResultados();
        elegir("btop");
        escribirClave("clave");
        keyClick(Qt.Key_Return);
        const p = mandados("pkg_install");
        const id = p[p.length - 1].id;
        evento({ ev: "pkg_state", id: id, state: "validando", phase: "", pct: 0, error: "", apps: [] });
        evento({ ev: "pkg_state", id: id, state: "corriendo", phase: "resolviendo", pct: 5, error: "", apps: [] });
        return id;
    }

    function terminar(id, estado, extra) {
        evento(Object.assign({ ev: "pkg_state", id: id, state: estado, phase: "", pct: 100, error: "", apps: [] }, extra || {}));
    }

    function initTestCase() {
        sinIconos = Qt.createComponent("../bar/Icon.qml").status === Component.Error;
        verify(Core);
        // Espera un poco a que se termine de escribir, aunque no haya movimiento; acá, nada.
        compare(Paquetes.espera, 250);
        Config.set("lengua", "es");
        Motion.still = true;
        // "Bat" se parece a bat, pero no es su id exacto.
        DesktopEntries.applications = { values: [app("btop", { name: "btop++" }), app("Mapas"), app("Bat", { id: "bat-viewer", name: "bat" })] };
    }

    function init() {
        Motion.still = true;
        Paquetes.espera = 0;
        cierres = 0;
        lanzadas = [];
        Quickshell.ejecutado = [];
        Stub.proceso.running = true;
        Stub.proceso.escrito = [];
        evento({ ev: "pkg_helper", aur: "paru" });
        Panels.shown = { name: "run", screen: "" };
        abrir();
    }

    function cleanup() {
        // Lo que quedó corriendo termina, para que el próximo test arranque limpio.
        if (Paquetes.running)
            terminar(Paquetes.job.id, "error", { error: "x" });
        Paquetes.dismiss();
        Paquetes.find("");
        lanzador.destroy();
        lanzador = null;
        Panels.close();
        Notifs.clear();
        wait(0);
    }

    // ---------- pestañas ----------

    function test_tabs_and_tab_key() {
        compare(lanzador.tab, "apps");
        compare(lanzador.ancho, 0);
        const pestanas = uno("pestanas");
        compare(pestanas.options.map(o => o[1]), ["Apps", "Paquetes"]);
        compare(pestanas.current, "apps");
        compare(uno("pie").text, "cambia entre Apps y Paquetes");
        keyClick(Qt.Key_Tab);
        compare(lanzador.tab, "paq");
        compare(pestanas.current, "paq");
        // En Paquetes el panel es más ancho, como `DF.run.w` del prototipo.
        compare(lanzador.ancho, 40);
        const pq = uno("pq");
        compare(pq.placeholder, "Buscar paquetes para instalar");
        tryVerify(() => pq.activeFocus);
        keyClick(Qt.Key_Tab);
        compare(lanzador.tab, "apps");
        verify(!hay("pq"));
        tryVerify(() => todos("campo-apps")[0].activeFocus);
        // Con un clic también.
        mouseClick(todos("pestana-paq", pestanas)[0]);
        compare(lanzador.tab, "paq");
    }

    function test_install_phrase_goes_to_packages() {
        const campo = uno("campo-apps");
        campo.text = "instalar btop";
        const fila = todos("fila-apps")[0];
        compare(fila.text, "Buscar «btop» en Paquetes");
        compare(fila.trailing, "Repos oficiales y AUR");
        verify(fila.selected);
        keyClick(Qt.Key_Return);
        compare(cierres, 0);
        compare(lanzador.tab, "paq");
        compare(uno("pq").text, "btop");
        tryVerify(() => mandados("pkg_search").length === 1);
        compare(mandados("pkg_search")[0].q, "btop");
    }

    // ---------- buscar ----------

    function test_empty_shows_hints() {
        keyClick(Qt.Key_Tab);
        compare(uno("pk-vacio").text, "Buscá un paquete: primero en los repos oficiales y después en AUR.");
        const pistas = todos("pk-pista");
        compare(pistas.map(p => p.text), ["btop", "neovim", "visual-studio-code-bin", "obsidian", "spotify"]);
        mouseClick(pistas[1]);
        compare(uno("pq").text, "neovim");
        tryVerify(() => mandados("pkg_search").length === 1);
        compare(mandados("pkg_search")[0].q, "neovim");
    }

    function test_grouped_results_repos_first() {
        keyClick(Qt.Key_Tab);
        const id = buscar("bt");
        // Mientras busca, los tres puntos en cada grupo.
        verify(hay("pk-buscando-repo"));
        verify(hay("pk-buscando-aur"));
        resultados(id, "repo", [btop, bat]);
        compare(uno("pk-titulo-repo").text, "Repos oficiales · 2");
        verify(!hay("pk-buscando-repo"));
        verify(hay("pk-buscando-aur"));
        compare(uno("pk-titulo-aur").text, "AUR");
        compare(filas().map(f => f.pkg.name), ["btop", "bat"]);
        // Lo de una búsqueda vieja no cuenta.
        resultados(id - 1, "aur", [btopGit]);
        verify(hay("pk-buscando-aur"));
        resultados(id, "aur", [btopGit]);
        verify(!hay("pk-buscando-aur"));
        compare(uno("pk-titulo-aur").text, "AUR · 1");
        compare(filas().map(f => f.pkg.name), ["btop", "bat", "btop-git"]);
        compare(filas().map(f => f.meta), ["1,9 MiB", "", "12 votos"]);
        compare(filas().map(f => f.pkg.installed), [false, true, false]);
        compare(todos("pk-instalado-fila").length, 1);
        compare(filas().map(f => f.selected), [true, false, false]);
    }

    function test_nothing_found_and_errors() {
        keyClick(Qt.Key_Tab);
        const id = buscar("zzz");
        resultados(id, "repo", []);
        resultados(id, "aur", [], "No se pudo hablar con AUR: sin conexión");
        compare(uno("pk-nada-repo").text, "Nada en core, extra ni multilib.");
        compare(uno("pk-nada-aur").text, "No se pudo hablar con AUR: sin conexión");
        compare(filas().length, 0);
        const id2 = buscar("zzzz");
        resultados(id2, "aur", []);
        compare(uno("pk-nada-aur").text, "Nada en AUR.");
    }

    function test_arrows_wrap_and_enter_opens_the_card() {
        conResultados();
        keyClick(Qt.Key_Up);
        compare(filas().map(f => f.selected), [false, false, true]);
        keyClick(Qt.Key_Down);
        keyClick(Qt.Key_Down);
        compare(filas().map(f => f.selected), [false, true, false]);
        keyClick(Qt.Key_Up);
        keyClick(Qt.Key_Return);
        verify(hay("pk-tarjeta"));
        compare(uno("pk-nombre").text, "btop");
        compare(uno("pk-comando").text, "sudo pacman -S --needed --noconfirm btop");
        const clave = uno("pk-clave");
        compare(clave.placeholder, "Contraseña de sudo");
        verify(clave.password);
        tryVerify(() => clave.activeFocus);
        compare(uno("pk-nota").text, "La contraseña solo se le pasa a sudo esta vez: no se guarda ni queda en ningún registro.");
        verify(!hay("pk-aviso-aur"));
        // Esc vuelve a la búsqueda (no cierra el lanzador).
        keyClick(Qt.Key_Escape);
        verify(!hay("pk-tarjeta"));
        compare(uno("pq").text, "bt");
        tryVerify(() => uno("pq").activeFocus);
        // Volver también.
        elegir("btop");
        tocar("pk-volver");
        verify(hay("pq"));
    }

    function test_aur_card_with_helper_and_pkgbuild() {
        conResultados();
        elegir("btop-git");
        compare(uno("pk-comando").text, "paru -S --needed --noconfirm btop-git");
        verify(uno("pk-aviso-aur").text.indexOf("--noconfirm") >= 0);
        // A paru o yay también les llega por sudo, no una sola vez.
        compare(uno("pk-nota").text, "La contraseña se le pasa a sudo durante esta instalación, también cuando paru o yay lo llaman: no se guarda ni queda en ningún registro.");
        const ver = uno("pk-ver-pkgbuild");
        compare(ver.text, "Ver PKGBUILD");
        verify(!hay("pk-pkgbuild"));
        mouseClick(ver);
        compare(mandados("pkg_pkgbuild").map(p => p.name), ["btop-git"]);
        compare(uno("pk-pkgbuild").text, "Bajando el PKGBUILD…");
        evento({ ev: "pkg_pkgbuild", name: "otro", text: "no", error: "" });
        compare(uno("pk-pkgbuild").text, "Bajando el PKGBUILD…");
        evento({ ev: "pkg_pkgbuild", name: "btop-git", text: "pkgname=btop-git\npkgver=r1820", error: "" });
        compare(uno("pk-pkgbuild").text, "pkgname=btop-git\npkgver=r1820");
        compare(uno("pk-pkgbuild").textFormat, Text.PlainText);
        compare(ver.text, "Ocultar PKGBUILD");
        mouseClick(ver);
        verify(!hay("pk-pkgbuild"));
        // Otra vez no lo vuelve a pedir.
        mouseClick(ver);
        compare(mandados("pkg_pkgbuild").length, 1);
        // Con yay, el comando es el de yay.
        evento({ ev: "pkg_helper", aur: "yay" });
        compare(uno("pk-comando").text, "yay -S --needed --noconfirm btop-git");
    }

    function test_pkgbuild_error() {
        keyClick(Qt.Key_Tab);
        const id = buscar("yay");
        resultados(id, "repo", []);
        resultados(id, "aur", [Object.assign({}, btopGit, { name: "yay-bin" })]);
        elegir("yay-bin");
        tocar("pk-ver-pkgbuild");
        evento({ ev: "pkg_pkgbuild", name: "yay-bin", text: "", error: "AUR no respondió." });
        compare(uno("pk-pkgbuild").text, "AUR no respondió.");
    }

    // Al abrir Paquetes y al terminar bien una instalación se vuelve a preguntar por paru o yay:
    // así AUR se puede instalar apenas se instala uno, sin reiniciar.
    function test_helper_is_asked_again() {
        evento({ ev: "pkg_helper", aur: "" });
        compare(mandados("pkg_helper").length, 0);
        const id = instalarBtop();
        compare(mandados("pkg_helper").length, 1);
        terminar(id, "ok");
        compare(mandados("pkg_helper").length, 2);
        evento({ ev: "pkg_helper", aur: "paru" });
        tocar("pk-otro");
        const otra = buscar("btop");
        resultados(otra, "repo", [btop]);
        resultados(otra, "aur", [btopGit]);
        elegir("btop-git");
        verify(!hay("pk-sin-ayudante"));
        compare(uno("pk-comando").text, "paru -S --needed --noconfirm btop-git");
        // Una que falla no pregunta.
        tocar("pk-volver");
        elegir("btop");
        escribirClave("clave");
        keyClick(Qt.Key_Return);
        const p = mandados("pkg_install");
        terminar(p[p.length - 1].id, "error", { error: "x" });
        compare(mandados("pkg_helper").length, 2);
    }

    function test_aur_without_helper() {
        evento({ ev: "pkg_helper", aur: "" });
        conResultados();
        // Los resultados de AUR se ven igual.
        compare(filas().map(f => f.pkg.name), ["btop", "bat", "btop-git"]);
        elegir("btop-git");
        compare(uno("pk-sin-ayudante").text, "Para AUR hace falta paru o yay.");
        verify(!hay("pk-clave"));
        verify(!hay("pk-instalar"));
        verify(!hay("pk-comando"));
        verify(hay("pk-volver"));
        // Los oficiales se instalan igual.
        tocar("pk-volver");
        elegir("btop");
        verify(hay("pk-clave"));
    }

    function test_already_installed() {
        conResultados();
        elegir("bat");
        compare(uno("pk-ya").text, "Ya está instalado");
        verify(!hay("pk-clave"));
        // bat no tiene app en el lanzador.
        verify(!hay("pk-abrir"));
        tocar("pk-volver");
        verify(hay("pq"));
        // btop sí (está en DesktopEntries), aunque llegue instalado.
        const id = buscar("btop");
        resultados(id, "repo", [Object.assign({}, btop, { installed: true })]);
        elegir("btop");
        tocar("pk-abrir");
        compare(lanzadas, ["btop"]);
        compare(cierres, 1);
    }

    // ---------- instalar ----------

    function test_password_is_cleared_and_sent_once() {
        conResultados();
        elegir("btop");
        const clave = uno("pk-clave");
        // Vacía no manda nada.
        tocar("pk-instalar");
        compare(mandados("pkg_install").length, 0);
        escribirClave("secreta");
        compare(clave.text, "secreta");
        keyClick(Qt.Key_Return);
        // El campo se vacía enseguida, siempre, y deshacer no la trae de vuelta.
        compare(clave.text, "");
        const entrada = todos("entrada", clave)[0];
        entrada.undo();
        compare(clave.text, "");
        keySequence(StandardKey.Undo);
        compare(clave.text, "");
        const p = mandados("pkg_install");
        compare(p.length, 1);
        compare(p[0].name, "btop");
        compare(p[0].origin, "repo");
        compare(p[0].password, "secreta");
        // No queda en ningún lado de la shell.
        verify(JSON.stringify(Paquetes.job).indexOf("secreta") < 0);
        verify(JSON.stringify(lanzador.res).indexOf("secreta") < 0);
        // Mientras prueba la contraseña.
        evento({ ev: "pkg_state", id: p[0].id, state: "validando", phase: "", pct: 0, error: "", apps: [] });
        compare(uno("pk-nota").text, "Probando la contraseña…");
        // Mientras tanto el botón no anda, y Enter igual vacía el campo.
        verify(!uno("pk-instalar").enabled);
        escribirClave("otra");
        keyClick(Qt.Key_Return);
        compare(clave.text, "");
        // Ya hay una en curso: no sale otra.
        compare(mandados("pkg_install").length, 1);
    }

    function test_install_button_also_clears() {
        conResultados();
        elegir("btop");
        escribirClave("conboton");
        tocar("pk-instalar");
        compare(uno("pk-clave").text, "");
        compare(mandados("pkg_install")[0].password, "conboton");
    }

    function test_wrong_password_shakes() {
        conResultados();
        elegir("btop");
        Motion.still = false;
        escribirClave("mala");
        keyClick(Qt.Key_Return);
        const id = mandados("pkg_install")[0].id;
        evento({ ev: "pkg_state", id: id, state: "validando", phase: "", pct: 0, error: "", apps: [] });
        evento({ ev: "pkg_state", id: id, state: "mal", phase: "", pct: 0, error: "", apps: [] });
        const clave = uno("pk-clave");
        verify(clave.bad);
        verify(uno("paquetes").sacudiendo);
        compare(uno("pk-mal").text, "Contraseña incorrecta.");
        compare(clave.text, "");
        tryVerify(() => clave.activeFocus);
        verify(Paquetes.job === null);
        verify(!hay("pk-salida"));
        // Se puede probar de nuevo.
        escribirClave("buena");
        keyClick(Qt.Key_Return);
        compare(mandados("pkg_install").length, 2);
        compare(mandados("pkg_install")[1].password, "buena");
    }

    function test_output_is_embedded_and_follows_the_end() {
        const id = instalarBtop();
        verify(!hay("pk-tarjeta"));
        compare(uno("pk-estado").text, "Resolviendo…");
        compare(uno("pk-nombre-salida").text, "btop");
        compare(uno("pk-sigue").text, "Podés cerrar el lanzador: la instalación sigue y te avisa cuando termina.");
        const salida = uno("pk-salida");
        compare(Paquetes.out.get(0).line, "$ sudo pacman -S --needed --noconfirm btop");
        for (let i = 0; i < 80; i++)
            evento({ ev: "pkg_out", id: id, line: i === 0 ? ":: Retrieving packages..." : "linea " + i });
        // Lo de otra instalación no se suma.
        evento({ ev: "pkg_out", id: id + 100, line: "ajena" });
        compare(salida.count, 81);
        compare(Paquetes.out.get(1).kind, "b");
        waitForItemPolished(salida);
        tryVerify(() => salida.contentHeight > salida.height && salida.atYEnd);
        // La persona sube con la rueda: ya no se va al final.
        mouseWheel(salida, salida.width / 2, salida.height / 2, 0, 1200);
        tryVerify(() => !salida.moving);
        verify(salida.contentY < salida.contentHeight - salida.height - 100);
        const arriba = salida.contentY;
        evento({ ev: "pkg_out", id: id, line: "otra" });
        waitForItemPolished(salida);
        wait(20);
        compare(salida.contentY, arriba);
        // Vuelve abajo: sigue otra vez.
        mouseWheel(salida, salida.width / 2, salida.height / 2, 0, -12000);
        tryVerify(() => !salida.moving);
        evento({ ev: "pkg_out", id: id, line: "y otra" });
        waitForItemPolished(salida);
        tryVerify(() => salida.atYEnd);
        // Avance y etapa.
        evento({ ev: "pkg_state", id: id, state: "corriendo", phase: "descargando", pct: 40, error: "", apps: [] });
        compare(uno("pk-estado").text, "Descargando…");
        compare(uno("pk-barra").pct, 40);
        // La pestaña dice que hay una instalación.
        compare(uno("pestanas").options[1][3], 1);
        // Escribir no toca la contraseña escondida ni la búsqueda; Tab sigue cambiando de pestaña.
        verify(uno("paquetes").activeFocus);
        keyClick("x");
        compare(Paquetes.query, "bt");
        keyClick(Qt.Key_Tab);
        compare(lanzador.tab, "apps");
        keyClick(Qt.Key_Tab);
        compare(lanzador.tab, "paq");
        verify(hay("pk-salida"));
        verify(uno("paquetes").activeFocus);
        // Las líneas son texto, no HTML.
        evento({ ev: "pkg_out", id: id, line: "<b>negrita</b>" });
        const textos = todos("pk-linea", salida.contentItem);
        verify(textos.length > 0);
        compare(textos[0].textFormat, Text.PlainText);
    }

    function test_output_keeps_the_last_2000_lines() {
        const id = instalarBtop();
        for (let i = 0; i < 2100; i++)
            evento({ ev: "pkg_out", id: id, line: "l" + i });
        compare(Paquetes.out.count, 2000);
        // La primera era el comando.
        compare(Paquetes.out.get(0).line, "l100");
        compare(Paquetes.out.get(1999).line, "l2099");
    }

    function test_reopen_during_install_shows_the_output() {
        const id = instalarBtop();
        evento({ ev: "pkg_out", id: id, line: "resolving dependencies..." });
        lanzador.destroy();
        Panels.close();
        wait(0);
        // Con el lanzador cerrado la salida sigue llegando.
        evento({ ev: "pkg_out", id: id, line: "installing btop..." });
        Panels.shown = { name: "run", screen: "" };
        abrir();
        compare(lanzador.tab, "paq");
        compare(lanzador.ancho, 40);
        compare(uno("pk-salida").count, 3);
        compare(uno("pk-estado").text, "Resolviendo…");
        // Terminada, vuelve a abrir en Apps, y Paquetes en la búsqueda.
        terminar(id, "ok");
        lanzador.destroy();
        abrir();
        compare(lanzador.tab, "apps");
        keyClick(Qt.Key_Tab);
        compare(uno("pq").text, "bt");
        verify(!hay("pk-salida"));
        // El paquete muestra cómo terminó.
        tryVerify(() => mandados("pkg_search").length === 2);
        resultados(mandados("pkg_search")[1].id, "repo", [btop]);
        elegir("btop");
        compare(uno("pk-estado").text, "btop quedó instalado");
    }

    function test_done_with_the_launcher_open_and_open_the_app() {
        const id = instalarBtop();
        terminar(id, "ok", { apps: [{ name: "btop++", desktop: "/usr/share/applications/btop.desktop" }] });
        // Abierto, no avisa.
        compare(Notifs.count, 0);
        compare(uno("pk-estado").text, "btop quedó instalado");
        compare(uno("pk-listo").text, "Listo: ya está en Apps");
        compare(uno("pk-barra").pct, 100);
        verify(!hay("pk-sigue"));
        compare(uno("pestanas").options[1][3], 0);
        tocar("pk-abrir");
        compare(lanzadas, ["btop"]);
        compare(cierres, 1);
    }

    function test_open_app_not_in_the_list_yet() {
        const id = instalarBtop();
        terminar(id, "ok", { apps: [{ name: "Nueva", desktop: "/usr/share/applications/org.nueva.App.desktop" }] });
        tocar("pk-abrir");
        compare(lanzadas, []);
        compare(Quickshell.ejecutado, [["gio", "launch", "/usr/share/applications/org.nueva.App.desktop"]]);
        compare(cierres, 1);
    }

    function test_search_another_after_done() {
        const id = instalarBtop();
        terminar(id, "ok");
        compare(uno("pk-listo").text, "Listo");
        verify(!hay("pk-abrir"));
        tocar("pk-otro");
        verify(hay("pq"));
        verify(Paquetes.job === null);
        tryVerify(() => uno("pq").activeFocus);
    }

    function test_failure_shows_the_reason() {
        const id = instalarBtop();
        terminar(id, "error", { error: "Otro programa está instalando: probá en un rato." });
        compare(uno("pk-estado").text, "No se pudo instalar");
        compare(uno("pk-fallo").text, "Otro programa está instalando: probá en un rato.");
        tocar("pk-otro");
        verify(hay("pq"));
    }

    function test_notice_when_the_launcher_is_closed() {
        const id = instalarBtop();
        lanzador.destroy();
        Panels.close();
        wait(0);
        terminar(id, "ok", { apps: [{ name: "btop++", desktop: "/usr/share/applications/btop.desktop" }] });
        compare(Notifs.count, 1);
        compare(Notifs.list[0].title, "Paquete instalado");
        compare(Notifs.list[0].body, "btop 1.4.5-1: ya está en Apps");
        compare(Notifs.list[0].symbol, "check_circle");
        abrir();
    }

    function test_notice_on_failure_when_closed() {
        const id = instalarBtop();
        Panels.close();
        terminar(id, "error", { error: "Ya hay una instalación en curso." });
        compare(Notifs.count, 1);
        compare(Notifs.list[0].title, "No se pudo instalar");
        compare(Notifs.list[0].body, "btop: Ya hay una instalación en curso.");
        compare(Notifs.list[0].symbol, "error");
    }

    // ---------- arreglos de la revisión ----------

    function test_results_stay_while_typing() {
        conResultados();
        compare(filas().map(f => f.pkg.name), ["btop", "bat", "btop-git"]);
        const antes = mandados("pkg_search").length;
        uno("pq").text = "btop";
        // Hasta que llega lo nuevo queda lo de antes: ni vacío ni los puntos de los oficiales.
        compare(filas().map(f => f.pkg.name), ["btop", "bat", "btop-git"]);
        verify(!hay("pk-buscando-repo"));
        verify(!hay("pk-nada-repo"));
        tryVerify(() => mandados("pkg_search").length === antes + 1);
        const id = mandados("pkg_search")[antes].id;
        compare(filas().map(f => f.pkg.name), ["btop", "bat", "btop-git"]);
        // AUR busca por internet: los tres puntos, con lo de antes debajo.
        verify(hay("pk-buscando-aur"));
        resultados(id, "repo", [btop]);
        compare(filas().map(f => f.pkg.name), ["btop", "btop-git"]);
        resultados(id, "aur", []);
        verify(!hay("pk-buscando-aur"));
        compare(filas().map(f => f.pkg.name), ["btop"]);
        // Sin texto, las sugerencias.
        uno("pq").text = "";
        verify(hay("pk-vacio"));
        compare(filas().length, 0);
    }

    function test_wrong_password_with_the_launcher_closed() {
        conResultados();
        elegir("btop");
        escribirClave("mala");
        keyClick(Qt.Key_Return);
        const id = mandados("pkg_install")[0].id;
        lanzador.destroy();
        Panels.close();
        wait(0);
        evento({ ev: "pkg_state", id: id, state: "mal", phase: "", pct: 0, error: "", apps: [] });
        compare(Notifs.count, 1);
        compare(Notifs.list[0].title, "Contraseña incorrecta.");
        compare(Notifs.list[0].body, "No se instaló btop.");
        // Al volver a abrir, la tarjeta de btop lo dice.
        Panels.shown = { name: "run", screen: "" };
        abrir();
        compare(lanzador.tab, "paq");
        compare(uno("pk-nombre").text, "btop");
        compare(uno("pk-mal").text, "Contraseña incorrecta.");
        verify(uno("pk-clave").bad);
        tryVerify(() => uno("pk-clave").activeFocus);
        // Una vez visto, la próxima vez abre en Apps.
        lanzador.destroy();
        abrir();
        compare(lanzador.tab, "apps");
    }

    function test_notice_on_the_apps_tab() {
        const id = instalarBtop();
        keyClick(Qt.Key_Tab);
        compare(lanzador.tab, "apps");
        terminar(id, "ok");
        compare(Notifs.count, 1);
        compare(Notifs.list[0].title, "Paquete instalado");
    }

    function test_notice_without_reason() {
        const id = instalarBtop();
        Panels.close();
        terminar(id, "error", { error: "" });
        compare(Notifs.list[0].body, "btop: Falló la instalación");
        Panels.shown = { name: "run", screen: "" };
        compare(uno("pk-fallo").text, "Falló la instalación");
    }

    function test_another_install_while_one_runs() {
        instalarBtop();
        keyClick(Qt.Key_Tab);
        uno("campo-apps").text = "instalar btop-git";
        keyClick(Qt.Key_Return);
        compare(lanzador.tab, "paq");
        // Pedido así, se ve la búsqueda aunque haya una instalación en curso.
        compare(uno("pq").text, "btop-git");
        tryVerify(() => mandados("pkg_search").length === 2);
        resultados(mandados("pkg_search")[1].id, "aur", [btopGit]);
        elegir("btop-git");
        compare(uno("pk-nota").text, "Ya hay una instalación en curso.");
        const boton = uno("pk-instalar");
        verify(!boton.enabled);
        escribirClave("clave");
        keyClick(Qt.Key_Return);
        compare(uno("pk-clave").text, "");
        compare(mandados("pkg_install").length, 1);
    }

    // Con la actualización del sistema en curso tampoco se instala: una a la vez.
    function test_blocked_during_a_system_update() {
        evento({ ev: "upd_list", checked: Date.now(), next: 0, repo: [{ name: "mesa", old: "1", new: "2", repo: "extra" }], aur: [], download: 0, checking: false, error: "" });
        verify(Actualizaciones.run("clave"));
        const upd = mandados("upd_run")[0].id;
        evento({ ev: "pkg_state", id: upd, state: "corriendo", phase: "instalando", pct: 30, error: "", apps: [] });
        conResultados();
        elegir("btop");
        compare(uno("pk-nota").text, "Se está actualizando el sistema.");
        verify(!uno("pk-instalar").enabled);
        escribirClave("clave");
        keyClick(Qt.Key_Return);
        compare(uno("pk-clave").text, "");
        compare(mandados("pkg_install").length, 0);
        // Terminada, ya se puede.
        evento({ ev: "pkg_state", id: upd, state: "ok", phase: "", pct: 100, error: "", apps: [] });
        verify(uno("pk-instalar").enabled);
        Notifs.clear();
    }

    function test_open_only_by_exact_id() {
        // bat está instalado, pero la app "bat-viewer" no es la suya.
        conResultados();
        elegir("bat");
        verify(!hay("pk-abrir"));
        tocar("pk-volver");
        const id = buscar("btop");
        resultados(id, "repo", [Object.assign({}, btop, { installed: true })]);
        elegir("btop");
        verify(hay("pk-abrir"));
    }

    function test_open_ignores_odd_paths() {
        const id = instalarBtop();
        terminar(id, "ok", { apps: [{ name: "Rara", desktop: "/tmp/../usr/share/applications/rara.desktop" }] });
        tocar("pk-abrir");
        compare(Quickshell.ejecutado, []);
        compare(lanzadas, []);
        compare(cierres, 0);
    }

    function test_open_from_home_applications() {
        const id = instalarBtop();
        terminar(id, "ok", { apps: [{ name: "Mía", desktop: "/home/prueba/.local/share/applications/mia.desktop" }] });
        tocar("pk-abrir");
        compare(Quickshell.ejecutado, [["gio", "launch", "/home/prueba/.local/share/applications/mia.desktop"]]);
    }

    function test_escape_goes_back_from_cards_without_a_field() {
        conResultados();
        elegir("bat");
        tryVerify(() => uno("paquetes").activeFocus);
        keyClick(Qt.Key_Escape);
        verify(hay("pq"));
        evento({ ev: "pkg_helper", aur: "" });
        elegir("btop-git");
        verify(hay("pk-sin-ayudante"));
        keyClick(Qt.Key_Escape);
        verify(hay("pq"));
        evento({ ev: "pkg_helper", aur: "paru" });
        // La salida terminada también vuelve (y deja de mostrarse).
        elegir("btop");
        escribirClave("clave");
        keyClick(Qt.Key_Return);
        const id = mandados("pkg_install")[0].id;
        evento({ ev: "pkg_state", id: id, state: "corriendo", phase: "", pct: 5, error: "", apps: [] });
        terminar(id, "ok");
        keyClick(Qt.Key_Escape);
        verify(hay("pq"));
        verify(Paquetes.job === null);
    }

    // ---------- el núcleo ----------

    function test_core_restart_ends_the_install_with_error() {
        const id = instalarBtop();
        Panels.close();
        Stub.proceso.started();
        compare(Paquetes.job.state, "error");
        compare(Paquetes.job.error, "Se reinició el núcleo de Smooty y no se sabe cómo terminó la instalación.");
        verify(!Paquetes.running);
        compare(Notifs.count, 1);
        compare(Notifs.list[0].title, "No se pudo instalar");
        // Lo que llegue después de esa instalación no cambia nada.
        terminar(id, "ok");
        compare(Paquetes.job.state, "error");
    }

    // Un pedido que el núcleo no pudo leer mientras se espera la instalación: no llega ningún
    // estado, así que termina con error en vez de quedar probando la contraseña.
    function test_invalid_request_ends_the_pending_install() {
        conResultados();
        elegir("btop");
        escribirClave("clave");
        keyClick(Qt.Key_Return);
        compare(Paquetes.job.state, "validando");
        ignoreWarning("smooty-core: pedido inválido: invalid type: integer `1`, expected a string at line 1 column 20");
        evento({ ev: "error", msg: "pedido inválido: invalid type: integer `1`, expected a string at line 1 column 20" });
        compare(Paquetes.job.state, "error");
        compare(Paquetes.job.error, "El núcleo de Smooty no entendió el pedido de instalación.");
        verify(!Paquetes.running);
        compare(uno("pk-fallo").text, "El núcleo de Smooty no entendió el pedido de instalación.");
        // Lo que llegue después de esa instalación no cambia nada.
        const p = mandados("pkg_install");
        terminar(p[p.length - 1].id, "ok");
        compare(Paquetes.job.state, "error");
        // Una instalación de la que ya llegó un estado no es la del pedido inválido.
        tocar("pk-otro");
        const otra = buscar("btop");
        resultados(otra, "repo", [btop]);
        elegir("btop");
        escribirClave("clave");
        keyClick(Qt.Key_Return);
        const q = mandados("pkg_install");
        const id = q[q.length - 1].id;
        evento({ ev: "pkg_state", id: id, state: "corriendo", phase: "resolviendo", pct: 5, error: "", apps: [] });
        ignoreWarning("smooty-core: pedido inválido: EOF while parsing");
        evento({ ev: "error", msg: "pedido inválido: EOF while parsing" });
        compare(Paquetes.job.state, "corriendo");
        terminar(id, "ok");
        compare(Paquetes.job.state, "ok");
    }

    function test_core_restart_ends_the_search() {
        keyClick(Qt.Key_Tab);
        const id = buscar("bt");
        resultados(id, "repo", [btop]);
        Stub.proceso.started();
        verify(!hay("pk-buscando-aur"));
        compare(uno("pk-nada-aur").text, "Se reinició el núcleo de Smooty. Probá de nuevo.");
        compare(filas().map(f => f.pkg.name), ["btop"]);
    }

    function test_without_core_everything_ends() {
        keyClick(Qt.Key_Tab);
        Stub.proceso.running = false;
        uno("pq").text = "bt";
        tryVerify(() => hay("pk-nada-aur"));
        compare(uno("pk-nada-repo").text, "El núcleo de Smooty no está corriendo.");
        compare(uno("pk-nada-aur").text, "El núcleo de Smooty no está corriendo.");
        Stub.proceso.running = true;
    }
}
