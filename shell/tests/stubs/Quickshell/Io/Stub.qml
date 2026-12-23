pragma Singleton
import QtQuick

// Deja que el test llegue a lo que cada singleton crea por dentro.
QtObject {
    // Todos los FileView, por ruta.
    property var archivos: ({})
    // El de config.json y el de su respaldo `.roto`.
    property var archivo
    property var respaldo
    // El del núcleo (`smooty-core serve`, lanzado con `sh`).
    property var proceso
    // Todos los Process, en el orden en que se crearon.
    property var procesos: []
    // Rutas escritas con FileView.setText, en orden.
    property var escrituras: []
}
