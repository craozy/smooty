import QtQuick
import QtTest
import Quickshell.Io
import "../core"

// El almacén de avisos y su historial.
TestCase {
    name: "Avisos"

    readonly property string ruta: "/home/prueba/.config/smooty/avisos.json"

    SignalSpy {
        id: pasos
        target: Panels
        signalName: "flashed"
    }

    // Un aviso vivo de mentira: anota lo que le piden.
    function vivo(extra) {
        const n = { hechos: [], resident: false, actions: [] };
        n.dismiss = () => n.hechos.push("dismiss");
        n.expire = () => n.hechos.push("expire");
        n.sendInlineReply = t => n.hechos.push("reply " + t);
        return Object.assign(n, extra);
    }

    function guardado() {
        return JSON.parse(Stub.archivos[ruta].disco);
    }

    function initTestCase() {
        // Los singletons se crean al usarlos.
        verify(Notifs);
        verify(Core);
    }

    // Antes de leer no se guarda nada, y lo que había se suma atrás de lo nuevo.
    function test_1_no_guarda_antes_de_leer() {
        Notifs.push({ id: 1, summary: "Temprano" }, null);
        wait(600);
        compare(Stub.archivos[ruta].guardados, 0);
        Stub.archivos[ruta].disco = '[{"key":"1:1","title":"Viejo","time":1}]';
        Stub.archivos[ruta].loaded();
        Stub.archivo.disco = "{}";
        Stub.archivo.loaded();
        compare(Notifs.list.map(n => n.title), ["Temprano", "Viejo"]);
        tryCompare(Stub.archivos[ruta], "guardados", 1);
        compare(guardado().length, 2);
    }

    function test_2_push_dismiss_clear() {
        Notifs.clear();
        compare(Notifs.count, 0);
        pasos.clear();
        const a = vivo(), b = vivo();
        Notifs.push({ id: 2, summary: "Uno" }, a);
        const key = Notifs.push({ id: 3, summary: "Dos" }, b);
        compare(Notifs.count, 2);
        compare(Notifs.list[0].title, "Dos");
        compare(Notifs.list[0].key, key);
        compare(pasos.count, 2);
        compare(pasos.signalArguments[0][0], "toast");
        wait(600);
        verify(Stub.archivos[ruta].disco.indexOf("Dos") >= 0);

        Notifs.update(key, { title: "Tres" });
        compare(Notifs.list[0].title, "Tres");
        Notifs.dismiss(key);
        compare(Notifs.count, 1);
        compare(b.hechos, ["dismiss"]);
        Notifs.clear();
        compare(Notifs.count, 0);
        compare(a.hechos, ["dismiss"]);
        tryVerify(() => guardado().length === 0);
    }

    function test_3_forget_no_vuelve_a_descartar() {
        const a = vivo();
        const key = Notifs.push({ id: 4, summary: "Se fue" }, a);
        Notifs.forget(key);
        compare(Notifs.count, 0);
        compare(a.hechos, []);
    }

    function test_4_responder_e_invocar() {
        const a = vivo();
        Notifs.reply(Notifs.push({ id: 5, hasInlineReply: true }, a), "dale");
        compare(a.hechos, ["reply dale"]);
        compare(Notifs.count, 0);

        const corridas = [];
        const accion = id => ({ identifier: id, invoke: () => corridas.push(id) });
        const b = vivo({ actions: [accion("otra"), accion("default")] });
        Notifs.invoke(Notifs.push({ id: 6 }, b));
        const c = vivo({ actions: [accion("primera"), accion("segunda")], resident: true });
        Notifs.invoke(Notifs.push({ id: 7 }, c));
        compare(corridas, ["default", "primera"]);
        compare(Notifs.count, 0);
        // Al que no es residente lo cierra Quickshell al invocar.
        compare(b.hechos, []);
        compare(c.hechos, ["dismiss"]);
    }

    function test_5_los_que_no_entran_vencen() {
        const a = vivo();
        Notifs.push({ id: 8 }, a);
        for (let i = 0; i < 50; i++)
            Notifs.push({ id: 100 + i }, null);
        compare(Notifs.count, 50);
        compare(a.hechos, ["expire"]);
        Notifs.clear();
    }

    function test_6_no_molestar() {
        Notifs.setDnd(true);
        compare(Config.c.dnd, 1);
        verify(Notifs.dnd);
        pasos.clear();
        Notifs.push({ id: 9 }, null);
        compare(pasos.count, 0);
        Notifs.push({ id: 10, urgent: true }, null);
        compare(pasos.count, 1);
        Notifs.setDnd(false);
        compare(Config.c.dnd, 0);
        // Con un panel abierto no se muestra.
        pasos.clear();
        Panels.toggle("dash", "DP-1");
        Notifs.push({ id: 11 }, null);
        compare(pasos.count, 0);
        Panels.close();
    }

    function test_7_sin_historial_se_vacia_el_archivo() {
        Notifs.push({ id: 12, summary: "Guardado" }, null);
        tryVerify(() => Stub.archivos[ruta].disco.indexOf("Guardado") >= 0);
        Config.set("hist", 0);
        tryCompare(Stub.archivos[ruta], "disco", "[]");
        verify(Notifs.count > 0);
    }
}
