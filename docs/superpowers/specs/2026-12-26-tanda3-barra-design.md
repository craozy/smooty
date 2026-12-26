# Tanda 3: módulos nuevos de la barra

Aprobado por la persona sobre el prototipo (`docs/prototipo/smooty.html`, commit a33c2d9;
artefacto 1798246056-ef87). El prototipo es la referencia de aspecto, textos, estilos y
movimiento; los datos del prototipo son de ejemplo.

## Actualizaciones (`upd`, en la barra de fábrica, antes de `ctl`)
- Isla con la cantidad pendiente; estilos «Ícono con número» · «Solo número» · «Punto»; «Ocultar
  si no hay actualizaciones» (prendido de fábrica).
- Panel: lista de los repos oficiales y de AUR (`nombre viejo → nuevo`, repo, chip «kernel» en
  `linux*`), «Revisado hace … · la próxima en …», ↻, tamaño para bajar y «Actualizar todo».
- «Actualizar todo»: el mismo flujo de Paquetes (comando exacto, contraseña de sudo, salida
  embebida con etapa y avance, sigue con el panel cerrado, aviso al terminar). Comandos:
  `sudo -A pacman -Syu --noconfirm` y, con AUR incluido y paru/yay, `<paru|yay> -Sua --noconfirm`.
  Al terminar: cuenta en 0, aviso «Sistema actualizado» y, si se actualizó el kernel, «conviene
  reiniciar» con un botón que abre Apagar.
- Revisar: `checkupdates` (pacman-contrib, no toca la base del sistema) y `paru -Qua`/`yay -Qua`;
  cada «Revisar cada» 1 h · 6 h (de fábrica) · 1 día, y al tocar ↻. «Incluir AUR» (prendido).
- Dependencia nueva: `pacman-contrib`.
- Migración única: a las barras guardadas se les agrega `upd` antes de `ctl` (o de su isla
  compartida), como hizo el ✦.

## Velocidad de internet (`net`, para agregar)
- Isla con ↓/↑ en vivo; estilos «Bajada y subida» · «Solo bajada» · «Gráfico»; unidad MB/s ·
  Mbit/s. Panel: interfaz y red, dos gráficos del último minuto con actual y pico, «Hoy: … bajados
  · … subidos» (se cuenta desde la medianoche y se guarda en `~/.config/smooty`).
- Datos de `/proc/net/dev` (la interfaz por la que sale la ruta por defecto), una muestra por
  segundo solo mientras el módulo está en la barra o el panel abierto.

## Temporizador y Pomodoro (`tim`, para agregar)
- Isla: ícono quieto; corriendo, anillo de progreso con `mm:ss` (estilos «Anillo» · «Texto» ·
  «Píldora con barra»). Panel con pestañas Pomodoro (concentración 25, descanso 5, largo 15,
  ciclos 4; Iniciar/Pausar, Saltar, Reiniciar; la etapa siguiente queda en pausa) y Temporizador
  (1 · 5 · 10 · 15 · 30 min, mm:ss a mano, +, Iniciar/Pausar/Cancelar). Al terminar, aviso y la isla
  late (no con movimiento reducido). «No molestar durante la concentración» (prendido).
- Todo en la shell; el tiempo sobrevive a cerrar el panel (no a reiniciar la shell).

## Auriculares Bluetooth (en la isla `ctl`)
- Con auriculares conectados que informan batería: ícono y porcentaje junto al volumen; estilos
  «Ícono y porcentaje» · «Solo ícono» · «Ocultar». En el panel de control y en Ajustes → Bluetooth
  se ve la batería (izquierdo/derecho/estuche solo si el dispositivo lo informa). Aviso al 15 %.
- Datos del módulo Bluetooth de Quickshell (batería de BlueZ).
