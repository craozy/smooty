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
    height: 1000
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

    // El que recibe lo que el campo no se queda.
    Item {
        id: afueraDelCampo
        x: 10
        y: 160
        width: 300
        height: campo.height

        signal escapado

        Keys.onEscapePressed: escapado()

        Field {
            id: campo
            width: 300
            placeholder: "Buscar"
        }
    }

    SignalSpy {
        id: escapes
        target: afueraDelCampo
        signalName: "escapado"
    }

    SignalSpy {
        id: borrados
        target: campo
        signalName: "deletePressed"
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

    Slider {
        id: fino
        x: 10
        y: 700
        width: 200
        thin: true
    }

    Item {
        x: 220
        y: 700
        width: 100
        height: 150

        Seg {
            id: angosto
            width: parent.width
            options: [["a", "Sobrio"], ["b", "Vibrante"], ["c", "Intenso"]]
        }
    }

    // Sin ancho puesto: mide lo que piden sus botones.
    Seg {
        id: natural
        x: 120
        y: 290
        options: [["si", "Sí"], ["oscuro", "Oscuro"]]
    }

    Cover {
        id: foto
        x: 330
        y: 680
        width: 100
    }

    IconCircle {
        id: fotoCirculo
        x: 330
        y: 790
        width: 100
        height: 100
    }

    ListItem {
        id: filaImagen
        x: 10
        y: 920
        width: 300
        source: Qt.resolvedUrl("fixtures/cian.png")
        fit: true
    }

    Cover {
        id: cambia
        x: 10
        y: 770
        width: 100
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

    // El color del píxel (x, y) de `item` está a menos de 8 por canal de `hex`.
    function cerca(item, x, y, hex) {
        const img = grabImage(item);
        return [img.red(x, y), img.green(x, y), img.blue(x, y)].every((v, i) => Math.abs(v - parseInt(hex.slice(1 + 2 * i, 3 + 2 * i), 16)) < 8);
    }

    // cuadrantes.png: 1600 × 900, cuatro cuadrantes en x 300–1300 y negro afuera.
    // Recortada como object-fit: cover en un cuadrado se ve x 350–1250, sin el negro.
    function cuadrantes(item) {
        tryVerify(() => cerca(item, 25, 25, "#ff0000"), 3000, "arriba a la izquierda, rojo");
        verify(cerca(item, 75, 25, "#00ff00"), "arriba a la derecha, verde");
        verify(cerca(item, 25, 75, "#0000ff"), "abajo a la izquierda, azul");
        verify(cerca(item, 75, 75, "#ffff00"), "abajo a la derecha, amarillo");
        // Estirada o achicada para entrar, en los bordes se vería el negro.
        verify(cerca(item, 3, 25, "#ff0000"), "borde izquierdo");
        verify(cerca(item, 97, 75, "#ffff00"), "borde derecho");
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

    function test_field_without_passDelete_still_deletes_text() {
        borrados.clear();
        campo.forceActiveFocus();
        campo.text = "hola";
        keyClick(Qt.Key_Home);
        keyClick(Qt.Key_Delete);
        compare(campo.text, "ola");
        compare(borrados.count, 0);
        campo.text = "";
    }

    function test_field_escape_leaves_the_field() {
        campo.forceActiveFocus();
        escapes.clear();
        keyClick(Qt.Key_Escape);
        compare(escapes.count, 1);
    }

    // QtTest no sabe mandar teclas repetidas: se le pasa el evento al manejador.
    function test_field_delete_ignores_autorepeat() {
        campo.passDelete = true;
        borrados.clear();
        const primero = { isAutoRepeat: false, accepted: false };
        campo.suprimir(primero);
        compare(borrados.count, 1);
        const repetido = { isAutoRepeat: true, accepted: false };
        campo.suprimir(repetido);
        compare(borrados.count, 1);
        // Igual no edita el texto.
        verify(repetido.accepted);
        campo.passDelete = false;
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

    function test_seg_disabled_option_is_dim_and_silent() {
        waitForRendering(segmentos);
        segmentos.disabled = ["c"];
        const tres = hijo(segmentos, "opcion-c");
        compare(tres.parent.opacity, .45);
        compare(hijo(segmentos, "opcion-b").parent.opacity, 1);
        elegido.clear();
        const p = tres.mapToItem(segmentos, tres.width / 2, tres.height / 2);
        mouseClick(segmentos, p.x, p.y);
        compare(elegido.count, 0);
        segmentos.disabled = [];
        compare(tres.parent.opacity, 1);
        mouseClick(segmentos, p.x, p.y);
        compare(elegido.count, 1);
        compare(elegido.signalArguments[0][0], "c");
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
        const h = tapa.spec.h;
        // A la izquierda de la forma `a` se ve el fondo, y la esquina queda recortada por el radio.
        tryVerify(() => cerca(tapa, 3, 50, W.oklch(.42, .13, h)));
        verify(cerca(tapa, 90, 70, W.oklch(.72, .15, h + 40)), "forma a");
        verify(cerca(tapa, 59, 65, W.oklch(.93, .07, h + 80)), "forma b");
        verify(!cerca(tapa, 0, 0, W.oklch(.42, .13, h)), "esquina");
        compare(tapa.height, 100);
    }

    function test_cover_image_fills_like_object_fit_cover() {
        foto.url = Qt.resolvedUrl("fixtures/cuadrantes.png");
        cuadrantes(foto);
        verify(foto.hasImage);
    }

    function test_cover_switches_images_and_back() {
        const magenta = Qt.resolvedUrl("fixtures/magenta.png"), cian = Qt.resolvedUrl("fixtures/cian.png");
        for (const [url, color] of [[magenta, "#ff00ff"], [cian, "#00ffff"], [magenta, "#ff00ff"], [cian, "#00ffff"]]) {
            cambia.url = url;
            tryVerify(() => cerca(cambia, 50, 50, color), 3000, String(url));
        }
        // Sin imagen vuelve la tapa armada.
        cambia.url = "";
        tryVerify(() => cerca(cambia, 3, 50, W.oklch(.42, .13, cambia.spec.h)));
    }

    function test_icon_circle_shows_its_source() {
        fotoCirculo.source = Qt.resolvedUrl("fixtures/cuadrantes.png");
        cuadrantes(fotoCirculo);
        verify(fotoCirculo.hasImage);
    }

    function test_list_item_image_fit() {
        const c = findChild(filaImagen, "circulo");
        verify(c instanceof IconCircle);
        tryVerify(() => c.hasImage, 3000);
        const img = findChild(c, "imagen");
        verify(img);
        verify(Math.abs(img.paintedWidth - .65 * c.width) <= 1, String(img.paintedWidth));
        verify(Math.abs(img.width - .65 * c.width) <= 1, String(img.width));
        // Centrada y entera, sobre el color del círculo.
        compare(img.x + img.width / 2, c.width / 2);
        compare(img.y + img.height / 2, c.height / 2);
        compare(img.fillMode, Image.PreserveAspectFit);
        // El texto principal toma su tamaño en em.
        filaImagen.textSize = 1.5;
        compare(findChild(filaImagen, "texto").font.pixelSize, Math.round(1.5 * Config.em));
    }

    function test_thin_slider_rounds_every_corner_the_same() {
        fino.value = 50;
        for (const nombre of ["relleno", "resto"]) {
            const lados = hijo(fino, nombre);
            compare(lados.children[0].radius, .7 * Config.em, nombre);
            compare(lados.children[1].radius, .7 * Config.em, nombre);
        }
        compare(fino.height, 1.5 * Config.em);
    }

    function test_seg_at_its_natural_width_stays_on_one_line() {
        compare(natural.width, natural.implicitWidth);
        compare(natural.height, 2.75 * Config.em);
        compare(hijo(natural, "opcion-oscuro").parent.y, 0);
    }

    function test_seg_wraps_and_fills_each_line() {
        const a = hijo(angosto, "opcion-a"), b = hijo(angosto, "opcion-b"), c = hijo(angosto, "opcion-c");
        // Ninguno entra al lado de otro en 100 px: uno por fila, y cada uno llena la suya.
        verify(angosto.implicitWidth > 100);
        compare(a.parent.y, 0);
        compare(b.parent.y, 2.75 * Config.em + .2 * Config.em);
        compare(c.parent.y, 2 * (2.75 * Config.em + .2 * Config.em));
        compare(b.width, 100);
        compare(angosto.height, 3 * 2.75 * Config.em + 2 * .2 * Config.em);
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
