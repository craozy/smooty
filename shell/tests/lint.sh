#!/usr/bin/env bash
# Revisa la sintaxis de todos los .qml de la shell. Quickshell puede no estar
# instalado, así que se apagan las categorías que dependen de sus tipos.
set -u
cd "$(dirname "$0")/.."

qmllint=${QMLLINT:-$(command -v qmllint || echo /usr/lib/qt6/bin/qmllint)}
fallo=0
while IFS= read -r -d '' f; do
    "$qmllint" --import disable --type disable --unqualified disable --property disable "$f" || fallo=1
done < <(find . -name '*.qml' -print0)
exit $fallo
