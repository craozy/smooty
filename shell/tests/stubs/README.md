# Quickshell de mentira, solo para tests

Qt compila todos los singletons de una carpeta al importarla, así que sin estos
stubs no se puede importar `shell/core` en una máquina sin Quickshell.
Nunca tienen que quedar en una ruta que la shell real use.
