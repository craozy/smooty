# Tanda 2 de fondos e inteligencia artificial

Aprobado por la persona sobre el prototipo (`docs/prototipo/smooty.html`, artefacto
1798168093-c8cb; copias: Fondos tanda 2 1798161543-29e4, IA 1798168168-9e93). El prototipo es la
referencia de aspecto, textos y movimiento; las respuestas de IA del prototipo son de ejemplo.

## Parte 1 — Fondos

### Un fondo distinto por escritorio
- Interruptor "Un fondo distinto por escritorio" (apagado de fábrica) en Mis fondos. Prendido:
  chips de los espacios 1–N (los de la barra) con su fondo en miniatura; elegir un espacio y tocar
  un fondo se lo asigna; cada miniatura muestra con números a qué espacios va.
- Cambiar de espacio cambia el fondo con el círculo desde el botón del espacio en la barra; cada
  monitor muestra el fondo de su espacio activo.
- Con la rotación prendida, rota solo el fondo del espacio actual. Un fondo elegido desde la Web
  o desde el Selector va al espacio actual.
- Config: `porEspacio` `si|no`, `fondosEspacio` `{ "<espacio>": "<ruta o fondo de fábrica>" }`.

### Favoritos de la web
- Corazón arriba a la izquierda en cada resultado de la Web (la tilde de "ya bajado" pasa abajo a
  la derecha); chip "Favoritos (N)" junto a la resolución: muestra solo los marcados (de cualquier
  búsqueda), filtra por texto, se pueden bajar desde ahí. Se guardan en la config (`favoritos`:
  lista de resultados con id, miniatura, url completa, resolución, ext).

### Fondos animados
- La carpeta de fondos acepta videos cortos y GIF (`mp4`, `webm`, `mkv`, `gif`); sus miniaturas
  llevan un ícono de play (la miniatura es el primer cuadro, generado por el núcleo con `ffmpeg`
  si está; si no, un ícono).
- Con uno puesto, se reproduce en bucle, sin sonido. Grupo "Fondos animados" → "Pausar los fondos
  animados": Con ventanas en pantalla completa (de fábrica) · Siempre que haya una ventana ·
  Nunca; con movimiento reducido o "calma", queda el primer cuadro. Línea de estado (se mueve /
  en pausa y por qué / quieto) y nota "Los fondos animados usan más batería."
- Los colores salen del primer cuadro. Entran en la rotación y en los fondos por escritorio.
- Dependencias: `qt6-multimedia` (reproducir); `ffmpeg` opcional (miniaturas).

## Parte 2 — Inteligencia artificial

### Motores y privacidad
- Dos motores: **Local** (Ollama, `http://127.0.0.1:11434`) y **Nube** (proveedor a elegir:
  Anthropic, OpenAI, Google Gemini, OpenRouter, con su clave de API). "Motor": Local · Nube ·
  Automático (de fábrica). Automático: lo rápido y lo privado al local; lo pesado (textos largos,
  explicaciones, crear fondos) a la nube. Si el elegido no está, contesta el otro; si ninguno,
  "Sin motor".
- Privacidad: "Nunca mandar a la nube" capturas / portapapeles / avisos (prendidos de fábrica):
  esas tareas van siempre al local. El dictado es siempre local.
- Cada respuesta muestra un chip "Local" / "Nube" / "Sin motor".
- La clave de API se guarda en el llavero del sistema (`secret-tool`, libsecret), nunca en la
  config ni en un log ni en argv; a curl se le pasa por stdin.
- Ajustes → **Inteligencia artificial** (grupo Sistema, antes de Apps): Motor (con la tabla de
  qué va a cada uno); Local (estado de Ollama con los comandos para instalarlo, modelo, uso de
  memoria, Probar, modelo de dictado); Nube (proveedor, clave oculta con Guardar/Borrar, modelo,
  Probar); Privacidad; Funciones (un interruptor por función).

### Funciones
- **Asistente en la isla:** Súper + A (y un módulo ✦ en la barra) transforma la isla en un chat
  (sugerencias, respuestas que van apareciendo, chip del motor). Puede actuar sobre la shell:
  modo claro/oscuro, brillo, volumen, no molestar, luz cálida, cambiar el fondo, abrir una app en
  un espacio, programar/cancelar el apagado, armar un escritorio (programar: terminal + editor +
  navegador). Cada acción muestra "Hecho: …" con Deshacer; apagar y armar el escritorio piden
  confirmación. Las órdenes comunes se reconocen sin modelo (reglas en castellano); el resto va al
  modelo, que contesta texto o una acción de la lista (JSON), nunca un comando libre.
- **Lanzador que entiende frases:** órdenes reconocidas → fila de acción arriba; otras → "Preguntar
  a la IA: «…»" que abre el asistente.
- **Preguntar sobre la pantalla:** después de una captura de área, "Preguntar a la IA" abre el
  asistente con la captura adjunta (modelo con visión).
- **Portapapeles:** en cada texto, ✦ con Traducir · Resumir · Corregir · Más formal; el resultado
  queda copiado.
- **Dictado:** mantener Súper + H: OSD con la onda debajo de la barra; al soltar, el texto se
  escribe donde está el foco (`wtype`). Local con whisper.cpp (`whisper-cli`) y `pw-record`.
- **Resumen de avisos:** con 3 o más, tarjeta "Resumen" arriba en el panel de avisos.
- **Fondos generados:** pestaña "Crear" en Fondo (junto a Mis fondos y Web): descripción,
  resolución, "Generar" → 4 opciones → tocar una la pone con el círculo y la guarda en Mis fondos
  ("creado con IA"). Solo nube con un proveedor que genere imágenes (OpenAI, Gemini); si no, la
  pestaña lo explica.
- **Paleta por descripción:** en Color, "Describí tus colores" → paleta aplicada en vivo con
  Deshacer (el modelo devuelve tono y croma en JSON).
- **Ayuda en la terminal:** en kitty, `? <lo que querés hacer>` propone un comando (con
  `smooty-core ai cmd`) y pregunta antes de correrlo; nunca lo corre solo.

## Reglas comunes
- Nada sale de la PC sin que la persona use una función; las funciones privadas nunca van a la
  nube; los textos enviados no se guardan en disco (salvo el historial del asistente en memoria
  durante la sesión).
- Todas las llamadas con tiempo máximo y cancelables; un motor caído no traba la shell.
- Textos en español rioplatense (más en/pt), como el prototipo.
