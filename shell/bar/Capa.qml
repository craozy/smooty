import QtQuick
import "../core"
import "../panels/panels.js" as P

// La capa de la barra de `screenName`: con Alt + Tab, la chuleta o los emojis abiertos en ese
// monitor, `encima` (la capa Overlay, sobre las ventanas en pantalla completa); si no, la de
// siempre (Top). Lo usa Bar.
QtObject {
    property string screenName: ""

    readonly property bool encima: P.over(Panels.current) && Panels.shown.screen === screenName
}
