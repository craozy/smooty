import QtQuick
import QtTest
import Quickshell.Io
import "../core"
import "../panels"
import "../settings"
import "../settings/sections"

// El selector de emojis: categorías, búsqueda en castellano y en el idioma de la shell, el
// teclado, el tono de piel, escribir con wtype (por su entrada, nunca en los argumentos) o
// copiar, y los recientes en ~/.config/smooty. Con unos pocos emojis de muestra, en el formato
// de shell/data/emojis.json.
TestCase {
    id: caso
    name: "Emojis"
    when: windowShown
    width: 900
    height: 1400
    visible: true

    readonly property var muestra: ({
            cats: ["caras", "gestos", "cor", "ani", "com", "via", "obj", "sim", "ban"],
            e: ["😀", "😂", "❤️", "👍", "👋", "🧑‍🤝‍🧑", "🐶", "🍓", "🚌", "💡", "✅", "🇦🇷"],
            c: "002111345678",
            t: "000112000000",
            es: ["cara sonriendo\tfeliz sonrisa", "cara llorando de risa\tjaja", "corazón rojo\tamor", "pulgar hacia arriba\tok me gusta", "mano saludando\thola chau", "dos personas de la mano", "cara de perro\tmascota", "fresa\tfrutilla", "autobús\tcolectivo bondi", "bombilla\tlamparita idea", "botón de marca de verificación\tlisto ok", "Bandera: Argentina\tbandera"],
            en: ["grinning face", "face with tears of joy", "red heart\tlove", "thumbs up", "waving hand", "people holding hands", "dog face", "strawberry", "bus", "light bulb", "check mark button", "flag: Argentina"],
            pt: ["rosto risonho", "rosto chorando de rir", "coração vermelho", "polegar para cima", "mão acenando", "duas pessoas de mãos dadas", "rosto de cachorro", "morango", "ônibus", "lâmpada", "botão de marca de seleção", "bandeira: Argentina"]
        })

    Component {
        id: cAjustes

        Atajos {
            width: 800
        }
    }

    Component {
        id: cPanel

        EmojiPanel {
            width: 400
            panel: ({ name: "emoji", transient: false, close: () => Panels.close() })
        }
    }

    property var vista: null

    function hijo(raiz, nombre) {
        const c = findChild(raiz, nombre);
        verify(c, nombre);
        return c;
    }

    function celdas() {
        const r = [];
        const buscar = it => {
            if (it.objectName === "celda" && it.visible)
                r.push(it);
            for (let i = 0; i < it.children.length; i++)
                buscar(it.children[i]);
        };
        buscar(hijo(vista, "grilla"));
        return r.sort((a, b) => a.indice - b.indice);
    }

    function proceso(cmd) {
        return Stub.procesos.find(p => JSON.stringify(p.command) === JSON.stringify(cmd)) || null;
    }

    // Lo que recibe `p` por su entrada al arrancar.
    function entrada(p) {
        p.escrito = [];
        p.started();
        return p.escrito;
    }

    // wtype está corriendo.
    function escribiendo() {
        const p = proceso(["wtype", "-"]);
        return !!p && p.running;
    }

    function recientesArchivo() {
        return Stub.archivos[Config.dir + "/emojis.json"];
    }

    function escribir(texto) {
        hijo(vista, "buscar").text = texto;
    }

    function tecla(k, mods) {
        keyClick(k, mods || Qt.NoModifier);
    }

    function initTestCase() {
        verify(Config);
        verify(Core);
        verify(Emojis);
        Stub.archivo.loadFailed(FileViewError.FileNotFound);
        verify(Config.leido);
        Stub.proceso.running = true;
        // Los datos, como si los leyera del disco.
        const datos = Stub.archivos[Emojis.rutaDatos];
        verify(datos, Emojis.rutaDatos);
        datos.disco = JSON.stringify(muestra);
        datos.loaded();
        verify(Emojis.datos);
        // Sin archivo de recientes: los de fábrica.
        recientesArchivo().existe = false;
        recientesArchivo().reload();
        compare(Emojis.recientes.length, 12);
    }

    // Lo que quedó esperando o corriendo de otra prueba se escribe y termina.
    function terminar() {
        for (let i = 0; i < 3; i++) {
            Panels.settled("DP-1");
            wait(120);
            const w = proceso(["wtype", "-"]);
            if (w && w.running) {
                w.running = false;
                w.exited(0, 0);
            }
        }
    }

    function init() {
        terminar();
        Config.setAll({ emoAl: "escribir", emoTono: 0, lengua: "es" });
        Motion.still = true;
        Emojis.recientes = ["😂", "❤️"];
        Stub.proceso.stdout.read(JSON.stringify({ ev: "window", title: "~", app_id: "kitty" }));
        Panels.toggle("emoji", "DP-1");
        vista = createTemporaryObject(cPanel, caso);
        verify(vista);
        waitForRendering(vista);
        hijo(vista, "buscar").forceActiveFocus();
    }

    function cleanup() {
        Panels.close();
    }

    function test_opens_on_the_recents_and_goes_through_the_categories() {
        compare(hijo(vista, "titulo").text, "Recientes");
        compare(celdas().map(c => c.texto), ["😂", "❤️"]);
        compare(hijo(vista, "nombre").text, "Cara llorando de risa");
        tecla(Qt.Key_Tab);
        compare(hijo(vista, "titulo").text, "Caras");
        compare(celdas().map(c => c.texto), ["😀", "😂"]);
        tecla(Qt.Key_Tab);
        compare(hijo(vista, "titulo").text, "Gestos");
        tecla(Qt.Key_Backtab);
        tecla(Qt.Key_Backtab);
        tecla(Qt.Key_Backtab);
        compare(hijo(vista, "titulo").text, "Kaomoji");
        verify(celdas().every(c => c.kao));
        // Un clic en la pestaña.
        mouseClick(hijo(vista, "cat-ban"));
        compare(celdas().map(c => c.texto), ["🇦🇷"]);
        // Sin recientes, abre en Caras.
        Emojis.recientes = [];
        const otra = createTemporaryObject(cPanel, caso);
        compare(hijo(otra, "titulo").text, "Caras");
    }

    function test_searches_in_spanish_and_in_the_shell_language() {
        escribir("frutilla");
        compare(hijo(vista, "titulo").text, "Resultados para «frutilla»");
        compare(celdas().map(c => c.texto), ["🍓"]);
        escribir("heart");
        compare(celdas().length, 0);
        compare(hijo(vista, "vacio").text, "Ningún emoji coincide.");
        Config.set("lengua", "en");
        escribir("heart");
        compare(celdas().map(c => c.texto), ["❤️"]);
        compare(hijo(vista, "nombre").text, "Red heart");
        escribir("corazón");
        compare(celdas().map(c => c.texto), ["❤️"]);
        Config.set("lengua", "es");
        escribir("mesa");
        compare(celdas().map(c => c.texto), ["(╯°□°)╯︵ ┻━┻", "┬─┬ノ( º _ ºノ)"]);
    }

    function test_keyboard_moves_and_picks() {
        mouseClick(hijo(vista, "cat-kao"));
        hijo(vista, "buscar").forceActiveFocus();
        compare(vista.sel, 0);
        tecla(Qt.Key_Right);
        compare(vista.sel, 1);
        tecla(Qt.Key_Down);
        compare(vista.sel, 3);
        tecla(Qt.Key_Left);
        compare(vista.sel, 2);
        tecla(Qt.Key_Up);
        compare(vista.sel, 0);
        // Lo escrito sigue en el campo: las flechas no mueven el cursor.
        escribir("a");
        compare(hijo(vista, "buscar").text, "a");
        escribir("");
        tecla(Qt.Key_Return);
        compare(Panels.current, "");
        compare(Emojis.recientes[0], "¯\\_(ツ)_/¯");
    }

    function test_writes_with_wtype_through_its_input() {
        mouseClick(hijo(vista, "cat-cor"));
        mouseClick(celdas()[0]);
        compare(Panels.current, "");
        compare(Emojis.recientes, ["❤️", "😂"]);
        // Recién cuando el panel terminó de cerrarse (la barra soltó el teclado y el foco volvió
        // a la ventana).
        wait(300);
        verify(!escribiendo());
        Panels.settled("DP-1");
        wait(150);
        verify(escribiendo());
        const p = proceso(["wtype", "-"]);
        compare(entrada(p), ["❤️"]);
        verify(!p.command.some(a => a.indexOf("❤") >= 0));
        p.exited(0, 0);
        // Se guarda en ~/.config/smooty.
        tryVerify(() => JSON.parse(recientesArchivo().disco).recientes[0] === "❤️");
    }

    // Si el panel no avisa que se cerró (otro monitor, un aviso que sigue), escribe igual al rato.
    function test_writes_anyway_after_a_while() {
        mouseClick(hijo(vista, "cat-caras"));
        mouseClick(celdas()[0]);
        wait(300);
        verify(!escribiendo());
        tryVerify(() => escribiendo(), 3000);
        compare(entrada(proceso(["wtype", "-"])), ["😀"]);
        proceso(["wtype", "-"]).exited(0, 0);
    }

    // Lo elegido mientras wtype todavía escribe (o espera) no se pierde: va después.
    function test_picks_in_a_row_are_not_lost() {
        mouseClick(hijo(vista, "cat-caras"));
        mouseClick(celdas()[0]);
        Panels.toggle("emoji", "DP-1");
        mouseClick(celdas()[1]);
        Panels.settled("DP-1");
        tryVerify(() => escribiendo());
        const p = proceso(["wtype", "-"]);
        compare(entrada(p), ["😀😂"]);
        Panels.toggle("emoji", "DP-1");
        mouseClick(celdas()[0]);
        Panels.settled("DP-1");
        wait(200);
        // Sigue el primero: no se vuelve a lanzar hasta que termine.
        verify(!p.stdinEnabled);
        // Como Quickshell: deja de correr y después avisa cómo salió.
        p.running = false;
        p.exited(0, 0);
        tryVerify(() => escribiendo());
        compare(entrada(p), ["😀"]);
        p.exited(0, 0);
    }

    // Con un panel abierto otra vez (Super + . de nuevo), no escribe aunque pase el segundo: lo
    // escribiría en la búsqueda. Espera a que ese también se cierre.
    function test_waits_while_a_panel_is_open_again() {
        mouseClick(hijo(vista, "cat-caras"));
        mouseClick(celdas()[0]);
        Panels.toggle("emoji", "DP-1");
        wait(1300);
        compare(Panels.current, "emoji");
        verify(!escribiendo());
        Panels.close();
        Panels.settled("DP-1");
        tryVerify(() => escribiendo(), 500);
        compare(entrada(proceso(["wtype", "-"])), ["😀"]);
    }

    // Solo cuenta el monitor donde se eligió.
    function test_only_the_monitor_of_the_pick_counts() {
        mouseClick(hijo(vista, "cat-caras"));
        mouseClick(celdas()[0]);
        Panels.settled("HDMI-A-1");
        wait(400);
        verify(!escribiendo());
        Panels.settled("DP-1");
        tryVerify(() => escribiendo(), 500);
    }

    // Con la sesión bloqueada no se escribe (iría a la pantalla de bloqueo): queda copiado.
    function test_locked_copies() {
        mouseClick(hijo(vista, "cat-caras"));
        mouseClick(celdas()[1]);
        Ctl.locked = true;
        Panels.settled("DP-1");
        wait(300);
        Ctl.locked = false;
        verify(!escribiendo());
        compare(entrada(proceso(["wl-copy", "--type", "text/plain"])), ["😂"]);
    }

    // Copiar uno mientras wtype escribe otro: si wtype falla, se copia el que se estaba escribiendo.
    function test_a_copy_while_typing_does_not_mix_them() {
        mouseClick(hijo(vista, "cat-caras"));
        mouseClick(celdas()[0]);
        Panels.settled("DP-1");
        tryVerify(() => escribiendo());
        const w = proceso(["wtype", "-"]);
        compare(entrada(w), ["😀"]);
        Config.set("emoAl", "copiar");
        Panels.toggle("emoji", "DP-1");
        mouseClick(celdas()[1]);
        const c = proceso(["wl-copy", "--type", "text/plain"]);
        compare(entrada(c), ["😂"]);
        w.running = false;
        w.exited(1, 0);
        compare(entrada(c), ["😀"]);
        compare(Panels.tipNow.emoji, "😀");
    }

    function test_without_wtype_it_copies() {
        mouseClick(hijo(vista, "cat-caras"));
        mouseClick(celdas()[0]);
        Panels.settled("DP-1");
        tryVerify(() => escribiendo());
        proceso(["wtype", "-"]).noArranca();
        const c = proceso(["wl-copy", "--type", "text/plain"]);
        verify(c);
        compare(entrada(c), ["😀"]);
        compare(Panels.tipNow.text, "No se pudo escribir: quedó copiado");
        compare(Panels.tipNow.emoji, "😀");
    }

    function test_copies_without_a_window_or_when_chosen() {
        Stub.proceso.stdout.read(JSON.stringify({ ev: "window", title: "", app_id: "" }));
        mouseClick(hijo(vista, "cat-caras"));
        mouseClick(celdas()[1]);
        const c = proceso(["wl-copy", "--type", "text/plain"]);
        verify(c && c.running);
        compare(entrada(c), ["😂"]);
        compare(Panels.tipNow.text, "Copiado");
        compare(Panels.tipNow.emoji, "😂");
        c.exited(0, 0);
        // A propósito: copiar.
        Stub.proceso.stdout.read(JSON.stringify({ ev: "window", title: "~", app_id: "kitty" }));
        Config.set("emoAl", "copiar");
        const otra = createTemporaryObject(cPanel, caso);
        compare(hijo(otra, "pista").text, "↵ lo copia · ⇥ categoría");
        vista = otra;
        mouseClick(hijo(vista, "cat-com"));
        mouseClick(celdas()[0]);
        compare(entrada(proceso(["wl-copy", "--type", "text/plain"])), ["🍓"]);
    }

    function test_skin_tone() {
        mouseClick(hijo(vista, "cat-gestos"));
        compare(celdas().map(c => c.texto), ["👍", "👋", "🧑‍🤝‍🧑"]);
        mouseClick(hijo(vista, "tono-3"));
        compare(Config.c.emoTono, 3);
        compare(celdas().map(c => c.texto), ["👍🏽", "👋🏽", "🧑🏽‍🤝‍🧑🏽"]);
        compare(hijo(vista, "grande").text, "👍🏽");
        // En los recientes va con el tono y se reconoce.
        mouseClick(celdas()[0]);
        compare(Emojis.recientes[0], "👍🏽");
    }

    function test_recents_are_read_from_the_file() {
        recientesArchivo().existe = true;
        recientesArchivo().disco = JSON.stringify({ recientes: ["🐶", "🐶", 3] });
        recientesArchivo().reload();
        compare(Emojis.recientes, ["🐶"]);
        Emojis.borrarRecientes();
        compare(Emojis.recientes, []);
        tryVerify(() => JSON.parse(recientesArchivo().disco).recientes.length === 0);
    }

    // Ajustes → Atajos, «Selector de emojis».
    function test_settings_card() {
        Panels.close();
        const s = createTemporaryObject(cAjustes, caso);
        verify(s);
        const g = hijo(s, "mc-emo");
        hijo(g, "emoAl").picked("copiar");
        compare(Config.c.emoAl, "copiar");
        mouseClick(hijo(g, "tono-5"));
        compare(Config.c.emoTono, 5);
        Emojis.recientes = ["😂", "❤️", "(－‸ლ)"];
        compare(hijo(g, "fila-recientes").desc, "3 emojis: 😂 ❤️ (－‸ლ)");
        mouseClick(hijo(g, "borrarRecientes"));
        compare(Emojis.recientes, []);
        compare(hijo(g, "fila-recientes").desc, "Vacío");
        verify(!hijo(g, "borrarRecientes").enabled);
        compare(hijo(g, "fila-probar").desc, "Super + . desde cualquier campo de texto");
        Settings.screen = "DP-1";
        mouseClick(hijo(g, "abrirEmojis"));
        compare(Panels.current, "emoji");
    }
}
