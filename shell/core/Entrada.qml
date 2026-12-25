import QtQuick
import Quickshell.Io

// Corre un programa y le pasa un texto por su entrada, que después se cierra. Lo privado (lo
// dictado, lo que contestó la IA) no va en los argumentos: ahí lo vería cualquiera en
// /proc/<pid>/cmdline, y wl-copy se queda corriendo mientras sirve el portapapeles.
Process {
    id: proc

    property string _texto: ""

    // Corre `cmd` (sin el texto) y le escribe `texto` por la entrada.
    function enviar(cmd, texto) {
        _texto = texto;
        command = cmd;
        stdinEnabled = true;
        running = true;
    }

    stdinEnabled: true
    onStarted: {
        proc.write(proc._texto);
        proc._texto = "";
        // Cerrar la entrada: el programa lee hasta el final.
        proc.stdinEnabled = false;
    }
}
