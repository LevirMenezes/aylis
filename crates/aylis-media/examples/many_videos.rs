//! Muitos vídeos ao vivo e a entrada (30/11): N `VideoPlayer` numa grade, cada um alimentado
//! por um `FrameSink` numa thread própria (um quadro BGRA sintético a cada `1/fps`), e uma
//! thread que clica na faixa de cima da janela com o `SendInput` (o mouse de verdade, como o
//! do usuário). Mede quanto o apertar e o soltar levam para chegar ao `on_pointer_down` e ao
//! `on_pointer_up` do form. Antes de os acordes se juntarem, com 81 vídeos o soltar chegava
//! segundos depois (o arrasto não soltava).
//!
//! ```text
//! AYLIS_WAKE_TRACE=1 AYLIS_LATENCY=1 cargo run --release -p aylis-media --example many_videos -- [videos] [fps] [cliques] [max_paint_rate] [custo_ms] [janelas]
//! ```
//!
//! Padrão: 81 vídeos a 15 quadros por segundo, 10 cliques. `custo_ms` (01/12): quanto a pintura
//! da área dos vídeos gasta na thread da tela, uma vez por quadro (como um app que compõe dezenas
//! de texturas: ~18 ms por volta deixam a thread sempre ocupada). `janelas` (01/12): depois dos
//! cliques, quantas vezes abrir uma segunda janela (`show`), arrastá-la pela `TitleBar` com o
//! mouse de verdade e fechá-la (`close`); mede quanto ela leva para aparecer e para sumir, e se
//! andou com o arrasto. A última linha, `AYLIS_MANY_VIDEOS`,
//! é o JSON da rodada (para `medicoes/muitos_videos.json`); o `AYLIS_WAKE_TRACE` imprime, a cada
//! segundo, quantas vezes o laço acordou por outra thread (`waker (bomba)`). O cursor do mouse
//! volta ao lugar no fim. Com `cliques` 0, nada é clicado sozinho e a janela fica aberta: aperte
//! e arraste na faixa de cima (o quadrado laranja segue o mouse até soltar). Só no Windows.
//!
//! `AYLIS_STACKS=<segundos>`: amostra a pilha da thread da tela (o amostrador do profiler da
//! IDE, a cada 2 ms) durante esse tempo, depois de 4 s no ar, imprime as funções que mais
//! aparecem (só nela e com o que ela chama) e fecha.

fn main() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(windows)]
    return windows_main::run();
    #[cfg(not(windows))]
    {
        eprintln!("o exemplo many_videos é só do Windows (SendInput)");
        Ok(())
    }
}

