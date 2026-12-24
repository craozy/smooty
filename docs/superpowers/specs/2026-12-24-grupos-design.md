# Ajustes en grupos y módulos agrupados en una isla

Aprobado por la persona sobre el prototipo (`docs/prototipo/smooty.html`, artefacto
1798126008-b0c9). El prototipo es la referencia de aspecto, textos y movimiento.

## Por qué

Ajustes tiene 15 secciones en una lista sin orden; y la persona quiere juntar módulos vecinos de
la barra en una sola isla (por ejemplo red, volumen, campanita y ajustes).

## Qué se ve

### Ajustes en grupos
- La columna de secciones tiene tres títulos chicos (tenues): **Personalización** (Apariencia,
  Barra superior, Módulos, Movimiento), **Dispositivos** (Pantalla, Sonido, Mouse, Red,
  Bluetooth) y **Sistema** (Notificaciones, Atajos, Energía y bloqueo, Apps, Terminal, Sistema).
- Ajustes abre en Apariencia. La búsqueda no cambia.

### Módulos agrupados
- Con la barra en "Islas", módulos vecinos de una misma zona pueden compartir una isla: un solo
  fondo, cada módulo con su estilo, separados por un espacio chico y, si está prendido
  "Divisor en las islas compartidas" (Forma, de fábrica sí), una línea finita tenue.
- En Barra superior: soltar un módulo *encima* de otro los agrupa (mientras se arrastra, el de
  destino se resalta); soltar *entre* módulos reordena y lo saca de su grupo; entre módulos
  agrupados, un botón `link_off` los separa ahí. En las opciones del módulo elegido, la fila
  "Isla compartida" con "Unir al anterior / siguiente" y "Separar del anterior / siguiente".
- Al cambiar los grupos, los bordes de la isla se mueven con el resorte.
- Tocar un módulo de una isla compartida abre su panel, que sale de ese módulo.
- Con la barra "Continua" se ve igual que hoy. De fábrica no hay grupos.
- El ajuste de ancho de la barra sigue funcionando: una isla cubre solo sus módulos visibles.
- Búsqueda: "Agrupar módulos" y "Divisor de las islas compartidas" llevan a Barra superior.
- Restablecer vuelve a sin grupos y con divisor.

## Reglas

- Config: `grupos` es una lista de listas de claves de módulos (de fábrica `[]`); `divisor`
  `si|no` (de fábrica `si`). Después de cada cambio, los grupos se rehacen desde el orden de las
  zonas: solo tramos de vecinos de una misma zona, de al menos dos; un módulo que se mueve, se
  esconde o se quita sale de su grupo, y un grupo de uno desaparece.
- Textos en español rioplatense, como el prototipo.

## Enfoques

- **Fondo por grupo dibujado aparte (elegido, como el prototipo):** los módulos agrupados pierden
  su fondo propio y una capa debajo dibuja un fondo por grupo con el tamaño de sus módulos
  visibles. No cambia cómo se mide ni se acomoda cada módulo.
- Un contenedor por grupo que reparenta los módulos: más simple de dibujar, pero rompe el ajuste
  de ancho y el morph de los paneles, que hoy miden cada módulo por separado.
