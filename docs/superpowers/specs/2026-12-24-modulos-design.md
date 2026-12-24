# Ajustes → Módulos: estilos de los módulos de la barra

Aprobado por la persona sobre el prototipo (`docs/prototipo/smooty.html`, sección "Módulos";
artefacto versión 1798086824-432a). El prototipo es la referencia de aspecto, textos y
movimiento.

## Por qué

La persona quiere elegir cómo se ve cada módulo de la barra, con estilos variados, como los
que ofrece Serpantinum (ilyamiro). Se toma la idea, no el código: todo es propio, como el
resto de Smooty.

## Qué se ve

- Sección nueva de Ajustes **"Módulos"** (ícono `widgets`), justo después de "Barra
  superior". Arriba: "Tocá un estilo y la barra cambia al instante." y un botón "Ordenar en
  Barra".
- Una tarjeta por módulo con estilos (los 13 de la barra), en el orden de la barra (los que
  no están en la barra, al final). Cada tarjeta: el nombre y una fila de **tiles**, cada uno una vista previa viva
  del módulo con ese estilo, sobre el fondo de pantalla actual, animada (espacio activo que
  cambia, música que avanza, valores que se mueven). Tocar un tile lo marca (aro, tilde, pop
  con el resorte) y la barra real cambia en el momento, con el resorte; los vecinos se
  deslizan.
- Estilos:
  - **Espacios** (`tags`): Formas (el de hoy), Píldoras (el activo se estira en píldora),
    Números, Rastro (una línea bajo los puntos que se desliza al activo y se estira con la
    velocidad).
  - **Reloj** (`reloj`): Clásico (el de hoy), Píldora (la hora en una píldora llena),
    Insignia (la hora y una burbuja con el día, "jue 24").
  - **Música** (`musica`): Clásico (el de hoy), Mini (la portada dentro de un anillo de
    progreso), Ambiente (un tinte con los colores de la portada detrás del título).
  - **Estado: red, volumen y batería** (`estado`): Íconos (el de hoy), Texto (cada ícono
    con su porcentaje), Anillo (un anillo alrededor de cada ícono).
  - **Sistema: CPU y GPU** (`sistema`): Texto (el de hoy), Anillo, Onda (un gráfico chico en
    vivo).
  - **Launcher** (`lanzador`): Ícono (el de hoy), Texto ("Apps"), Puntos (una grilla de 3×3
    puntos).
  - **Título de ventana** (`titulo`): Texto (el de hoy), Con ícono (el de la app), Píldora.
  - **Clima** (`clima`): Clásico (el de hoy), Píldora, Detalle (con la máxima y la mínima).
  - **Notificaciones** (`avisos`): Insignia (el de hoy), Punto (sin número), Contador (el número
    en una píldora).
  - **Apagar** (`apagar`): Ícono (el de hoy), Acento (sobre el color de error), Texto ("Apagar").
  - **Bandeja** (`bandeja`): Íconos (el de hoy), Recuadros (un recuadro por ícono), Plegada
    (se abre al pasar el puntero).
  - **Idioma del teclado** (`idioma`): Texto (el de hoy), Con ícono, Píldora.
  - **Ajustes** (`ajustes`): Ícono (el de hoy), Giro (el engranaje gira al pasar el puntero),
    Texto ("Ajustes").
- Opciones dentro de cada tarjeta, debajo de los tiles: Reloj (fecha, segundos, 24/12 h),
  Música (mostrar el nombre de la canción; no en Mini), Estado (número del volumen, solo en
  Íconos; "Mostrar la batería", nuevo), Notificaciones ("Animar la campanita": se mece un
  poquito cuando llega un aviso y, mientras haya avisos, cada tanto; quieta con movimiento
  reducido o "calma"). Cualquier módulo que no está en la barra muestra "No está en la barra ·
  Sumar". La elección "Puntos/Números" de Espacios pasa a ser los tiles.
- Barra superior: se queda con ordenar (arrastrar) y Forma; el texto pasa a "Módulos:
  arrastralos para ordenarlos; su estilo está en Módulos" con un botón "Abrir Módulos"; al
  tocar un módulo con estilos, un botón "Ver en Módulos" lleva a su tarjeta.
- Batería en la barra: ícono con el porcentaje según el estilo, solo si hay batería
  (UPower) y "Mostrar la batería" está prendido.
- Búsqueda: "Módulos y estilos", "Estilo de los espacios/del reloj/de la música", "Red,
  volumen y batería", "Uso del sistema, CPU y GPU", el estilo de cada uno de los otros ocho y
  "Campanita animada" llevan a la tarjeta.
- Modo claro y oscuro; con movimiento reducido o "calma", las vistas previas quedan quietas.

## Reglas

- Config: claves nuevas `reloj`, `musica`, `estado`, `sistema`, `lanzador`, `titulo`,
  `clima`, `avisos`, `apagar`, `bandeja`, `idioma`, `ajustes` (con sus valores), `bateria` y
  `campana` (si/no); `tags` suma `pildoras` y `rastro`. Valores desconocidos vuelven al de
  fábrica (el estilo de hoy), así una config vieja se ve igual que antes.
- Las vistas previas usan los mismos componentes de la barra (no copias dibujadas aparte),
  con datos de muestra, para que lo que se ve sea lo que queda.
- Rendimiento: las vistas previas se animan solo mientras la sección está abierta.
- Textos en español rioplatense; nada de código ni de dibujos copiados de Serpantinum.

## Enfoques

- **Componentes de la barra con estilo como propiedad (elegido):** cada módulo toma su
  estilo de la config y lo dibuja; la vista previa es el mismo componente con el estilo fijo
  y datos de muestra. Lo que se ve en el tile es exactamente lo que queda en la barra.
- Dibujos aparte para las vistas previas: más libertad visual, pero se desfasan de la barra.
- Archivos de estilo cargados con Loader por nombre: más extensible, más complejo de lo que
  pide la persona.

## Lo que queda al constructor

La forma exacta de cada estilo (tamaños, curvas) siguiendo el prototipo; cómo pasar datos de
muestra a los módulos; dónde vive cada estilo dentro del módulo.