#[cfg(windows)]
mod windows_main {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use aylis_controls::{Form, Label, Rectangle};
    use aylis_core::*;
    use aylis_media::{Frame, VideoPlayer};
    use windows::Win32::Foundation::{HWND, POINT};
    use windows::Win32::Graphics::Gdi::ClientToScreen;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_MOUSE, MOUSE_EVENT_FLAGS, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEINPUT, SendInput,
    };
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, GA_ROOT, GetAncestor, GetCursorPos, GetForegroundWindow, GetWindowRect, IsWindowVisible, SetCursorPos, SetForegroundWindow, WindowFromPoint,
    };
    use windows::core::PCWSTR;

    const TITLE: &str = "aylis — muitos videos";
    /// A segunda janela (o `show` e o `close` com os vídeos rodando).
    const SECOND: &str = "aylis — muitos videos, a segunda janela";
    /// A faixa de cima, sem vídeo, onde os cliques caem (pixels lógicos).
    const STRIP: f32 = 80.0;

    /// Quando o último apertar e o último soltar chegaram ao form.
    #[derive(Default)]
    struct Seen {
        down: Option<Instant>,
        up: Option<Instant>,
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

    /// A janela de título `title`, se existe e está na tela: visível e não encoberta (o Aylis
    /// mostra a janela encoberta e a descobre com o primeiro quadro).
    fn visible_window(title: &str) -> Option<HWND> {
        let title: Vec<u16> = title.encode_utf16().chain([0]).collect();
        // SAFETY: o título é uma string UTF-16 terminada em zero; só consultas, com o `u32` local
        // do tamanho que o `DWMWA_CLOAKED` escreve.
        unsafe {
            let h = FindWindowW(PCWSTR::null(), PCWSTR(title.as_ptr())).ok().filter(|h| !h.is_invalid())?;
            let mut cloaked = 0u32;
            let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, (&mut cloaked as *mut u32).cast(), 4);
            (IsWindowVisible(h).as_bool() && cloaked == 0).then_some(h)
        }
    }

    /// Espera `cond` valer (a cada 1 ms, até `limit`); devolve quanto levou, em ms.
    fn wait_until(limit: Duration, mut cond: impl FnMut() -> bool) -> Option<f64> {
        let t = Instant::now();
        while t.elapsed() < limit {
            if cond() {
                return Some(t.elapsed().as_secs_f64() * 1000.0);
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        None
    }

    fn window_rect(h: HWND) -> RECT {
        let mut r = RECT::default();
        // SAFETY: só lê o retângulo da janela do exemplo.
        let _ = unsafe { GetWindowRect(h, &mut r) };
        r
    }

    /// Uma rodada da segunda janela: `show`, arrastar pela barra de título e `close`. Devolve
    /// (aparecer em ms, andou com o arrasto, sumir em ms).
    fn second_window_round(poster: &Poster, second: ComponentId) -> (Option<f64>, bool, Option<f64>) {
        poster.post(move |ui| {
            let _ = ui.show(second);
        });
        let shown = wait_until(Duration::from_secs(30), || visible_window(SECOND).is_some());
        let mut moved = false;
        if let Some(h) = visible_window(SECOND) {
            std::thread::sleep(Duration::from_millis(300));
            // SAFETY: a janela é do próprio exemplo.
            let _ = unsafe { SetForegroundWindow(h) };
            std::thread::sleep(Duration::from_millis(200));
            let before = window_rect(h);
            // Na barra de título própria, longe dos botões.
            let (x, y) = (before.left + 120, before.top + 16);
            // SAFETY: o cursor sobre a barra de título da janela do exemplo.
            let _ = unsafe { SetCursorPos(x, y) };
            std::thread::sleep(Duration::from_millis(50));
            mouse(MOUSEEVENTF_LEFTDOWN);
            for step in 1..=20 {
                std::thread::sleep(Duration::from_millis(15));
                // SAFETY: arrasta o cursor (o mouse continua apertado).
                let _ = unsafe { SetCursorPos(x + step * 6, y + step * 3) };
            }
            std::thread::sleep(Duration::from_millis(100));
            mouse(MOUSEEVENTF_LEFTUP);
            moved = wait_until(Duration::from_secs(2), || window_rect(h).left != before.left).is_some();
        }
        poster.post(move |ui| {
            ui.close(second);
        });
        let gone = wait_until(Duration::from_secs(30), || visible_window(SECOND).is_none());
        (shown, moved, gone)
    }

    fn percentile(v: &[f64], q: f64) -> f64 {
        let mut v = v.to_vec();
        v.sort_by(f64::total_cmp);
        if v.is_empty() { 0.0 } else { v[((v.len() - 1) as f64 * q).round() as usize] }
    }

    /// Liga o amostrador na thread da tela depois de 4 s, desliga depois de `seconds`, imprime
    /// o resumo e fecha.
    fn sample_stacks(ui: &Ui, seconds: f64) {
        let poster = ui.poster();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(4));
            poster.post(|_| {
                aylis_core::profile::start();
                aylis_platform_winit::sampler::start();
            });
            std::thread::sleep(Duration::from_secs_f64(seconds));
            poster.post(|ui| {
                aylis_platform_winit::sampler::stop();
                std::thread::sleep(Duration::from_millis(50));
                let stacks = aylis_core::profile::take_stacks();
                aylis_core::profile::stop();
                report_stacks(&stacks);
                ui.request_close();
            });
        });
    }

    /// As funções que mais aparecem: "só nela" (a de dentro da amostra) e "com o que chama"
    /// (em qualquer ponto da pilha, uma vez por amostra).
    fn report_stacks(stacks: &[aylis_core::profile::Stack]) {
        use std::collections::{HashMap, HashSet};
        let total = stacks.len().max(1) as f64;
        let mut own: HashMap<&str, usize> = HashMap::new();
        let mut with: HashMap<&str, usize> = HashMap::new();
        for s in stacks {
            if let Some(leaf) = s.frames.last() {
                *own.entry(leaf.as_str()).or_default() += 1;
            }
            let unique: HashSet<&str> = s.frames.iter().map(String::as_str).collect();
            for f in unique {
                *with.entry(f).or_default() += 1;
            }
        }
        let print = |title: &str, map: &HashMap<&str, usize>, n: usize| {
            let mut v: Vec<_> = map.iter().collect();
            v.sort_by(|a, b| b.1.cmp(a.1));
            println!("== {title} ({} amostras)", stacks.len());
            for (name, count) in v.into_iter().take(n) {
                let short: String = name.chars().take(150).collect();
                println!("{:6.1}%  {short}", *count as f64 * 100.0 / total);
            }
        };
        print("só nela", &own, 30);
        print("com o que chama", &with, 70);
        // `AYLIS_STACKS_OUT=arquivo`: as pilhas inteiras, uma por linha (de fora para dentro).
        if let Ok(path) = std::env::var("AYLIS_STACKS_OUT") {
            let text: String = stacks.iter().map(|s| s.frames.join(" > ") + "
").collect();
            let _ = std::fs::write(path, text);
        }
    }

    pub fn run() -> Result<(), Box<dyn std::error::Error>> {
        let mut args = std::env::args().skip(1);
        let count: usize = args.next().and_then(|n| n.parse().ok()).unwrap_or(81);
        let fps: f64 = args.next().and_then(|n| n.parse().ok()).unwrap_or(15.0);
        let clicks: usize = args.next().and_then(|n| n.parse().ok()).unwrap_or(10);
        // O `max_paint_rate` do form (0: desligado, cada quadro que chega pinta na volta seguinte).
        let paint_rate: f32 = args.next().and_then(|n| n.parse().ok()).unwrap_or(0.0);
        let paint_cost_ms: u64 = args.next().and_then(|n| n.parse().ok()).unwrap_or(0);
        let window_rounds: usize = args.next().and_then(|n| n.parse().ok()).unwrap_or(0);

        let mut ui = Ui::new();
        aylis_controls::register(&mut ui);
        aylis_media::register(&mut ui);
        let (width, height) = (1280.0f32, 800.0f32);
        let form = ui.add_root(Form::new(TITLE, width, height));
        ui.set_prop(form, "max_paint_rate", paint_rate)?;
        let columns = (count as f32).sqrt().ceil().max(1.0) as usize;
        let rows = count.div_ceil(columns).max(1);
        let (cw, ch) = (width / columns as f32, (height - STRIP) / rows as f32);
        // Embaixo dos vídeos, a área deles: a pintura gasta o `custo_ms` (uma vez a cada 4 ms; a
        // área pode ser pintada em pedaços no mesmo quadro).
        if paint_cost_ms > 0 {
            let area = ui.add(Rectangle::new(width, height - STRIP), form);
            ui.control_mut(area).unwrap().set_position(0.0, STRIP);
            ui.set_prop(area, "fill", Color::rgb(16, 16, 20))?;
            let last: std::cell::Cell<Option<Instant>> = std::cell::Cell::new(None);
            ui.on_paint(area, move |c, ctx, base| {
                base(c, ctx);
                if last.get().is_some_and(|t| t.elapsed() < Duration::from_millis(4)) {
                    return;
                }
                let end = Instant::now() + Duration::from_millis(paint_cost_ms);
                while Instant::now() < end {
                    std::hint::spin_loop();
                }
                last.set(Some(Instant::now()));
            });
        }
        // A segunda janela: barra de título própria, para arrastar pelo `StartDrag`.
        let second = ui.add_root(Form::new(SECOND, 520.0, 320.0));
        ui.set_prop(second, "border_style", PropValue::Enum("custom".into()))?;
        ui.add(aylis_controls::TitleBar::default(), second);
        let mut players = Vec::new();
        for i in 0..count {
            let p = ui.add(VideoPlayer::default(), form);
            let (c, r) = ((i % columns) as f32, (i / columns) as f32);
            ui.control_mut(p).unwrap().set_position(c * cw, STRIP + r * ch).set_size(cw - 2.0, ch - 2.0);
            players.push(p);
        }

        // Na faixa de cima: o estado do botão e um quadrado que segue o mouse enquanto ele está
        // apertado (para arrastar à mão e ver se solta na hora).
        let status = ui.add(Label::new("Aperte e arraste na faixa de cima; o quadrado segue o mouse até soltar."), form);
        ui.control_mut(status).unwrap().set_position(120.0, 28.0).set_size(900.0, 24.0);
        let square = ui.add(Rectangle::new(40.0, 40.0), form);
        ui.control_mut(square).unwrap().set_position(20.0, 20.0);
        ui.set_prop(square, "fill", Color::rgb(230, 120, 40))?;
        // O clique atravessa o texto e o quadrado e chega ao form (em qualquer escala do monitor).
        ui.set_prop(status, "hit_test", false)?;
        ui.set_prop(square, "hit_test", false)?;
        let pressed = Arc::new(AtomicBool::new(false));

        let seen: Arc<Mutex<Seen>> = Arc::default();
        let (s, p) = (seen.clone(), pressed.clone());
        ui.on(form, "on_pointer_down", move |ui, _, _| {
            s.lock().unwrap().down = Some(Instant::now());
            p.store(true, Ordering::Relaxed);
            let _ = ui.set_prop(status, "text", "Apertado: arrastando");
        });
        let (s, p) = (seen.clone(), pressed.clone());
        ui.on(form, "on_pointer_up", move |ui, _, _| {
            s.lock().unwrap().up = Some(Instant::now());
            p.store(false, Ordering::Relaxed);
            let _ = ui.set_prop(status, "text", "Solto");
        });
        let p = pressed.clone();
        ui.on(form, "on_pointer_move", move |ui, _, args| {
            let EventArgs::Pointer(e) = args else { return };
            if p.load(Ordering::Relaxed) {
                let y = (e.position.y - 20.0).clamp(0.0, STRIP - 40.0);
                if let Some(c) = ui.control_mut(square) {
                    c.set_position(e.position.x - 20.0, y);
                }
            }
        });

        // Os vídeos: um quadro de 320×180 a cada `1/fps`, cada um na sua thread.
        let stop = Arc::new(AtomicBool::new(false));
        for (i, &p) in players.iter().enumerate() {
            let sink = VideoPlayer::sink(&ui, p).expect("o player dá um FrameSink");
            let stop = stop.clone();
            std::thread::spawn(move || {
                let (w, h) = (320u32, 180u32);
                let every = Duration::from_secs_f64(1.0 / fps);
                let mut next = Instant::now() + every.mul_f64(i as f64 / count as f64);
                let mut n = 0u32;
                while !stop.load(Ordering::Relaxed) {
                    let shade = ((n * 7 + i as u32 * 13) % 255) as u8;
                    let pixels: Vec<u8> = (0..w * h).flat_map(|_| [shade, 255 - shade, 128, 255]).collect();
                    sink.push_frame(Frame::bgra(w, h, pixels, n as f64 / fps));
                    n += 1;
                    next += every;
                    std::thread::sleep(next.saturating_duration_since(Instant::now()));
                }
            });
        }

        // Os cliques automáticos, na faixa de cima (com 0, a janela fica aberta para clicar à mão).
        if clicks > 0 {
            let poster = ui.poster();
            let s = seen.clone();
            let stop_clicks = stop.clone();
            std::thread::spawn(move || {
                let title: Vec<u16> = TITLE.encode_utf16().chain([0]).collect();
                let hwnd = loop {
                    // SAFETY: o título é uma string UTF-16 terminada em zero que vive até o fim do laço.
                    if let Ok(h) = unsafe { FindWindowW(PCWSTR::null(), PCWSTR(title.as_ptr())) }
                        && !h.is_invalid()
                    {
                        break HWND(h.0);
                    }
                    std::thread::sleep(Duration::from_millis(50));
                };
                // SAFETY: a janela é do próprio exemplo.
                let _ = unsafe { SetForegroundWindow(hwnd) };
                // Os vídeos já andando há um tempo.
                std::thread::sleep(Duration::from_secs(3));
                let mut back = POINT::default();
                // SAFETY: só lê a posição do cursor.
                let _ = unsafe { GetCursorPos(&mut back) };
                let mut at = POINT { x: 60, y: 30 };
                // SAFETY: converte um ponto da área cliente da janela do exemplo.
                let _ = unsafe { ClientToScreen(hwnd, &mut at) };
                let (mut downs, mut ups, mut lost) = (Vec::new(), Vec::new(), 0usize);
                for _ in 0..clicks {
                    *s.lock().unwrap() = Seen::default();
                    // SAFETY: põe o cursor sobre a faixa de cima da janela do exemplo.
                    let _ = unsafe { SetCursorPos(at.x, at.y) };
                    std::thread::sleep(Duration::from_millis(50));
                    // Só com a janela do exemplo em primeiro plano sob o cursor: o clique não cai
                    // em outro programa.
                    // SAFETY: só consultas sobre janelas.
                    if unsafe { GetForegroundWindow() != hwnd || GetAncestor(WindowFromPoint(at), GA_ROOT) != hwnd } {
                        eprintln!("many_videos: a janela não está em primeiro plano sob o cursor; clique pulado");
                        lost += 2;
                        continue;
                    }
                    let t = Instant::now();
                    mouse(MOUSEEVENTF_LEFTDOWN);
                    match wait_for(&s, |s| s.down, Duration::from_secs(10)) {
                        Some(seen) => downs.push(seen.duration_since(t).as_secs_f64() * 1000.0),
                        None => lost += 1,
                    }
                    std::thread::sleep(Duration::from_millis(200));
                    let t = Instant::now();
                    mouse(MOUSEEVENTF_LEFTUP);
                    match wait_for(&s, |s| s.up, Duration::from_secs(10)) {
                        Some(seen) => ups.push(seen.duration_since(t).as_secs_f64() * 1000.0),
                        None => lost += 1,
                    }
                    std::thread::sleep(Duration::from_millis(300));
                }
                let r = |v: f64| (v * 100.0).round() / 100.0;
                let (mut shown, mut gone, mut moved, mut missing) = (Vec::new(), Vec::new(), 0usize, 0usize);
                for _ in 0..window_rounds {
                    let (s, m, g) = second_window_round(&poster, second);
                    match s {
                        Some(ms) => shown.push(ms),
                        None => missing += 1,
                    }
                    match g {
                        Some(ms) => gone.push(ms),
                        None => missing += 1,
                    }
                    moved += m as usize;
                    std::thread::sleep(Duration::from_millis(300));
                }
                // SAFETY: devolve o cursor aonde estava.
                let _ = unsafe { SetCursorPos(back.x, back.y) };
                let mut json = serde_json::json!({
                    "videos": count,
                    "fps": fps,
                    "custo_ms": paint_cost_ms,
                    "cliques": clicks,
                    "perdidos": lost,
                    "apertar_p50_ms": r(percentile(&downs, 0.5)),
                    "apertar_max_ms": r(percentile(&downs, 1.0)),
                    "soltar_p50_ms": r(percentile(&ups, 0.5)),
                    "soltar_max_ms": r(percentile(&ups, 1.0)),
                });
                if window_rounds > 0 {
                    json["janelas"] = serde_json::json!({
                        "rodadas": window_rounds,
                        "nao_vieram": missing,
                        "aparecer_max_ms": r(percentile(&shown, 1.0)),
                        "sumir_max_ms": r(percentile(&gone, 1.0)),
                        "arrastadas": moved,
                    });
                }
                println!("AYLIS_MANY_VIDEOS {json}");
                stop_clicks.store(true, Ordering::Relaxed);
                poster.post(|ui| ui.request_close());
            });
        }

        if let Some(seconds) = std::env::var("AYLIS_STACKS").ok().and_then(|s| s.parse::<f64>().ok()) {
            sample_stacks(&ui, seconds);
        }
        // `AYLIS_FRAME_REUSE_KB`: o limite do reaproveitamento dos quadros (`0` desliga), como o
        // projeto faria; o Direct2D também lê a variável no diagnóstico.
        if let Some(kb) = std::env::var("AYLIS_FRAME_REUSE_KB").ok().and_then(|v| v.trim().parse().ok()) {
            aylis_core::image_cache::set_frame_reuse_kb(kb);
        }
        let started = Instant::now();
        aylis_platform_winit::run(ui, form)?;
        // Os bitmaps de quadro criados na placa (Direct2D): com o anterior reaproveitado, um por
        // vídeo, e não um por quadro.
        let created = aylis_d2d::pixel_bitmaps_created();
        if created > 0 {
            println!("AYLIS_FRAME_BITMAPS criados={created} por_segundo={:.1}", created as f64 / started.elapsed().as_secs_f64());
        }
        // As cópias de quadro que o Skia fez (lendo sem cópia, nenhuma).
        let copies = aylis_skia::pixel_copies();
        if copies > 0 {
            println!("AYLIS_FRAME_COPIES copias={copies} por_segundo={:.1}", copies as f64 / started.elapsed().as_secs_f64());
        }
        stop.store(true, Ordering::Relaxed);
        Ok(())
    }
}
