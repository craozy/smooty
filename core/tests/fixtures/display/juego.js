.pragma library

// Lo que emite smooty-core al pedir "Pantalla completa" y conservarlo, con un compositor
// que informa la VRR activa y la da apagada (no hay una ventana en pantalla completa).
// Lo verifica core/tests/display.rs (juego_through_serve_matches_shell_fixture) y lo usa
// shell/tests/tst_pantalla.qml.

var REQUEST = {"cmd":"set_display","output":"DP-1","mode":{"width":2560,"height":1440,"hz":143.998,"scale":1.25,"transform":90,"vrr":"juego"}};

// La respuesta a `display_query`, la de REQUEST (pendiente) y la de `confirm_display`.
var EVENTS = [
    {"ev":"display","outputs":[{"name":"DP-1","desc":"Dell Inc. DELL U2723QE","modes":[{"width":2560,"height":1440,"hz":143.998},{"width":2560,"height":1440,"hz":60.0},{"width":1920,"height":1080,"hz":60.0}],"mode":{"width":2560,"height":1440,"hz":143.998},"scale":1.25,"transform":90,"vrr":"no","x":1920,"y":0}],"pending":"","confirmed":[]},
    {"ev":"display","outputs":[{"name":"DP-1","desc":"Dell Inc. DELL U2723QE","modes":[{"width":2560,"height":1440,"hz":143.998},{"width":2560,"height":1440,"hz":60.0},{"width":1920,"height":1080,"hz":60.0}],"mode":{"width":2560,"height":1440,"hz":143.998},"scale":1.25,"transform":90,"vrr":"juego","x":1920,"y":0}],"pending":"DP-1","confirmed":[]},
    {"ev":"display","outputs":[{"name":"DP-1","desc":"Dell Inc. DELL U2723QE","modes":[{"width":2560,"height":1440,"hz":143.998},{"width":2560,"height":1440,"hz":60.0},{"width":1920,"height":1080,"hz":60.0}],"mode":{"width":2560,"height":1440,"hz":143.998},"scale":1.25,"transform":90,"vrr":"juego","x":1920,"y":0}],"pending":"","confirmed":["DP-1"]}
];

// Después de reiniciar el núcleo (cada inicio de sesión), con "juego" guardado en
// `pantallas` de config.json y el compositor dándola apagada: la respuesta a
// `display_query` y el pedido de la shell al cambiar la escala a 1,5.
var RESTARTED = {"ev":"display","outputs":[{"name":"DP-1","desc":"Dell Inc. DELL U2723QE","modes":[{"width":2560,"height":1440,"hz":143.998},{"width":2560,"height":1440,"hz":60.0},{"width":1920,"height":1080,"hz":60.0}],"mode":{"width":2560,"height":1440,"hz":143.998},"scale":1.25,"transform":90,"vrr":"juego","x":1920,"y":0}],"pending":"","confirmed":[]};

var SCALE_REQUEST = {"cmd":"set_display","output":"DP-1","mode":{"width":2560,"height":1440,"hz":143.998,"scale":1.5,"transform":90,"vrr":"juego"}};
