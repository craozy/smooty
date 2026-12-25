//! A qué motor va cada pedido. Las tareas privadas (capturas, portapapeles y avisos, si su
//! privacidad está prendida) van solo al local, sin respaldo. En automático: lo rápido al
//! local y lo pesado (textos largos, explicaciones, imágenes) a la nube. Si el elegido no
//! contesta, contesta el otro.

use crate::ai::{Config, Engine, Motor, Prompt, Task};

/// Desde cuántos caracteres un pedido es largo.
pub const LONG: usize = 1500;

/// Desde cuántos caracteres un pedido de explicar o resumir ya es pesado.
pub const EXPLAIN_LONG: usize = 400;

/// Palabras que piden una explicación o un resumen.
const HEAVY_WORDS: [&str; 8] = [
    "explicá",
    "explicame",
    "explica",
    "resumí",
    "resumime",
    "resume",
    "explain",
    "summarize",
];

/// Si `task` no puede salir de la PC.
pub fn private(task: Task, cfg: &Config) -> bool {
    match task {
        Task::Captura => cfg.priv_captura,
        Task::Clip => cfg.priv_clip,
        Task::Avisos => cfg.priv_avisos,
        _ => false,
    }
}

/// Si el pedido es pesado: largo, o largo y pide explicar o resumir.
pub fn heavy(prompt: &Prompt) -> bool {
    let chars = prompt.chars();
    let last = prompt.last_user().to_lowercase();
    chars > LONG || (chars > EXPLAIN_LONG && HEAVY_WORDS.iter().any(|w| last.contains(w)))
}

/// Los motores a probar, en orden.
pub fn order(task: Task, cfg: &Config, prompt: &Prompt) -> Vec<Engine> {
    if private(task, cfg) {
        return vec![Engine::Local];
    }
    let first = match cfg.motor {
        Motor::Local => Engine::Local,
        Motor::Nube => Engine::Nube,
        Motor::Auto => match task {
            Task::Cmd | Task::Paleta => Engine::Local,
            // Para ver una imagen hace falta un modelo con visión.
            _ if prompt.has_image() => Engine::Nube,
            Task::Captura => Engine::Nube,
            _ if heavy(prompt) => Engine::Nube,
            _ => Engine::Local,
        },
    };
    vec![first, first.other()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::{Role, Turn};

    fn prompt(text: &str) -> Prompt {
        Prompt::text("", text)
    }

    fn with_image(text: &str) -> Prompt {
        Prompt {
            turns: vec![Turn {
                role: Role::User,
                text: text.into(),
                image: Some("QUJD".into()),
            }],
            ..Prompt::default()
        }
    }

    const LOCAL_FIRST: [Engine; 2] = [Engine::Local, Engine::Nube];
    const CLOUD_FIRST: [Engine; 2] = [Engine::Nube, Engine::Local];

    #[test]
    fn auto_sends_short_and_quick_to_local_and_heavy_to_the_cloud() {
        let cfg = Config::default();
        assert_eq!(order(Task::Chat, &cfg, &prompt("hola")), LOCAL_FIRST);
        let long = "a".repeat(LONG + 1);
        assert_eq!(order(Task::Chat, &cfg, &prompt(&long)), CLOUD_FIRST);
        let explain = format!("Explicame esto: {}", "b".repeat(EXPLAIN_LONG));
        assert_eq!(order(Task::Chat, &cfg, &prompt(&explain)), CLOUD_FIRST);
        // Corto, aunque pida explicar, va al local.
        assert_eq!(
            order(Task::Chat, &cfg, &prompt("explicá qué es DNS")),
            LOCAL_FIRST
        );
        for task in [Task::Cmd, Task::Paleta] {
            assert_eq!(order(task, &cfg, &prompt(&long)), LOCAL_FIRST);
        }
        assert_eq!(
            order(Task::Chat, &cfg, &with_image("¿qué es?")),
            CLOUD_FIRST
        );
    }

    #[test]
    fn private_tasks_never_reach_the_cloud() {
        // De fábrica las tres son privadas: solo local, aunque se elija la nube y el
        // pedido sea largo o tenga una imagen.
        let cfg = Config {
            motor: Motor::Nube,
            ..Config::default()
        };
        let long = "a".repeat(LONG * 2);
        for task in [Task::Captura, Task::Clip, Task::Avisos] {
            assert_eq!(order(task, &cfg, &prompt(&long)), [Engine::Local]);
            assert_eq!(order(task, &cfg, &with_image("x")), [Engine::Local]);
        }
        // Con la privacidad apagada siguen las reglas de siempre.
        let open = Config {
            priv_captura: false,
            priv_clip: false,
            priv_avisos: false,
            ..Config::default()
        };
        assert_eq!(order(Task::Captura, &open, &with_image("x")), CLOUD_FIRST);
        assert_eq!(order(Task::Clip, &open, &prompt("hola")), LOCAL_FIRST);
        assert_eq!(order(Task::Avisos, &open, &prompt(&long)), CLOUD_FIRST);
    }

    #[test]
    fn chosen_motor_goes_first_and_the_other_backs_it() {
        let local = Config {
            motor: Motor::Local,
            ..Config::default()
        };
        let cloud = Config {
            motor: Motor::Nube,
            ..Config::default()
        };
        let long = "a".repeat(LONG + 1);
        assert_eq!(order(Task::Chat, &local, &prompt(&long)), LOCAL_FIRST);
        assert_eq!(order(Task::Cmd, &cloud, &prompt("hola")), CLOUD_FIRST);
    }
}
