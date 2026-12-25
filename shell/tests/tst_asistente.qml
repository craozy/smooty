import QtQuick
import QtTest
import Quickshell
import Quickshell.Io
import Quickshell.Services.Pipewire
import "../core"
import "../panels"
import "../bar" as Barra

// El asistente en la isla, con eventos de IA armados a mano: las reglas y sus acciones con
// Deshacer, las confirmaciones, las respuestas que llegan de a pedazos y el motor que contestó.
// Los tests van en orden.
TestCase {
    id: caso
    name: "Asistente"
    when: windowShown
    width: 600
    height: 1400
    visible: true

    property Item panel: null
    property int cierres: 0
    property var lanzadas: []

    Component {
        id: islaAsistente

        Barra.AiBtn {}
    }

    Component {
        id: panelAsistente

        Asistente {
            width: 480
        }
    }

    function evento(o) {
        Stub.proceso.stdout.read(JSON.stringify(o));
    }

    function mandado(cmd) {
        return Stub.proceso.escrito.map(l => JSON.parse(l)).filter(p => p.cmd === cmd);
    }

    function todos(item, nombre, lista) {
        const r = lista || [];
        if (item.objectName === nombre && item.visible)
            r.push(item);
        for (let i = 0; i < item.children.length; i++)
            todos(item.children[i], nombre, r);
        return r;
    }

    function uno(nombre) {
        const r = todos(panel, nombre);
        compare(r.length, 1, nombre);
        return r[0];
    }

    // El último mensaje del asistente.
    function ultimo() {
        const r = todos(panel, "ia");
        verify(r.length > 0);
        return r[r.length - 1];
    }

    function en(item, nombre) {
        const r = todos(item, nombre);
        return r.length ? r[r.length - 1] : null;
    }

    function escribir(texto) {
        const campo = uno("campo");
        campo.text = texto;
        campo.accepted(texto);
    }

    function app(nombre, programa, categorias) {
        return {
            id: programa, name: nombre, genericName: "", keywords: [], icon: "", noDisplay: false, categories: categorias,
            runInTerminal: false, command: [programa], workingDirectory: "", execute: () => caso.lanzadas.push(programa)
        };
    }

    function initTestCase() {
        verify(Core);
        verify(Ia);
        verify(Stub.proceso);
        Stub.proceso.running = true;
        Stub.archivo.disco = "{}";
        Stub.archivo.loaded();
        tryVerify(() => Config.leido);
        DesktopEntries.applications = {
            values: [app("Kitty", "kitty", ["TerminalEmulator"]), app("Zen Browser", "zen-browser", ["WebBrowser"]),
                app("Zed", "zed", ["TextEditor"]), app("Firefox", "firefox", ["WebBrowser"])]
        };
        evento({ ev: "workspaces", outputs: [{ output: "", focused: true, workspaces: [
                        { id: "w1", index: 1, active: true, occupied: true },
                        { id: "w2", index: 2, active: false, occupied: true },
                        { id: "w3", index: 3, active: false, occupied: false }] }] });
    }

    function init() {
        Ia.reset();
        cierres = 0;
        lanzadas = [];
        Quickshell.ejecutado = [];
        Stub.proceso.escrito = [];
        panel = panelAsistente.createObject(caso);
        panel.panel = { name: "ai", transient: false, close: () => caso.cierres++ };
        Motion.still = true;
    }

    function cleanup() {
        panel.destroy();
        wait(0);
    }

    function test_01_estado_de_los_motores_al_leer_la_config() {
        // El núcleo mira config.json solo y avisa cómo quedaron los motores: la shell no lo pide.
        Config.set("ia", Object.assign({}, Config.c.ia, { motor: "local" }));
        Motion.still = true;
        compare(mandado("ai_status").length, 0);
        compare(uno("motor").text, "Motor local");
        Config.set("ia", Object.assign({}, Config.c.ia, { motor: "auto" }));
        Motion.still = true;
        compare(uno("motor").text, "Automático: local y nube");
    }

    function test_02_vacio_con_sugerencias() {
        verify(uno("vacio"));
        compare(todos(panel, "sugerencia").map(s => s.modelData), ["Poné el modo claro", "Bajá el brillo al 40", "Abrí Zen en el escritorio 2", "Cambiá el fondo", "Armame el escritorio para programar", "¿Qué es Wayland?"]);
        compare(uno("campo").placeholder, "Pedile algo a Smooty");
        verify(uno("campo").activeFocus);
    }

    function test_03_modo_claro_por_reglas_con_deshacer() {
        compare(Config.c.modo, "oscuro");
        mouseClick(todos(panel, "sugerencia")[0]);
        compare(Config.c.modo, "claro");
        compare(uno("campo").text, "");
        compare(todos(panel, "yo")[0].t, "Poné el modo claro");
        const m = ultimo();
        compare(en(m, "texto").text, "Listo, puse el modo claro. Los colores siguen saliendo del fondo.");
        compare(en(m, "texto-tarjeta").text, "Hecho: modo claro");
        // Lo entendió la shell sin modelo: en el equipo.
        compare(en(m, "chip").text, "Local");
        compare(en(m, "nombre-motor").text, "En tu equipo, sin modelo");
        // Ninguna pregunta al modelo.
        compare(mandado("ai_ask").length, 0);
        mouseClick(en(m, "deshacer"));
        compare(Config.c.modo, "oscuro");
        compare(en(ultimo(), "texto-tarjeta").text, "Deshecho: modo claro");
        compare(en(ultimo(), "deshacer"), null);
        // Ya pedida, la sugerencia no vuelve; quedan tres.
        compare(todos(panel, "sugerencia").length, 3);
        verify(todos(panel, "sugerencia").every(s => s.modelData !== "Poné el modo claro"));
    }

    function test_04_brillo_y_volumen() {
        evento({ ev: "brightness", available: true, percent: 70 });
        escribir("Bajá el brillo al 40");
        compare(mandado("set_brightness").map(p => p.percent), [40]);
        compare(en(ultimo(), "texto").text, "Bajé el brillo del monitor al 40 %.");
        mouseClick(en(ultimo(), "deshacer"));
        compare(mandado("set_brightness").map(p => p.percent), [40, 70]);

        Pipewire.defaultAudioSink = { ready: true, audio: { volume: .5, muted: true } };
        escribir("subí el volumen");
        compare(Pipewire.defaultAudioSink.audio.volume, .7);
        compare(Pipewire.defaultAudioSink.audio.muted, false);
        mouseClick(en(ultimo(), "deshacer"));
        compare(Pipewire.defaultAudioSink.audio.volume, .5);
        Pipewire.defaultAudioSink = null;
        escribir("volumen al 20");
        compare(en(ultimo(), "texto").text, "No encontré una salida de audio.");
        compare(en(ultimo(), "tarjeta"), null);
    }

    // Los procesos de logind: el de programar, el de cancelar y el que lee lo programado.
    function proceso(nombre) {
        const p = Stub.procesos.find(x => x.objectName === nombre);
        verify(p, nombre);
        return p;
    }

    // Termina el proceso `nombre` con `code` y, si falló, `err` en su salida de errores.
    function terminar(nombre, code, err) {
        const p = proceso(nombre);
        verify(p.running, nombre);
        if (p.stderr)
            p.stderr.text = err || "";
        p.running = false;
        p.exited(code, 0);
    }

    function test_05_apagar_pide_confirmacion() {
        proceso("programar-apagado").running = false;
        escribir("Apagá en 30 minutos");
        const m = ultimo();
        verify(/^Necesito que lo confirmes: el equipo se apagaría a las \d\d:\d\d\.$/.test(en(m, "texto").text));
        verify(/^Apagar a las \d\d:\d\d, en 30 minutos$/.test(en(m, "texto-tarjeta").text));
        compare(en(m, "confirmar").text, "Programar");
        // Nada sin confirmar.
        verify(!proceso("programar-apagado").running);
        mouseClick(en(m, "cancelar"));
        compare(en(ultimo(), "texto-tarjeta").text, "Cancelado. No cambié nada.");
        verify(!proceso("programar-apagado").running);
        compare(Ia.apagado, 0);

        escribir("apagá en 30 minutos");
        mouseClick(en(ultimo(), "confirmar"));
        compare(proceso("programar-apagado").command, ["shutdown", "-h", "+30"]);
        // Recién cuando `shutdown` termina bien queda programado.
        compare(Ia.apagado, 0);
        terminar("programar-apagado", 0);
        verify(Ia.apagado > Date.now() + 29 * 60000);
        verify(/^Hecho: apagado a las \d\d:\d\d$/.test(en(ultimo(), "texto-tarjeta").text));
        compare(Notifs.list[0].title, "Apagado programado");
        verify(/^A las \d\d:\d\d\. Lo cancelás desde Apagar\.$/.test(Notifs.list[0].body));
        mouseClick(en(ultimo(), "deshacer"));
        compare(proceso("cancelar-apagado").command, ["shutdown", "-c"]);
        terminar("cancelar-apagado", 0);
        compare(Ia.apagado, 0);

        // Cancelar siempre se lo pide a logind, aunque la shell no sepa de ninguno.
        escribir("cancelá el apagado");
        compare(en(ultimo(), "texto").text, "No había ningún apagado programado.");
        terminar("cancelar-apagado", 0);
    }

    function test_05b_apagar_que_falla() {
        escribir("apagá en 10 minutos");
        mouseClick(en(ultimo(), "confirmar"));
        terminar("programar-apagado", 1, "Failed to call ScheduleShutdown: Access denied\n");
        compare(Ia.apagado, 0);
        compare(en(ultimo(), "texto").text, "No se pudo programar el apagado: Failed to call ScheduleShutdown: Access denied");
        compare(en(ultimo(), "tarjeta"), null);
        // Desde el lanzador (sin mensaje), el error va como aviso.
        Ia.run({ accion: "apagar", minutos: 5 });
        terminar("programar-apagado", 1, "sin permiso");
        compare(Notifs.list[0].title, "No se pudo programar el apagado");
        compare(Notifs.list[0].body, "sin permiso");
        compare(Ia.apagado, 0);
    }

    // Al arrancar se lee lo que tiene programado logind.
    function test_05c_lee_el_apagado_de_logind() {
        const leer = proceso("leer-apagado");
        compare(leer.command.slice(0, 2), ["busctl", "get-property"]);
        compare(leer.command.slice(-1), ["ScheduledShutdown"]);
        const en10 = Date.now() + 10 * 60000;
        leer.stdout.text = '(st) "poweroff" ' + en10 * 1000;
        leer.running = false;
        leer.exited(0, 0);
        compare(Ia.apagado, en10);
        Ia.cancelShutdown();
        terminar("cancelar-apagado", 0);
        compare(Ia.apagado, 0);
    }

    function test_06_armar_el_escritorio_pide_confirmacion() {
        escribir("Armame el escritorio para programar");
        compare(en(ultimo(), "texto-tarjeta").text, "Código, Terminal y Navegador en el espacio 3");
        compare(lanzadas, []);
        compare(mandado("focus_workspace").length, 0);
        mouseClick(en(ultimo(), "confirmar"));
        compare(mandado("focus_workspace").map(p => p.id), ["w3"]);
        compare(lanzadas, ["zed", "kitty", "zen-browser"]);
        compare(en(ultimo(), "texto-tarjeta").text, "Hecho: escritorio para programar");
        // Abrir apps no se deshace.
        compare(en(ultimo(), "deshacer"), null);
    }

    function test_07_abrir_una_app_en_un_espacio() {
        escribir("Abrí Zen en el escritorio 2");
        compare(mandado("focus_workspace").map(p => p.id), ["w2"]);
        compare(lanzadas, ["zen-browser"]);
        compare(en(ultimo(), "texto").text, "Abrí Zen Browser en el escritorio 2 y te llevé ahí.");
        escribir("abrime firefox");
        compare(lanzadas, ["zen-browser", "firefox"]);
        compare(en(ultimo(), "texto").text, "Abrí Firefox en el escritorio 1.");
    }

    function test_08_respuesta_del_modelo_de_a_pedazos() {
        escribir("¿Qué es Wayland?");
        const p = mandado("ai_ask");
        compare(p.length, 1);
        compare(p[0].task, "chat");
        compare(p[0].json, false);
        compare(p[0].messages, [{ role: "user", text: "¿Qué es Wayland?" }]);
        verify(p[0].system.indexOf('"accion":"apagar"') >= 0);
        verify(uno("pensando"));
        // Mientras contesta, sin sugerencias.
        compare(todos(panel, "sugerencia").length, 0);
        evento({ ev: "ai_delta", id: p[0].id, text: "Wayland es " });
        compare(en(ultimo(), "texto").text, "Wayland es  ▍");
        compare(todos(panel, "pensando").length, 0);
        compare(en(ultimo(), "chip"), null);
        evento({ ev: "ai_delta", id: p[0].id, text: "un protocolo." });
        // Lo de otro pedido no se mezcla.
        evento({ ev: "ai_delta", id: p[0].id + 50, text: "OTRO" });
        compare(en(ultimo(), "texto").text, "Wayland es un protocolo. ▍");
        evento({ ev: "ai_done", id: p[0].id, engine: "nube", text: "Wayland es un protocolo.", error: "" });
        compare(en(ultimo(), "texto").text, "Wayland es un protocolo.");
        compare(en(ultimo(), "chip").text, "Nube");
        compare(en(ultimo(), "nombre-motor").text, "Claude Sonnet 5.6");
        compare(en(ultimo(), "tarjeta"), null);

        // La siguiente pregunta lleva la conversación.
        escribir("¿y X11?");
        const q = mandado("ai_ask")[1];
        compare(q.messages, [{ role: "user", text: "¿Qué es Wayland?" }, { role: "assistant", text: "Wayland es un protocolo." }, { role: "user", text: "¿y X11?" }]);
        evento({ ev: "ai_done", id: q.id, engine: "local", text: "Es el de antes.", error: "" });
        compare(en(ultimo(), "chip").text, "Local");
        compare(en(ultimo(), "nombre-motor").text, "Llama 3.2 3B, en tu equipo");
    }

    function test_09_el_modelo_pide_una_accion_de_la_lista() {
        compare(Config.c.dnd, 0);
        escribir("silenciá todo un rato");
        const id = mandado("ai_ask")[0].id;
        // El JSON no se ve mientras llega.
        evento({ ev: "ai_delta", id: id, text: "{\"accion\":" });
        verify(uno("pensando"));
        evento({ ev: "ai_done", id: id, engine: "local", text: "{\"accion\":\"no_molestar\",\"valor\":true}", error: "" });
        compare(Config.c.dnd, 1);
        compare(en(ultimo(), "texto-tarjeta").text, "Hecho: No molestar activado");
        mouseClick(en(ultimo(), "deshacer"));
        compare(Config.c.dnd, 0);

        // Una que pide confirmación, también la pide si la manda el modelo.
        escribir("andá cerrando todo en una hora");
        const id2 = mandado("ai_ask")[1].id;
        evento({ ev: "ai_done", id: id2, engine: "local", text: "```json\n{\"accion\":\"apagar\",\"minutos\":60}\n```", error: "" });
        compare(en(ultimo(), "confirmar").text, "Programar");
        compare(Quickshell.ejecutado.length, 0);
        Ia.confirm(Ia.msgs.count - 1, false);
    }

    function test_10_nunca_un_comando_libre() {
        escribir("borrá mi carpeta");
        const id = mandado("ai_ask")[0].id;
        evento({ ev: "ai_done", id: id, engine: "nube", text: "{\"accion\":\"comando\",\"cmd\":\"rm -rf ~\"}", error: "" });
        compare(en(ultimo(), "texto").text, "Eso no lo sé hacer: puedo cambiar algunos ajustes, abrir apps y contestar preguntas.");
        compare(Quickshell.ejecutado, []);
        compare(lanzadas, []);
        compare(en(ultimo(), "tarjeta"), null);
    }

    function test_11_sin_motor_dice_como_arreglarlo() {
        escribir("contame un chiste");
        const id = mandado("ai_ask")[0].id;
        // Dice por qué, con el motivo del núcleo, y cómo arreglarlo.
        evento({ ev: "ai_done", id: id, engine: "ninguno", text: "", error: "Sin motor: elegiste el motor Local." });
        compare(en(ultimo(), "texto").text, "Sin motor: elegiste el motor Local.");
        compare(en(ultimo(), "chip").text, "Sin motor");
        compare(en(ultimo(), "texto-tarjeta").text, "Configurá un motor");
        // Sin motivo, el texto de siempre.
        escribir("contame otro");
        evento({ ev: "ai_done", id: mandado("ai_ask")[1].id, engine: "ninguno", text: "", error: "" });
        compare(en(ultimo(), "texto").text, "No hay ningún motor disponible: falta Ollama y no hay una clave de API guardada.");
        compare(en(ultimo(), "texto-tarjeta").text, "Configurá un motor");
        mouseClick(en(ultimo(), "abrir-ajustes"));
        compare(Settings.shown, true);
        compare(Settings.tab, "ia");
        Settings.close();
        // Un error de un motor que sí respondió: el error, sin tarjeta.
        escribir("otra cosa");
        const id2 = mandado("ai_ask")[2].id;
        evento({ ev: "ai_done", id: id2, engine: "local", text: "", error: "se pasó el tiempo" });
        compare(en(ultimo(), "texto").text, "se pasó el tiempo");
        compare(en(ultimo(), "tarjeta"), null);
    }

    function test_12_el_nucleo_se_reinicia_y_nada_se_traba() {
        escribir("¿cuánto es 2 + 2?");
        verify(Ia.busy);
        Stub.proceso.started();
        verify(!Ia.busy);
        compare(en(ultimo(), "texto").text, "Se reinició el núcleo de Smooty. Probá de nuevo.");
        compare(en(ultimo(), "chip").text, "Sin motor");
    }

    function test_13_conversacion_nueva_corta_lo_pendiente() {
        escribir("explicame Rust");
        const id = mandado("ai_ask")[0].id;
        mouseClick(uno("nueva"));
        compare(mandado("ai_cancel"), [{ cmd: "ai_cancel", id: id }]);
        compare(Ia.msgs.count, 0);
        verify(uno("vacio"));
        evento({ ev: "ai_done", id: id, engine: "nube", text: "tarde", error: "" });
        compare(Ia.msgs.count, 0);
        compare(todos(panel, "sugerencia").length, 6);
    }

    function test_14_la_conversacion_sigue_al_cerrar_el_panel() {
        escribir("poné el modo oscuro");
        panel.destroy();
        panel = panelAsistente.createObject(caso);
        compare(todos(panel, "yo").length, 1);
        compare(en(ultimo(), "texto-tarjeta").text, "Hecho: modo oscuro");
    }

    function test_15_apagado_en_ajustes() {
        const f = Object.assign({}, Config.c.ia.funciones, { asistente: 0 });
        Config.set("ia", Object.assign({}, Config.c.ia, { funciones: f }));
        Motion.still = true;
        verify(uno("apagado"));
        compare(todos(panel, "campo").length, 0);
        Ia.send("poné el modo claro");
        compare(Ia.msgs.count, 0);
        compare(Config.c.modo, "oscuro");
        mouseClick(uno("encender"));
        compare(Settings.tab, "ia");
        Settings.close();
        Config.set("ia", Object.assign({}, Config.c.ia, { funciones: Object.assign({}, f, { asistente: 1 }) }));
        Motion.still = true;
    }

    // La isla ✦ de la barra: se ve solo con el asistente prendido.
    function test_16_isla_de_la_barra() {
        const isla = islaAsistente.createObject(caso);
        verify(isla.shown);
        verify(isla.button);
        verify(isla.full > 0);
        let tocada = 0;
        isla.activated.connect(() => tocada++);
        waitForRendering(isla);
        mouseClick(isla);
        compare(tocada, 1);
        const f = Config.c.ia.funciones;
        Config.set("ia", Object.assign({}, Config.c.ia, { funciones: Object.assign({}, f, { asistente: 0 }) }));
        Motion.still = true;
        verify(!isla.shown);
        Config.set("ia", Object.assign({}, Config.c.ia, { funciones: f }));
        Motion.still = true;
        verify(isla.shown);
        isla.destroy();
    }

    // Lo del protocolo que usan las otras funciones: imágenes y dictado.
    function test_17_imagenes_y_dictado_del_nucleo() {
        let imagen = null, dictado = null;
        const fi = ev => imagen = ev, fd = ev => dictado = ev;
        Core.aiImaged.connect(fi);
        Core.dictated.connect(fd);
        const id = Core.aiImage("montañas al atardecer", 3840, 2160, 4);
        compare(mandado("ai_image"), [{ cmd: "ai_image", id: id, prompt: "montañas al atardecer", w: 3840, h: 2160, n: 4 }]);
        evento({ ev: "ai_image", id: id, state: "listo", paths: ["/f/ia-1.png"], error: "" });
        compare(imagen.paths, ["/f/ia-1.png"]);
        Core.dictate(true);
        Core.dictate(false);
        compare(mandado("dictate").map(p => p.on), [true, false]);
        evento({ ev: "dictate", state: "listo", level: 0, text: "hola", error: "" });
        compare(dictado.text, "hola");
        Core.aiImaged.disconnect(fi);
        Core.dictated.disconnect(fd);
    }

    // Lo que llegó antes de un error se ve, con el error abajo.
    function test_18_texto_a_medias_y_error() {
        escribir("contame de Rust");
        const id = mandado("ai_ask")[0].id;
        evento({ ev: "ai_delta", id: id, text: "Rust es un lenguaje" });
        evento({ ev: "ai_done", id: id, engine: "nube", text: "Rust es un lenguaje", error: "Se cortó la conexión con Anthropic." });
        compare(en(ultimo(), "texto").text, "Rust es un lenguaje\n\n(Se cortó: Se cortó la conexión con Anthropic.)");
        compare(en(ultimo(), "chip").text, "Nube");
    }

    // Mientras contesta, el botón de enviar es Parar; parar deja "Cancelado." si no había llegado nada.
    function test_19_parar_la_respuesta() {
        verify(uno("enviar"));
        compare(todos(panel, "parar").length, 0);
        escribir("una pregunta larga");
        const id = mandado("ai_ask")[0].id;
        compare(todos(panel, "enviar").length, 0);
        mouseClick(uno("parar"));
        compare(mandado("ai_cancel"), [{ cmd: "ai_cancel", id: id }]);
        verify(!Ia.busy);
        compare(en(ultimo(), "texto").text, "Cancelado.");
        compare(todos(panel, "pensando").length, 0);
        compare(en(ultimo(), "chip"), null);
        verify(uno("enviar"));
        // Con algo ya escrito, queda lo que llegó.
        escribir("otra");
        const id2 = mandado("ai_ask")[1].id;
        evento({ ev: "ai_delta", id: id2, text: "Empiezo" });
        Ia.stop();
        compare(en(ultimo(), "texto").text, "Empiezo");
        // Mandar otra cosa también corta la anterior.
        escribir("tercera");
        escribir("cuarta");
        compare(mandado("ai_cancel").length, 3);
        compare(todos(panel, "texto").filter(t => t.text === "Cancelado.").length, 2);
    }

    // Las sugerencias en otro idioma también las entienden las reglas.
    function test_20_sugerencias_en_ingles() {
        Config.set("lengua", "en");
        Motion.still = true;
        const s = todos(panel, "sugerencia")[0];
        compare(s.modelData, "Poné el modo claro");
        mouseClick(s);
        compare(Config.c.modo, "claro");
        compare(todos(panel, "yo")[0].t, "Switch to light mode");
        compare(mandado("ai_ask").length, 0);
        Config.set("modo", "oscuro");
        Config.set("lengua", "es");
        Motion.still = true;
    }

    // Deshacer el volumen sin salida de audio no rompe nada.
    function test_21_deshacer_el_volumen_sin_salida() {
        Pipewire.defaultAudioSink = { ready: true, audio: { volume: .5, muted: false } };
        escribir("volumen al 30");
        Pipewire.defaultAudioSink = null;
        mouseClick(en(ultimo(), "deshacer"));
        compare(en(ultimo(), "texto-tarjeta").text, "Deshecho: volumen al 30 %");
    }

    // Sin núcleo, o si se reinicia, las imágenes y el dictado terminan con error: nada se traba.
    function test_22_imagenes_y_dictado_sin_nucleo() {
        const vistos = [];
        const fi = ev => vistos.push(["imagen", ev.state, ev.error]), fd = ev => vistos.push(["dictado", ev.state, ev.error]);
        Core.aiImaged.connect(fi);
        Core.dictated.connect(fd);
        Stub.proceso.running = false;
        const id = Core.aiImage("x", 1920, 1080, 4);
        Core.dictate(true);
        wait(0);
        compare(vistos, [["imagen", "error", "El núcleo de Smooty no está corriendo."], ["dictado", "error", "El núcleo de Smooty no está corriendo."]]);
        Stub.proceso.running = true;
        vistos.length = 0;
        // Pendientes cuando el núcleo se reinicia.
        const id2 = Core.aiImage("y", 1920, 1080, 4);
        Core.dictate(true);
        evento({ ev: "dictate", state: "escuchando", level: .3, text: "", error: "" });
        vistos.length = 0;
        Stub.proceso.started();
        compare(vistos, [["imagen", "error", "Se reinició el núcleo de Smooty. Probá de nuevo."], ["dictado", "error", "Se reinició el núcleo de Smooty. Probá de nuevo."]]);
        // Una imagen que ya terminó no vuelve a avisar.
        vistos.length = 0;
        const id3 = Core.aiImage("z", 1920, 1080, 4);
        evento({ ev: "ai_image", id: id3, state: "listo", paths: ["/f/a.png"], error: "" });
        Stub.proceso.started();
        compare(vistos.map(v => v[0] + ":" + v[1]), ["imagen:listo"]);
        Core.aiImaged.disconnect(fi);
        Core.dictated.disconnect(fd);
    }
}
