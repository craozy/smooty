import QtQuick
import QtTest
import Quickshell
import Quickshell.Io
import "../core"
import "../overlays"
import "../panels"

// El dictado: Super + H empieza y otra vez termina (`dictate toggle`), el OSD con la onda que sigue
// el nivel del micrófono, y lo dictado se escribe con wtype donde está el foco. Siempre local.
TestCase {
    id: caso
    name: "Dictado"
    when: windowShown
    width: 600
    height: 300
    visible: true

    Component {
        id: cOsd

        DictadoOsd {}
    }

    Ipc {
        id: ipc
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

    function uno(item, nombre) {
        const r = todos(item, nombre);
        compare(r.length, 1, nombre);
        return r[0];
    }

    function escribe() {
        return Stub.procesos.find(p => p.objectName === "dictado-escribir");
    }

    function copia() {
        return Stub.procesos.find(p => p.objectName === "dictado-copiar");
    }

    // Lo que recibe `p` por su entrada al arrancar; después la cierra.
    function entrada(p) {
        p.escrito = [];
        p.started();
        verify(!p.stdinEnabled);
        return p.escrito;
    }

    // Si `texto` aparece en los argumentos de algún programa (se vería en /proc/<pid>/cmdline).
    function enArgumentos(texto) {
        const tiene = c => (Array.isArray(c) ? c : (c && c.command) || []).some(a => String(a).indexOf(texto) >= 0);
        return Stub.procesos.some(p => tiene(p.command)) || Quickshell.ejecutado.some(tiene);
    }

    function dictado() {
        for (let i = 0; i < ipc.data.length; i++) {
            if (ipc.data[i].target === "dictate")
                return ipc.data[i];
        }
        return null;
    }

    function initTestCase() {
        verify(Core);
        verify(Dictado);
        Stub.proceso.running = true;
        Stub.archivo.disco = "{}";
        Stub.archivo.loaded();
        tryVerify(() => Config.leido);
    }

    function init() {
        Config.set("ia", Object.assign({}, Config.c.ia, { funciones: Object.assign({}, Config.c.ia.funciones, { dictado: 1 }) }));
        Motion.still = true;
        Dictado.state = "";
        Dictado._descartar = false;
        Ctl.locked = false;
        Quickshell.ejecutado = [];
        Stub.proceso.escrito = [];
        if (escribe())
            escribe().running = false;
    }

    function test_escucha_con_la_onda_y_escribe_lo_dictado() {
        const osd = createTemporaryObject(cOsd, caso);
        verify(!osd.visible);
        // Super + H.
        dictado().toggle();
        compare(mandado("dictate"), [{ cmd: "dictate", on: true }]);
        verify(osd.visible);
        compare(uno(osd, "texto-dictado").text, "Escuchando…");
        compare(uno(osd, "chip-dictado").engine, "local");
        const barras = todos(osd, "barra");
        compare(barras.length, 18);
        // El nivel del micrófono mueve la última barra.
        evento({ ev: "dictate", state: "escuchando", level: 0, text: "", error: "" });
        const quieta = barras[17].height;
        evento({ ev: "dictate", state: "escuchando", level: 0.9, text: "", error: "" });
        verify(barras[17].height > quieta);
        compare(Dictado.levels[Dictado.levels.length - 1], 0.9);

        // Otra vez Super + H: termina y lo pasa a texto.
        dictado().toggle();
        compare(mandado("dictate"), [{ cmd: "dictate", on: true }, { cmd: "dictate", on: false }]);
        compare(uno(osd, "texto-dictado").text, "Pasando a texto…");
        evento({ ev: "dictate", state: "procesando", level: 0, text: "", error: "" });
        evento({ ev: "dictate", state: "listo", level: 0, text: "Bajá el brillo al 40", error: "" });
        compare(uno(osd, "texto-dictado").text, "Bajá el brillo al 40");
        compare(escribe().command, ["wtype", "-"]);
        verify(escribe().running);
        compare(entrada(escribe()), ["Bajá el brillo al 40"]);
        verify(!enArgumentos("Bajá el brillo"));
        escribe().running = false;
        escribe().exited(0, 0);
        tryVerify(() => !osd.visible);
        compare(Quickshell.ejecutado, []);
    }

    function test_sin_wtype_queda_copiado() {
        Dictado.start();
        Dictado.stop();
        evento({ ev: "dictate", state: "listo", level: 0, text: "hola", error: "" });
        // wtype arrancó y falló.
        compare(entrada(escribe()), ["hola"]);
        escribe().running = false;
        escribe().exited(1, 0);
        compare(copia().command, ["wl-copy", "--type", "text/plain"]);
        verify(copia().running);
        compare(entrada(copia()), ["hola"]);
        copia().running = false;
        copia().exited(0, 0);
        verify(!enArgumentos("hola"));
        compare(Dictado.state, "error");
        compare(Dictado.error, "No se pudo escribir con wtype: el texto quedó copiado.");
    }

    // Sin wtype instalado, Quickshell no avisa `exited`: solo deja de correr. Igual queda copiado.
    function test_wtype_que_no_arranca_queda_copiado() {
        Dictado.start();
        Dictado.stop();
        evento({ ev: "dictate", state: "listo", level: 0, text: "hola", error: "" });
        verify(escribe().running);
        escribe().noArranca();
        verify(copia().running);
        compare(entrada(copia()), ["hola"]);
        copia().running = false;
        copia().exited(0, 0);
        compare(Dictado.state, "error");
        compare(Dictado.error, "No se pudo escribir con wtype: el texto quedó copiado.");
        // Lo que no se escribió no queda esperando: un arranque tardío no lo escribe.
        escribe().escrito = [];
        escribe().started();
        compare(escribe().escrito, [""]);
    }

    // Sin wtype ni wl-copy, lo dice.
    function test_sin_wtype_ni_wl_copy_lo_dice() {
        Dictado.start();
        Dictado.stop();
        evento({ ev: "dictate", state: "listo", level: 0, text: "hola", error: "" });
        escribe().noArranca();
        copia().noArranca();
        compare(Dictado.state, "error");
        compare(Dictado.error, "No se pudo escribir con wtype ni copiar con wl-copy.");
    }

    function test_mantener_con_start_y_stop() {
        dictado().start();
        dictado().start();
        compare(mandado("dictate").length, 1);
        dictado().stop();
        compare(mandado("dictate"), [{ cmd: "dictate", on: true }, { cmd: "dictate", on: false }]);
    }

    function test_error_del_nucleo() {
        const osd = createTemporaryObject(cOsd, caso);
        Dictado.start();
        evento({ ev: "dictate", state: "error", level: 0, text: "", error: "Falta whisper-cli." });
        compare(uno(osd, "texto-dictado").text, "Falta whisper-cli.");
        verify(!escribe() || !escribe().running);
    }

    // Sin núcleo, Core avisa con un error y el OSD lo dice.
    function test_sin_nucleo_dice_por_que() {
        Stub.proceso.running = false;
        Dictado.start();
        tryCompare(Dictado, "state", "error");
        compare(Dictado.error, "El núcleo de Smooty no está corriendo.");
        Stub.proceso.running = true;
    }

    function test_apagado_no_escucha() {
        Config.set("ia", Object.assign({}, Config.c.ia, { funciones: Object.assign({}, Config.c.ia.funciones, { dictado: 0 }) }));
        Motion.still = true;
        Dictado.toggle();
        compare(mandado("dictate").length, 0);
        compare(Dictado.error, "El dictado está apagado en Ajustes → Inteligencia artificial.");
    }

    function test_lo_dictado_sin_controles_y_vacio_no_se_escribe() {
        Dictado.start();
        Dictado.stop();
        evento({ ev: "dictate", state: "listo", level: 0, text: "hola\u001b[2J\nchau", error: "" });
        compare(entrada(escribe()), ["hola [2J chau"]);
        escribe().running = false;
        Dictado.state = "";
        Dictado.start();
        Dictado.stop();
        evento({ ev: "dictate", state: "listo", level: 0, text: "\n ", error: "" });
        verify(!escribe().running);
    }

    // Al bloquearse se deja de escuchar y lo que llegue no se escribe.
    function test_al_bloquear_corta() {
        Dictado.start();
        Ctl.locked = true;
        compare(Dictado.state, "");
        compare(mandado("dictate"), [{ cmd: "dictate", on: true }, { cmd: "dictate", on: false }]);
        evento({ ev: "dictate", state: "listo", level: 0, text: "secreto", error: "" });
        verify(!escribe() || !escribe().running);
        Ctl.locked = false;
    }

    // Bloquear, desbloquear y volver a dictar antes de que termine lo descartado: lo viejo no se
    // escribe y el OSD sigue con el dictado nuevo.
    function test_lo_descartado_no_se_escribe_en_el_nuevo() {
        Dictado.start();
        Ctl.locked = true;
        Ctl.locked = false;
        Dictado.start();
        compare(Dictado.state, "escuchando");
        evento({ ev: "dictate", state: "procesando", level: 0, text: "", error: "" });
        compare(Dictado.state, "escuchando");
        evento({ ev: "dictate", state: "listo", level: 0, text: "lo de antes", error: "" });
        verify(!escribe() || !escribe().running);
        compare(Dictado.state, "escuchando");
        // El dictado nuevo sí.
        evento({ ev: "dictate", state: "escuchando", level: 0.5, text: "", error: "" });
        Dictado.stop();
        evento({ ev: "dictate", state: "listo", level: 0, text: "lo nuevo", error: "" });
        compare(entrada(escribe()), ["lo nuevo"]);
        escribe().running = false;
    }

    // Si el núcleo empieza a escuchar sin que la shell lo sepa (un pedido en cola), se ve el OSD.
    function test_el_osd_sigue_al_nucleo() {
        evento({ ev: "dictate", state: "escuchando", level: 0.2, text: "", error: "" });
        compare(Dictado.state, "escuchando");
        Dictado.toggle();
        compare(mandado("dictate"), [{ cmd: "dictate", on: false }]);
    }

    function test_bloqueado_no_escucha() {
        Ctl.locked = true;
        Dictado.toggle();
        compare(mandado("dictate").length, 0);
        compare(Dictado.state, "");
    }
}
