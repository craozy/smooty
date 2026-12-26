import QtQuick
import QtTest
import Quickshell
import Quickshell.Io
import "../core"
import "../bar"
import "../panels"

// Las actualizaciones: la isla con sus estilos, el panel con la lista y «Actualizar todo», que
// sigue como una instalación de Paquetes (la contraseña, la salida embebida, el aviso al terminar).
// El núcleo se simula con eventos armados a mano (`upd_list`, `pkg_state`, `pkg_out`).
TestCase {
    id: caso
    name: "Actualizaciones"
    when: windowShown
    width: 700
    height: 900
    visible: true

    Component {
        id: cIsla
        Updates {}
    }

    Component {
        id: cPanel
        UpdatesPanel {
            width: 480
        }
    }

    readonly property bool sinIconos: Qt.createComponent("../bar/Icon.qml").status === Component.Error
    readonly property var linux: ({ name: "linux", old: "6.18.1.arch1-1", new: "6.18.2.arch1-1", repo: "core" })
    readonly property var firmware: ({ name: "linux-firmware", old: "20251125-1", new: "20251211-1", repo: "core" })
    readonly property var mesa: ({ name: "mesa", old: "1:25.3.1-1", new: "1:25.3.2-1", repo: "extra" })
    readonly property var paru: ({ name: "paru-bin", old: "2.1.0-1", new: "2.1.0-2", repo: "aur" })

    property Item panel: null

    function iconos(n) {
        if (sinIconos)
            for (let i = 0; i < n; i++)
                ignoreWarning(new RegExp("Icon\\.qml.*variableAxes"));
    }

    function evento(o) {
        Stub.proceso.stdout.read(JSON.stringify(o));
    }

    function mandados(cmd) {
        return Stub.proceso.escrito.map(l => JSON.parse(l)).filter(p => p.cmd === cmd);
    }

    function lista(repo, aur, extra) {
        evento(Object.assign({ ev: "upd_list", checked: Date.now() - 12 * 60000, next: Date.now() + 348 * 60000, repo: repo, aur: aur, download: 612.4 * 1048576, checking: false, error: "" }, extra || {}));
    }

    function todos(nombre, item, out) {
        const r = out || [];
        const it = item || panel;
        if (it.objectName === nombre && it.visible)
            r.push(it);
        for (let i = 0; i < it.children.length; i++)
            todos(nombre, it.children[i], r);
        return r;
    }

    function uno(nombre, item) {
        const r = todos(nombre, item);
        compare(r.length, 1, nombre);
        return r[0];
    }

    function hay(nombre, item) {
        return todos(nombre, item).length > 0;
    }

    // Visible de verdad: el item y todos los de arriba.
    function seVe(item) {
        for (let i = item; i !== null; i = i.parent) {
            if (!i.visible)
                return false;
        }
        return true;
    }

    function tocar(nombre) {
        const it = uno(nombre);
        waitForItemPolished(it.parent);
        mouseClick(it);
    }

    function abrir() {
        panel = createTemporaryObject(cPanel, caso);
        panel.panel = { name: "upd", transient: false, close: () => {} };
        Panels.shown = { name: "upd", screen: "" };
        return panel;
    }

    // Abre el panel con tres pendientes, va a Actualizar todo y manda la contraseña. Devuelve el id.
    function actualizar(clave) {
        lista([linux, mesa], [paru]);
        abrir();
        tocar("actualizar-todo");
        compare(panel.vista, "conf");
        const campo = uno("up-clave");
        tryVerify(() => campo.activeFocus);
        for (const c of clave)
            keyClick(c);
        keyClick(Qt.Key_Return);
        compare(campo.text, "");
        const p = mandados("upd_run");
        compare(p.length, 1);
        compare(p[0].password, clave);
        // La tarjeta muestra lo de AUR: el núcleo lo corre.
        compare(p[0].aur, true);
        return p[0].id;
    }

    function estado(id, state, extra) {
        evento(Object.assign({ ev: "pkg_state", id: id, state: state, phase: "", pct: 0, error: "", apps: [] }, extra || {}));
    }

    function initTestCase() {
        verify(Core);
        verify(Stub.proceso);
    }

    function init() {
        Config.set("lengua", "es");
        Config.set("actualiz", "icono");
        Config.set("ocultarAct", "si");
        Config.set("incAur", "si");
        // Después de Config.set: cada cambio de la config vuelve a poner `still` según `calma`.
        Motion.still = true;
        evento({ ev: "pkg_helper", aur: "paru" });
        Actualizaciones.job = null;
        Actualizaciones.wrongPending = false;
        Notifs.clear();
        Stub.proceso.escrito = [];
    }

    function cleanup() {
        Panels.close();
        panel = null;
        Motion.still = false;
        // Lo que haya quedado corriendo termina, para el próximo test.
        if (Actualizaciones.running)
            estado(Actualizaciones.job.id, "error");
        Notifs.clear();
    }

    // ---------- la isla ----------

    function test_isla_estilos() {
        iconos(1);
        const a = createTemporaryObject(cIsla, caso, { look: "icono", sample: { count: 23 } });
        verify(seVe(uno("insignia", a)));
        compare(uno("cifra", a).text, "23");
        verify(!hay("numero", a));
        verify(!hay("punto", a));
        a.look = "numero";
        verify(seVe(uno("numero", a)));
        verify(!seVe(findChild(a, "icono")));
        verify(!hay("insignia", a));
        a.look = "punto";
        verify(seVe(uno("punto", a)));
        verify(!hay("insignia", a));
        // Sin pendientes, Solo número muestra el ícono.
        a.look = "numero";
        a.sample = { count: 0 };
        verify(!hay("numero", a));
        verify(seVe(uno("icono", a)));
        // Más angosta sin número.
        const sinNumero = a.full;
        a.sample = { count: 23 };
        verify(a.full > sinNumero);
    }

    function test_isla_se_esconde_sin_actualizaciones() {
        iconos(1);
        lista([], []);
        const a = createTemporaryObject(cIsla, caso);
        compare(a.count, 0);
        compare(a.shown, false);
        Config.set("ocultarAct", "no");
        compare(a.shown, true);
        Config.set("ocultarAct", "si");
        lista([linux, mesa], [paru]);
        compare(a.shown, true);
        compare(a.count, 3);
        // AUR cuenta solo si se incluye.
        Config.set("incAur", "no");
        compare(a.count, 2);
        // Con el panel abierto se ve aunque no haya.
        lista([], []);
        compare(a.shown, false);
        Panels.shown = { name: "upd", screen: "" };
        compare(a.shown, true);
    }

    function test_mientras_actualiza_el_icono_baja_y_sube() {
        iconos(1);
        Motion.still = false;
        const a = createTemporaryObject(cIsla, caso, { sample: { count: 3, running: true } });
        verify(findChild(a, "rebote").running);
        a.sample = { count: 3, running: false };
        verify(!findChild(a, "rebote").running);
        // Con movimiento reducido, quieto.
        Motion.still = true;
        a.sample = { count: 3, running: true };
        verify(!findChild(a, "rebote").running);
    }

    // ---------- el panel ----------

    function test_lista_con_el_kernel_y_aur() {
        lista([linux, firmware, mesa], [paru]);
        abrir();
        compare(panel.vista, "list");
        const filas = todos("up-fila");
        compare(filas.map(f => f.pkg.name), ["linux", "linux-firmware", "mesa", "paru-bin"]);
        // «kernel» solo en el kernel, no en el firmware.
        compare(filas.map(f => seVe(findChild(f, "kernel"))), [true, false, false, false]);
        compare(todos("up-titulo").map(t => t.text), ["Repos oficiales · 3", "AUR · 1"]);
        compare(uno("para-bajar").text, "612 MiB para bajar");
        compare(uno("revisado").text, "Revisado hace 12 min · la próxima en 5 h 48 min");
        // Sin AUR, solo los oficiales y lo dice.
        Config.set("incAur", "no");
        compare(todos("up-fila").length, 3);
        compare(uno("para-bajar").text, "612 MiB para bajar · sin AUR");
    }

    function test_revisar_ahora() {
        lista([mesa], []);
        abrir();
        tocar("revisar");
        compare(mandados("upd_check").length, 1);
        compare(uno("revisado").text, "Buscando actualizaciones…");
        verify(!uno("revisar").enabled);
        // Llega la lista nueva.
        lista([mesa, linux], [], { checked: Date.now() });
        compare(uno("revisado").text, "Revisado recién · la próxima en 5 h 48 min");
        compare(todos("up-fila").length, 2);
        // Lo que manda el núcleo mientras revisa también lo dice.
        lista([mesa, linux], [], { checking: true });
        compare(uno("revisado").text, "Buscando actualizaciones…");
    }

    function test_sin_red_o_sin_pacman_contrib_lo_dice_y_conserva_la_lista() {
        lista([mesa], [], { error: "Falta pacman-contrib para revisar actualizaciones." });
        abrir();
        compare(uno("error-revisar").text, "Falta pacman-contrib para revisar actualizaciones.");
        compare(todos("up-fila").length, 1);
        // Falló solo lo de AUR: la lista de los oficiales y el error como nota.
        lista([mesa, linux], [], { error: "No se pudo revisar AUR." });
        compare(todos("up-fila").length, 2);
        verify(hay("actualizar-todo"));
        compare(uno("error-revisar").text, "No se pudo revisar AUR.");
    }

    function test_al_dia() {
        lista([], [paru]);
        Config.set("incAur", "no");
        abrir();
        verify(hay("al-dia"));
        compare(uno("al-dia-nota").text, "No hay paquetes para actualizar");
        compare(uno("aur-afuera").text, "AUR tiene 1 pendientes, pero no se incluye: lo cambiás en Ajustes del módulo.");
        verify(!hay("actualizar-todo"));
        verify(!hay("reiniciar"));
    }

    function test_actualizar_todo_con_la_contrasena() {
        const id = actualizar("clave");
        // El comando exacto, con AUR.
        compare(uno("up-comando").text, "sudo pacman -Syu --noconfirm\nparu -Sua --noconfirm");
        compare(uno("up-resumen").text, "2 de los repos oficiales y 1 de AUR · 612 MiB para bajar · incluye el kernel");
        verify(hay("up-aviso-aur"));
        // Mientras prueba la contraseña sigue en la tarjeta.
        estado(id, "validando");
        compare(panel.vista, "conf");
        compare(uno("up-nota").text, "Probando la contraseña…");
        // Corre: la salida, más ancha.
        estado(id, "corriendo", { phase: "descargando", pct: 30 });
        compare(panel.vista, "run");
        compare(panel.ancho, 34);
        compare(uno("up-estado").text, "Descargando…");
        compare(uno("up-barra").pct, 30);
        verify(hay("up-sigue"));
        evento({ ev: "pkg_out", id: id, line: ":: Synchronizing package databases..." });
        evento({ ev: "pkg_out", id: id, line: "(1/3) upgrading linux" });
        compare(uno("up-salida").count, 3);
        compare(Actualizaciones.out.get(0).line, "$ sudo pacman -Syu --noconfirm");
        compare(Actualizaciones.out.get(1).kind, "b");
        compare(Actualizaciones.out.get(2).kind, "i");
        evento({ ev: "pkg_out", id: id, line: "$ paru -Sua --noconfirm" });
        // Termina con el kernel: en 0, aviso y «conviene reiniciar».
        estado(id, "ok", { pct: 100, reboot: true });
        compare(Actualizaciones.count, 0);
        compare(uno("up-estado").text, "Sistema actualizado");
        compare(uno("up-listo").text, "Listo: 3 paquetes actualizados");
        compare(uno("up-reiniciar").text, "Conviene reiniciar: se actualizó el kernel");
        compare(Notifs.list[0].title, "Sistema actualizado: conviene reiniciar");
        compare(Notifs.list[0].body, "Se actualizó el kernel");
        tocar("up-ver");
        compare(panel.vista, "list");
        compare(uno("al-dia-nota").text, "Se actualizaron 3 paquetes. Conviene reiniciar: se actualizó el kernel");
        // Reiniciar abre Apagar.
        tocar("reiniciar");
        compare(Panels.current, "pow");
    }

    // El comando de AUR lo manda el núcleo con la salida, justo antes de correrlo: la shell no lo
    // adivina por la etapa (mkinitcpio, a mitad de pacman, parece una compilación).
    function test_la_salida_muestra_el_comando_de_aur() {
        const id = actualizar("clave");
        estado(id, "corriendo", { phase: "instalando", pct: 40 });
        evento({ ev: "pkg_out", id: id, line: "==> Starting build: '6.18.2-arch1-1'" });
        estado(id, "corriendo", { phase: "compilando", pct: 45 });
        estado(id, "corriendo", { phase: "pkgbuild", pct: 70 });
        compare(Actualizaciones.out.count, 2);
        compare(Actualizaciones.out.get(1).line, "==> Starting build: '6.18.2-arch1-1'");
        evento({ ev: "pkg_out", id: id, line: "$ paru -Sua --noconfirm" });
        compare(Actualizaciones.out.count, 3);
        compare(Actualizaciones.out.get(2).line, "$ paru -Sua --noconfirm");
    }

    // Sin paru ni yay, lo de AUR no se puede actualizar: no cuenta, no se lista, y lo dice.
    function test_sin_ayudante_aur_no_cuenta() {
        evento({ ev: "pkg_helper", aur: "" });
        lista([linux, mesa], [paru]);
        compare(Actualizaciones.count, 2);
        abrir();
        compare(todos("up-fila").map(f => f.pkg.name), ["linux", "mesa"]);
        compare(uno("aur-afuera").text, "AUR tiene 1 pendientes, pero hace falta paru o yay para actualizarlos.");
        compare(uno("para-bajar").text, "612 MiB para bajar · sin AUR");
        tocar("actualizar-todo");
        compare(uno("up-comando").text, "sudo pacman -Syu --noconfirm");
        compare(uno("up-resumen").text, "2 de los repos oficiales · 612 MiB para bajar · incluye el kernel");
        verify(!hay("up-aviso-aur"));
        const campo = uno("up-clave");
        tryVerify(() => campo.activeFocus);
        keyClick("x");
        keyClick(Qt.Key_Return);
        const id = mandados("upd_run")[0].id;
        // La tarjeta no mostraba lo de AUR: el núcleo no lo corre.
        compare(mandados("upd_run")[0].aur, false);
        estado(id, "corriendo", { phase: "pkgbuild", pct: 50 });
        // Sin comando de AUR que mostrar.
        compare(Actualizaciones.out.count, 1);
        estado(id, "ok", { pct: 100 });
        // Lo de AUR queda pendiente.
        compare(Actualizaciones.list.aur.map(p => p.name), ["paru-bin"]);
        compare(Actualizaciones.count, 0);
    }

    // Recién actualizado, el núcleo vuelve a revisar: lo que ya se actualizó lo saca él antes de
    // avisar que revisa (ver `Checker::check`). La shell muestra lo que manda el núcleo, también
    // si la revisión falla.
    function test_la_revision_de_despues_muestra_lo_que_manda_el_nucleo() {
        iconos(1);
        const a = createTemporaryObject(cIsla, caso);
        const id = actualizar("clave");
        estado(id, "corriendo", { phase: "instalando", pct: 50 });
        compare(a.count, 3);
        evento({ ev: "pkg_out", id: id, line: "$ paru -Sua --noconfirm" });
        estado(id, "ok", { pct: 100 });
        compare(a.count, 0);
        lista([], [], { checking: true });
        compare(a.count, 0);
        verify(Actualizaciones.checking);
        lista([], [], { error: "No se pudieron revisar las actualizaciones: revisá la conexión y probá de nuevo." });
        compare(a.count, 0);
        verify(!Actualizaciones.checking);
        compare(Actualizaciones.list.error, "No se pudieron revisar las actualizaciones: revisá la conexión y probá de nuevo.");
    }

    // Con «Incluir AUR» apagado, o sin nada de AUR pendiente, la tarjeta no lo muestra y el
    // núcleo no lo corre.
    function test_sin_aur_en_la_tarjeta_el_nucleo_no_lo_corre() {
        Config.set("incAur", "no");
        Motion.still = true;
        lista([linux, mesa], [paru]);
        verify(Actualizaciones.run("clave"));
        compare(mandados("upd_run")[0].aur, false);
        estado(mandados("upd_run")[0].id, "ok", { pct: 100 });
        Config.set("incAur", "si");
        Motion.still = true;
        lista([linux, mesa], []);
        verify(Actualizaciones.run("clave"));
        compare(mandados("upd_run")[1].aur, false);
        estado(mandados("upd_run")[1].id, "ok", { pct: 100 });
    }

    function test_sin_kernel_no_pide_reiniciar() {
        const id = actualizar("clave");
        estado(id, "corriendo", { phase: "instalando", pct: 50 });
        evento({ ev: "pkg_out", id: id, line: "$ paru -Sua --noconfirm" });
        estado(id, "ok", { pct: 100, reboot: false });
        verify(!hay("up-reiniciar"));
        compare(Notifs.list[0].title, "Sistema actualizado");
        compare(Notifs.list[0].body, "3 paquetes actualizados");
    }

    // La tarjeta incluía lo de AUR pero el núcleo no lo corrió (se apagó «Incluir AUR» o ya no
    // estaba el ayudante): cuenta solo lo que corrió y lo de AUR queda pendiente.
    function test_cuenta_lo_que_de_verdad_corrio() {
        const id = actualizar("clave");
        estado(id, "corriendo", { phase: "instalando", pct: 50 });
        evento({ ev: "pkg_out", id: id, line: "(1/2) upgrading mesa" });
        compare(uno("up-cuantos").text, "3 paquetes");
        estado(id, "ok", { pct: 100, reboot: false });
        compare(uno("up-listo").text, "Listo: 2 paquetes actualizados");
        compare(Notifs.list[0].body, "2 paquetes actualizados");
        compare(Actualizaciones.list.aur.map(p => p.name), ["paru-bin"]);
        compare(Actualizaciones.count, 1);
    }

    // pacman actualizó el kernel y después falló lo de AUR: el error y «conviene reiniciar».
    function test_falla_aur_despues_del_kernel() {
        const id = actualizar("clave");
        estado(id, "corriendo", { phase: "compilando", pct: 80 });
        estado(id, "error", { pct: 80, error: "Falló paru", reboot: true });
        compare(uno("up-fallo").text, "Falló paru");
        compare(uno("up-reiniciar").text, "Conviene reiniciar: se actualizó el kernel");
        tocar("up-reiniciar-btn");
        compare(Panels.current, "pow");
    }

    function test_contrasena_incorrecta() {
        const id = actualizar("mala");
        estado(id, "validando");
        estado(id, "mal");
        compare(panel.vista, "conf");
        compare(uno("up-mal").text, "Contraseña incorrecta.");
        verify(uno("up-clave").bad);
        tryVerify(() => uno("up-clave").activeFocus);
        compare(Actualizaciones.job, null);
        // Con el panel abierto no hace falta el aviso.
        compare(Notifs.list.length, 0);
        // Esc vuelve a la lista.
        keyClick(Qt.Key_Escape);
        compare(panel.vista, "list");
    }

    function test_sigue_con_el_panel_cerrado_y_avisa() {
        const id = actualizar("clave");
        estado(id, "corriendo", { phase: "instalando", pct: 40 });
        panel.destroy();
        panel = null;
        Panels.close();
        evento({ ev: "pkg_out", id: id, line: "(2/3) upgrading mesa" });
        // Al volver, se ve la salida.
        abrir();
        compare(panel.vista, "run");
        compare(uno("up-salida").count, 2);
        panel.destroy();
        panel = null;
        Panels.close();
        estado(id, "error", { error: "pacman está ocupado: otra instalación o actualización está corriendo." });
        compare(Notifs.list[0].title, "No se pudo actualizar");
        compare(Notifs.list[0].body, "pacman está ocupado: otra instalación o actualización está corriendo.");
    }

    function test_contrasena_incorrecta_con_el_panel_cerrado() {
        const id = actualizar("mala");
        panel.destroy();
        panel = null;
        Panels.close();
        estado(id, "mal");
        compare(Notifs.list[0].title, "Contraseña incorrecta.");
        compare(Notifs.list[0].body, "No se actualizó el sistema.");
        abrir();
        compare(panel.vista, "conf");
        compare(uno("up-mal").text, "Contraseña incorrecta.");
    }

    function test_si_el_nucleo_se_reinicia_termina_con_error() {
        const id = actualizar("clave");
        estado(id, "corriendo", { phase: "instalando", pct: 40 });
        Stub.proceso.started();
        compare(Actualizaciones.job.state, "error");
        compare(uno("up-fallo").text, "Se reinició el núcleo de Smooty y no se sabe cómo terminó la actualización.");
        verify(!Core.pkgBusy);
    }

    function test_una_instalacion_a_la_vez() {
        const id = actualizar("clave");
        estado(id, "corriendo", { phase: "instalando", pct: 40 });
        verify(Core.pkgBusy);
        compare(Paquetes.install({ name: "btop", version: "1", repo: "extra" }, "clave"), false);
        compare(mandados("pkg_install").length, 0);
        compare(Actualizaciones.run("clave"), false);
        estado(id, "ok", { pct: 100 });
        verify(!Core.pkgBusy);
    }

    // Con una instalación de Paquetes en curso no se actualiza: una a la vez.
    function test_bloqueada_durante_una_instalacion_de_paquetes() {
        lista([linux, mesa], [paru]);
        verify(Paquetes.install({ name: "btop", version: "1", repo: "extra" }, "clave"));
        const pkg = mandados("pkg_install")[0].id;
        abrir();
        verify(!uno("actualizar-todo").enabled);
        compare(uno("otra-corre").text, "Ya hay una instalación en curso.");
        tocar("actualizar-todo");
        compare(panel.vista, "list");
        compare(Actualizaciones.run("clave"), false);
        compare(mandados("upd_run").length, 0);
        // Terminada, ya se puede.
        estado(pkg, "ok", { pct: 100 });
        verify(uno("actualizar-todo").enabled);
        verify(!hay("otra-corre"));
        Paquetes.dismiss();
    }

    function test_el_engranaje_lleva_a_la_tarjeta_del_modulo() {
        lista([mesa], []);
        abrir();
        tocar("ajustes-modulo");
        verify(Settings.shown);
        compare(Settings.tab, "modulos");
        compare(Settings.jump, "mc-upd");
        Settings.close();
    }
}
