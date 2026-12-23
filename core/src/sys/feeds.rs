//! Fuentes que corren solo mientras la shell las mira.

use std::collections::HashMap;
use std::panic::{self, AssertUnwindSafe};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::{Emit, Source};
use crate::proto::Event;

/// Cuánto se espera, en total, a que las fuentes se cierren.
const STOP_WAIT: Duration = Duration::from_secs(1);

/// Una fuente corriendo en su hilo.
struct Feed {
    stop: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

/// Las fuentes que están corriendo.
pub struct Feeds {
    emit: Emit,
    lookup: fn(&str) -> Option<Source>,
    running: HashMap<String, Feed>,
    /// Hilos de fuentes paradas que pueden no haber terminado.
    stopping: Vec<JoinHandle<()>>,
}

impl Feeds {
    pub fn new(emit: Emit) -> Feeds {
        Feeds::with_lookup(emit, super::source)
    }

    /// Como `new`, pero busca las fuentes con `lookup`.
    pub fn with_lookup(emit: Emit, lookup: fn(&str) -> Option<Source>) -> Feeds {
        Feeds {
            emit,
            lookup,
            running: HashMap::new(),
            stopping: Vec::new(),
        }
    }

    /// Arranca (`on`) o para la fuente `name`.
    pub fn set(&mut self, name: &str, on: bool) {
        if !on {
            if let Some(feed) = self.running.remove(name) {
                feed.stop.store(true, Ordering::Relaxed);
                self.stopping.retain(|thread| !thread.is_finished());
                self.stopping.push(feed.thread);
            }
            return;
        }
        // Una fuente que ya terminó (por un pánico, por ejemplo) se puede volver a arrancar.
        if self
            .running
            .get(name)
            .is_some_and(|feed| !feed.thread.is_finished())
        {
            return;
        }
        let Some(source) = (self.lookup)(name) else {
            (self.emit)(Event::Error {
                msg: format!("no conozco la fuente {name}"),
            });
            return;
        };
        let stop = Arc::new(AtomicBool::new(false));
        let thread = {
            let (name, stop, emit) = (name.to_string(), stop.clone(), self.emit.clone());
            thread::spawn(move || run(&name, source, &stop, &emit))
        };
        self.running.insert(name.to_string(), Feed { stop, thread });
    }

