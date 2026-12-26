import QtQuick
import QtTest
import Quickshell
import Quickshell.Io
import "../core"
import "../bar"
import "../panels"

// El temporizador y el Pomodoro: el ciclo completo con No molestar (que vuelve a como estaba),
// pausar, saltar y reiniciar en cualquier etapa, el temporizador, la isla con sus estilos y el
// panel. Para no esperar minutos, lo que falta se acorta a mano.
TestCase {
    id: caso
    name: "Temporizador"
    when: windowShown
    width: 700
    height: 900
    visible: true

    Component {
        id: cIsla
        Tempo {}
    }

    Component {
        id: cPanel
        TempoPanel {
            width: 380
        }
    }

    readonly property bool sinIconos: Qt.createComponent("../bar/Icon.qml").status === Component.Error

    function iconos(n) {
        if (sinIconos)
            for (let i = 0; i < n; i++)
                ignoreWarning(new RegExp("Icon\\.qml.*variableAxes"));
    }

    // Deja que a lo que corre le falte casi nada y espera a que termine.
    function terminar(cual) {
        const antes = Notifs.count;
        const casi = { left: .1, endsAt: Date.now() + 100 };
        if (cual === "P")
            Temporizador.pomo = Object.assign({}, Temporizador.pomo, casi);
        else
            Temporizador.timer = Object.assign({}, Temporizador.timer, casi);
        tryVerify(() => Notifs.count === antes + 1, 3000);
        return Notifs.list[0];
    }

    // El que se ve con ese nombre (las dos pestañas tienen sus botones).
    function boton(raiz, nombre) {
        const r = [];
        const buscar = it => {
            if (it.objectName === nombre && seVe(it))
                r.push(it);
            for (let i = 0; i < it.children.length; i++)
                buscar(it.children[i]);
        };
        buscar(raiz);
        compare(r.length, 1, nombre);
        return r[0];
    }

    function seVe(item) {
        for (let i = item; i !== null; i = i.parent) {
            if (!i.visible)
                return false;
        }
        return true;
    }

    // No molestar se anota en la config: hasta leerla, no se toca.
    function initTestCase() {
        verify(Config);
        Stub.archivo.loadFailed(FileViewError.FileNotFound);
        verify(Config.leido);
    }

    function init() {
        Config.set("pdndAntes", -1);
        Config.set("lengua", "es");
        Config.set("tempo", "anillo");
        Config.set("pdnd", "si");
        Config.set("foco", 25);
        Config.set("corto", 5);
        Config.set("largo", 15);
        Config.set("ciclos", 2);
        Config.set("dnd", 0);
        Motion.still = true;
        Temporizador.pomoReset();
        Temporizador.timerCancel();
        Temporizador.timerSet(300);
        Temporizador.tab = "pomo";
        Notifs.clear();
    }

    function cleanup() {
        Temporizador.pomoReset();
        Temporizador.timerCancel();
        Config.set("dnd", 0);
        Motion.still = false;
    }

    function test_pomodoro_completo_con_no_molestar() {
        compare(Temporizador.pomo.ph, "foco");
        compare(Temporizador.active, "");
        Temporizador.pomoGo();
        verify(Temporizador.pomo.run);
        compare(Temporizador.active, "P");
        compare(Config.c.dnd, 1);
        // Lo de antes queda anotado en la config, por si la shell se cierra en medio.
        compare(Config.c.pdndAntes, 0);
        // En pausa, No molestar vuelve; al seguir, se prende otra vez.
        Temporizador.pomoGo();
        compare(Config.c.dnd, 0);
        verify(!Temporizador.pomo.run);
        Temporizador.pomoGo();
        compare(Config.c.dnd, 1);
        let n = terminar("P");
        compare(n.title, "Terminó la concentración");
        compare(n.body, "Tomate 5 minutos");
        // El descanso queda en pausa y No molestar, como estaba.
        compare(Temporizador.pomo.ph, "corto");
        verify(!Temporizador.pomo.run);
        compare(Config.c.dnd, 0);
        compare(Config.c.pdndAntes, -1);
        Temporizador.pomoGo();
        // En el descanso no se prende.
        compare(Config.c.dnd, 0);
        verify(Temporizador.resting);
        n = terminar("P");
        compare(n.title, "Terminó el descanso");
        compare(n.body, "A concentrarse: 2 de 2");
        compare(Temporizador.pomo.ph, "foco");
        compare(Temporizador.pomo.n, 2);
        Temporizador.pomoGo();
        n = terminar("P");
        compare(n.body, "Tomate 15 minutos");
        compare(Temporizador.pomo.ph, "largo");
        Temporizador.pomoGo();
        n = terminar("P");
        compare(n.title, "Terminó el descanso largo");
        compare(n.body, "Arrancá otra tanda cuando quieras");
        compare(Temporizador.pomo.ph, "foco");
        compare(Temporizador.pomo.n, 1);
    }

    function test_no_molestar_que_ya_estaba_prendido_sigue_prendido() {
        Config.set("dnd", 1);
        Temporizador.pomoGo();
        compare(Config.c.dnd, 1);
        terminar("P");
        compare(Config.c.dnd, 1);
        // Sin la opción, no se toca.
        Config.set("dnd", 0);
        Config.set("pdnd", "no");
        Temporizador.pomoReset();
        Temporizador.pomoGo();
        compare(Config.c.dnd, 0);
        // Prenderla en medio de una concentración lo prende; apagarla lo devuelve.
        Config.set("pdnd", "si");
        tryVerify(() => Config.c.dnd === 1);
        Config.set("pdnd", "no");
        tryVerify(() => Config.c.dnd === 0);
    }

    // Cambiar No molestar a mano en medio de una concentración: al terminar (o al volver a arrancar)
    // queda lo último que se eligió, en las dos direcciones.
    function test_no_molestar_a_mano_durante_la_concentracion() {
        // Estaba apagado; se apaga y se vuelve a prender a mano: al terminar sigue prendido.
        Temporizador.pomoGo();
        compare(Config.c.dnd, 1);
        Notifs.setDnd(false);
        compare(Config.c.dnd, 0);
        compare(Config.c.pdndAntes, 0);
        Notifs.setDnd(true);
        compare(Config.c.dnd, 1);
        compare(Config.c.pdndAntes, 1);
        terminar("P");
        compare(Config.c.dnd, 1);
        compare(Config.c.pdndAntes, -1);
        // Estaba prendido; se apaga a mano: al terminar queda apagado.
        Temporizador.pomoReset();
        Temporizador.pomoGo();
        compare(Config.c.pdndAntes, 1);
        Notifs.setDnd(false);
        compare(Config.c.dnd, 0);
        compare(Config.c.pdndAntes, 0);
        Temporizador.pomoReset();
        compare(Config.c.dnd, 0);
        compare(Config.c.pdndAntes, -1);
        // Fuera de una concentración no se anota nada.
        Notifs.setDnd(true);
        compare(Config.c.dnd, 1);
        compare(Config.c.pdndAntes, -1);
    }

    function test_saltar_y_reiniciar_en_cualquier_etapa() {
        Temporizador.pomoGo();
        compare(Config.c.dnd, 1);
        Temporizador.pomoSkip();
        compare(Temporizador.pomo.ph, "corto");
        verify(!Temporizador.pomo.run);
        compare(Config.c.dnd, 0);
        Temporizador.pomoGo();
        Temporizador.pomoSkip();
        compare(Temporizador.pomo.ph, "foco");
        compare(Temporizador.pomo.n, 2);
        Temporizador.pomoSkip();
        compare(Temporizador.pomo.ph, "largo");
        Temporizador.pomoGo();
        Temporizador.pomoReset();
        compare(Temporizador.pomo.ph, "foco");
        compare(Temporizador.pomo.n, 1);
        verify(!Temporizador.pomo.run);
        compare(Temporizador.pomo.left, 1500);
        // Saltar no avisa.
        compare(Notifs.count, 0);
    }

    function test_otros_minutos_cambian_la_etapa_que_no_empezo() {
        Config.set("foco", 10);
        compare(Temporizador.pomo.tot, 600);
        Temporizador.pomoGo();
        Config.set("foco", 20);
        compare(Temporizador.pomo.tot, 600);
        Temporizador.pomoSkip();
        Temporizador.pomoSkip();
        compare(Temporizador.pomo.n, 2);
        Config.set("ciclos", 1);
        // No hay de qué preocuparse con el mínimo: la config pide 2 como poco.
        compare(Config.c.ciclos, 2);
    }

    // Como uno de cocina: sigue durante la suspensión y, al despertar, termina y avisa.
    function test_sigue_durante_la_suspension() {
        Temporizador.timerSet(600);
        Temporizador.timerGo();
        // Se suspendió 20 minutos: lo que falta no se lleva de a 2 s por vuelta.
        Temporizador.timer = Object.assign({}, Temporizador.timer, { endsAt: Date.now() - 600000 });
        Stub.proceso.stdout.read(JSON.stringify({ ev: "logind", event: "wake" }));
        compare(Notifs.count, 1);
        compare(Notifs.list[0].title, "Terminó el temporizador");
        compare(Temporizador.timer.tot, 0);
        // El Pomodoro, igual.
        Temporizador.pomoGo();
        Temporizador.pomo = Object.assign({}, Temporizador.pomo, { endsAt: Date.now() - 1000 });
        tryVerify(() => Notifs.count === 2, 2000);
        compare(Temporizador.pomo.ph, "corto");
    }

    // En pausa, lo que falta queda quieto; al seguir, cuenta desde ahí.
    function test_la_pausa_conserva_lo_que_falta() {
        Temporizador.timerSet(300);
        Temporizador.timerGo();
        Temporizador.timer = Object.assign({}, Temporizador.timer, { endsAt: Date.now() + 50000 });
        Temporizador.timerGo();
        verify(Math.abs(Temporizador.timer.left - 50) < 1, String(Temporizador.timer.left));
        const quieto = Temporizador.timer.left;
        wait(600);
        compare(Temporizador.timer.left, quieto);
        Temporizador.timerGo();
        verify(Math.abs(Temporizador.timer.endsAt - (Date.now() + quieto * 1000)) < 1000);
    }

    // Si el reloj del sistema vuelve atrás, lo que falta no crece.
    function test_el_reloj_que_vuelve_atras_no_suma_tiempo() {
        Temporizador.timerSet(300);
        Temporizador.timerGo();
        const ahora = Date.now();
        Temporizador._tick(ahora);
        const antes = Temporizador.timer.left;
        Temporizador._tick(ahora - 3600000);
        verify(Temporizador.timer.left <= antes, Temporizador.timer.left + " > " + antes);
        verify(Temporizador.timer.left > antes - 1);
        verify(Temporizador.timer.run);
    }

    function test_temporizador() {
        Temporizador.timerSet(90);
        Temporizador.timerGo();
        verify(Temporizador.timer.run);
        compare(Temporizador.timer.tot, 90);
        compare(Temporizador.active, "T");
        Temporizador.timerPlus();
        compare(Temporizador.timer.tot, 150);
        Temporizador.timerGo();
        verify(!Temporizador.timer.run);
        // En pausa a medias, también se ve.
        Temporizador.timer = Object.assign({}, Temporizador.timer, { left: 100, endsAt: 0 });
        compare(Temporizador.active, "T");
        Temporizador.timerCancel();
        compare(Temporizador.timer.tot, 0);
        compare(Temporizador.active, "");
        // +1 sin empezar suma a lo elegido.
        Temporizador.timerPlus();
        compare(Temporizador.timer.set, 150);
        Temporizador.timerSet(90);
        Temporizador.timerGo();
        const n = terminar("T");
        compare(n.title, "Terminó el temporizador");
        compare(n.body, "Pasaron 1 minuto y 30 segundos");
        compare(Temporizador.timer.tot, 0);
        // No molestar no tiene que ver con el temporizador.
        compare(Config.c.dnd, 0);
    }

    // ---------- la isla ----------

    function test_isla_quieta_y_corriendo() {
        iconos(1);
        const a = createTemporaryObject(cIsla, caso);
        verify(!a.on);
        verify(!findChild(a, "texto").visible);
        const quieta = a.full;
        Temporizador.pomoGo();
        verify(a.on);
        compare(findChild(a, "texto").text, "25:00");
        verify(seVe(findChild(a, "anillo")));
        verify(a.full > quieta);
        // En pausa a medias sigue a la vista, más tenue.
        Temporizador.pomo = Object.assign({}, Temporizador.pomo, { left: 1400, endsAt: Date.now() + 1400000 });
        Temporizador.pomoGo();
        verify(a.paused);
        compare(findChild(a, "texto").opacity, .55);
        a.look = "pildora";
        verify(seVe(findChild(a, "pildora")));
        verify(!findChild(a, "texto").visible);
        a.look = "texto";
        verify(findChild(a, "texto").visible);
        verify(!findChild(a, "anillo").visible);
    }

    function test_isla_estilos_con_muestra() {
        iconos(1);
        const a = createTemporaryObject(cIsla, caso, { look: "pildora", sample: { run: true, tot: 1500, left: 750, resting: true } });
        compare(a.progress, .5);
        const p = findChild(a, "pildora");
        compare(p.color, a.th.ter);
        compare(findChild(a, "avance").width, (p.width - 1.1 * Config.em) * .5);
        a.sample = { run: true, tot: 1500, left: 750, resting: false };
        compare(p.color, a.th.pric);
    }

    function test_al_terminar_late() {
        iconos(1);
        const a = createTemporaryObject(cIsla, caso);
        Motion.still = false;
        Temporizador.timerGo();
        terminar("T");
        verify(a.latiendo);
        tryVerify(() => !a.latiendo, 4000);
        compare(a.pulso, 1);
        // Con movimiento reducido, no.
        Motion.still = true;
        Temporizador.timerGo();
        terminar("T");
        verify(!a.latiendo);
    }

    // ---------- el panel ----------

    function test_panel_pomodoro() {
        const p = createTemporaryObject(cPanel, caso);
        const principal = () => boton(p, "principal");
        compare(findChild(p, "falta").text, "25:00");
        compare(findChild(p, "etapa").text, "Concentración 1 de 2");
        compare(findChild(p, "despues").text, "Después: descanso corto de 5 min\nNo molestar se activa mientras te concentrás");
        compare(principal().text, "Iniciar");
        mouseClick(principal());
        verify(Temporizador.pomo.run);
        compare(principal().text, "Pausar");
        mouseClick(principal());
        Temporizador.pomo = Object.assign({}, Temporizador.pomo, { left: 1200, endsAt: 0 });
        compare(principal().text, "Seguir");
        mouseClick(findChild(p, "saltar"));
        compare(findChild(p, "etapa").text, "Descanso corto");
        compare(findChild(p, "despues").text, "Después: concentración 2 de 2\nNo molestar se activa mientras te concentrás");
        mouseClick(findChild(p, "reiniciar"));
        compare(findChild(p, "etapa").text, "Concentración 1 de 2");
    }

    function test_panel_temporizador() {
        const p = createTemporaryObject(cPanel, caso);
        Temporizador.tab = "tim";
        waitForItemPolished(p);
        compare(findChild(p, "etapa").text, "Elegí cuánto");
        compare(findChild(p, "falta").text, "5:00");
        verify(!findChild(p, "cancelar").enabled);
        mouseClick(findChild(p, "atajo-10"));
        compare(Temporizador.timer.set, 600);
        compare(findChild(p, "falta").text, "10:00");
        // A mano: lo que no se entiende lo dice; con Enter empieza.
        const campo = findChild(p, "otro");
        campo.forceActiveFocus();
        keyClick(Qt.Key_X);
        keyClick(Qt.Key_Return);
        verify(findChild(p, "otro-mal").visible);
        campo.text = "7:30";
        keyClick(Qt.Key_Return);
        verify(!p.err);
        verify(Temporizador.timer.run);
        compare(Temporizador.timer.tot, 450);
        compare(findChild(p, "etapa").text, "Falta");
        verify(!findChild(p, "otro").visible);
        verify(findChild(p, "cancelar").enabled);
        mouseClick(findChild(p, "mas"));
        compare(Temporizador.timer.tot, 510);
        mouseClick(boton(p, "principal"));
        compare(findChild(p, "etapa").text, "En pausa");
        mouseClick(findChild(p, "cancelar"));
        compare(Temporizador.timer.tot, 0);
    }
}
