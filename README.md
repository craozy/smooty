# Smooty

Una shell de escritorio para Wayland: un núcleo en Rust (`core/`) y una interfaz en Quickshell/QML (`shell/`). Pensada para Hyprland, Niri, Sway y Mango.

## Estado

En desarrollo (etapa 1, la base). Por ahora están el modelo común del núcleo y la detección del compositor. La shell todavía no existe.

El diseño está en `docs/superpowers/specs/` y la referencia visual en `docs/prototipo/smooty.html`.

## Tests

Hace falta Rust estable 1.85 o más nuevo.

```sh
cd core && cargo test
```

## Licencia

MIT. Ver `LICENSE`.
