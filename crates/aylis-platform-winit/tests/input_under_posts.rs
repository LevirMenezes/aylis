//! A entrada passa na frente do trabalho de outras threads: 81 threads chamam `post` sem parar
//! (como dezenas de vídeos ao vivo), e o soltar do mouse, mandado com o `SendInput`, chega ao
//! `on_pointer_up` do form em menos de 100 ms. Antes, cada `post` virava uma mensagem postada,
//! que no Windows passa à frente do mouse e do teclado: o soltar chegava segundos depois.
//!
//! Usa o mouse de verdade (o cursor volta ao lugar) e uma janela real, por isso fica fora da
//! bateria do `test-all`. Pula se a janela não ficar em primeiro plano sob o cursor (outra
//! janela por cima, sessão sem área de trabalho), para não clicar em outro programa.
//!
//! ```text
//! cargo test -p aylis-platform-winit --features cpu --test input_under_posts
//! ```

fn main() {
    #[cfg(windows)]
    windows_main::run();
}

#[cfg(windows)]
mod windows_main {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use aylis_controls::{Form, Rectangle};
    use aylis_core::{Color, Ui};
    use windows::Win32::Foundation::{HWND, POINT};
    use windows::Win32::Graphics::Gdi::ClientToScreen;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_MOUSE, MOUSE_EVENT_FLAGS, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEINPUT, SendInput,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, GA_ROOT, GetAncestor, GetCursorPos, GetForegroundWindow, SetCursorPos, SetForegroundWindow, WindowFromPoint,
    };
    use windows::core::PCWSTR;

    const TITLE: &str = "aylis — entrada sob posts";
    const THREADS: usize = 81;
    const CLICKS: usize = 5;
    const LIMIT_MS: f64 = 100.0;

    #[derive(Default)]
    struct Seen {
        down: Option<Instant>,
        up: Option<Instant>,
    }

    /// O resultado: as latências do soltar, ou por que pulou.
    enum Outcome {
        Ups(Vec<f64>),
        Skipped(String),
    }

    fn mouse(flags: MOUSE_EVENT_FLAGS) {
        let input = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: flags, ..Default::default() } } };
        // SAFETY: um único `INPUT` válido, com o tamanho dele.
        unsafe { SendInput(&[input], std::mem::size_of::<INPUT>() as i32) };
    }

    fn wait_for(seen: &Mutex<Seen>, pick: fn(&Seen) -> Option<Instant>, limit: Duration) -> Option<Instant> {
        let started = Instant::now();
        while started.elapsed() < limit {
            if let Some(at) = pick(&seen.lock().unwrap()) {
                return Some(at);
            }
            std::thread::sleep(Duration::from_micros(200));
        }
        None
    }

    /// A janela está em primeiro plano e é ela que está sob `at` (o clique não cai em outro
    /// programa).
    fn ours_under(hwnd: HWND, at: POINT) -> bool {
        // SAFETY: só consultas sobre janelas.
        unsafe { GetForegroundWindow() == hwnd && GetAncestor(WindowFromPoint(at), GA_ROOT) == hwnd }
    }

    fn clicks(hwnd: HWND, seen: &Mutex<Seen>) -> Outcome {
        // SAFETY: a janela é do próprio teste.
        let _ = unsafe { SetForegroundWindow(hwnd) };
        std::thread::sleep(Duration::from_millis(500));
        let mut at = POINT { x: 60, y: 30 };
        // SAFETY: converte um ponto da área cliente da janela do teste.
        let _ = unsafe { ClientToScreen(hwnd, &mut at) };
        let mut ups = Vec::new();
        for _ in 0..CLICKS {
            *seen.lock().unwrap() = Seen::default();
            // SAFETY: põe o cursor sobre a faixa livre da janela do teste.
            let _ = unsafe { SetCursorPos(at.x, at.y) };
            std::thread::sleep(Duration::from_millis(50));
            if !ours_under(hwnd, at) {
                return Outcome::Skipped("a janela do teste não ficou em primeiro plano sob o cursor".into());
            }
            mouse(MOUSEEVENTF_LEFTDOWN);
            if wait_for(seen, |s| s.down, Duration::from_secs(10)).is_none() {
                mouse(MOUSEEVENTF_LEFTUP);
                ups.push(f64::INFINITY);
                continue;
            }
            std::thread::sleep(Duration::from_millis(150));
            let t = Instant::now();
            mouse(MOUSEEVENTF_LEFTUP);
            ups.push(wait_for(seen, |s| s.up, Duration::from_secs(10)).map_or(f64::INFINITY, |up| up.duration_since(t).as_secs_f64() * 1000.0));
            std::thread::sleep(Duration::from_millis(200));
        }
        Outcome::Ups(ups)
    }

    pub fn run() {
        let mut ui = Ui::new();
        aylis_controls::register(&mut ui);
        let form = ui.add_root(Form::new(TITLE, 900.0, 700.0));
        // A grade que as threads mudam (cada `post` muda a cor de um quadrado e marca a área dele).
        let squares: Vec<_> = (0..THREADS)
            .map(|i| {
                let r = ui.add(Rectangle::new(90.0, 60.0), form);
                ui.control_mut(r).unwrap().set_position((i % 9) as f32 * 100.0, 80.0 + (i / 9) as f32 * 68.0);
                r
            })
            .collect();
        let seen: Arc<Mutex<Seen>> = Arc::default();
        let s = seen.clone();
        ui.on(form, "on_pointer_down", move |_, _, _| s.lock().unwrap().down = Some(Instant::now()));
        let s = seen.clone();
        ui.on(form, "on_pointer_up", move |_, _, _| s.lock().unwrap().up = Some(Instant::now()));

        let stop = Arc::new(AtomicBool::new(false));
        for (i, &square) in squares.iter().enumerate() {
            let (poster, stop) = (ui.poster(), stop.clone());
            std::thread::spawn(move || {
                let mut n = 0u32;
                while !stop.load(Ordering::Relaxed) {
                    let shade = ((n * 7 + i as u32 * 13) % 255) as u8;
                    poster.post(move |ui| {
                        let _ = ui.set_prop(square, "fill", Color::rgb(shade, 255 - shade, 128));
                    });
                    n += 1;
                    std::thread::sleep(Duration::from_millis(2));
                }
            });
        }

        let outcome: Arc<Mutex<Option<Outcome>>> = Arc::default();
        let (out, poster, s, stop_all) = (outcome.clone(), ui.poster(), seen.clone(), stop.clone());
        std::thread::spawn(move || {
            let title: Vec<u16> = TITLE.encode_utf16().chain([0]).collect();
            let started = Instant::now();
            let hwnd = loop {
                // SAFETY: o título é uma string UTF-16 terminada em zero que vive até o fim do laço.
                if let Ok(h) = unsafe { FindWindowW(PCWSTR::null(), PCWSTR(title.as_ptr())) }
                    && !h.is_invalid()
                {
                    break Some(HWND(h.0));
                }
                if started.elapsed() > Duration::from_secs(30) {
                    break None;
                }
                std::thread::sleep(Duration::from_millis(50));
            };
            let mut back = POINT::default();
            // SAFETY: só lê a posição do cursor.
            let _ = unsafe { GetCursorPos(&mut back) };
            let result = match hwnd {
                Some(hwnd) => clicks(hwnd, &s),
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
            Some(Outcome::Ups(ups)) => {
                let worst = ups.iter().copied().fold(0.0, f64::max);
                println!("input_under_posts: soltar em {ups:.1?} ms ({THREADS} threads postando)");
                assert!(worst < LIMIT_MS, "o soltar levou {worst:.1} ms com {THREADS} threads postando (limite {LIMIT_MS} ms): {ups:.1?}");
            }
            Some(Outcome::Skipped(why)) => println!("input_under_posts: pulou ({why})"),
            None => panic!("o laço acabou antes dos cliques"),
        }
    }
}
