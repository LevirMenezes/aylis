//! A entrada e o arrasto da janela com dezenas de vídeos ao vivo e a thread da tela ocupada (a
//! cena de `busy/mod.rs`: 81 câmeras nas resoluções de uma grade 9×9 real, 15 quadros por segundo
//! cada, e a pintura da grade gastando 18 ms na thread da tela). Com o mouse de verdade
//! (`SendInput`):
//!
//! - o apertar e o soltar chegam ao form em menos de 300 ms. Antes, o acorde de cada quadro de
//!   vídeo era um `PostMessage`, que o Windows entrega antes do mouse: nenhum clique chegava em
//!   10 s;
//! - a janela de barra própria (`TitleBar`) anda com o arrasto: o `StartDrag` sai no próprio
//!   apertar, com o botão ainda apertado (antes, só com a fila vazia, e o botão já estava solto);
//! - um `show` dá janela e um `close` a tira da tela em menos de 2 s (o `busy_windows` confere
//!   isso sem mouse, no `test-all`).
//!
//! Mexe no mouse (o cursor volta ao lugar), por isso só roda com a feature `real-input` (fora do
//! `test-all`; é do "Antes do commit" quando se mexe no laço). Pula se a janela não ficar em
//! primeiro plano sob o cursor (outra janela por cima, sessão sem área de trabalho), para não
//! clicar em outro programa.
//!
//! ```text
//! cargo test --release -p aylis-media --features real-input --test busy_ui_thread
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

    use aylis_core::{ComponentId, Poster, Ui};
    use windows::Win32::Foundation::{HWND, POINT};
    use windows::Win32::Graphics::Gdi::ClientToScreen;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_MOUSE, MOUSE_EVENT_FLAGS, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEINPUT, SendInput,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GA_ROOT, GetAncestor, GetCursorPos, GetForegroundWindow, SetCursorPos, SetForegroundWindow, WindowFromPoint};

    use crate::busy::{self, find, rect, wait_until};

    const TITLE: &str = "aylis — tela ocupada";
    const SECOND: &str = "aylis — tela ocupada, a segunda janela";
    const CLICKS: usize = 4;
    const CLICK_LIMIT_MS: f64 = 300.0;
    const WINDOW_LIMIT_MS: f64 = 2000.0;

    #[derive(Default)]
    struct Seen {
        down: Option<Instant>,
        up: Option<Instant>,
    }

    /// O que a rodada mediu, ou por que pulou.
    enum Outcome {
        Measured { downs: Vec<f64>, ups: Vec<f64>, shown: Option<f64>, moved: bool, gone: Option<f64> },
        Skipped(String),
    }

    fn mouse(flags: MOUSE_EVENT_FLAGS) {
        let input = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: flags, ..Default::default() } } };
        // SAFETY: um único `INPUT` válido, com o tamanho dele.
        unsafe { SendInput(&[input], std::mem::size_of::<INPUT>() as i32) };
    }

    /// A janela está em primeiro plano e é ela que está sob `at`.
    fn ours_under(hwnd: HWND, at: POINT) -> bool {
        // SAFETY: só consultas sobre janelas.
        unsafe { GetForegroundWindow() == hwnd && GetAncestor(WindowFromPoint(at), GA_ROOT) == hwnd }
    }

    fn rounds(hwnd: HWND, seen: &Mutex<Seen>, poster: &Poster, second: ComponentId) -> Outcome {
        // SAFETY: a janela é do próprio teste.
        let _ = unsafe { SetForegroundWindow(hwnd) };
        // Os vídeos já andando há um tempo.
        std::thread::sleep(Duration::from_secs(3));
        let mut at = POINT { x: 60, y: 30 };
        // SAFETY: converte um ponto da área cliente da janela do teste.
        let _ = unsafe { ClientToScreen(hwnd, &mut at) };
        let (mut downs, mut ups) = (Vec::new(), Vec::new());
        for _ in 0..CLICKS {
            *seen.lock().unwrap() = Seen::default();
            // SAFETY: põe o cursor sobre a faixa livre da janela do teste.
            let _ = unsafe { SetCursorPos(at.x, at.y) };
            std::thread::sleep(Duration::from_millis(50));
            if !ours_under(hwnd, at) {
                return Outcome::Skipped("a janela do teste não ficou em primeiro plano sob o cursor".into());
            }
            mouse(MOUSEEVENTF_LEFTDOWN);
            downs.push(wait_until(Duration::from_secs(10), || seen.lock().unwrap().down.is_some()).unwrap_or(f64::INFINITY));
            std::thread::sleep(Duration::from_millis(100));
            mouse(MOUSEEVENTF_LEFTUP);
            ups.push(wait_until(Duration::from_secs(10), || seen.lock().unwrap().up.is_some()).unwrap_or(f64::INFINITY));
            std::thread::sleep(Duration::from_millis(200));
        }
        // A segunda janela: aparece, anda pela barra de título e some.
        poster.post(move |ui| {
            let _ = ui.show(second);
        });
        let shown = wait_until(Duration::from_secs(10), || find(SECOND, true).is_some());
        let mut moved = false;
        if let Some(h) = find(SECOND, true) {
            std::thread::sleep(Duration::from_millis(300));
            // SAFETY: a janela é do próprio teste.
            let _ = unsafe { SetForegroundWindow(h) };
            std::thread::sleep(Duration::from_millis(300));
            let before = rect(h);
            // Na barra de título própria, longe dos botões.
            let start = POINT { x: before.left + 120, y: before.top + 16 };
            // SAFETY: o cursor sobre a barra de título da segunda janela.
            let _ = unsafe { SetCursorPos(start.x, start.y) };
            std::thread::sleep(Duration::from_millis(50));
            if !ours_under(h, start) {
                return Outcome::Skipped("a segunda janela não ficou em primeiro plano sob o cursor".into());
            }
            mouse(MOUSEEVENTF_LEFTDOWN);
            for step in 1..=20 {
                std::thread::sleep(Duration::from_millis(15));
                // SAFETY: arrasta o cursor (o botão continua apertado).
                let _ = unsafe { SetCursorPos(start.x + step * 6, start.y + step * 3) };
            }
            std::thread::sleep(Duration::from_millis(100));
            mouse(MOUSEEVENTF_LEFTUP);
            moved = wait_until(Duration::from_secs(2), || rect(h).left != before.left).is_some();
        }
        poster.post(move |ui| {
            ui.close(second);
        });
        let gone = wait_until(Duration::from_secs(10), || find(SECOND, true).is_none());
        Outcome::Measured { downs, ups, shown, moved, gone }
    }

    pub fn run() {
        let mut ui = Ui::new();
        let scene = busy::scene(&mut ui, TITLE, SECOND);
        let (form, second, stop) = (scene.form, scene.second, scene.stop.clone());
        let seen: Arc<Mutex<Seen>> = Arc::default();
        let s = seen.clone();
        ui.on(form, "on_pointer_down", move |_, _, _| s.lock().unwrap().down = Some(Instant::now()));
        let s = seen.clone();
        ui.on(form, "on_pointer_up", move |_, _, _| s.lock().unwrap().up = Some(Instant::now()));

        let outcome: Arc<Mutex<Option<Outcome>>> = Arc::default();
        let (out, poster, s, stop_all) = (outcome.clone(), ui.poster(), seen.clone(), stop.clone());
        std::thread::spawn(move || {
            let hwnd = wait_until(Duration::from_secs(30), || find(TITLE, false).is_some()).and_then(|_| find(TITLE, false));
            let mut back = POINT::default();
            // SAFETY: só lê a posição do cursor.
            let _ = unsafe { GetCursorPos(&mut back) };
            let result = match hwnd {
                Some(hwnd) => rounds(hwnd, &s, &poster, second),
                None => Outcome::Skipped("a janela do teste não apareceu".into()),
            };
            // SAFETY: devolve o cursor aonde estava.
            let _ = unsafe { SetCursorPos(back.x, back.y) };
            *out.lock().unwrap() = Some(result);
            stop_all.store(true, Ordering::Relaxed);
            poster.post(|ui| ui.request_close());
        });

        aylis_platform_winit::run(ui, form).expect("o laço da janela");
        stop.store(true, Ordering::Relaxed);
        match outcome.lock().unwrap().take() {
            Some(Outcome::Measured { downs, ups, shown, moved, gone }) => {
                let worst = downs.iter().chain(&ups).copied().fold(0.0, f64::max);
                println!("busy_ui_thread: apertar {downs:.1?} ms, soltar {ups:.1?} ms; a segunda janela apareceu em {shown:.1?} ms, sumiu em {gone:.1?} ms, andou: {moved}");
                assert!(worst < CLICK_LIMIT_MS, "o clique levou {worst:.1} ms com a tela ocupada (limite {CLICK_LIMIT_MS} ms): apertar {downs:.1?}, soltar {ups:.1?}");
                assert!(shown.is_some_and(|ms| ms < WINDOW_LIMIT_MS), "a janela do show não apareceu em {WINDOW_LIMIT_MS} ms: {shown:?}");
                assert!(gone.is_some_and(|ms| ms < WINDOW_LIMIT_MS), "a janela do close não sumiu em {WINDOW_LIMIT_MS} ms: {gone:?}");
                assert!(moved, "a janela da barra própria não andou com o arrasto");
            }
            Some(Outcome::Skipped(why)) => println!("busy_ui_thread: pulou ({why})"),
            None => panic!("o laço acabou antes dos cliques"),
        }
    }
}
