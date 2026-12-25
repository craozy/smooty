# Rotación automática de fondos

Aprobado por la persona sobre el prototipo (`docs/prototipo/smooty.html`, artefacto
1798159461-8c1b; copia que abre en el grupo: 1798159510-46da). El prototipo es la referencia de
aspecto, textos y movimiento (salvo la velocidad: en el prototipo un minuto dura un segundo).

## Qué se ve

- Ajustes → Apariencia → Fondo, pestaña "Mis fondos", debajo de las miniaturas, el grupo
  **"Rotación automática"**: interruptor "Cambiar el fondo solo" (ícono `autorenew`, de fábrica
  apagado); "Cada" 15 min · 30 min · 1 h · 3 h · Una vez por día (de fábrica 1 h); "Orden" Al
  azar · En orden (con su descripción: "No repite ninguno hasta mostrarlos todos" / "Como están
  en la carpeta"); "Cambiar ahora" con "Siguiente". Con el interruptor apagado, las otras filas
  atenuadas y deshabilitadas.
- Líneas tenues debajo: el estado ("Próximo cambio en 42 min", "en 2 h 10 min", "mañana a las
  9:00", "Apagada.", "Toca cambiar: cambia apenas desbloquees.") y de dónde salen los fondos
  ("Usa los N fondos de tu carpeta. Los que bajes de Wallhaven se suman solos. Mientras la
  pantalla está bloqueada no cambia, y elegir uno a mano reinicia la cuenta.").
- Un botón chico en el encabezado del grupo Fondo ("Rotación" apagada / "Cada 15 min" prendida)
  para prenderla o apagarla, también en la pestaña Web; y el mismo en el Selector de Súper +
  Mayús + W.
- Cada cambio usa el círculo desde el centro de la pantalla y los colores siguen al fondo nuevo;
  con movimiento reducido, instantáneo.
- Búsqueda: "Rotación de fondos" y "Cambiar el fondo solo" llevan al grupo.

## Reglas

- Usa los fondos de la carpeta de fondos (incluidos los bajados de la web); no una imagen propia
  suelta fuera de la carpeta.
- Al azar: mazo mezclado, sin repetir hasta mostrar todos, nunca el actual; uno elegido a mano
  sale del mazo. En orden: el siguiente de la lista de la carpeta, dando la vuelta.
- Con la pantalla bloqueada no cambia; si se cumplió el plazo, cambia apenas se desbloquea.
- Elegir un fondo a mano (miniatura, Selector, web), tocar "Siguiente" o cambiar "Cada" reinicia
  la cuenta. "Una vez por día" = 24 h desde el último cambio.
- La hora del último cambio se guarda (config), así al prender la PC no cambia de golpe ni pierde
  la cuenta; si al arrancar ya pasó el plazo, cambia una vez.
- Config: `rotar` `si|no` (de fábrica `no`), `cada` `15|30|60|180|dia` (de fábrica `60`), `orden`
  `azar|orden` (de fábrica `azar`), y la hora del último cambio. Restablecer la apaga.
- Con menos de dos fondos en la carpeta no hace nada (y lo dice en la línea de estado).