    /// Para todas las fuentes y espera hasta `STOP_WAIT` a que sus hilos terminen,
    /// para que no queden programas hijos sueltos. A las que no lleguen se las abandona.
    pub fn stop_all(&mut self) {
        for (_, feed) in self.running.drain() {
            feed.stop.store(true, Ordering::Relaxed);
            self.stopping.push(feed.thread);
        }
        let limit = Instant::now() + STOP_WAIT;
        while !self.stopping.is_empty() && Instant::now() < limit {
            let (done, pending): (Vec<_>, Vec<_>) =
                self.stopping.drain(..).partition(JoinHandle::is_finished);
            for thread in done {
                // Los pánicos ya los atrapa `run`.
                let _ = thread.join();
            }
            self.stopping = pending;
            thread::sleep(Duration::from_millis(5));
        }
        self.stopping.clear();
    }
}

impl Drop for Feeds {
    fn drop(&mut self) {
        self.stop_all();
    }
}

/// Corre una fuente; si entra en pánico, avisa con un `Error` que la nombra.
fn run(name: &str, source: Source, stop: &AtomicBool, emit: &Emit) {
    let Err(payload) = panic::catch_unwind(AssertUnwindSafe(|| source(stop, &**emit))) else {
        return;
    };
    let text = payload
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("error desconocido");
    emit(Event::Error {
        msg: format!("falló la fuente {name}: {text}"),
    });
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;
    use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
    use std::time::{Duration, Instant};

    use super::*;

    /// Cuántas veces arrancó `counted`.
    static STARTS: AtomicUsize = AtomicUsize::new(0);

    /// Emite `tic` cada 20 ms hasta que se levanta `stop`.
    fn tick(stop: &AtomicBool, emit: &dyn Fn(Event)) {
        while !stop.load(Ordering::Relaxed) {
            emit(Event::Error { msg: "tic".into() });
            thread::sleep(Duration::from_millis(20));
        }
    }

    /// Como `tick`, contando los arranques.
    fn counted(stop: &AtomicBool, emit: &dyn Fn(Event)) {
        STARTS.fetch_add(1, Ordering::SeqCst);
        tick(stop, emit);
    }

    fn broken(_stop: &AtomicBool, _emit: &dyn Fn(Event)) {
        panic!("se rompió la fuente");
    }

    /// Cuáles de las fuentes `slow` terminaron de cerrarse.
    static CLOSED: [AtomicBool; 2] = [AtomicBool::new(false), AtomicBool::new(false)];

    /// Tarda 100 ms en cerrarse, como una que tiene que matar un programa hijo.
    fn slow<const N: usize>(stop: &AtomicBool, emit: &dyn Fn(Event)) {
        tick(stop, emit);
        thread::sleep(Duration::from_millis(100));
        CLOSED[N].store(true, Ordering::SeqCst);
    }

    /// No mira `stop`.
    fn stuck(_stop: &AtomicBool, emit: &dyn Fn(Event)) {
        emit(Event::Error { msg: "tic".into() });
        thread::sleep(Duration::from_secs(5));
    }

    fn lookup(name: &str) -> Option<Source> {
        match name {
            "x" | "y" => Some(tick),
            "contada" => Some(counted),
            "rota" => Some(broken),
            "lenta" => Some(slow::<0>),
            "lenta parada" => Some(slow::<1>),
            "trabada" => Some(stuck),
            _ => None,
        }
    }

    /// Unas fuentes de prueba y los mensajes de los errores que emiten.
    fn feeds() -> (Feeds, Receiver<String>) {
        let (tx, rx) = mpsc::channel();
        let emit: Emit = Arc::new(move |event| {
            if let Event::Error { msg } = event {
                let _ = tx.send(msg);
            }
        });
        (Feeds::with_lookup(emit, lookup), rx)
    }

    const SOON: Duration = Duration::from_secs(1);

    #[test]
    fn set_starts_once() {
        let (mut feeds, rx) = feeds();
        feeds.set("contada", true);
        feeds.set("contada", true);
        assert_eq!(rx.recv_timeout(SOON).unwrap(), "tic");
        thread::sleep(Duration::from_millis(100));
        assert_eq!(STARTS.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn unset_stops() {
        let (mut feeds, rx) = feeds();
        feeds.set("x", true);
        rx.recv_timeout(SOON).unwrap();
        feeds.set("x", false);
        thread::sleep(Duration::from_millis(100));
        while rx.try_recv().is_ok() {}
        assert_eq!(
            rx.recv_timeout(Duration::from_millis(300)),
            Err(RecvTimeoutError::Timeout)
        );
    }

    #[test]
    fn unknown_source_reports() {
        let (mut feeds, rx) = feeds();
        feeds.set("nada", true);
        assert_eq!(rx.recv_timeout(SOON).unwrap(), "no conozco la fuente nada");
    }

    #[test]
    fn drop_stops_all() {
        let (mut feeds, rx) = feeds();
        feeds.set("x", true);
        feeds.set("y", true);
        rx.recv_timeout(SOON).unwrap();
        drop(feeds);
        // Cuando terminan todos los hilos, nadie más retiene la salida.
        let limit = Instant::now() + SOON;
        loop {
            match rx.recv_timeout(Duration::from_millis(100)) {
                Err(RecvTimeoutError::Disconnected) => break,
                _ => assert!(Instant::now() < limit, "alguna fuente sigue corriendo"),
            }
        }
    }

    #[test]
    fn drop_waits_for_sources_to_close() {
        let (mut feeds, rx) = feeds();
        feeds.set("lenta", true);
        rx.recv_timeout(SOON).unwrap();
        drop(feeds);
        assert!(CLOSED[0].load(Ordering::SeqCst));
    }

    #[test]
    fn drop_waits_for_unwatched_sources_too() {
        let (mut feeds, rx) = feeds();
        feeds.set("lenta parada", true);
        rx.recv_timeout(SOON).unwrap();
        let before = Instant::now();
        feeds.set("lenta parada", false);
        assert!(before.elapsed() < Duration::from_millis(50), "set esperó");
        drop(feeds);
        assert!(CLOSED[1].load(Ordering::SeqCst));
    }

    #[test]
    fn drop_gives_up_on_a_stuck_source() {
        let (mut feeds, rx) = feeds();
        feeds.set("trabada", true);
        rx.recv_timeout(SOON).unwrap();
        let before = Instant::now();
        drop(feeds);
        assert!(before.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn panic_reports_and_can_be_watched_again() {
        let (mut feeds, rx) = feeds();
        for _ in 0..2 {
            feeds.set("rota", true);
            let msg = rx.recv_timeout(SOON).expect("no avisó del pánico");
            assert!(
                msg.contains("rota") && msg.contains("se rompió la fuente"),
                "{msg}"
            );
            // El hilo termina enseguida después de avisar.
            let limit = Instant::now() + SOON;
            while !feeds.running["rota"].thread.is_finished() {
                assert!(Instant::now() < limit, "el hilo no terminó");
                thread::sleep(Duration::from_millis(5));
            }
        }
    }
}
