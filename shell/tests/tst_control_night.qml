import QtQuick
import QtTest
import Quickshell.Io
import "../core"
import "../panels"

// El botón de Luz cálida muestra el ajuste: con horario, de día la luz está apagada.
TestCase {
    id: caso
    name: "BotonLuzCalida"
    when: windowShown
    width: 400
    height: 700
    visible: true

    Component {
        id: centro

        Control {
            width: 360
        }
    }

    function initTestCase() {
        verify(Core);
        Stub.archivo.disco = '{}';
        Stub.archivo.loaded();
    }

    readonly property bool sinIconos: Qt.createComponent("../bar/Icon.qml").status === Component.Error

    // Con Qt < 6.7 Icon.qml no carga y QML lo avisa una vez por cada ícono del panel
    // (son 11). Es esperado; cualquier otro aviso es un fallo.
    function init() {
        if (sinIconos)
            for (let i = 0; i < 11; i++)
                ignoreWarning(new RegExp("Icon\\.qml.*variableAxes"));
    }

    function test_muestra_el_ajuste_y_no_la_luz() {
        const control = createTemporaryObject(centro, caso);
        const boton = findChild(control, "night");
        verify(boton);
        waitForRendering(control);
        Config.set("night", 1);
        Stub.proceso.stdout.read(JSON.stringify({ ev: "night", on: false, tool: "wlsunset" }));
        compare(boton.checked, true);
        mouseClick(boton);
        compare(Config.c.night, 0);
        Stub.proceso.stdout.read(JSON.stringify({ ev: "night", on: true, tool: "wlsunset" }));
        compare(boton.checked, false);
    }
}
