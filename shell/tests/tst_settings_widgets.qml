import QtQuick
import QtTest
import Quickshell.Io
import "../core"
import "../widgets"
import "../settings"

// Las piezas de Ajustes.
TestCase {
    id: caso
    name: "PiezasAjustes"
    when: windowShown
    width: 700
    height: 900
    visible: true

    Switch {
        id: interruptor
        x: 20
        y: 20
    }

    Select {
        id: lista
        x: 100
        y: 20
        options: [["a", "Uno"], ["b", "Dos"], ["c", "Tres"]]
        current: "a"
        overlay: capa
    }

    Select {
        id: listaAbajo
        x: 300
        y: 840
        options: [["1", "1"], ["2", "2"], ["3", "3"], ["4", "4"], ["5", "5"], ["6", "6"], ["7", "7"], ["8", "8"], ["9", "9"], ["10", "10"]]
        current: "10"
        overlay: capa
    }

    Group {
        id: grupo
        y: 80
        width: 600
        title: "Grupo"

        SetRow {
            id: primera
            label: "Primera"
        }

        SetRow {
            id: segunda
            label: "Segunda"
        }

        SetRow {
            id: tercera
            label: "Tercera"
        }
    }

    Item {
        y: 320
        width: 600
        height: 200

        SetRow {
            id: fila
            width: 600
            label: "Un ajuste"
            desc: "Con su explicación"

            Rectangle {
                id: control
                implicitWidth: 200
                implicitHeight: 30
            }
        }
    }

    Item {
        y: 480
        width: 500
        height: 100

        RangeOpt {
            id: rango
            label: "Alto"
            key: "alto"
            min: 30
            max: 56
            unit: " px"
        }
    }

    TextBox {
        id: clave
        y: 600
        password: true
        placeholder: "Contraseña"
    }

    TextBox {
        id: ciudad
        x: 300
        y: 600
        text: "Salta"
    }

    Item {
        y: 660
        width: 600

        SetRow {
            id: anchoPuesto
            width: 600
            label: "Con ancho"

            TextBox {
                id: angosto
                width: 12 * Config.em
            }
        }

        SetRow {
            id: varios
            width: 600
            label: "Varios"

            Rectangle {
                id: bajo
                implicitWidth: 50
                implicitHeight: 20
            }

            Repeater {
                model: 0
                Item {}
            }

            Rectangle {
                id: alto_
                width: 80
                height: 40
            }
        }
    }

    Component {
        id: campoSuelto

        TextBox {}
    }

    Loader {
        id: cargador
        x: 300
        y: 20
        active: false
        sourceComponent: campoSuelto
    }

    SignalSpy {
        id: sueltos
        signalName: "accepted"
    }

    Chooser {
        id: selector
    }

    // La capa de la ventana, arriba de todo.
    Item {
        id: capa
        anchors.fill: parent
    }

    SignalSpy {
        id: cambios
        target: interruptor
        signalName: "toggled"
    }

    SignalSpy {
        id: elegidos
        target: lista
        signalName: "picked"
    }

    SignalSpy {
        id: aceptados
        target: ciudad
        signalName: "accepted"
    }

    SignalSpy {
        id: rutas
        target: selector
        signalName: "chosen"
    }

    SignalSpy {
        id: sinSelector
        target: selector
        signalName: "unavailable"
    }

    function init() {
        Motion.still = true;
        cambios.clear();
        elegidos.clear();
        aceptados.clear();
        rutas.clear();
        sinSelector.clear();
    }

    function cleanup() {
        Motion.still = false;
    }

    function hijo(raiz, nombre) {
        const o = findChild(raiz, nombre);
        verify(o, nombre);
        return o;
    }

    function test_switch_toggles_and_disabled() {
        compare(interruptor.width, 3.4 * Config.em);
        compare(interruptor.height, 2 * Config.em);
        compare(hijo(interruptor, "perilla").x, .4 * Config.em);
        mouseClick(interruptor, interruptor.width / 2, interruptor.height / 2);
        compare(cambios.count, 1);
        // La zona de clic sobresale .4 em.
        mouseClick(interruptor, -.3 * Config.em, interruptor.height / 2);
        compare(cambios.count, 2);
        interruptor.checked = true;
        fuzzyCompare(hijo(interruptor, "perilla").x, 1.8 * Config.em, .01);
        compare(hijo(interruptor, "perilla").scale, 1.25);
        interruptor.enabled = false;
        compare(interruptor.opacity, .45);
        mouseClick(interruptor, interruptor.width / 2, interruptor.height / 2);
        compare(cambios.count, 2);
        interruptor.enabled = true;
        interruptor.checked = false;
    }

    function test_select_opens_in_overlay_and_picks() {
        compare(capa.children.length, 0);
        mouseClick(lista, lista.width / 2, lista.height / 2);
        compare(capa.children.length, 1);
        const panel = hijo(capa, "lista");
        verify(panel.y >= lista.y + lista.height, "debajo del control");
        compare(hijo(capa, "fila-0").color, Theme.pric);
        const segunda_ = hijo(capa, "fila-1");
        tryVerify(() => segunda_.y > 0);
        mouseClick(segunda_, segunda_.width / 2, segunda_.height / 2);
        compare(elegidos.count, 1);
        compare(elegidos.signalArguments[0][0], "b");
        tryCompare(capa.children, "length", 0);
    }

    function test_select_closes_outside_and_with_escape() {
        mouseClick(lista, lista.width / 2, lista.height / 2);
        compare(capa.children.length, 1);
        mouseClick(caso, 690, 890);
        tryCompare(capa.children, "length", 0);
        mouseClick(lista, lista.width / 2, lista.height / 2);
        compare(capa.children.length, 1);
        keyClick(Qt.Key_Escape);
        tryCompare(capa.children, "length", 0);
        compare(elegidos.count, 0);
    }

    function test_select_opens_above_with_seven_rows() {
        mouseClick(listaAbajo, listaAbajo.width / 2, listaAbajo.height / 2);
        const panel = hijo(capa, "lista");
        verify(panel.y + panel.height <= listaAbajo.y, "arriba del control");
        const vista = hijo(capa, "vista");
        tryVerify(() => hijo(capa, "fila-1").y > 0);
        const paso = hijo(capa, "fila-1").y - hijo(capa, "fila-0").y;
        verify(vista.height < 7 * paso + 1 && vista.height > 6 * paso, "siete filas");
        verify(vista.contentY > 0, "la elegida queda a la vista");
        keyClick(Qt.Key_Escape);
        tryCompare(capa.children, "length", 0);
    }

    function test_group_marks_first_last_visible() {
        verify(primera.first && !primera.last);
        verify(!segunda.first && !segunda.last);
        verify(tercera.last && !tercera.first);
        compare(primera.width, 600);
        primera.visible = false;
        verify(segunda.first && !primera.first);
        tercera.visible = false;
        verify(segunda.last);
        primera.visible = true;
        tercera.visible = true;
        verify(primera.first && !segunda.first && !segunda.last && tercera.last);
    }

    function test_row_wraps_when_narrow() {
        const texto = hijo(fila, "texto");
        fila.width = 600;
        tryVerify(() => control.mapToItem(fila, 0, 0).x > texto.x + texto.width);
        verify(control.mapToItem(fila, 0, 0).y < texto.y + texto.height, "al lado");
        compare(fila.height, Math.max(3.9 * Config.em, texto.height + 1.6 * Config.em));
        fila.width = 300;
        tryVerify(() => control.mapToItem(fila, 0, 0).y >= texto.y + texto.height, 1000, "abajo del texto");
        fuzzyCompare(control.parent.width, 300 - 2.2 * Config.em, 1);
        verify(fila.height > control.mapToItem(fila, 0, 0).y + control.height);
        fila.width = 600;
    }

    function test_range_opt_maps() {
        Config.set("alto", 30);
        const barra = hijo(rango, "barra");
        compare(barra.value, 0);
        compare(rango.valueText, "30 px");
        compare(rango.width, 500);
        mouseClick(barra, barra.width / 2, barra.height / 2);
        compare(Config.c.alto, 43);
        compare(barra.value, 50);
    }

    function test_textbox_password_echo() {
        const entrada = hijo(clave, "entrada");
        compare(clave.height, 2.75 * Config.em);
        compare(entrada.echoMode, TextInput.Password);
        entrada.forceActiveFocus();
        keyClick(Qt.Key_A);
        keyClick(Qt.Key_B);
        compare(clave.text, "ab");
        verify(entrada.displayText !== "ab");
        compare(hijo(ciudad, "entrada").echoMode, TextInput.Normal);
    }

    function test_textbox_accepts_on_enter_and_focus_loss() {
        const entrada = hijo(ciudad, "entrada");
        compare(entrada.text, "Salta");
        entrada.forceActiveFocus();
        keyClick(Qt.Key_Return);
        compare(aceptados.count, 1);
        compare(aceptados.signalArguments[0][0], "Salta");
        // Sin cambios, perder el foco no repite el aviso.
        caso.forceActiveFocus();
        compare(aceptados.count, 1);
        entrada.forceActiveFocus();
        keyClick(Qt.Key_S);
        caso.forceActiveFocus();
        compare(aceptados.count, 2);
        compare(aceptados.signalArguments[1][0], "Saltas");
    }

    function test_row_right_aligns_the_control() {
        const borde = 600 - 1.1 * Config.em;
        // Solo con ancho implícito.
        fuzzyCompare(control.mapToItem(fila, control.width, 0).x, borde, 1);
        // Con el ancho puesto, mayor o menor que el implícito.
        compare(angosto.width, 12 * Config.em);
        fuzzyCompare(angosto.mapToItem(anchoPuesto, angosto.width, 0).x, borde, 1);
        angosto.width = 20 * Config.em;
        fuzzyCompare(angosto.mapToItem(anchoPuesto, angosto.width, 0).x, borde, 1);
        angosto.width = 12 * Config.em;
    }

    function test_row_centers_several_controls() {
        fuzzyCompare(bajo.mapToItem(varios, 0, 10).y, alto_.mapToItem(varios, 0, 20).y, 1);
        // El Repeater no ocupa lugar: un solo espacio entre los dos.
        fuzzyCompare(alto_.mapToItem(varios, 0, 0).x - bajo.mapToItem(varios, 50, 0).x, Config.em, 1);
        fuzzyCompare(alto_.mapToItem(varios, 80, 0).x, 600 - 1.1 * Config.em, 1);
    }

    function test_textbox_accepts_when_hidden_or_unloaded() {
        for (const salida of ["ocultar", "descargar"]) {
            cargador.active = true;
            sueltos.target = cargador.item;
            sueltos.clear();
            hijo(cargador.item, "entrada").forceActiveFocus();
            keyClick(Qt.Key_X);
            compare(sueltos.count, 0);
            if (salida === "ocultar")
                cargador.visible = false;
            else
                cargador.active = false;
            compare(sueltos.count, 1, salida);
            compare(sueltos.signalArguments[0][0], "x");
            caso.forceActiveFocus();
            cargador.active = false;
            cargador.visible = true;
            compare(sueltos.count, 1, salida + ", una sola vez");
        }
    }

    function test_select_keeps_tab() {
        const entrada = hijo(ciudad, "entrada");
        mouseClick(lista, lista.width / 2, lista.height / 2);
        keyClick(Qt.Key_Tab);
        verify(!entrada.activeFocus);
        keyClick(Qt.Key_Backtab, Qt.ShiftModifier);
        verify(!entrada.activeFocus);
        verify(!hijo(clave, "entrada").activeFocus);
        compare(capa.children.length, 1);
        keyClick(Qt.Key_Escape);
        tryCompare(capa.children, "length", 0);
    }

    function test_chooser_emits_path() {
        selector.tool = "";
        selector.pick("imagen", "/a");
        compare(sinSelector.count, 1);
        selector.tool = "zenity";
        selector.pick("imagen", "/a");
        const p = Stub.procesos.find(x => x.command && x.command[0] === "zenity");
        verify(p && p.running);
        p.stdout.text = "/a/b.png\n";
        p.running = false;
        p.exited(0, 0);
        compare(rutas.count, 1);
        compare(rutas.signalArguments[0][0], "/a/b.png");
        // Cancelado: no avisa.
        selector.pick("imagen", "/a");
        p.running = false;
        p.exited(1, 0);
        compare(rutas.count, 1);
    }

    // Atenuada: el texto y los controles a .45, el fondo de la fila no; los controles van en una
    // sola capa para que no se vean las piezas encimadas.
    function test_row_dim() {
        const texto = findChild(fila, "texto");
        verify(texto);
        compare(texto.opacity, 1);
        compare(control.parent.opacity, 1);
        fila.dim = true;
        fuzzyCompare(texto.opacity, .45, .01);
        fuzzyCompare(control.parent.opacity, .45, .01);
        verify(control.parent.layer.enabled);
        fila.dim = false;
        compare(texto.opacity, 1);
        verify(!control.parent.layer.enabled);
    }
}
