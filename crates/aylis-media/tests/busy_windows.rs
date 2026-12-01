//! As janelas, os timers e os vídeos com dezenas de vídeos ao vivo e a thread da tela ocupada
//! (a cena de `busy/mod.rs`: 81 câmeras nas resoluções de uma grade 9×9 real, 15 quadros por
//! segundo cada, e a pintura da grade gastando 18 ms na thread da tela). Sem mouse nem teclado,
//! por isso roda no `test-all` (abre duas janelas na tela por alguns segundos):
//!
//! - `show` dá janela, e `close` a tira da tela, em menos de 2 s, três vezes;
//! - os pedidos à janela (`Maximize`, `Restore`) valem em menos de 2 s;
//! - um `set_timeout` de 50 ms roda em menos de 1 s;
//! - os vídeos continuam andando (a grade é pintada pelo menos 10 vezes por segundo).
//!
//! No código de 01/12 antes da correção, cada quadro de vídeo virava um `PostMessage`, as
//! janelas, os pedidos a elas e os timers só andavam com a fila do Windows vazia, e ela não
//! esvaziava: a janela do `show` não aparecia em 10 s.
//!
//! ```text
//! cargo test --release -p aylis-media --test busy_windows
//! ```

#[cfg(windows)]
mod busy;

fn main() {
    #[cfg(windows)]
    windows_main::run();
}

#[cfg(windows)]
mod windows_main {
    use std::sync::atomic::Ordering;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use aylis_core::{Ui, WindowCommand};

    use crate::busy::{self, find, maximized, wait_until};

    const TITLE: &str = "aylis — janelas com a tela ocupada";
    const SECOND: &str = "aylis — janelas com a tela ocupada, a segunda";
    const ROUNDS: usize = 3;
    const WINDOW_LIMIT: Duration = Duration::from_secs(2);
    const TIMER_LIMIT: Duration = Duration::from_secs(1);
    /// O mínimo de pinturas da grade por segundo (os vídeos andando).
    const MIN_PAINTS_PER_S: f64 = 10.0;

    #[derive(Default, Debug)]
    struct Measured {
        shown: Vec<Option<f64>>,
        gone: Vec<Option<f64>>,
        maximized: Option<f64>,
        restored: Option<f64>,
        timer: Option<f64>,
        paints_per_s: f64,
    }

    pub fn run() {
        let mut ui = Ui::new();
        let scene = busy::scene(&mut ui, TITLE, SECOND);
        let (form, second, paints, stop) = (scene.form, scene.second, scene.paints.clone(), scene.stop.clone());
        let result: Arc<Mutex<Option<Measured>>> = Arc::default();
        let (out, poster) = (result.clone(), ui.poster());
        std::thread::spawn(move || {
            let mut m = Measured::default();
            if wait_until(Duration::from_secs(30), || find(TITLE, true).is_some()).is_none() {
                *out.lock().unwrap() = Some(m);
                poster.post(|ui| ui.request_close());
                return;
            }
            // Os vídeos andando há um tempo, e a pintura medida por 3 s.
            std::thread::sleep(Duration::from_secs(2));
            let (p0, t0) = (paints.load(Ordering::Relaxed), Instant::now());
            std::thread::sleep(Duration::from_secs(3));
            m.paints_per_s = (paints.load(Ordering::Relaxed) - p0) as f64 / t0.elapsed().as_secs_f64();
            for _ in 0..ROUNDS {
                poster.post(move |ui| {
                    let _ = ui.show(second);
                });
                let shown = wait_until(WINDOW_LIMIT * 5, || find(SECOND, true).is_some());
                m.shown.push(shown);
                if shown.is_some() && m.maximized.is_none() {
                    let h = find(SECOND, true).unwrap();
                    poster.post(move |ui| ui.window_command(second, WindowCommand::Maximize));
                    m.maximized = wait_until(WINDOW_LIMIT * 5, || maximized(h));
                    poster.post(move |ui| ui.window_command(second, WindowCommand::Restore));
                    m.restored = wait_until(WINDOW_LIMIT * 5, || !maximized(h));
                }
                std::thread::sleep(Duration::from_millis(200));
                poster.post(move |ui| {
                    ui.close(second);
                });
                m.gone.push(wait_until(WINDOW_LIMIT * 5, || find(SECOND, true).is_none()));
                std::thread::sleep(Duration::from_millis(200));
            }
            // Um timer pedido de outra thread (o `post` chega, e o timer tem de vencer).
            let fired: Arc<Mutex<Option<Instant>>> = Arc::default();
            let (f, t) = (fired.clone(), Instant::now());
            poster.post(move |ui| {
                ui.set_timeout(50, move |_| *f.lock().unwrap() = Some(Instant::now()));
            });
            m.timer = wait_until(TIMER_LIMIT * 5, || fired.lock().unwrap().is_some()).map(|_| t.elapsed().as_secs_f64() * 1000.0);
            *out.lock().unwrap() = Some(m);
            poster.post(|ui| ui.request_close());
        });
        aylis_platform_winit::run(ui, form).expect("o laço da janela");
        stop.store(true, Ordering::Relaxed);
        let m = result.lock().unwrap().take().expect("o laço acabou antes das medidas");
        println!("busy_windows: {m:?}");
        let limit = WINDOW_LIMIT.as_secs_f64() * 1000.0;
        assert!(!m.shown.is_empty(), "a janela principal não apareceu");
        assert!(m.shown.iter().all(|s| s.is_some_and(|ms| ms < limit)), "a janela do show não apareceu em {limit} ms: {:?}", m.shown);
        assert!(m.gone.iter().all(|s| s.is_some_and(|ms| ms < limit)), "a janela do close não sumiu em {limit} ms: {:?}", m.gone);
        assert!(m.maximized.is_some_and(|ms| ms < limit), "o Maximize não valeu em {limit} ms: {:?}", m.maximized);
        assert!(m.restored.is_some_and(|ms| ms < limit), "o Restore não valeu em {limit} ms: {:?}", m.restored);
        assert!(m.timer.is_some_and(|ms| ms < TIMER_LIMIT.as_secs_f64() * 1000.0), "o timer de 50 ms não venceu em 1 s: {:?}", m.timer);
        assert!(m.paints_per_s >= MIN_PAINTS_PER_S, "os vídeos pararam: {:.1} pinturas por segundo", m.paints_per_s);
    }
}
