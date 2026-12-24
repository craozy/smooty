import QtQuick
import QtTest
import Quickshell
import Quickshell.Io
import "../core"
import "../settings/sections"

// Ajustes → Apps: las apps predeterminadas y los colores de la shell en otras apps.
TestCase {
    id: caso
    name: "Apps"
    when: windowShown
    width: 800
    height: 2400
    visible: true

    Item {
        id: ventana
        property Item overlay: capa
        property bool iconos: false
    }

    Apps {
        id: apps
        width: 760
        win: ventana
    }

    Item {
        id: capa
        anchors.fill: parent
    }

    function pedidos(cmd) {
        return Stub.proceso.escrito.map(l => JSON.parse(l)).filter(p => p.cmd === cmd);
    }

    function evento(o) {
        Stub.proceso.stdout.read(JSON.stringify(o));
    }

    function hijo(nombre, padre) {
        const it = findChild(padre || apps, nombre);
        verify(it, nombre);
        return it;
    }

    function tocar(item) {
        verify(item.visible, "no se ve");
        // Que las columnas terminen de acomodar antes de apuntar.
        wait(50);
        mouseClick(item);
    }

    function prender(app) {
        tocar(hijo("interruptor", hijo("tema-" + app)));
    }

    function app(id, nombre, categoria) {
        return { id: id, name: nombre, icon: "", command: [id, "%u"], categories: [categoria], noDisplay: false };
    }

    function temas(linked) {
        evento({ ev: "themes", apps: [{ id: "kitty", on: true, linked: linked, file: "/home/prueba/.config/kitty/kitty.conf", msg: "" }] });
    }

    function initTestCase() {
        DesktopEntries.applications = { values: [
            app("kitty", "kitty", "TerminalEmulator"), app("foot", "Foot", "TerminalEmulator"),
            app("firefox", "Firefox", "WebBrowser"), app("folio", "Folio", "FileManager")
        ] };
        Stub.archivo.disco = "{}";
        Stub.archivo.loaded();
        evento({ ev: "caps", matugen: false, ruido: false, nvim: true, starship: true, zen: "nativo", chooser: "zenity", os: "", others: [] });
    }

    function init() {
        Config.set("temas", { kitty: 1, gtk: 0, qt: 0, bordes: 1, nvim: 0, zen: 0 });
        Config.set("sinLinea", []);
        Config.set("plantillas", []);
        evento({ ev: "themes", apps: [] });
        evento({ ev: "zen", state: "nada", msg: "" });
        evento({ ev: "nvim", state: "", backup: "", msg: "" });
        Quickshell.ejecutado = [];
        Stub.proceso.escrito = [];
    }

    function test_terminal_muestra_kitty() {
        compare(hijo("app-ter").currentText, "kitty");
        compare(hijo("app-nav").currentText, "Firefox");
        verify(!hijo("app-ed").visible);
        compare(hijo("fila-ed").desc, "No hay ninguna instalada");
    }

    function test_elegir_el_navegador() {
        tocar(hijo("app-nav"));
        tocar(hijo("fila-0", capa));
        compare(Config.c.nav, "firefox");
        verify(Quickshell.ejecutado.some(c => c.join(" ") === "xdg-settings set default-web-browser firefox.desktop"));
        compare(Quickshell.ejecutado.length, 2);
    }

    function test_la_linea_de_importacion() {
        verify(!hijo("linea-kitty").visible);
        temas(false);
        const fila = hijo("linea-kitty");
        verify(fila.visible);
        compare(fila.label, "¿Agregar la línea en ~/.config/kitty/kitty.conf?");
        tocar(hijo("si", fila));
        compare(pedidos("theme_link"), [{ cmd: "theme_link", id: "kitty" }]);
        tocar(hijo("no", fila));
        compare(Config.c.sinLinea, ["kitty"]);
        verify(!fila.visible);
    }

    function test_los_errores_van_en_la_fila() {
        evento({ ev: "themes", apps: [{ id: "kitty", on: true, linked: true, file: "", msg: "no se pudo escribir" }] });
        compare(hijo("tema-kitty").desc, "no se pudo escribir");
        compare(hijo("tema-kitty").descColor, Theme.err);
    }

    function test_bordes() {
        prender("bordes");
        compare(Config.c.temas.bordes, 0);
    }

    function test_neovim() {
        prender("nvim");
        compare(Config.c.temas.nvim, 1);
        compare(pedidos("nvim_install"), [{ cmd: "nvim_install", force: false }]);
        const fila = hijo("nvim-preguntar");
        verify(!fila.visible);
        evento({ ev: "nvim", state: "preguntar", backup: "", msg: "" });
        verify(fila.visible);
        tocar(hijo("reemplazar", fila));
        compare(pedidos("nvim_install")[1].force, true);
        tocar(hijo("cancelar", fila));
        compare(Config.c.temas.nvim, 0);
        verify(!fila.visible);
    }

    function test_prompt() {
        const fila = hijo("tema-prompt");
        verify(fila.visible);
        verify(!hijo("linea-prompt").visible);
        prender("prompt");
        compare(Config.c.temas.prompt, 1);
        evento({ ev: "themes", apps: [{ id: "prompt", on: true, linked: false, file: Config.home + "/.bashrc", msg: "" }] });
        compare(hijo("linea-prompt").label, "¿Agregar la línea en ~/.bashrc?");
        tocar(hijo("si", hijo("linea-prompt")));
        compare(pedidos("theme_link"), [{ cmd: "theme_link", id: "prompt" }]);
        evento({ ev: "themes", apps: [{ id: "prompt", on: true, linked: true, file: Config.home + "/.bashrc", msg: "" }] });
        verify(!hijo("linea-prompt").visible);
        compare(fila.desc, "Se ve en las terminales que abras desde ahora.");
        // Sin starship no se ofrece.
        const con = { ev: "caps", matugen: false, nvim: true, starship: true, zen: "nativo", chooser: "zenity", os: "", others: [] };
        evento(Object.assign({}, con, { starship: false }));
        verify(!fila.visible);
        evento(con);
    }

    function test_zen_pide_la_contrasena_y_la_borra() {
        verify(!hijo("zen-instalar").visible);
        prender("zen");
        compare(pedidos("zen_install").length, 0);
        const fila = hijo("zen-instalar");
        verify(fila.visible);
        verify(fila.desc.indexOf("fx-autoconfig") >= 0);
        const campo = hijo("clave", fila);
        const entrada = hijo("entrada", campo);
        entrada.forceActiveFocus();
        keyClick("a");
        keyClick("b");
        // Enter solo no instala.
        keyClick(Qt.Key_Return);
        compare(pedidos("zen_install").length, 0);
        tocar(hijo("instalar", fila));
        compare(pedidos("zen_install"), [{ cmd: "zen_install", password: "ab" }]);
        compare(campo.text, "");
    }

    function test_zen_sin_cargador_y_con_error() {
        prender("zen");
        evento({ ev: "zen", state: "falta_cargador", msg: "La contraseña no es correcta." });
        const fila = hijo("zen-instalar");
        compare(fila.desc, "Falta el cargador: una actualización de Zen lo borró.");
        compare(hijo("instalar", fila).text, "Instalar de nuevo");
        compare(hijo("tema-zen").desc, "La contraseña no es correcta.");
        compare(hijo("tema-zen").descColor, Theme.err);
        evento({ ev: "zen", state: "listo", msg: "" });
        verify(!fila.visible);
    }

    function test_zen_flatpak_no_tiene_campo() {
        evento({ ev: "zen", state: "flatpak", msg: "" });
        prender("zen");
        // Prepara el perfil, sin contraseña.
        compare(pedidos("zen_install"), [{ cmd: "zen_install", password: "" }]);
        verify(!hijo("zen-instalar").visible);
        compare(hijo("tema-zen").desc, "Zen está instalado como flatpak: los colores se aplican al reabrirlo.");
    }

    function test_zen_que_aparece_despues_pide_la_contrasena() {
        evento({ ev: "zen", state: "sin_zen", msg: "" });
        prender("zen");
        verify(!hijo("zen-instalar").visible);
        evento({ ev: "zen", state: "nada", msg: "" });
        verify(hijo("zen-instalar").visible);
        // Con Zen nativo no se manda nada sin la contraseña.
        compare(pedidos("zen_install").length, 0);
    }

    function test_zen_que_aparece_despues_como_flatpak_se_prepara() {
        evento({ ev: "zen", state: "sin_zen", msg: "" });
        prender("zen");
        compare(pedidos("zen_install").length, 0);
        evento({ ev: "zen", state: "flatpak", msg: "" });
        compare(pedidos("zen_install"), [{ cmd: "zen_install", password: "" }]);
        // La respuesta repite el estado: no se vuelve a pedir.
        evento({ ev: "zen", state: "flatpak", msg: "" });
        compare(pedidos("zen_install").length, 1);
    }

    function test_la_linea_de_gtk_nombra_los_dos_archivos() {
        Config.set("temas", { kitty: 0, gtk: 1, qt: 0, bordes: 1, nvim: 0, zen: 0 });
        evento({ ev: "themes", apps: [{ id: "gtk", on: true, linked: false, file: "/home/prueba/.config/gtk-3.0/gtk.css", msg: "" }] });
        compare(hijo("linea-gtk").label, "¿Agregar la línea en ~/.config/gtk-3.0/gtk.css y ~/.config/gtk-4.0/gtk.css?");
    }

    function test_sumar_y_borrar_una_plantilla() {
        const chooser = hijo("selector");
        const antes = Stub.procesos.length;
        verify(!hijo("plantilla-salida").visible);
        tocar(hijo("elegir"));
        const proc = Stub.procesos.find(p => p.command && p.command[0] === "zenity");
        verify(proc, "zenity");
        proc.stdout.text = "/home/prueba/mi.tpl\n";
        proc.running = false;
        proc.exited(0, 0);
        const fila = hijo("plantilla-salida");
        verify(fila.visible);
        hijo("salida", fila).text = "~/.config/mi.conf";
        tocar(hijo("sumar", fila));
        compare(Config.c.plantillas, [{ entrada: "/home/prueba/mi.tpl", salida: "~/.config/mi.conf" }]);
        verify(!fila.visible);
        evento({ ev: "themes", apps: [{ id: "propia:~/.config/mi.conf", on: true, linked: false, file: "", msg: "falló" }] });
        const puesta = hijo("plantilla");
        compare(puesta.label, "mi.tpl");
        compare(puesta.desc, "~/.config/mi.conf\nfalló");
        tocar(hijo("borrar", puesta));
        compare(Config.c.plantillas, []);
    }
}
