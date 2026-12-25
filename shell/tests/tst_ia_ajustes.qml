import QtQuick
import QtTest
import Quickshell
import Quickshell.Io
import "../core"
import "../settings/sections"

// Ajustes → Inteligencia artificial, con los eventos del núcleo armados a mano: el motor y lo que
// va a cada uno, Ollama, la clave (que nunca se ve entera), las pruebas, la privacidad y las
// funciones. Los tests van en orden.
TestCase {
    id: caso
    name: "AjustesIA"
    when: windowShown
    width: 760
    height: 2400
    visible: true

    QtObject {
        id: ventana
        property Item overlay: capa
    }

    property Item seccion: null

    Component {
        id: seccionIA

        IA {
            width: 700
            win: ventana
        }
    }

    Item {
        id: capa
        anchors.fill: parent
        z: 10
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
        const r = todos(seccion, nombre);
        compare(r.length, 1, nombre);
        return r[0];
    }

    // La descripción de la fila que contiene a `item`.
    function desc(item) {
        let p = item;
        while (p && !("desc" in p))
            p = p.parent;
        return p.desc;
    }

    function estado(o) {
        evento(Object.assign({ ev: "ai_status", ollama: "ok", models: [], cloud: "sin_clave", provider: "anthropic", images: false }, o));
    }

    function initTestCase() {
        verify(Core);
        verify(Stub.proceso);
        Stub.proceso.running = true;
        Stub.archivo.disco = "{}";
        Stub.archivo.loaded();
        tryVerify(() => Config.leido);
    }

    function init() {
        Stub.proceso.escrito = [];
        Quickshell.ejecutado = [];
        seccion = seccionIA.createObject(caso);
        Motion.still = true;
    }

    function cleanup() {
        seccion.destroy();
        wait(0);
    }

    function test_01_grupos_como_el_prototipo() {
        // Al abrirse pregunta cómo están los motores.
        compare(mandado("ai_status").length, 1);
        for (const g of ["mc-iamotor", "mc-ialocal", "mc-ianube", "mc-iapriv", "mc-iafun"])
            verify(uno(g), g);
        compare(uno("mc-iamotor").title, "Motor");
        compare(uno("mc-iapriv").title, "Nunca mandar a la nube");
        compare(uno("motor").options.map(o => o[1]), ["Local", "Nube", "Automático"]);
        compare(uno("motor").current, "auto");
        compare(uno("whisper").options.map(o => o[1]), ["base, rápido", "small, más preciso"]);
        compare(uno("proveedor").options.map(o => o[1]), ["Anthropic Claude", "OpenAI", "Google Gemini", "OpenRouter"]);
        compare(uno("modelo-nube").options.map(o => o[0]), ["claude-sonnet-5-6", "claude-opus-5-6", "claude-haiku-5-5"]);
        // Vacío en la config: se ve el de fábrica del núcleo.
        compare(Config.c.ia.modeloNube, "");
        compare(uno("modelo-nube").current, "claude-sonnet-5-6");
        // Las nueve funciones, prendidas de fábrica, y la privacidad, también.
        for (const f of ["asistente", "lanzador", "captura", "clip", "dictado", "avisos", "crear", "paleta", "terminal"])
            verify(uno("f-" + f).checked, f);
        for (const p of ["privCaptura", "privClip", "privAvisos"])
            verify(uno(p).checked, p);
    }

    function test_02_motor_y_reparto() {
        estado({ ollama: "ok", cloud: "ok", images: true });
        const motores = () => todos(seccion, "ruta").map(r => r.engine);
        // Rápido, pesado, crear fondos, lo privado y el dictado.
        compare(motores(), ["local", "nube", "nube", "local", "local"]);
        verify(/^Lo rápido y lo privado va al motor local/.test(desc(uno("motor"))));
        uno("motor").picked("nube");
        Motion.still = true;
        compare(Config.c.ia.motor, "nube");
        compare(motores(), ["nube", "nube", "nube", "local", "local"]);
        verify(/^Todo va a Anthropic Claude/.test(desc(uno("motor"))));
        // Sin Ollama, lo privado no tiene motor: nunca va a la nube.
        estado({ ollama: "sin_ollama", cloud: "ok", images: true });
        compare(motores(), ["nube", "nube", "nube", "none", "local"]);
        // Local elegido a mano y sin Ollama: ninguno, aunque haya nube.
        uno("motor").picked("local");
        Motion.still = true;
        compare(motores(), ["none", "none", "none", "none", "local"]);
        uno("motor").picked("auto");
        Motion.still = true;
    }

    function test_03_ollama_sin_instalar() {
        estado({ ollama: "sin_ollama" });
        compare(desc(uno("instalar")), "No está instalado");
        compare(todos(seccion, "texto-comandos").length, 0);
        verify(!uno("probar-local").enabled);
        mouseClick(uno("instalar"));
        compare(uno("texto-comandos").text, "sudo pacman -S ollama\nsudo systemctl enable --now ollama\nollama pull llama3.2:3b");
        mouseClick(uno("copiar"));
        compare(Quickshell.ejecutado, [["wl-copy", "--", "sudo pacman -S ollama\nsudo systemctl enable --now ollama\nollama pull llama3.2:3b"]]);
        mouseClick(uno("ya-instalado"));
        compare(mandado("ai_status").length, 2);
        estado({ ollama: "ok", models: ["llama3.2:3b", "mistral:7b"] });
        compare(todos(seccion, "texto-comandos").length, 0);
        compare(todos(seccion, "instalar").length, 0);
        compare(uno("ollama").desc, "Conectado. Corre en tu equipo, sin internet");
        // Los modelos que ya están en Ollama también se pueden elegir.
        compare(uno("modelo-local").options.map(o => o[0]), ["llama3.2:3b", "gemma3:4b", "qwen2.5:7b", "mistral:7b"]);
        verify(/^Ocupa 2 GB y usa unos 4 GB/.test(desc(uno("modelo-local"))));
        uno("modelo-local").picked("mistral:7b");
        compare(Config.c.ia.modeloLocal, "mistral:7b");
        compare(desc(uno("modelo-local")), "Uno que ya bajaste con Ollama");
        Config.set("ia", Object.assign({}, Config.c.ia, { modeloLocal: "llama3.2:3b" }));
        Motion.still = true;
    }

    function test_04_probar_los_motores() {
        estado({ ollama: "ok", cloud: "ok" });
        verify(uno("probar-local").enabled);
        mouseClick(uno("probar-local"));
        compare(mandado("ai_test"), [{ cmd: "ai_test", engine: "local" }]);
        compare(desc(uno("probar-local")), "Probando…");
        evento({ ev: "ai_test", engine: "local", ok: true, ms: 840, error: "" });
        compare(desc(uno("probar-local")), "Respondió en 840 ms");
        mouseClick(uno("probar-nube"));
        evento({ ev: "ai_test", engine: "nube", ok: false, ms: 0, error: "la clave no sirve" });
        compare(desc(uno("probar-nube")), "la clave no sirve");
    }

    function test_05_la_clave_nunca_se_ve_entera() {
        estado({ cloud: "sin_clave" });
        compare(uno("clave").placeholder, "sk-ant-…");
        compare(uno("clave").password, true);
        compare(todos(seccion, "borrar-clave").length, 0);
        uno("clave").text = "sk-ant-secreta-x9Qz";
        mouseClick(uno("guardar-clave"));
        // Va al núcleo y el campo se vacía enseguida.
        compare(mandado("ai_key"), [{ cmd: "ai_key", provider: "anthropic", key: "sk-ant-secreta-x9Qz" }]);
        compare(uno("clave").text, "");
        evento({ ev: "ai_key", provider: "anthropic", saved: true, last4: "x9Qz", error: "" });
        compare(desc(uno("clave")), "Guardada en el llavero · •••• x9Qz");
        compare(uno("clave").placeholder, "•••••••••••• guardada");
        // Ni en la config ni en la pantalla.
        verify(JSON.stringify(Config.c).indexOf("secreta") < 0);
        verify(JSON.stringify(Core.aiKeys).indexOf("secreta") < 0);
        // Vacío no manda nada.
        mouseClick(uno("guardar-clave"));
        compare(mandado("ai_key").length, 1);
        mouseClick(uno("borrar-clave"));
        compare(mandado("ai_key")[1], { cmd: "ai_key", provider: "anthropic", key: "" });
        evento({ ev: "ai_key", provider: "anthropic", saved: false, last4: "", error: "" });
        verify(/^Sin guardar/.test(desc(uno("clave"))));
        compare(todos(seccion, "borrar-clave").length, 0);
        // El error del llavero se muestra aparte de si hay clave.
        evento({ ev: "ai_key", provider: "anthropic", saved: false, last4: "", error: "no está instalado secret-tool" });
        compare(desc(uno("clave")), "Sin guardar. Se guarda en el llavero del sistema, nunca en texto plano.\nno está instalado secret-tool");
        // Guardada, aunque la nube dé error: lo que dice `ai_key`, no el estado de la nube.
        estado({ cloud: "error" });
        evento({ ev: "ai_key", provider: "anthropic", saved: true, last4: "x9Qz", error: "El llavero no respondió." });
        compare(desc(uno("clave")), "Guardada en el llavero · •••• x9Qz\nEl llavero no respondió.");
        compare(todos(seccion, "borrar-clave").length, 1);
        // Con el llavero bloqueado el núcleo sabe que está, pero no sus últimos 4.
        estado({ cloud: "ok" });
        evento({ ev: "ai_key", provider: "anthropic", saved: true, last4: "", error: "" });
        compare(desc(uno("clave")), "Guardada en el llavero");
        compare(todos(seccion, "borrar-clave").length, 1);
        evento({ ev: "ai_key", provider: "anthropic", saved: false, last4: "", error: "" });
    }

    function test_06_cambiar_de_proveedor() {
        uno("proveedor").picked("openrouter");
        Motion.still = true;
        compare(Config.c.ia.proveedor, "openrouter");
        compare(Config.c.ia.modeloNube, "");
        compare(uno("modelo-nube").options.map(o => o[0]), ["anthropic/claude-sonnet-5.6", "openai/gpt-6.2-sol", "google/gemini-4-neon", "openrouter/auto"]);
        compare(uno("modelo-nube").options[3][1], "El que elija OpenRouter");
        compare(uno("modelo-nube").current, "anthropic/claude-sonnet-5.6");
        compare(uno("clave").placeholder, "sk-or-…");
        uno("modelo-nube").picked("openai/gpt-6.2-sol");
        compare(Config.c.ia.modeloNube, "openai/gpt-6.2-sol");
        // Volver al de fábrica guarda vacío.
        uno("modelo-nube").picked("anthropic/claude-sonnet-5.6");
        compare(Config.c.ia.modeloNube, "");
        uno("modelo-nube").picked("openrouter/auto");
        uno("proveedor").picked("anthropic");
        Motion.still = true;
        compare(Config.c.ia.modeloNube, "");
    }

    // Una nube con error no cuenta como clave guardada; Enter en el campo es Guardar.
    function test_06b_clave_con_error_y_enter() {
        uno("proveedor").picked("gemini");
        Motion.still = true;
        estado({ cloud: "error", provider: "gemini" });
        verify(/^Sin guardar/.test(desc(uno("clave"))));
        compare(todos(seccion, "borrar-clave").length, 0);
        const entrada = findChild(uno("clave"), "entrada");
        entrada.forceActiveFocus();
        uno("clave").text = "AIza-secreta";
        keyClick(Qt.Key_Return);
        compare(mandado("ai_key"), [{ cmd: "ai_key", provider: "gemini", key: "AIza-secreta" }]);
        compare(uno("clave").text, "");
        // Dejar el campo no guarda nada.
        uno("clave").text = "AIza-otra";
        entrada.focus = false;
        compare(mandado("ai_key").length, 1);
        uno("clave").text = "";
        uno("proveedor").picked("anthropic");
        Motion.still = true;
    }

    function test_07_privacidad_y_funciones() {
        uno("privClip").toggled();
        compare(Config.c.ia.privClip, 0);
        uno("privClip").toggled();
        compare(Config.c.ia.privClip, 1);
        uno("f-lanzador").toggled();
        compare(Config.c.ia.funciones.lanzador, 0);
        compare(Config.c.ia.funciones.asistente, 1);
        uno("f-lanzador").toggled();
        compare(Config.c.ia.funciones.lanzador, 1);
        uno("whisper").picked("small");
        compare(Config.c.ia.whisper, "small");
        uno("whisper").picked("base");
        Motion.still = true;
    }

    // El asistente y el dictado dicen la combinación que tienen en Atajos, no la de fábrica.
    function test_07b_funciones_con_su_atajo() {
        compare(desc(uno("f-asistente")), "Super + A abre el chat; puede cambiar ajustes y abrir apps");
        compare(desc(uno("f-dictado")), "Tocá Super + H, hablá y volvé a tocar; siempre local");
        evento({ ev: "binds", actions: [
            { id: "asistente", label: "Asistente", group: "shell", keys: "Super + A", mods_only: false },
            { id: "dictado", label: "Dictado", group: "shell", keys: "Super + H", mods_only: false }
        ] });
        Config.set("atajos", { asistente: "Super + Mayús + I", dictado: "Super + V" });
        Motion.still = true;
        compare(desc(uno("f-asistente")), "Super + Mayús + I abre el chat; puede cambiar ajustes y abrir apps");
        compare(desc(uno("f-dictado")), "Tocá Super + V, hablá y volvé a tocar; siempre local");
        Config.set("atajos", {});
        Motion.still = true;
        compare(desc(uno("f-asistente")), "Super + A abre el chat; puede cambiar ajustes y abrir apps");
        evento({ ev: "binds", actions: [] });
    }

    // `?` está en el prompt de Smooty: sin él, la fila lo dice y lleva a Terminal.
    function test_08_la_terminal_necesita_el_prompt() {
        Config.set("temas", Object.assign({}, Config.c.temas, { prompt: 0 }));
        Motion.still = true;
        compare(uno("falta-prompt").text, "Necesita un prompt de Smooty");
        uno("ir-terminal").clicked();
        compare(Settings.tab, "terminal");
        Config.set("temas", Object.assign({}, Config.c.temas, { prompt: 1 }));
        Motion.still = true;
        compare(todos(seccion, "falta-prompt").length, 0);
        compare(todos(seccion, "ir-terminal").length, 0);
    }
}
