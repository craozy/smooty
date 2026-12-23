.pragma library

// Los selectores de archivos del sistema: zenity o kdialog.

var TITLES = { imagen: "Elegir un fondo", carpeta: "Elegir una carpeta", archivo: "Elegir una plantilla" };

// El comando que abre el selector `tool` para `kind`; kdialog empieza en la carpeta `start`.
function command(kind, tool, start) {
    if (tool === "kdialog") {
        if (kind === "carpeta")
            return ["kdialog", "--getexistingdirectory", start];
        const args = ["kdialog", "--getopenfilename", start];
        if (kind === "imagen")
            args.push("image/jpeg image/png image/webp");
        return args;
    }
    const args = ["zenity", "--file-selection", "--title=" + TITLES[kind]];
    if (kind === "carpeta")
        args.push("--directory");
    else if (kind === "imagen")
        args.push("--file-filter=Imágenes | *.jpg *.jpeg *.png *.webp");
    return args;
}

// Copia `src` a la carpeta `dir`, sin pisar lo que ya esté.
function copyCommand(src, dir) {
    return ["sh", "-c", "mkdir -p \"$1\" && { [ -e \"$1/${2##*/}\" ] || cp \"$2\" \"$1\"/; }", "sh", dir, src];
}
