import QtQuick
import QtTest
import Quickshell
import "../core"
import "../bar"

// La capa de la barra (lo que Bar toma de Capa): Alt + Tab, la chuleta y los emojis toman el
// teclado, así que tienen que verse aunque haya una ventana en pantalla completa. Mientras uno de
// ellos está abierto en ese monitor la barra va a la capa Overlay; al cerrarlo, vuelve a Top.
TestCase {
    id: caso
    name: "CapaBarra"

    Capa {
        id: capa
        screenName: "DP-1"
    }

    Capa {
        id: otra
        screenName: "HDMI-A-1"
    }

    function init() {
        Quickshell.screens = [{ name: "DP-1" }, { name: "HDMI-A-1" }];
        Panels.close();
    }

    function cleanupTestCase() {
        Panels.close();
    }

    function test_encima_con_alt_tab_la_chuleta_y_los_emojis() {
        verify(!capa.encima);
        for (const p of ["alt", "keys", "emoji"]) {
            Panels.toggle(p, "DP-1");
            verify(capa.encima, p);
            // Solo en el monitor donde se abrió.
            verify(!otra.encima, p);
            Panels.close();
            verify(!capa.encima, p);
        }
    }

    function test_los_demas_paneles_no() {
        for (const p of ["run", "clip", "ctl", "dash", "game", "notes"]) {
            Panels.toggle(p, "DP-1");
            verify(!capa.encima, p);
            Panels.close();
        }
    }

    // Si se desconecta el monitor del panel, el panel se cierra: al volver a enchufarlo (con el
    // mismo nombre) no aparece encima, con la máscara de un panel que ya no está.
    function test_un_monitor_que_se_desconecta_cierra_su_panel() {
        Panels.toggle("alt", "HDMI-A-1");
        verify(otra.encima);
        Quickshell.screens = [{ name: "DP-1" }];
        compare(Panels.current, "");
        Quickshell.screens = [{ name: "DP-1" }, { name: "HDMI-A-1" }];
        verify(!otra.encima);
        // Los de otro monitor siguen.
        Panels.toggle("keys", "DP-1");
        Quickshell.screens = [{ name: "DP-1" }];
        compare(Panels.shown, { name: "keys", screen: "DP-1" });
    }

    function test_en_el_otro_monitor() {
        Panels.toggle("alt", "HDMI-A-1");
        verify(otra.encima);
        verify(!capa.encima);
    }
}
