# Fondos de la web (Wallhaven y Wallhalla)

Aprobado por la persona sobre el prototipo (`docs/prototipo/smooty.html`, artefacto 1798143286-fa47;
copia que abre en la pestaña: 1798143587-97b3). El prototipo es la referencia de aspecto, textos y
movimiento.

## Por qué

La persona quiere buscar fondos en la web desde el selector de fondos (Ajustes → Apariencia →
Fondo, donde lleva Súper + Mayús + W) y filtrar por la resolución a bajar (en su caso, 4K).

## Qué se ve

- Dos pestañas arriba de las miniaturas: **Mis fondos** (lo de hoy, más los bajados con "Nuevo"
  durante la sesión) y **Web**.
- En Web: buscador "Buscar fondos" (busca 350 ms después de dejar de escribir o con Enter; sin
  texto, "Populares"); botones de fuente **Wallhaven** y **Wallhalla** (los dos prendidos; no se
  puede apagar el último: tiembla); resolución **4K · 1440p · 1080p** (de fábrica, la del monitor:
  4K = al menos 3840×2160, 1440p = al menos 2560×1440, 1080p = al menos 1920×1080), con "Tu
  monitor es de W × H"; la nota "Solo fondos aptos para todo público. Se guardan en tu carpeta
  de fondos."; encabezado "Populares" o "Resultados para «…»" con "N fondos de 4K o más"; grilla
  16:9 con la resolución abajo a la izquierda y la marca de la fuente (WH / WL) arriba a la
  derecha; "Cargar más".
- Tocar un resultado: aro de progreso mientras se baja; al terminar, se pone de fondo con el
  círculo desde esa miniatura y aparece en Mis fondos con "Nuevo". Uno ya bajado muestra una
  tilde y se pone enseguida.
- Estados: esqueletos mientras carga (quietos con movimiento reducido); "No se encontró nada";
  "No hay fondos de 4K…" con "Ver en 1440p"; error por fuente ("No se pudo buscar en Wallhalla"
  + "Reintentar") sin perder los resultados de la otra; sin conexión, las dos fallan.
- Búsqueda de Ajustes: "Fondos de la web" y "Wallhaven y Wallhalla" llevan a Apariencia, pestaña
  Web.

## Reglas

- Solo contenido apto para todo público: Wallhaven con `purity=100` (SFW) y sin clave de API;
  Wallhalla, solo lo que su sitio muestra sin cuenta.
- Nada se baja sin que la persona toque un resultado. Las miniaturas se cargan de la web solo
  mientras la pestaña Web está a la vista.
- Lo bajado va a la carpeta de fondos (la de Ajustes, `Wallpapers` de fábrica), con nombre
  `wallhaven-<id>.<ext>` / `wallhalla-<id>.<ext>`, escrito en un temporal y renombrado al final
  (la lista de fondos no ve archivos a medias). Si ya existe, no se baja de nuevo.
- Las búsquedas y las bajadas las hace el núcleo (curl, con tiempo máximo), en un trabajador
  aparte, sin trabar lo demás. Wallhaven usa su API pública
  (`https://wallhaven.cc/api/v1/search`); Wallhalla no tiene API: se leen sus páginas HTML, y si
  cambian y no se entiende nada, esa fuente da error y la otra sigue andando.
- Textos en español rioplatense, como el prototipo.

## Enfoques

- **El núcleo busca y baja; la shell muestra (elegido):** sigue el patrón del resto (el núcleo
  hace la red y los archivos; la shell solo dibuja), y los fallos de una fuente quedan aislados.
- La shell con XMLHttpRequest: menos piezas, pero mezcla red y archivos en QML y no puede
  escribir de forma segura en la carpeta de fondos.
