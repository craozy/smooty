import QtQuick
import "../bar"
import "../core/shapes.js" as S

// Una de las ocho formas del prototipo, quieta.
TagShape {
    property int n: 0

    a: S.SH[n % 8]
    b: a
}
