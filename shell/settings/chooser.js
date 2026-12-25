.pragma library
.import "../i18n/i18n.js" as I

// Los selectores de archivos del sistema: zenity o kdialog. Para un fondo, imágenes y también
// videos cortos y GIF (los fondos animados).

var TITLES = { imagen: "Elegir un fondo", carpeta: "Elegir una carpeta", archivo: "Elegir una plantilla" };

// El comando que abre el selector `tool` para `kind`; kdialog empieza en la carpeta `start`.
// `t` traduce (I18n.t).
function command(kind, tool, start, t) {
    const tr = t || I.es;
    if (tool === "kdialog") {
        if (kind === "carpeta")
            return ["kdialog", "--getexistingdirectory", start];
        const args = ["kdialog", "--getopenfilename", start];
        if (kind === "imagen")
            args.push("image/jpeg image/png image/webp image/gif video/mp4 video/webm video/x-matroska");
        return args;
    }
    const args = ["zenity", "--file-selection", "--title=" + tr(TITLES[kind])];
    if (kind === "carpeta")
        args.push("--directory");
    else if (kind === "imagen")
        args.push("--file-filter=" + tr("Imágenes y videos") + " | *.jpg *.jpeg *.png *.webp *.gif *.mp4 *.webm *.mkv");
    return args;
}

// Copia la imagen `src` a la carpeta `dir` (la crea si falta) e imprime dónde quedó. Se copia a
// un temporal sin extensión de imagen y después se renombra, así no se lista a medio copiar. No
// pisa nada, tampoco un enlace roto (a un disco sin montar, por ejemplo): si hay otra con el
// mismo nombre va como `nombre-2`, `nombre-3`…; si es la misma imagen, no se copia de nuevo.
// El proceso se llama `copiar-fondo`.
var COPY_SCRIPT = 'mkdir -p "$1" || exit 1\n' +
    'n=${2##*/}; d=$1/$n; i=2\n' +
    'while { [ -e "$d" ] || [ -L "$d" ]; } && ! cmp -s "$2" "$d"; do d=$1/${n%.*}-$i.${n##*.}; i=$((i+1)); done\n' +
    'if [ ! -e "$d" ] && [ ! -L "$d" ]; then\n' +
    '    t=$1/.smooty-$$.part\n' +
    '    cp -- "$2" "$t" && mv -- "$t" "$d" || { rm -f -- "$t"; exit 1; }\n' +
    'fi\n' +
    'printf %s "$d"';

function copyCommand(src, dir) {
    return ["sh", "-c", COPY_SCRIPT, "copiar-fondo", dir, src];
}
