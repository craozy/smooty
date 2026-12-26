# Tanda 4: uso diario

Aprobado por la persona sobre el prototipo (`docs/prototipo/smooty.html`, commit 47e1b4f;
artefacto 1798289643-0920). El prototipo es la referencia de aspecto, textos y movimiento.

## Alt+Tab con vista previa
- Alt + Tab abre en el centro una isla con las ventanas (miniatura en vivo, ícono y título; número
  del escritorio en las de otros), orden de uso más reciente, primero el escritorio actual. Tab /
  Mayús+Tab / flechas mueven; soltar Alt enfoca (cambiando de escritorio si hace falta); Esc cancela;
  mouse sí. Estilos «Vista previa» · «Íconos» · «Lista»; «Solo este escritorio». Sección nueva
  Ajustes → **Ventanas** (Personalización) con la tarjeta y «Probar».
- Miniaturas con la captura de ventanas del compositor (Quickshell `ScreencopyView` de un
  toplevel); donde el compositor no la da, el ícono grande de la app.

## Selector de emojis
- Súper + . abre una isla (desde el campo con foco o desde el reloj): búsqueda en castellano (y en
  el idioma de la shell), Recientes, categorías (caras, gestos, corazones, animales, comida, viajes,
  objetos, símbolos, banderas) + kaomojis, tono de piel, teclado completo. Al elegir: «escribir»
  (de fábrica, con `wtype`, por la entrada estándar) o «copiar»; si no hay dónde escribir, copia y
  avisa. Recientes guardados en `~/.config/smooty`.
- Datos: lista de emojis con palabras clave en es/en/pt generada de CLDR (Unicode, licencia libre),
  guardada en el repo con su aviso de licencia.

## Chuleta de atajos
- Súper + / (y Súper + F1) abre una hoja con todos los atajos agrupados (Ventanas, Escritorios,
  Apps, Capturas, Sistema, Inteligencia artificial), buscador, teclas como `kbd`, nota de dónde los
  guarda Smooty en el compositor de la sesión, choques marcados, «Cambiar atajos» → Ajustes →
  Atajos. Sale de la misma lista que Ajustes → Atajos.
- Atajos nuevos: Alt+Tab, cerrar ventana, pantalla completa, mover el foco, emojis, chuleta, modo
  juego (y los de escritorios que falten), en los cuatro compositores.

## Modo juego
- Súper + G, mosaico en el centro de control y píldora junto al reloj (con el panel de qué cambió).
  Prende No molestar, pausa los fondos animados, apaga animaciones y desenfoque, perfil de energía
  Rendimiento, frecuencia variable siempre y esconde la barra con una ventana en pantalla completa mientras está prendido (un juego nativo de Steam no siempre se reconoce como juego, así que vale cualquiera)
  (opción, prendida). Al apagarlo vuelve todo, salvo lo que se cambió a mano mientras tanto; si la
  shell se reinicia con el modo prendido, se restaura lo anterior (marca guardada, como el Pomodoro).
- «Prender solo con un juego en pantalla completa» (apagado de fábrica): Steam (`steam_app_*`),
  gamescope, o apps marcadas como juego.
- Ajustes → Energía, grupo «Rendimiento y juegos»: **Perfil de energía** (Ahorro · Equilibrado ·
  Rendimiento, con `power-profiles-daemon`) y las opciones del modo juego. Dependencia nueva:
  `power-profiles-daemon`.
