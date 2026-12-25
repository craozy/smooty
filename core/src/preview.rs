//! Los colores de otros fondos, para verlos antes de elegir: no se aplican a nada.

use std::collections::VecDeque;
use std::panic::{self, AssertUnwindSafe};
use std::sync::mpsc::{Receiver, TryRecvError};

use crate::compositor::Env;
use crate::proto::{Event, PaletteRequest};
use crate::serve::{Answer, Seeds, answer_palette, image_seeds, seeds_key};
use crate::sys::cmd;
use crate::sys::wallpapers::Thumbs;

/// Pedidos para el trabajador de las vistas previas.
#[derive(Clone, Debug, PartialEq)]
pub enum PreviewMsg {
    /// La paleta de otro fondo; solo cuenta la última.
    Palette(PaletteRequest),
    /// Los colores de estas imágenes, de a una.
    Seeds(Vec<String>),
}

/// Las semillas de `path`, de `seeds` o de la imagen (de un fondo animado, su primer cuadro,
/// según `still`). Una que no se puede leer no tiene.
/// `None` si es un video sin primer cuadro: ese va con el color del pedido.
fn seeds_of(seeds: &mut Seeds, path: &str, still: Still) -> Option<Vec<(f64, f64)>> {
    let image = still(path)?;
    let key = seeds_key(&image);
    if let Some(found) = seeds.get(&key) {
        return Some(found.clone());
    }
    // Una imagen rota puede hacer entrar en pánico a quien la lee.
    let found = panic::catch_unwind(AssertUnwindSafe(|| image_seeds(&image)))
        .ok()
        .and_then(Result::ok)
        .unwrap_or_default();
    // Las rotas no se guardan: pueden estar a medio copiar.
    if !found.is_empty() {
        seeds.insert(key, found.clone());
    }
    Some(found)
}

/// Atiende los pedidos hasta que se suelta el `Sender`. Una vista previa pasa adelante de las
/// imágenes que faltan; lo que quede al soltarlo se descarta.
pub fn worker(env: Env, rx: Receiver<PreviewMsg>, emit: &dyn Fn(Event)) {
    let path = env.get("PATH").cloned();
    let thumbs = Thumbs::new(&env);
    run(
        rx,
        emit,
        &|seeds, request| {
            answer_palette(
                seeds,
                request,
                &|prog| cmd::which(prog, path.as_deref()),
                &thumbs,
            )
        },
        &|path| thumbs.still(path),
    );
}

type Job<'a> = &'a dyn Fn(&mut Seeds, PaletteRequest) -> Result<Answer, String>;
/// Lo que se mira de un fondo para sacarle los colores (ver `Thumbs::still`).
type Still<'a> = &'a dyn Fn(&str) -> Option<String>;

