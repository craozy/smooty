import QtQuick
import QtTest
import Quickshell.Io
import "../core"

// Aparte: el núcleo arranca antes de que se lea config.json.
TestCase {
    name: "CoreArranque"

    function pedidos() {
        return Stub.proceso.escrito.map(l => JSON.parse(l));
    }

    function test_espera_a_leer_la_config() {
        verify(Core);
        verify(!Config.leido);
        Stub.proceso.started();
        compare(pedidos(), []);
        Stub.archivo.disco = '{"espacios": 7, "modo": "claro"}';
        Stub.archivo.loaded();
        // Un pedido de cada uno, ya con lo que dice el archivo.
        const cmds = pedidos();
        compare(cmds.map(p => p.cmd).sort(), ["palette", "workspace_count"]);
        compare(cmds.find(p => p.cmd === "workspace_count").n, 7);
        compare(cmds.find(p => p.cmd === "palette").dark, false);
    }
}
