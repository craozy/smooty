# La barra con forma de notch y el selector de fondos

Aprobado por la persona sobre el prototipo (`docs/prototipo/notch-y-fondos.html`): el notch con las
curvas hacia afuera, con la opción de pestañas, y el selector de fondos tal como está.

## Qué se ve

### Notch

- Ajustes → Barra superior → Forma → Estilo suma **"Notch"** (de fábrica sigue "Islas"). La barra se
  pega al borde de la pantalla: lo del centro va adentro de una forma negra que sale del borde, con
  las esquinas de arriba curvadas hacia afuera y las de abajo redondas, como en los celulares.
- Las cuatro curvas tienen **el radio de las ventanas**.
- "A los costados": **Pestañas** (cada esquina en una forma pegada a su lado de la pantalla) o
  **Sueltos** (sobre el fondo, con un velo suave detrás).
- "Color del notch": **Negro** o **Del tema**. Sobre negro, el contenido usa siempre los colores del
  modo oscuro, también con la shell en claro.
- "Ancho mínimo" y "Cámara y parlante" (un dibujo, sin función).
- Los paneles cuelgan del borde: los del centro son el notch que crece; los de los costados salen de
  su módulo. Con "Se desprende" se abren debajo, como siempre. Con la barra abajo, todo espejado.

### Selector de fondos

- Un panel que sale del centro con **Super + Mayús + W** o con "Abrir" en Ajustes → Apariencia →
  Fondo. Las miniaturas de Ajustes quedan.
- Un carrusel con los incluidos y los de la carpeta: el elegido se abre a 16:9. También en
  cuadrícula, con filtro por origen y por color, uno al azar y agregar una imagen.
- Recorrer **muestra los colores** en toda la shell sin cambiar el fondo; Enter lo pone (crece desde
  el notch) y Esc deja todo como estaba.

## Qué no

- Un fondo distinto por monitor.
- El radio de las ventanas en Niri, Sway y Mango: no se consulta; ahí va el de Redondez.
- Cámara o sensores de verdad.

## Cómo

- **Configuración:** `barra: notch`, `costados` (`pestanas` de fábrica, `sueltos`), `ncolor`
  (`negro`, `tema`), `nancho` (160–420, 280) y `lente` (`no`, `si`).
- **Núcleo:** el evento `palette` suma `dark` (los colores del modo oscuro); el evento `rounding`
  dice el radio de las ventanas (Hyprland); un trabajador nuevo, `preview`, contesta las vistas
  previas y saca los colores de cada imagen sin tocar los temas ni la pantalla de inicio. Las vistas
  previas pasan adelante y solo cuenta la última.
- **`shell/notch/`:** `notch.js` (la forma y las medidas), `NotchShape.qml` (la dibuja) y `Notch.qml` (las tres
  de la barra, con resortes).
- **`shell/wallpapers/`:** un módulo aparte, como `core`: `wallpapers.js` (lista, filtros, nombres),
  `Selector.qml` (el panel), `Carousel.qml`, `Mosaic.qml` y `Picture.qml` (las imágenes), `Add.qml`
  (elegir y copiar una; lo usa también Ajustes) y `Wallpapers.qml` (lo que sigue con el panel
  cerrado). Al agregar una imagen el panel se cierra, porque se queda con el teclado y taparía la
  ventana del sistema, y vuelve a abrirse con la imagen nueva elegida.
- **Colores por zona:** `Theme.of(item)` devuelve la paleta del antepasado más cercano que tenga
  `paleta`, o la de siempre. Así los mismos módulos y piezas sirven sobre negro.
- El velo va en la capa del fondo, no en la de la barra: ahí el desenfoque lo cortaría con un borde.

## Otras formas que se pensaron

- Una segunda copia de los módulos para el negro: duplica todo lo de la barra.
- Pasar toda la shell a oscuro con el notch negro: Ajustes dejaría de respetar "Claro".
- El selector adentro de Ajustes: no se ve el escritorio mientras se elige.

## Pruebas

- La forma: que cierre, que los lados pegados al borde no tengan curva hacia afuera, y los topes.
- La barra: ancho mínimo, módulos que no entran, y que islas y continua no cambien.
- Los paneles: de dónde salen y adónde vuelven, en el centro, en pestañas y con la barra abajo.
- El selector: teclado, filtros, vista previa que se deshace con Esc y se confirma con Enter.
- El núcleo: la vista previa no llega a los temas; la última gana; una imagen rota no corta el resto.
