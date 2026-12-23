import QtQuick
import QtTest
import "../core"
import "../widgets"
import "../widgets/widgets.js" as W

// El kit de piezas de los paneles. Sin íconos: Icon.qml pide Qt ≥ 6.7.
TestCase {
    id: caso
    name: "Piezas"
    when: windowShown
    width: 500
    height: 700
    // TestCase es invisible por defecto y así no recibe el mouse ni el teclado.
    visible: true

    Ease {
        id: suave
        kind: "sp"
        goal: 0
    }

    Slider {
        id: deslizador
        x: 10
        y: 10
        width: 400
    }

    Tile {
        id: mosaico
        x: 10
        y: 70
        width: 150
        text: "Wi-Fi"
    }

    Btn {
        id: boton
        x: 200
        y: 70
        text: "Conservar"
    }

    Field {
        id: campo
        x: 10
        y: 160
        width: 300
        placeholder: "Buscar"
    }

    // Con el ancho atado al de afuera, como en los paneles.
    Item {
        x: 10
        y: 230
        width: 300
        height: 50

        Seg {
            id: segmentos
            width: parent.width
            options: [["a", "Uno"], ["b", "Dos"], ["c", "Tres"]]
            current: "a"
        }
    }

    Gauge {
        id: medidor
        x: 10
        y: 290
        unit: "°"
        label: "Temp."
    }

    Calendar {
        id: calendario
        x: 120
        y: 290
        width: 300
        date: new Date(2026, 11, 23)
    }

    Cover {
        id: tapa
        x: 380
        y: 10
        width: 100
        seed: "Bohemian Rhapsody"
    }

    ListItem {
        id: fila
        x: 10
        y: 420
        width: 300
        text: "Firefox"
        trailing: "Navegador"
    }

    Viz {
        id: barras
        x: 10
        y: 480
        width: 200
        values: [0, .5, 1, 2]
    }

    Card {
        id: tarjeta
        x: 220
        y: 480
        width: 200

        Rectangle {
            width: 50
            height: 30
        }

        Rectangle {
            width: 50
            height: 20
        }
    }

    Head {
        id: cabeza
        x: 10
        y: 560
        width: 300
        title: "Avisos"

        Rectangle {
            width: 40
            height: 10
        }
    }

    Opt {
        id: opcion
        x: 10
        y: 600
        width: 300
        label: "Volumen"
        valueText: "40 %"

        Rectangle {
            width: 300
            height: 25
        }
    }

    Empty {
        id: vacio
        x: 320
        y: 600
        width: 170
        text: "Estás al día."
    }

    IconCircle {
        id: circulo
        x: 320
        y: 560
    }

    SignalSpy {
        id: filaApretada
        target: fila
        signalName: "clicked"
    }

    SignalSpy {
        id: movido
        target: deslizador
        signalName: "moved"
    }

    SignalSpy {
        id: apretado
        target: boton
        signalName: "clicked"
    }

    SignalSpy {
        id: aceptado
        target: campo
        signalName: "accepted"
    }

    SignalSpy {
        id: elegido
        target: segmentos
        signalName: "picked"
    }

    function init() {
        Motion.still = true;
        mouseMove(caso, 499, 699);
        movido.clear();
        apretado.clear();
        aceptado.clear();
        elegido.clear();
        filaApretada.clear();
    }

    function cleanup() {
        Motion.still = false;
    }

    function hijo(raiz, nombre) {
        const o = findChild(raiz, nombre);
        verify(o, nombre);
        return o;
    }

    function hijos(raiz, nombre) {
        let n = 0;
        for (let i = 0; i < raiz.children.length; i++)
            n += (raiz.children[i].objectName === nombre ? 1 : 0) + hijos(raiz.children[i], nombre);
        return n;
    }

    function test_ease_follows_the_goal() {
        suave.goal = 10;
        compare(suave.value, 10);
        Motion.still = false;
        suave.goal = 20;
        verify(suave.value < 20);
        tryCompare(suave, "value", 20, 3000);
    }

    function test_slider_click_and_drag() {
        const y = deslizador.height / 2;
        mouseClick(deslizador, 300, y);
        compare(movido.count, 1);
        fuzzyCompare(movido.signalArguments[0][0], 75, 2);

        movido.clear();
        mousePress(deslizador, 200, y);
        mouseMove(deslizador, 300, y);
        mouseMove(deslizador, deslizador.width, y);
        mouseRelease(deslizador, deslizador.width, y);
        verify(movido.count >= 2);
        compare(movido.signalArguments[movido.count - 1][0], 100);
    }

    function test_slider_parts_follow_the_value() {
        deslizador.value = 30;
        const m = W.sliderParts(30, 400, Config.em);
        compare(hijo(deslizador, "relleno").width, m.fill);
        compare(hijo(deslizador, "resto").width, m.rest);
        compare(hijo(deslizador, "manija").x, m.handle);
        deslizador.value = 50;
    }

    function test_tile_checked_color() {
        const fondo = hijo(mosaico, "fondo");
        compare(fondo.color, Theme.s2);
        mosaico.checked = true;
        tryCompare(fondo, "color", Theme.pri);
        mosaico.checked = false;
        tryCompare(fondo, "color", Theme.s2);
    }

    function test_btn_click() {
        mouseClick(boton, boton.width / 2, boton.height / 2);
        compare(apretado.count, 1);
        compare(boton.height, 2.75 * Config.em);
    }

    function test_field_accepts_on_enter() {
        campo.forceActiveFocus();
        verify(hijo(campo, "borde").visible);
        keyClick(Qt.Key_H);
        keyClick(Qt.Key_O);
        keyClick(Qt.Key_L);
        keyClick(Qt.Key_A);
        compare(campo.text, "hola");
        keyClick(Qt.Key_Return);
        compare(aceptado.count, 1);
        compare(aceptado.signalArguments[0][0], "hola");
        campo.text = "";
    }

    function test_seg_picks() {
        waitForRendering(segmentos);
        const dos = hijo(segmentos, "opcion-b");
        const p = dos.mapToItem(segmentos, dos.width / 2, dos.height / 2);
        mouseClick(segmentos, p.x, p.y);
        compare(elegido.count, 1);
        compare(elegido.signalArguments[0][0], "b");
        compare(hijo(segmentos, "opcion-a").color, Theme.pri);
        compare(dos.color, Theme.s2);
    }

    function test_gauge_text() {
        medidor.value = 52;
        compare(hijo(medidor, "valor").text, "52°");
        compare(hijo(medidor, "arco").sweepAngle, 187.2);
        medidor.value = null;
        compare(hijo(medidor, "valor").text, "–");
    }

    function test_calendar_today() {
        compare(hijos(calendario, "cabecera"), 7);
        compare(hijos(calendario, "dia"), 35);
        const hoy = hijo(calendario, "hoy");
        compare(hoy.text, "23");
        compare(hoy.color, Theme.onpri);
    }

    function test_cover_draws_the_generated_cover() {
        const fondo = W.oklch(.42, .13, tapa.spec.h);
        // El Canvas pinta en el próximo cuadro.
        tryVerify(() => grabImage(tapa).red(3, 50) !== 255 || fondo.slice(1, 3) === "ff");
        const img = grabImage(tapa);
        // A la izquierda de la forma `a` se ve el fondo, y la esquina queda recortada por el radio.
        fuzzyCompare(img.red(3, 50), parseInt(fondo.slice(1, 3), 16), 2);
        fuzzyCompare(img.green(3, 50), parseInt(fondo.slice(3, 5), 16), 2);
        fuzzyCompare(img.blue(3, 50), parseInt(fondo.slice(5, 7), 16), 2);
        verify(img.pixel(0, 0) !== img.pixel(3, 50));
        compare(tapa.height, 100);
    }

    function test_list_item_click_and_selected() {
        mouseClick(fila, 20, fila.height / 2);
        compare(filaApretada.count, 1);
        fila.selected = true;
        compare(hijo(fila, "fondo").color, Theme.pric);
        fila.selected = false;
    }

    function test_viz_bars_grow_from_the_bottom() {
        compare(barras.children.length, 5);
        compare(barras.bar, (200 - 9) / 4);
        compare(barras.children[0].transform[0].yScale, .04);
        compare(barras.children[1].transform[0].yScale, .5);
        compare(barras.children[1].transform[0].origin.y, barras.height);
        compare(barras.height, 3.2 * Config.em);
    }

    function test_card_head_opt_and_empty_layout() {
        compare(tarjeta.implicitHeight, 2 * Config.em + 30 + .5 * Config.em + 20);
        compare(tarjeta.radius, 1.4 * Config.em * Config.c.redondez / 100);
        compare(cabeza.children[0].width, 300 - 40 - .6 * Config.em);
        compare(opcion.implicitHeight, opcion.children[0].height + .45 * Config.em + 25);
        compare(vacio.implicitHeight, vacio.children[0].implicitHeight + 4 * Config.em);
        compare(circulo.width, 2.6 * Config.em);
        compare(circulo.color, Theme.pric);
    }
}
