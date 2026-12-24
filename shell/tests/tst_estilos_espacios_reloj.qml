import QtQuick
import QtTest
import "../core"
import "../bar"

// Los estilos de Espacios y Reloj, con datos de muestra como en Ajustes → Módulos.
TestCase {
    id: caso
    name: "EstilosEspaciosReloj"
    when: windowShown
    width: 600
    height: 300
    visible: true

    readonly property real em: Config.em
    readonly property real bw: 1.75 * em

    Tags {
        id: espacios
        sample: ({ active: 1, occupied: [0, 3] })
    }

    Clock {
        id: reloj
        y: 60
        // Jueves 24 de diciembre, 15:07:09.
        sample: ({ date: new Date(2026, 11, 24, 15, 7, 9) })
    }

    function init() {
        Motion.still = true;
    }

    function cleanup() {
        // Todo vuelve sin animar.
        for (const [k, v] of [["tags", "formas"], ["reloj", "clasico"], ["fecha", "si"], ["segundos", "no"], ["formato", "24"]])
            Config.set(k, v);
        // `Config.set` vuelve a aplicar `calma`.
        Motion.still = true;
        espacios.look = Qt.binding(() => Config.c.tags);
        espacios.sample = { active: 1, occupied: [0, 3] };
        reloj.look = Qt.binding(() => Config.c.reloj);
        reloj.cut = [];
        Motion.still = false;
    }

    function hijo(item, nombre) {
        const h = findChild(item, nombre);
        verify(h, nombre);
        return h;
    }

    // ---------- Espacios ----------

    function test_tags_sample_needs_no_compositor() {
        // En las pruebas no hay compositor conocido: con muestra se ve igual.
        verify(espacios.shown);
        compare(espacios.espacios.length, 5);
        compare(espacios.active, 1);
        compare(espacios.espacios[3].occupied, true);
        compare(espacios.espacios[2].occupied, false);
    }

    function test_tags_look_follows_the_config() {
        compare(espacios.look, "formas");
        Config.set("tags", "rastro");
        compare(espacios.look, "rastro");
        compare(espacios.style, "rastro");
    }

    function test_tags_formas_like_before() {
        espacios.look = "formas";
        verify(hijo(espacios, "forma").visible);
        verify(!hijo(espacios, "linea").visible);
        verify(!hijo(espacios, "numero0").visible);
        verify(hijo(espacios, "punto0").visible);
        compare(espacios.full, 2 * .55 * em + 5 * bw);
        for (let i = 0; i < 5; i++)
            compare(hijo(espacios, "espacio" + i).width, bw);
        // El activo se esconde bajo la forma.
        compare(hijo(espacios, "punto1").parent.opacity, 0);
    }

    function test_tags_pildoras_stretch_the_active() {
        espacios.look = "pildoras";
        verify(!hijo(espacios, "forma").visible);
        verify(!hijo(espacios, "linea").visible);
        const activo = hijo(espacios, "espacio1").width;
        for (const i of [0, 2, 3, 4]) {
            verify(activo > hijo(espacios, "espacio" + i).width, i);
            compare(hijo(espacios, "espacio" + i).width, 1.15 * em);
            verify(hijo(espacios, "punto1").width > hijo(espacios, "punto" + i).width, i);
        }
        compare(activo, 2.75 * em);
        compare(espacios.full, 2 * .55 * em + 5 * 1.15 * em + 1.6 * em);
        // Los ocupados se ven enteros; los vacíos, a medias.
        compare(hijo(espacios, "punto0").parent.opacity, 1);
        compare(hijo(espacios, "punto2").parent.opacity, .4);
        compare(hijo(espacios, "punto1").parent.opacity, 1);
    }

    function test_tags_numeros_show_digits() {
        espacios.look = "numeros";
        verify(hijo(espacios, "forma").visible);
        for (let i = 0; i < 5; i++) {
            const n = hijo(espacios, "numero" + i);
            verify(n.visible);
            compare(n.text, String(i + 1));
            verify(!hijo(espacios, "punto" + i).visible);
        }
        compare(hijo(espacios, "numero1").color, Theme.onpri);
    }

    function test_tags_rastro_line_ends_under_the_active() {
        espacios.look = "rastro";
        verify(!hijo(espacios, "forma").visible);
        const linea = hijo(espacios, "linea");
        verify(linea.visible);
        compare(linea.x + linea.width / 2, 1.5 * bw);
        compare(hijo(espacios, "punto1").color, Theme.pri);
        compare(hijo(espacios, "punto1").parent.opacity, 1);
        Motion.still = false;
        espacios.sample = { active: 4, occupied: [0, 3] };
        // Con el resorte: todavía no llegó, y se estira con la velocidad.
        tryVerify(() => linea.width > .5 * bw + 1, 1000);
        tryCompare(linea, "x", 4 * bw + bw / 4, 3000);
        compare(linea.width, .5 * bw);
        compare(linea.y + linea.height, espacios.height - .3 * em);
    }

    function test_tags_unknown_look_is_formas() {
        espacios.look = "estrellas";
        compare(espacios.style, "formas");
        verify(hijo(espacios, "forma").visible);
        compare(espacios.full, 2 * .55 * em + 5 * bw);
    }

    // ---------- Reloj ----------

    function test_clock_sample_reads_only_the_sample() {
        compare(reloj.look, "clasico");
        compare(hijo(reloj, "hora").text, "15:07");
        compare(hijo(reloj, "fecha").text, "jue 24 dic");
        // No corre el reloj ni es un botón: es una vista previa.
        verify(!hijo(reloj, "tic").running);
        verify(!reloj.button);
        reloj.sample = { date: new Date(2026, 11, 25, 9, 30) };
        compare(hijo(reloj, "hora").text, "09:30");
        compare(hijo(reloj, "fecha").text, "vie 25 dic");
    }

    function test_clock_clasico_like_before() {
        reloj.look = "clasico";
        const fecha = hijo(reloj, "fecha"), hora = hijo(reloj, "hora");
        verify(fecha.visible);
        verify(!hijo(reloj, "insignia").visible);
        compare(hijo(reloj, "fondoHora").opacity, 0);
        compare(hora.color, Theme.on);
        compare(reloj.pad, .85 * em);
        compare(reloj.full, 2 * .85 * em + fecha.implicitWidth + reloj.gap + hora.implicitWidth);
        compare(reloj.parts["#cdate"], fecha.implicitWidth + reloj.gap);
        reloj.cut = ["#cdate"];
        verify(!fecha.visible);
        compare(reloj.pad, .85 * em);
    }

    function test_clock_pildora_fills_behind_the_time() {
        reloj.look = "pildora";
        const fondo = hijo(reloj, "fondoHora"), hora = hijo(reloj, "hora"), fecha = hijo(reloj, "fecha");
        compare(fondo.opacity, 1);
        compare(fondo.color, Theme.pri);
        compare(hora.color, Theme.onpri);
        compare(fondo.height, reloj.height - .6 * em);
        compare(fondo.width, hora.implicitWidth + 1.5 * em);
        compare(fondo.radius, fondo.height / 2 * Math.min(1, Config.c.redondez / 100));
        // La hora va dentro del fondo.
        const p = hora.mapToItem(fondo, 0, 0);
        verify(p.x >= 0 && p.x + hora.width <= fondo.width);
        verify(fecha.visible);
        compare(reloj.pad, .85 * em);
        compare(reloj.full, .85 * em + fecha.implicitWidth + reloj.gap + fondo.width + .3 * em);
        // Sin la fecha, la píldora queda cerca de los dos bordes.
        compare(reloj.parts["#cdate"], reloj.full - (.6 * em + fondo.width));
        reloj.cut = ["#cdate"];
        compare(reloj.pad, .3 * em);
    }

    function test_clock_insignia_shows_the_short_day() {
        reloj.look = "insignia";
        const dia = hijo(reloj, "dia"), insignia = hijo(reloj, "insignia"), hora = hijo(reloj, "hora");
        compare(dia.text, "jue 24");
        verify(insignia.visible);
        verify(!hijo(reloj, "fecha").visible);
        compare(insignia.color, Theme.ter);
        compare(dia.color, Theme.onter);
        // La burbuja va después de la hora.
        tryVerify(() => insignia.mapToItem(reloj, 0, 0).x > hora.mapToItem(reloj, 0, 0).x + hora.width);
        compare(reloj.full, .85 * em + hora.implicitWidth + reloj.gap + insignia.width + .45 * em);
        compare(reloj.parts["#cdate"], reloj.full - (2 * .85 * em + hora.implicitWidth));
        reloj.cut = ["#cdate"];
        verify(!insignia.visible);
    }

    function test_clock_options_work_in_every_look() {
        for (const look of ["clasico", "pildora", "insignia"]) {
            reloj.look = look;
            Config.set("segundos", "si");
            compare(hijo(reloj, "hora").text, "15:07:09", look);
            Config.set("formato", "12");
            compare(hijo(reloj, "hora").text, "03:07:09 p. m.", look);
            Config.set("segundos", "no");
            compare(hijo(reloj, "hora").text, "03:07 p. m.", look);
            Config.set("formato", "24");
            Config.set("fecha", "no");
            verify(!hijo(reloj, "fecha").visible, look);
            verify(!hijo(reloj, "insignia").visible, look);
            compare(reloj.parts, {}, look);
            Config.set("fecha", "si");
            verify(hijo(reloj, look === "insignia" ? "insignia" : "fecha").visible, look);
        }
    }

    function test_clock_unknown_look_is_clasico() {
        reloj.look = "digital";
        compare(reloj.style, "clasico");
        verify(hijo(reloj, "fecha").visible);
        compare(hijo(reloj, "fondoHora").opacity, 0);
    }
}
