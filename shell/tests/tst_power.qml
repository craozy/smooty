import QtQuick
import QtTest
import Quickshell
import Quickshell.Io
import "../core"
import "../panels"
import "../widgets"

// El panel Apagar: Bloquear bloquea la sesión; las demás filas corren su comando y cierran el panel.
TestCase {
    id: caso
    name: "Apagar"
    when: windowShown
    width: 400
    height: 400
    // TestCase es invisible por defecto y así no recibe el mouse.
    visible: true

    property Item apagar: null

    Component {
        id: panelApagar

        PowerPanel {
            width: 300
        }
    }

    // Cuántos comandos iban corridos en cada cierre.
    property var cierres: []

    function filas() {
        const out = [];
        const buscar = item => {
            if (item instanceof ListItem)
                out.push(item);
            for (let i = 0; i < item.children.length; i++)
                buscar(item.children[i]);
        };
        buscar(apagar);
        return out;
    }

    function initTestCase() {
        // Con Qt < 6.7 Icon.qml no carga: el aviso de cada fila es esperado.
        if (Qt.createComponent("../bar/Icon.qml").status === Component.Error) {
            for (let i = 0; i < 4; i++)
                ignoreWarning(new RegExp("variableAxes"));
        }
        apagar = panelApagar.createObject(caso);
        apagar.panel = { name: "pow", transient: false, close: () => caso.cierres.push(Quickshell.ejecutado.length) };
    }

    function test_rows_run_their_command_and_close_data() {
        return [
            { tag: "Suspender", i: 1, icon: "bedtime", cmd: ["systemctl", "suspend"] },
            { tag: "Reiniciar", i: 2, icon: "restart_alt", cmd: ["systemctl", "reboot"] },
            { tag: "Apagar", i: 3, icon: "power_settings_new", cmd: ["systemctl", "poweroff"] }
        ];
    }

    function test_lock_row_locks_and_closes() {
        const fila = filas()[0];
        compare(fila.text, "Bloquear");
        compare(fila.icon, "lock");
        Quickshell.ejecutado = [];
        Panels.toggle("pow", "");
        verify(!Ctl.locked);
        waitForRendering(apagar);
        mouseClick(fila);
        verify(Ctl.locked);
        // No corre nada: la pantalla de bloqueo es de la shell.
        compare(Quickshell.ejecutado, []);
        compare(Panels.current, "");
    }

    function test_rows_run_their_command_and_close(data) {
        compare(filas().length, 4);
        const fila = filas()[data.i];
        compare(fila.text, data.tag);
        compare(fila.icon, data.icon);
        caso.cierres = [];
        Quickshell.ejecutado = [];
        waitForRendering(apagar);
        mouseClick(fila);
        compare(Quickshell.ejecutado, [data.cmd]);
        // Cierra después de correr el comando.
        compare(caso.cierres, [1]);
    }

    // Con un apagado programado por el asistente, arriba se ve a qué hora y se puede cancelar.
    function test_scheduled_shutdown_card() {
        const tarjeta = findChild(apagar, "programado");
        verify(tarjeta);
        verify(!tarjeta.visible);
        Ia.apagado = new Date(2026, 11, 25, 21, 30).getTime();
        verify(tarjeta.visible);
        compare(findChild(apagar, "programado-texto").text, "Se apaga a las 21:30");
        const cancelar = Stub.procesos.find(p => p.objectName === "cancelar-apagado");
        cancelar.running = false;
        waitForRendering(apagar);
        mouseClick(findChild(apagar, "programado-cancelar"));
        verify(cancelar.running);
        compare(cancelar.command, ["shutdown", "-c"]);
        compare(Ia.apagado, 0);
        verify(!tarjeta.visible);
    }
}
