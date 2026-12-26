import QtQuick
import QtTest
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import Quickshell.Hyprland
import "../core"
import "../panels"
import "../panels/alttab.js" as A

// Alt + Tab: el atajo por IPC, el orden de las ventanas, las teclas, la miniatura y que nunca
// quede el teclado tomado (Esc, soltar Alt, perder el foco, cerrar la última, el plazo). El
// núcleo se simula con eventos armados a mano (`windows`, `workspaces`).
TestCase {
    id: caso
    name: "AltTab"
    when: windowShown
    width: 900
    height: 700
    visible: true

    Ipc {
        id: ipc
    }

    Component {
        id: cPanel
        CambiarVentana {
            width: 62 * Config.em
        }
    }

    // Otro lugar donde puede quedar el foco.
    TextInput {
        id: otro
        width: 10
        height: 10
    }

    readonly property bool sinIconos: Qt.createComponent("../bar/Icon.qml").status === Component.Error

    property Item panel: null
    // Los Toplevel de mentira: cuántas veces se activó y se cerró cada uno.
    property var activados: []
    property var cerrados: []

    function evento(o) {
        Stub.proceso.stdout.read(JSON.stringify(o));
    }

    function mandados(cmd) {
        return Stub.proceso.escrito.map(l => JSON.parse(l)).filter(p => p.cmd === cmd);
    }

    function ventana(id, ws, used, extra) {
        return Object.assign({ id: id, app: "kitty", title: "Ventana " + id, workspace: ws, output: "DP-1", focused: false, fullscreen: false, used: used }, extra || {});
    }

    function ventanas(list) {
        evento({ ev: "windows", list: list });
    }

    function toplevel(appId, title) {
        const t = { appId: appId, title: title };
        t.activate = () => activados.push(t.title);
        t.close = () => cerrados.push(t.title);
        return t;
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

    // Aunque no se vea.
    function buscar(nombre, item) {
        if (item.objectName === nombre)
            return item;
        for (let i = 0; i < item.children.length; i++) {
            const r = buscar(nombre, item.children[i]);
            if (r)
                return r;
        }
        return null;
    }

    // Una tecla con Alt apretado (QtTest suelta Alt con la tecla: acá queda apretado).
    function conAlt(key, mods) {
        keyPress(key, Qt.AltModifier | (mods || 0));
        keyRelease(key);
    }

    function uno(nombre, item) {
        const r = todos(nombre, item);
        compare(r.length, 1, nombre);
        return r[0];
    }

    function blanco(nombre) {
        for (let i = 0; i < ipc.data.length; i++) {
            if (ipc.data[i].target === nombre)
                return ipc.data[i];
        }
        return null;
    }

    // El panel, como lo pone PanelHost cuando AltTab abre `alt`.
    function mostrar() {
        // El de antes queda como el fantasma de PanelItem: apagado.
        if (panel)
            panel.enabled = false;
        panel = createTemporaryObject(cPanel, caso);
        panel.panel = { name: "alt", transient: false, close: () => Panels.close() };
        tryVerify(() => panel.activeFocus);
        return panel;
    }

    function initTestCase() {
        verify(Core);
        verify(Stub.proceso);
        evento({
            ev: "workspaces",
            outputs: [
                { output: "DP-1", focused: true, workspaces: [{ id: "11", index: 1, name: "1", active: false, occupied: true }, { id: "12", index: 2, name: "2", active: true, occupied: true }] },
                { output: "HDMI-A-1", focused: false, workspaces: [{ id: "7", index: 3, name: "tres", active: true, occupied: true }] }
            ]
        });
    }

    function init() {
        Config.set("lengua", "es");
        Config.set("altab", "vista");
        Config.set("atSolo", "no");
        Config.set("atajos", {});
        // Después de Config.set: cada cambio de la config vuelve a poner `still` según `calma`.
        Motion.still = true;
        Panels.close();
        Quickshell.screens = [{ name: "DP-1" }, { name: "HDMI-A-1" }];
        evento({ ev: "compositor", name: "niri" });
        Hyprland.toplevels = { values: [] };
        AltTab._soltado = 0;
        AltTab._avisa = false;
        AltTab._fue = 0;
        Stub.proceso.running = true;
        ToplevelManager.toplevels = { values: [] };
        activados = [];
        cerrados = [];
        // b tiene el foco: c es la anterior y después van las de los otros escritorios.
        ventanas([ventana("a", "1", 50), ventana("b", "2", 90, { focused: true }), ventana("c", "2", 30), ventana("d", "3", 70, { app: "firefox", title: "GitHub", output: "HDMI-A-1" })]);
        Stub.proceso.escrito = [];
    }

    function cleanup() {
        AltTab.cancel();
        AltTab.plazo = 4000;
        AltTab.autoIr = 450;
        panel = null;
    }

    function test_el_atajo_abre_en_la_anterior_y_avanza() {
        verify(blanco("alttab"));
        compare(AltTab.list.map(w => w.id), ["b", "c", "d", "a"]);
        blanco("alttab").next();
        compare(Panels.shown, { name: "alt", screen: "DP-1" });
        verify(AltTab.kb);
        compare(AltTab.sel, 1);
        blanco("alttab").next();
        compare(AltTab.sel, 2);
        blanco("alttab").prev();
        blanco("alttab").prev();
        blanco("alttab").prev();
        compare(AltTab.sel, 3);
        compare(mandados("focus_window"), []);
    }

    function test_soltar_alt_va_a_la_elegida() {
        blanco("alttab").next();
        mostrar();
        blanco("alttab").next();
        keyRelease(Qt.Key_Alt);
        compare(Panels.current, "");
        compare(mandados("focus_window"), [{ cmd: "focus_window", id: "d" }]);
        verify(!AltTab.kb);
    }

    function test_el_compositor_avisa_que_se_solto_alt() {
        blanco("alttab").next();
        blanco("alttab").release();
        compare(Panels.current, "");
        compare(mandados("focus_window"), [{ cmd: "focus_window", id: "c" }]);
        // Sin Alt + Tab abierto no hace nada.
        blanco("alttab").release();
        compare(mandados("focus_window").length, 1);
    }

    function test_esc_cancela() {
        blanco("alttab").next();
        mostrar();
        keyClick(Qt.Key_Escape);
        compare(Panels.current, "");
        compare(mandados("focus_window"), []);
        // Y soltar Alt después ya no hace nada.
        keyRelease(Qt.Key_Alt);
        compare(mandados("focus_window"), []);
    }

    function test_teclas_para_moverse() {
        blanco("alttab").next();
        mostrar();
        conAlt(Qt.Key_Tab);
        compare(AltTab.sel, 2);
        conAlt(Qt.Key_Backtab, Qt.ShiftModifier);
        compare(AltTab.sel, 1);
        conAlt(Qt.Key_Right);
        conAlt(Qt.Key_Down);
        compare(AltTab.sel, 3);
        conAlt(Qt.Key_Right);
        compare(AltTab.sel, 0);
        conAlt(Qt.Key_Left);
        conAlt(Qt.Key_Up);
        compare(AltTab.sel, 2);
        verify(AltTab.kb);
        conAlt(Qt.Key_Return);
        compare(Panels.current, "");
        compare(mandados("focus_window"), [{ cmd: "focus_window", id: "d" }]);
    }

    // Un Alt + Tab rápido: si Alt se soltó antes de que la shell tomara el teclado (y el compositor
    // no avisa), la primera tecla llega sin Alt. Eso es soltar Alt: va a la elegida y la tecla no
    // hace lo suyo.
    function test_la_primera_tecla_sin_alt_es_soltar_alt() {
        blanco("alttab").next();
        mostrar();
        compare(uno("pie").tokens, A.hint(true));
        keyClick(Qt.Key_Tab);
        compare(Panels.current, "");
        compare(mandados("focus_window"), [{ cmd: "focus_window", id: "c" }]);
        compare(AltTab.sel, 1);
    }

    // Con la fila cambiada a Super + Tab, lo que se suelta es Super: Tab con Super sigue, soltar
    // Alt no hace nada, soltar Super va y el pie lo dice.
    function test_con_super_tab_se_suelta_super() {
        evento({ ev: "binds", actions: [{ id: "alttab", label: "Cambiar de ventana", group: "ventanas", keys: "Alt + Tab", mods_only: false, also: "" }] });
        Config.set("atajos", { alttab: "Super + Tab" });
        Motion.still = true;
        blanco("alttab").next();
        mostrar();
        compare(uno("pie").tokens, A.hint(true, ["Super"]));
        keyPress(Qt.Key_Tab, Qt.MetaModifier);
        keyRelease(Qt.Key_Tab);
        compare(Panels.current, "alt");
        compare(AltTab.sel, 2);
        keyRelease(Qt.Key_Alt);
        compare(Panels.current, "alt");
        keyRelease(Qt.Key_Meta);
        compare(Panels.current, "");
        compare(mandados("focus_window"), [{ cmd: "focus_window", id: "d" }]);
        // Y una tecla sin Super es que Super ya se soltó.
        Stub.proceso.escrito = [];
        blanco("alttab").next();
        mostrar();
        conAlt(Qt.Key_Tab);
        compare(Panels.current, "");
        compare(mandados("focus_window"), [{ cmd: "focus_window", id: "c" }]);
    }

    // Ni Q ni Supr cierran la elegida si llegan sin Alt.
    function test_q_sin_alt_no_cierra_la_ventana() {
        for (const k of [Qt.Key_Q, Qt.Key_Delete]) {
            Stub.proceso.escrito = [];
            blanco("alttab").next();
            mostrar();
            keyClick(k);
            compare(mandados("close_window"), []);
            compare(mandados("focus_window"), [{ cmd: "focus_window", id: "c" }]);
            compare(Panels.current, "");
        }
    }

    // Esc sin Alt sigue cancelando.
    function test_esc_sin_alt_cancela() {
        blanco("alttab").next();
        mostrar();
        keyClick(Qt.Key_Escape);
        compare(Panels.current, "");
        compare(mandados("focus_window"), []);
    }

    // Las dos llamadas de un Alt + Tab rápido llegan en cualquier orden.
    function test_soltar_y_despues_el_atajo() {
        blanco("alttab").release();
        blanco("alttab").next();
        compare(Panels.current, "");
        compare(mandados("focus_window"), [{ cmd: "focus_window", id: "c" }]);
        // Un aviso viejo de soltar Alt no cuenta.
        blanco("alttab").release();
        wait(AltTab.junto + 100);
        blanco("alttab").next();
        compare(Panels.current, "alt");
        verify(AltTab.kb);
    }

    function test_el_atajo_y_despues_soltar() {
        blanco("alttab").next();
        compare(Panels.current, "alt");
        blanco("alttab").release();
        compare(Panels.current, "");
        compare(mandados("focus_window"), [{ cmd: "focus_window", id: "c" }]);
    }

    // No se puede saber desde QML si Alt sigue apretado al tomar el teclado: sin ninguna tecla ni
    // aviso del compositor, al rato se cancela, sin hacer nada.
    function test_al_tomar_el_teclado_sin_teclas() {
        compare(AltTab.plazo, 4000);
        AltTab.plazo = 150;
        blanco("alttab").next();
        mostrar();
        verify(panel.activeFocus);
        tryCompare(Panels, "current", "", 2000);
        compare(mandados("focus_window"), []);
        compare(mandados("close_window"), []);
    }

    // En Niri, Sway y MangoWC el compositor no avisa al soltar Alt: en un Alt + Tab rápido (Alt
    // suelto antes de que la shell tome el teclado y ninguna tecla después), al rato va a la
    // anterior.
    function test_rapido_sin_aviso_de_soltar_va_a_la_anterior() {
        compare(AltTab.autoIr, 450);
        AltTab.autoIr = 100;
        for (const c of ["niri", "sway", "mango"]) {
            Stub.proceso.escrito = [];
            evento({ ev: "compositor", name: c });
            blanco("alttab").next();
            mostrar();
            compare(Panels.current, "alt", c);
            tryCompare(Panels, "current", "", 1000);
            compare(mandados("focus_window"), [{ cmd: "focus_window", id: "c" }], c);
        }
    }

    // Con Alt apretado, Tab otra vez (el atajo de nuevo) sigue como siempre.
    function test_rapido_con_alt_apretado_y_tab() {
        AltTab.autoIr = 150;
        blanco("alttab").next();
        mostrar();
        blanco("alttab").next();
        wait(400);
        compare(Panels.current, "alt");
        compare(AltTab.sel, 2);
        verify(AltTab.kb);
        keyRelease(Qt.Key_Alt);
        compare(mandados("focus_window"), [{ cmd: "focus_window", id: "d" }]);
    }

    // Cualquier tecla (también soltar una) o mover el puntero sobre el selector lo frena.
    function test_rapido_se_frena_con_una_tecla_o_el_puntero() {
        AltTab.autoIr = 150;
        blanco("alttab").next();
        mostrar();
        keyRelease(Qt.Key_Shift);
        wait(400);
        compare(Panels.current, "alt");
        AltTab.cancel();
        blanco("alttab").next();
        mostrar();
        mouseMove(panel, 20, 5);
        mouseMove(panel, 40, 8);
        mouseMove(panel, 60, 12);
        wait(400);
        compare(Panels.current, "alt");
        compare(mandados("focus_window"), []);
    }

    // Que sea Hyprland no alcanza: hasta que el compositor avise de verdad que se soltó Alt en un
    // Alt + Tab (`alttab release`), también ahí va solo a la anterior al rato.
    function test_rapido_tambien_en_hyprland_hasta_que_avisa() {
        AltTab.autoIr = 100;
        evento({ ev: "compositor", name: "hyprland" });
        verify(!AltTab.avisaAlSoltar);
        blanco("alttab").next();
        mostrar();
        tryCompare(Panels, "current", "", 1000);
        compare(mandados("focus_window"), [{ cmd: "focus_window", id: "c" }]);
        verify(!AltTab.avisaAlSoltar);
    }

    // Un aviso de soltar Alt sin un Alt + Tab (Alt solo, en una app) no cuenta: no dice si el
    // compositor avisa después de Tab.
    function test_un_aviso_suelto_no_cuenta() {
        AltTab.autoIr = 100;
        evento({ ev: "compositor", name: "hyprland" });
        blanco("alttab").release();
        wait(AltTab.junto + 50);
        verify(!AltTab.avisaAlSoltar);
        blanco("alttab").next();
        mostrar();
        tryCompare(Panels, "current", "", 1000);
        compare(mandados("focus_window"), [{ cmd: "focus_window", id: "c" }]);
    }

    // Con el aviso recibido en un Alt + Tab, ya no adivina (en cualquier compositor), toda la sesión.
    function test_rapido_no_despues_de_un_aviso_en_un_alt_tab() {
        AltTab.autoIr = 100;
        for (const c of ["hyprland", "sway"]) {
            AltTab._avisa = false;
            Stub.proceso.escrito = [];
            evento({ ev: "compositor", name: c });
            blanco("alttab").next();
            blanco("alttab").release();
            compare(mandados("focus_window"), [{ cmd: "focus_window", id: "c" }], c);
            verify(AltTab.avisaAlSoltar, c);
            wait(AltTab.junto + 50);
            blanco("alttab").next();
            mostrar();
            wait(300);
            compare(Panels.current, "alt", c);
            AltTab.cancel();
        }
    }

    // También cuenta el aviso que llega enseguida después de que la shell ya fue (vio soltar Alt
    // con el teclado) y el de un Alt + Tab rápido (el aviso antes que el atajo).
    function test_el_aviso_de_un_alt_tab_ya_resuelto_cuenta() {
        evento({ ev: "compositor", name: "hyprland" });
        blanco("alttab").next();
        mostrar();
        keyRelease(Qt.Key_Alt);
        blanco("alttab").release();
        verify(AltTab.avisaAlSoltar);
        AltTab._avisa = false;
        wait(AltTab.junto + 50);
        blanco("alttab").release();
        blanco("alttab").next();
        verify(AltTab.avisaAlSoltar);
    }

    // El aviso de soltar Alt de un Alt + Tab que la shell ya resolvió no vale para el siguiente:
    // un segundo Alt + Tab enseguida abre como siempre.
    function test_el_aviso_tardio_no_se_lleva_el_siguiente() {
        blanco("alttab").next();
        mostrar();
        keyRelease(Qt.Key_Alt);
        compare(mandados("focus_window"), [{ cmd: "focus_window", id: "c" }]);
        blanco("alttab").release();
        blanco("alttab").next();
        compare(Panels.current, "alt");
        verify(AltTab.kb);
        compare(mandados("focus_window").length, 1);
        // Pasado ese rato, un aviso con el selector cerrado vuelve a valer para el atajo que sigue.
        AltTab.cancel();
        wait(AltTab.junto + 50);
        blanco("alttab").release();
        blanco("alttab").next();
        compare(Panels.current, "");
        compare(mandados("focus_window").length, 2);
    }

    // Si fue el aviso del compositor el que hizo ir, no queda nada esperándolo: en un segundo
    // Alt + Tab rápido, su aviso puede llegar antes que su atajo y vale para ese.
    function test_el_aviso_que_hizo_ir_no_se_come_el_siguiente() {
        evento({ ev: "compositor", name: "hyprland" });
        blanco("alttab").next();
        blanco("alttab").release();
        compare(Panels.current, "");
        compare(mandados("focus_window"), [{ cmd: "focus_window", id: "c" }]);
        blanco("alttab").release();
        blanco("alttab").next();
        compare(Panels.current, "");
        compare(mandados("focus_window").length, 2);
    }

    // Abierto desde Ajustes o con `panel toggle`, nunca.
    function test_rapido_no_sin_el_atajo() {
        AltTab.autoIr = 100;
        AltTab.start(false, "");
        mostrar();
        wait(300);
        compare(Panels.current, "alt");
    }

    // Con `panel toggle alt` (sin `start`), la anterior elegida y sin esperar a Alt.
    function test_panel_toggle_elige_la_anterior() {
        AltTab.sel = 3;
        blanco("panel").toggle("ventanas");
        compare(Panels.current, "alt");
        compare(AltTab.sel, 1);
        verify(!AltTab.kb);
    }

    // Sin el monitor con el foco, en otro; sin monitores, no abre.
    function test_un_monitor_que_ya_no_esta() {
        Quickshell.screens = [{ name: "HDMI-A-1" }];
        blanco("alttab").next();
        compare(Panels.shown, { name: "alt", screen: "HDMI-A-1" });
        // Abierto en uno que se desconectó: se cierra y se abre en otro.
        Quickshell.screens = [{ name: "DP-1" }];
        blanco("alttab").next();
        compare(Panels.shown, { name: "alt", screen: "DP-1" });
        AltTab.cancel();
        Quickshell.screens = [];
        blanco("alttab").next();
        compare(Panels.current, "");
        verify(!AltTab.kb);
    }

    // En Hyprland cada ventana encuentra su Toplevel por la dirección, aunque haya dos iguales.
    function test_en_hyprland_por_la_direccion() {
        const uno_ = toplevel("kitty", "igual"), dos = toplevel("kitty", "igual");
        ToplevelManager.toplevels = { values: [uno_, dos] };
        Hyprland.toplevels = { values: [{ address: "2b", wayland: dos }, { address: "1a", wayland: uno_ }] };
        ventanas([ventana("0x1a", "2", 50, { title: "igual" }), ventana("0x2b", "2", 90, { title: "igual", focused: true })]);
        // Fuera de Hyprland no se sabe cuál es cuál: ninguna.
        compare(AltTab.toplevels, [null, null]);
        evento({ ev: "compositor", name: "hyprland" });
        compare(AltTab.toplevels[0], dos);
        compare(AltTab.toplevels[1], uno_);
    }

    function test_sin_ninguna_tecla_se_cierra_al_rato() {
        AltTab.plazo = 150;
        blanco("alttab").next();
        mostrar();
        tryCompare(Panels, "current", "", 2000);
        compare(mandados("focus_window"), []);
        // Abierto desde Ajustes no hay plazo: espera Enter, un clic o Esc como cualquier panel.
        AltTab.start(false, "");
        wait(400);
        compare(Panels.current, "alt");
    }

    function test_cada_tecla_vuelve_a_contar() {
        AltTab.plazo = 400;
        blanco("alttab").next();
        mostrar();
        for (let i = 0; i < 4; i++) {
            wait(200);
            conAlt(Qt.Key_Tab);
        }
        compare(Panels.current, "alt");
        tryCompare(Panels, "current", "", 2000);
    }

    // Si se vuelve a abrir mientras el anterior todavía se va, el anterior no lo cierra.
    function test_el_que_se_va_no_cierra_el_nuevo() {
        blanco("alttab").next();
        const viejo = mostrar();
        AltTab.cancel();
        blanco("alttab").next();
        viejo.enabled = false;
        panel = createTemporaryObject(cPanel, caso);
        tryVerify(() => panel.activeFocus);
        wait(50);
        compare(Panels.current, "alt");
    }

    function test_perder_el_foco_cierra() {
        blanco("alttab").next();
        mostrar();
        otro.forceActiveFocus();
        tryCompare(Panels, "current", "", 1000);
        compare(mandados("focus_window"), []);
    }

    // Una lista nueva del núcleo no vuelve a crear las miniaturas que siguen.
    function test_las_miniaturas_siguen_al_cambiar_la_lista() {
        const t = toplevel("firefox", "GitHub");
        ToplevelManager.toplevels = { values: [t] };
        AltTab.start(false, "");
        mostrar();
        const d = uno("ventana-d"), vivo = buscar("vivo", d).item;
        verify(vivo);
        ventanas([ventana("a", "1", 99), ventana("b", "2", 90, { focused: true }), ventana("c", "2", 30), ventana("d", "3", 40, { app: "firefox", title: "GitHub", output: "HDMI-A-1" })]);
        compare(AltTab.list.map(w => w.id), ["b", "c", "a", "d"]);
        compare(uno("ventana-d"), d);
        compare(buscar("vivo", d).item, vivo);
        // Y van a su lugar nuevo.
        ventanas([ventana("b", "2", 90, { focused: true }), ventana("c", "2", 30), ventana("d", "2", 95, { app: "firefox", title: "GitHub" })]);
        compare(AltTab.list.map(w => w.id), ["b", "d", "c"]);
        compare(uno("ventana-d"), d);
        verify(uno("ventana-c").x > d.x);
    }

    // Con muchas ventanas se desliza hasta la elegida; las que no se ven no se capturan.
    function test_muchas_ventanas() {
        const lista = [];
        for (let i = 0; i < 20; i++)
            lista.push(ventana("v" + i, "2", i, { app: "app" + i, title: "t" + i }));
        ventanas(lista);
        ToplevelManager.toplevels = { values: lista.map(w => toplevel(w.app, w.title)) };
        AltTab.start(false, "");
        mostrar();
        const desliza = uno("desliza");
        // Tres filas a la vista.
        verify(desliza.height < desliza.contentHeight);
        compare(desliza.contentY, 0);
        verify(buscar("vivo", uno("ventana-v19")).active);
        verify(!buscar("vivo", uno("ventana-v0")).active);
        AltTab.select(19);
        verify(desliza.contentY > 0);
        const v0 = uno("ventana-v0");
        verify(v0.y >= desliza.contentY && v0.y + v0.height <= desliza.contentY + desliza.height);
        verify(buscar("vivo", v0).active);
        verify(!buscar("vivo", uno("ventana-v19")).active);
        AltTab.select(0);
        compare(desliza.contentY, 0);
    }

    function test_cerrar_la_elegida() {
        blanco("alttab").next();
        mostrar();
        conAlt(Qt.Key_Delete);
        compare(mandados("close_window"), [{ cmd: "close_window", id: "c" }]);
        // El núcleo avisa que ya no está: queda elegida la que ocupó su lugar.
        ventanas([ventana("a", "1", 50), ventana("b", "2", 90, { focused: true }), ventana("d", "3", 70, { output: "HDMI-A-1" })]);
        compare(Panels.current, "alt");
        compare(AltTab.list.map(w => w.id), ["b", "d", "a"]);
        compare(AltTab.sel, 1);
        // Q también; si cambia la lista sigue elegida la misma ventana.
        conAlt(Qt.Key_Q);
        compare(mandados("close_window")[1], { cmd: "close_window", id: "d" });
        ventanas([ventana("z", "2", 99), ventana("a", "1", 50), ventana("b", "2", 90, { focused: true }), ventana("d", "3", 70, { output: "HDMI-A-1" })]);
        compare(AltTab.list[AltTab.sel].id, "d");
    }

    function test_cerrar_la_ultima_suelta_el_teclado() {
        ventanas([ventana("b", "2", 90, { focused: true })]);
        blanco("alttab").next();
        mostrar();
        compare(AltTab.sel, 0);
        conAlt(Qt.Key_Delete);
        ventanas([]);
        compare(Panels.current, "");
    }

    function test_sin_ventanas() {
        ventanas([]);
        blanco("alttab").next();
        mostrar();
        verify(uno("vacio"));
        compare(todos("ventanas").length, 0);
        keyRelease(Qt.Key_Alt);
        compare(Panels.current, "");
        compare(mandados("focus_window"), []);
    }

    function test_sin_nucleo_activa_el_toplevel() {
        ToplevelManager.toplevels = { values: [toplevel("kitty", "Ventana b"), toplevel("kitty", "Ventana c"), toplevel("firefox", "GitHub")] };
        Stub.proceso.running = false;
        blanco("alttab").next();
        blanco("alttab").release();
        compare(activados, ["Ventana c"]);
        AltTab.start(false, "");
        AltTab.select(2);
        AltTab.closeSelected();
        compare(cerrados, ["GitHub"]);
    }

    // Si el núcleo no manda la lista (uno viejo, o un compositor que no sabe leer), van las que ve
    // Quickshell: sin escritorio, la activa primero, y se enfocan y cierran con el Toplevel.
    function test_sin_la_lista_del_nucleo_van_las_de_quickshell() {
        ventanas([]);
        ToplevelManager.toplevels = { values: [toplevel("kitty", "uno"), Object.assign(toplevel("firefox", "GitHub"), { activated: true }), toplevel("mpv", "peli")] };
        verify(AltTab.soloQuickshell);
        compare(AltTab.list.map(w => w.title), ["GitHub", "uno", "peli"]);
        blanco("alttab").next();
        mostrar();
        compare(AltTab.sel, 1);
        compare(todos("numero").length, 0);
        conAlt(Qt.Key_Tab);
        compare(AltTab.sel, 2);
        keyRelease(Qt.Key_Alt);
        compare(activados, ["peli"]);
        compare(mandados("focus_window"), []);
        AltTab.start(false, "");
        AltTab.closeSelected();
        compare(cerrados, ["uno"]);
        compare(mandados("close_window"), []);
    }

    function test_solo_este_escritorio() {
        Config.set("atSolo", "si");
        Motion.still = true;
        compare(AltTab.list.map(w => w.id), ["b", "c"]);
    }

    function test_el_mouse_elige_y_va() {
        AltTab.start(false, "");
        mostrar();
        verify(!AltTab.kb);
        const d = uno("ventana-d");
        waitForItemPolished(panel);
        // Lo primero solo dice dónde está el puntero: lo que quedó debajo al abrir no se elige.
        mouseMove(d, d.width / 2, d.height / 2);
        compare(AltTab.sel, 1);
        mouseMove(d, 30, 30);
        mouseMove(d, 40, 40);
        compare(AltTab.sel, 2);
        mouseClick(d);
        compare(mandados("focus_window"), [{ cmd: "focus_window", id: "d" }]);
        compare(Panels.current, "");
    }

    function test_vista_previa_con_la_ventana_en_vivo() {
        const t = toplevel("firefox", "GitHub");
        ToplevelManager.toplevels = { values: [t] };
        AltTab.start(false, "");
        mostrar();
        compare(panel.ancho, A.width("vista", 4));
        const d = uno("ventana-d");
        const vivo = buscar("vivo", d);
        verify(vivo.active);
        verify(vivo.item);
        compare(vivo.item.captureSource, t);
        verify(vivo.item.live);
        // Hasta que llega la imagen, el ícono grande.
        verify(uno("icono-grande", d));
        vivo.item.sourceSize = Qt.size(1600, 900);
        vivo.item.hasContent = true;
        compare(todos("icono-grande", d).length, 0);
        verify(vivo.visible);
        // Achicada como `atThumb`: entra en la caja, al 90 %.
        const caja = uno("miniatura", d);
        compare(vivo.width, 1600 * Math.min(caja.width / 1600, caja.height / 900) * .9);
        // Las que no tienen Toplevel, solo el ícono.
        verify(!buscar("vivo", uno("ventana-a")).active);
        verify(uno("icono-grande", uno("ventana-a")));
    }

    function test_el_numero_del_escritorio_en_las_de_otros() {
        AltTab.start(false, "");
        mostrar();
        compare(todos("numero", uno("ventana-b")).length, 0);
        compare(todos("numero", uno("ventana-c")).length, 0);
        compare(uno("numero", uno("ventana-d")).children[0].text, "3");
        compare(uno("numero", uno("ventana-a")).children[0].text, "1");
    }

    // Una del scratchpad (o de un espacio especial de Hyprland) va con las de los otros
    // escritorios, sin número.
    function test_fuera_de_los_espacios() {
        ventanas([ventana("b", "2", 90, { focused: true }), ventana("s", "", 99, { output: "" }), ventana("a", "1", 50)]);
        compare(AltTab.list.map(w => w.id), ["b", "s", "a"]);
        AltTab.start(false, "");
        mostrar();
        compare(todos("numero", uno("ventana-s")).length, 0);
        compare(uno("numero", uno("ventana-a")).children[0].text, "1");
        Config.set("altab", "lista");
        Motion.still = true;
        compare(uno("donde", uno("ventana-s")).text, "Fuera de los espacios");
        Config.set("altab", "iconos");
        Motion.still = true;
        AltTab.select(1);
        compare(uno("nombre").children[1].text, "· Fuera de los espacios");
    }

    function test_iconos_y_lista() {
        Config.set("altab", "iconos");
        Motion.still = true;
        AltTab.start(false, "");
        mostrar();
        compare(panel.ancho, 27);
        compare(todos("miniatura").length, 0);
        verify(uno("forma", uno("ventana-c")));
        compare(todos("forma", uno("ventana-b")).length, 0);
        // El nombre de la elegida, con su escritorio si es de otro.
        const nombre = uno("nombre");
        compare(nombre.children[0].text, "Ventana c");
        verify(!nombre.children[1].visible);
        AltTab.select(2);
        compare(nombre.children[0].text, "GitHub");
        compare(nombre.children[1].text, "· Espacio 3");
        Config.set("altab", "lista");
        Motion.still = true;
        compare(panel.ancho, 27);
        compare(todos("nombre").length, 0);
        compare(uno("donde", uno("ventana-b")).text, "Este escritorio");
        compare(uno("donde", uno("ventana-d")).text, "Espacio 3");
        // Una debajo de otra, todo el ancho.
        compare(uno("ventana-c").y > uno("ventana-b").y, true);
        compare(uno("ventana-b").width, panel.width);
    }

    function test_en_filas_centradas() {
        ventanas([1, 2, 3, 4, 5, 6, 7].map(i => ventana("v" + i, "2", i)));
        AltTab.start(false, "");
        mostrar();
        // En 62 em entran 5 de 12 em: la segunda fila, de dos, va centrada.
        const p = uno("ventana-v7"), q = uno("ventana-v2"), r = uno("ventana-v1");
        compare(p.y, 0);
        compare(uno("ventana-v3").y, 0);
        verify(q.y > 0);
        compare(r.y, q.y);
        compare((q.x + r.x + r.width) / 2, panel.width / 2);
    }

    function test_la_sesion_bloqueada_no_abre() {
        Ctl.locked = true;
        blanco("alttab").next();
        compare(Panels.current, "");
        verify(!AltTab.kb);
        Ctl.locked = false;
    }
}
