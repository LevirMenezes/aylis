//! A cena dos testes com a thread da tela ocupada (`busy_ui_thread`, `busy_windows`): 81
//! `VideoPlayer` numa grade, cada um alimentado por um `FrameSink` numa thread própria (as
//! resoluções de uma grade 9×9 de câmeras, a 15 quadros por segundo, cada câmera no seu tempo), a
//! pintura da grade gastando `PAINT_COST` na thread da tela, e uma segunda janela de barra própria.

#![allow(dead_code)]

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use aylis_controls::{Form, Panel, TitleBar};
use aylis_core::{ComponentId, PropValue, Ui};
use aylis_media::{Frame, VideoPlayer};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowRect, IsWindowVisible, IsZoomed};
use windows::core::PCWSTR;

pub const VIDEOS: usize = 81;
pub const FPS: f64 = 15.0;
/// As câmeras de uma grade 9×9 real: (largura, altura, quantas).
pub const CAMERAS: [(u32, u32, usize); 4] = [(704, 480, 44), (1280, 720, 35), (1920, 1080, 1), (1024, 768, 1)];
/// O que a pintura da grade gasta na thread da tela (~18 ms por volta, como num app de vídeo).
pub const PAINT_COST: Duration = Duration::from_millis(18);
/// A faixa de cima, sem vídeo, onde os cliques caem (pixels lógicos).
pub const STRIP: f32 = 80.0;

/// A cena montada: o form principal, a segunda janela, os players e o que se mede.
pub struct Scene {
    pub form: ComponentId,
    pub second: ComponentId,
    pub players: Vec<ComponentId>,
    /// Quantas vezes a grade foi pintada (os vídeos andando).
    pub paints: Arc<AtomicUsize>,
    pub stop: Arc<AtomicBool>,
}

/// Monta a cena com os títulos `title` e `second_title`.
pub fn scene(ui: &mut Ui, title: &str, second_title: &str) -> Scene {
    aylis_controls::register(ui);
    aylis_media::register(ui);
    let (width, height) = (1280.0f32, 860.0f32);
    let form = ui.add_root(Form::new(title, width, height));
    // A grade: um painel que gasta o custo da pintura sempre que um vídeo dentro dele muda (uma
    // vez a cada 4 ms: ele pode ser pintado em pedaços no mesmo quadro).
    let grid = ui.add(Panel::new(width, height - STRIP), form);
    ui.control_mut(grid).unwrap().set_position(0.0, STRIP);
    let paints = Arc::new(AtomicUsize::new(0));
    let (last, count) = (std::cell::Cell::new(None::<Instant>), paints.clone());
    ui.on_paint(grid, move |c, ctx, base| {
        base(c, ctx);
        if last.get().is_some_and(|t| t.elapsed() < Duration::from_millis(4)) {
            return;
        }
        count.fetch_add(1, Ordering::Relaxed);
        let end = Instant::now() + PAINT_COST;
        while Instant::now() < end {
            std::hint::spin_loop();
        }
        last.set(Some(Instant::now()));
    });
    let side = (VIDEOS as f32).sqrt().ceil() as usize;
    let (cw, ch) = (width / side as f32, (height - STRIP) / side as f32);
    let players: Vec<ComponentId> = (0..VIDEOS)
        .map(|i| {
            let p = ui.add(VideoPlayer::default(), grid);
            ui.control_mut(p).unwrap().set_position((i % side) as f32 * cw + 1.0, (i / side) as f32 * ch + 1.0).set_size(cw - 2.0, ch - 2.0);
            p
        })
        .collect();
    // A segunda janela, com barra de título própria (o arrasto pelo `StartDrag`).
    let second = ui.add_root(Form::new(second_title, 520.0, 320.0));
    ui.set_prop(second, "border_style", PropValue::Enum("custom".into())).unwrap();
    ui.add(TitleBar::default(), second);
    let stop = Arc::new(AtomicBool::new(false));
    let sizes = CAMERAS.iter().flat_map(|&(w, h, n)| std::iter::repeat_n((w, h), n));
    for (i, (&p, size)) in players.iter().zip(sizes).enumerate() {
        camera(VideoPlayer::sink(ui, p).expect("o player dá um FrameSink"), size, i as f64 / VIDEOS as f64, stop.clone());
    }
    Scene { form, second, players, paints, stop }
}

/// Uma câmera: um quadro novo a cada `1/FPS` s, com a fase `phase` (0..1) e um tremor de até
/// ±4 ms (as câmeras de verdade chegam cada uma no seu tempo, pela rede).
fn camera(sink: aylis_media::FrameSink, (w, h): (u32, u32), phase: f64, stop: Arc<AtomicBool>) {
    std::thread::spawn(move || {
        let pixels: Vec<u8> = (0..w * h).flat_map(|i| [(i % 251) as u8, 90, (phase * 255.0) as u8, 255]).collect();
        let every = Duration::from_secs_f64(1.0 / FPS);
        let mut next = Instant::now() + every.mul_f64(phase);
        let mut seed = (phase * 1_000_003.0) as u64 | 1;
        let mut n = 0u32;
        while !stop.load(Ordering::Relaxed) {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            next += every;
            let at = next + Duration::from_micros(seed % 8_000) - Duration::from_millis(4);
            std::thread::sleep(at.saturating_duration_since(Instant::now()));
            // Um quadro novo a cada entrega (a mesma imagem o renderizador reaproveitaria).
            sink.push_frame(Frame::bgra(w, h, pixels.clone(), n as f64 / FPS));
            n += 1;
            if Instant::now() > next + every {
                next = Instant::now();
            }
        }
    });
}

/// Espera `cond` valer (a cada 0,5 ms, até `limit`); devolve quanto levou, em ms.
pub fn wait_until(limit: Duration, mut cond: impl FnMut() -> bool) -> Option<f64> {
    let t = Instant::now();
    while t.elapsed() < limit {
        if cond() {
            return Some(t.elapsed().as_secs_f64() * 1000.0);
        }
        std::thread::sleep(Duration::from_micros(500));
    }
    None
}

/// A janela de título `title`, se existe; com `on_screen`, só se visível e não encoberta (o
/// Aylis mostra a janela encoberta e a descobre com o primeiro quadro).
pub fn find(title: &str, on_screen: bool) -> Option<HWND> {
    let title: Vec<u16> = title.encode_utf16().chain([0]).collect();
    // SAFETY: o título é uma string UTF-16 terminada em zero; só consultas, com o `u32` local do
    // tamanho que o `DWMWA_CLOAKED` escreve.
    unsafe {
        let h = FindWindowW(PCWSTR::null(), PCWSTR(title.as_ptr())).ok().filter(|h| !h.is_invalid())?;
        if !on_screen {
            return Some(h);
        }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, (&mut cloaked as *mut u32).cast(), 4);
        (IsWindowVisible(h).as_bool() && cloaked == 0).then_some(h)
    }
}

pub fn rect(h: HWND) -> RECT {
    let mut r = RECT::default();
    // SAFETY: só lê o retângulo de uma janela do teste.
    let _ = unsafe { GetWindowRect(h, &mut r) };
    r
}

pub fn maximized(h: HWND) -> bool {
    // SAFETY: só consulta uma janela do teste.
    unsafe { IsZoomed(h).as_bool() }
}
