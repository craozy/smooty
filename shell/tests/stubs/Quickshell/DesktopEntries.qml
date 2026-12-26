pragma Singleton
import QtQuick

// Las apps instaladas: el test asigna `applications.values`.
QtObject {
    property var applications: ({ values: [] })

    // La app con exactamente ese id, o null.
    function byId(id) {
        return applications.values.find(a => String(a.id) === String(id)) || null;
    }

    // Como el de Quickshell, en simple: la app con ese id (sin importar mayúsculas), o null.
    function heuristicLookup(name) {
        const n = String(name).toLowerCase();
        return applications.values.find(a => String(a.id).toLowerCase() === n) || null;
    }
}
