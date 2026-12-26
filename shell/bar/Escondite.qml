import QtQuick
import "../core"
import "../widgets" as W

// La barra escondida por el modo juego (`body.gmfs` del prototipo): con «Ocultar la barra en
// juegos de pantalla completa» y una ventana en pantalla completa a la vista en `screenName`, se
// va por el borde (`corrida`, en px), se vuelve transparente (`opacidad`) y deja pasar el mouse
// (`mascara`). Lo usa Bar.
QtObject {
    id: esc

    property string screenName: ""
    property bool abajo: false
    // El alto de la barra y la separación, en px.
    property real alto: 0
    property real sep: 0

    readonly property bool oculta: ModoJuego.ocultaBarra(screenName)
    readonly property real opacidad: _opacidad.value
    readonly property real corrida: _corre.value

    // Lo que recibe el mouse: `normal` (la fila de islas), o nada mientras está escondida.
    function mascara(normal) {
        return oculta ? null : normal;
    }

    readonly property W.Ease _opacidad: W.Ease {
        goal: esc.oculta ? 0 : 1
    }

    readonly property W.Ease _corre: W.Ease {
        kind: "sp"
        goal: esc.oculta ? (esc.abajo ? 1 : -1) * (esc.alto + 3 * esc.sep) : 0
    }
}
