# La shell en varios idiomas

Aprobado por la persona: el español se queda y se suman inglés y portugués de Brasil; de fábrica,
el idioma del sistema.

## Por qué

Smooty se instala en computadoras de gente que no habla español. La shell tiene que verse en el
idioma de cada uno, sin que el español de hoy cambie.

## Qué se ve

- Ajustes → Sistema → **"Idioma"**: El del sistema (de fábrica), Español, English, Português.
  Cambia en el momento, sin recargar.
- En ese idioma: la barra, los paneles, Ajustes (también la búsqueda), los avisos de Smooty, los
  errores del núcleo, el bloqueo y la pantalla de inicio de sesión. También las fechas, el
  "a. m./p. m.", los nombres de las teclas y los separadores de la calculadora.
- Con el sistema en un idioma que no está, inglés.

## Qué no

- El instalador, `smooty-core` en la consola y el README siguen en español.
- Lo que no es de Smooty no se traduce: títulos de ventanas, avisos y nombres de apps, mensajes
  de PAM.

## Cómo se puede hacer

1. **Diccionarios en la shell, con el español como clave** (elegido). Los textos quedan en
   español en el código, se cambia en vivo y no hace falta compilar nada. Si se corrige un texto
   en español hay que corregir la clave: los tests lo avisan.
2. `qsTr` y archivos `.qm` de Qt. Es lo habitual, pero suma un paso de compilación y depende de
   que Quickshell cargue el traductor y lo cambie en vivo (no se probó).
3. Claves abstractas (`panel.power.off`). No se rompen al corregir un texto, pero el código deja
   de leerse, y habría que reescribir todos los textos y sus tests.

## Cómo

- `shell/i18n/`: `en.js` y `pt.js` (español → traducción, con `{0}`, `{1}`… en lo que cambia) e
  `i18n.js` (qué idioma toca, traducir, mensajes del núcleo, teclas). Fuera de `core/`, porque
  también los usa la pantalla de inicio, que no puede importar esa carpeta.
- `shell/core/I18n.qml`: el singleton con el idioma en uso (`lang`) y `t`, `msg`, `keys` y `opts`.
- Las tablas (secciones, estilos, opciones) siguen en español y se traducen donde se muestran.
  Las funciones de los `.js` que arman textos reciben `t`; sin él, español.
- El núcleo sigue mandando sus mensajes en español. La shell los reconoce con los `{n}` como
  comodines y traduce también lo que va adentro; lo que no conoce lo muestra como llegó.
- Clave nueva de la configuración: `lengua` (`auto`, `es`, `en`, `pt`). "Restablecer" no la toca.
- El idioma en uso va a `greeter.json` (`lang`); sin él, la pantalla de inicio usa el del sistema.

## Tests

- Los dos diccionarios tienen los mismos textos y las mismas partes que cambian.
- Todo texto de la shell está en los diccionarios y ninguno a la vista quedó sin traducir.
- Con la shell en inglés y en portugués, no queda español en las secciones de Ajustes, los paneles,
  la barra ni el bloqueo, cambiando el idioma con todo abierto.