fn run(rx: Receiver<PreviewMsg>, emit: &dyn Fn(Event), job: Job, still: Still) {
    let mut seeds = Seeds::new();
    let mut wanted: Option<PaletteRequest> = None;
    let mut queue: VecDeque<String> = VecDeque::new();
    loop {
        let idle = wanted.is_none() && queue.is_empty();
        let msg = if idle {
            rx.recv().map_err(|_| TryRecvError::Disconnected)
        } else {
            rx.try_recv()
        };
        match msg {
            Ok(PreviewMsg::Palette(request)) => {
                wanted = Some(request);
                continue;
            }
            Ok(PreviewMsg::Seeds(paths)) => {
                queue = paths.into();
                continue;
            }
            Err(TryRecvError::Disconnected) => return,
            Err(TryRecvError::Empty) => {}
        }
        if let Some(request) = wanted.take() {
            let (path, seed) = (request.path.clone(), request.seed);
            // Se leen antes, así una imagen rota no llega a `job`.
            if let Some(path) = &path
                && seeds_of(&mut seeds, path, still).is_some_and(|found| found.is_empty())
            {
                emit(Event::ImageSeeds {
                    path: path.clone(),
                    seeds: Vec::new(),
                });
                continue;
            }
            if let Ok(answer) = job(&mut seeds, request) {
                emit(Event::Preview {
                    path,
                    seed,
                    seeds: answer.seeds,
                    dark: answer.pal.on_black().clone(),
                    colors: answer.pal.colors,
                });
            }
        } else if let Some(path) = queue.pop_front() {
            let seeds = seeds_of(&mut seeds, &path, still).unwrap_or_default();
            emit(Event::ImageSeeds { path, seeds });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    const SALAR: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../shell/assets/fondos/salar.jpg"
    );

    fn request(path: Option<&str>, seed: usize, dark: bool) -> PaletteRequest {
        PaletteRequest {
            path: path.map(String::from),
            hue: 302.0,
            chroma: 0.14,
            seed,
            style: "vibrante".into(),
            dark,
            engine: String::new(),
        }
    }

    /// Lo que contesta a `msgs`, que ya estaban todos en la cola, hasta `n` eventos.
    fn answers(msgs: Vec<PreviewMsg>, n: usize) -> Vec<Event> {
        let (tx, rx) = mpsc::channel();
        let (events, got) = mpsc::channel();
        for msg in msgs {
            tx.send(msg).unwrap();
        }
        let thread = thread::spawn(move || {
            worker(Env::new(), rx, &|e| {
                let _ = events.send(e);
            })
        });
        let out = (0..n)
            .map(|_| got.recv_timeout(Duration::from_secs(20)).unwrap())
            .collect();
        drop(tx);
        thread.join().unwrap();
        assert!(got.try_recv().is_err(), "contestó de más");
        out
    }

    #[test]
    fn seeds_of_an_animated_wallpaper_come_from_its_still() {
        let cian = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../shell/tests/fixtures/cian.png"
        );
        let mut seeds = Seeds::new();
        let still = |p: &str| (p == "/f/mar.mp4").then(|| cian.to_string());
        assert!(
            !seeds_of(&mut seeds, "/f/mar.mp4", &still)
                .unwrap()
                .is_empty()
        );
        // Sin primer cuadro, sin colores (ni rota).
        assert_eq!(seeds_of(&mut seeds, "/f/otro.webm", &|_| None), None);
    }

    #[test]
    fn preview_goes_first_and_only_the_last() {
        let got = answers(
            vec![
                PreviewMsg::Seeds(vec![SALAR.into(), "/no/existe.jpg".into()]),
                PreviewMsg::Palette(request(None, 0, true)),
                PreviewMsg::Palette(request(Some(SALAR), 1, false)),
            ],
            3,
        );
        let Event::Preview {
            path,
            seed,
            seeds,
            colors,
            dark,
        } = &got[0]
        else {
            panic!("esperaba la vista previa, llegó {:?}", got[0]);
        };
        assert_eq!((path.as_deref(), *seed), (Some(SALAR), 1));
        assert!(!seeds.is_empty());
        assert_ne!(colors, dark, "en claro, los de sobre negro son otros");
        assert_eq!(
            got[1],
            Event::ImageSeeds {
                path: SALAR.into(),
                seeds: seeds.clone()
            }
        );
        // Una que no se puede leer no corta a las demás.
        assert_eq!(
            got[2],
            Event::ImageSeeds {
                path: "/no/existe.jpg".into(),
                seeds: vec![]
            }
        );
    }

    #[test]
    fn preview_of_a_broken_image_says_so() {
        let got = answers(
            vec![PreviewMsg::Palette(request(
                Some("/no/existe.jpg"),
                0,
                true,
            ))],
            1,
        );
        assert_eq!(
            got,
            [Event::ImageSeeds {
                path: "/no/existe.jpg".into(),
                seeds: vec![]
            }]
        );
    }

    #[test]
    fn preview_of_a_video_without_a_first_frame_uses_the_theme() {
        // Sin HOME ni ffmpeg no hay primer cuadro: como la paleta, va el color del pedido.
        let got = answers(
            vec![PreviewMsg::Palette(request(Some("/f/mar.mp4"), 0, true))],
            1,
        );
        let Event::Preview { path, seeds, .. } = &got[0] else {
            panic!("{got:?}");
        };
        assert_eq!(path.as_deref(), Some("/f/mar.mp4"));
        assert_eq!(seeds, &[(302.0, 0.14)]);
    }

    #[test]
    fn dark_mode_uses_the_same_colors_on_black() {
        let got = answers(vec![PreviewMsg::Palette(request(None, 0, true))], 1);
        assert!(matches!(&got[0], Event::Preview { colors, dark, .. } if colors == dark));
    }
}
