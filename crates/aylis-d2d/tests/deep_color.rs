//! A saída de 10 bits (`color_output = deep`): o quadro de 16 bits e a cópia pelo shader para a
//! textura de 10 bits, sem janela.
#![cfg(windows)]

use std::collections::BTreeSet;

use aylis_core::{Brush, Canvas, Color, GradientStop, PointF, RectF};

const W: u32 = 1024;

fn ramp(c: &mut dyn Canvas) {
    let stops = vec![GradientStop { offset: 0.0, color: Color::BLACK }, GradientStop { offset: 1.0, color: Color::WHITE }];
    c.fill_rect(RectF::new(0.0, 0.0, W as f32, 8.0), 0.0, &Brush::Linear { start: PointF::new(0.0, 0.0), end: PointF::new(W as f32, 0.0), stops });
    c.fill_rect(RectF::new(0.0, 8.0, W as f32, 8.0), 0.0, &Brush::Solid(Color::rgb(128, 64, 255)));
}

/// O degradê do preto ao branco em 1024 pixels: com 10 bits, quase um tom por pixel; com 8, no
/// máximo 256. A cor lisa é a mesma nos dois (o valor de 8 bits levado a 10).
#[test]
fn a_gradient_has_more_than_256_tones_with_deep_output() {
    let r = aylis_d2d::D2dRenderer::new().unwrap();
    let Some(deep) = r.render_deep_on_gpu(W, 16, 1.0, Color::WHITE, |c| ramp(c)) else {
        eprintln!("sem placa de vídeo: o teste não vale aqui");
        return;
    };
    let tones: BTreeSet<u16> = deep[..W as usize].iter().map(|p| p[0]).collect();
    assert!(tones.len() > 900, "{} tons de vermelho no degradê de 10 bits", tones.len());
    assert!(*tones.first().unwrap() <= 2 && *tones.last().unwrap() >= 1021);

    let standard = r.render_rgba_on_gpu(W, 16, 1.0, Color::WHITE, |c| ramp(c)).unwrap();
    let tones8: BTreeSet<u8> = standard[..W as usize * 4].chunks(4).map(|p| p[0]).collect();
    assert!(tones8.len() <= 256);

    // A cor lisa: o de 8 bits é o de 10 arredondado.
    let solid = deep[(10 * W + 500) as usize];
    let to8 = |v: u16| ((v as f32) * 255.0 / 1023.0).round() as u8;
    assert_eq!([to8(solid[0]), to8(solid[1]), to8(solid[2])], [128, 64, 255], "10 bits: {solid:?}");
    let px = &standard[((10 * W + 500) * 4) as usize..][..3];
    assert_eq!(px, [128, 64, 255]);
}

/// Numa janela, nos três modos de apresentar: a swap chain de 10 bits, a pintura por parte
/// (cada buffer de trás continua com o quadro inteiro que mostrou), o redimensionar e a troca do
/// `color_output` com a janela aberta.
#[test]
fn a_deep_window_presents_by_parts_and_switches_back() {
    use aylis_core::gpu::{ColorOutput, GpuChoice, PresentMode};
    use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_POPUP, WS_VISIBLE};
    use windows::core::w;

    let (w, h) = (64u32, 48u32);
    let renderer = aylis_d2d::D2dRenderer::new().expect("Direct2D");
    let frames: [(&[RectF], Color); 4] = [
        (&[], Color::WHITE),
        (&[RectF::new(0.0, 0.0, 20.0, 20.0)], Color::rgb(255, 0, 0)),
        (&[RectF::new(30.0, 20.0, 20.0, 20.0)], Color::rgb(0, 0, 255)),
        (&[RectF::new(10.0, 30.0, 10.0, 10.0), RectF::new(50.0, 0.0, 14.0, 10.0)], Color::rgb(0, 200, 0)),
    ];
    let mut expected: Vec<Vec<u8>> = Vec::new();
    let mut now = vec![0u8; (w * h * 4) as usize];
    for (areas, color) in &frames {
        for y in 0..h {
            for x in 0..w {
                let hit = areas.is_empty() || areas.iter().any(|a| (x as f32) >= a.x && (x as f32) < a.right() && (y as f32) >= a.y && (y as f32) < a.bottom());
                if hit {
                    let i = ((y * w + x) * 4) as usize;
                    now[i..i + 4].copy_from_slice(&[color.r, color.g, color.b, 255]);
                }
            }
        }
        expected.push(now.clone());
    }
    for (present, lag) in [(PresentMode::Window, 1), (PresentMode::Composition, 1), (PresentMode::Composed, 0)] {
        // SAFETY: uma janela da classe pronta "STATIC", fora da tela (visível: a encoberta não
        // gira os buffers), destruída no fim.
        let hwnd = unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!(""), WS_POPUP | WS_VISIBLE, -2000, -2000, w as i32, h as i32, None, None, None, None) }.expect("janela");
        let mut target = renderer.hwnd_target_colored(hwnd.0 as isize, w, h, false, GpuChoice::Auto, present, ColorOutput::Deep).expect("alvo");
        assert_eq!(target.bits(), 10, "{present:?}: a swap chain de 10 bits");
        for (k, (areas, color)) in frames.iter().enumerate() {
            let parts = (!areas.is_empty()).then_some((&[][..], *areas));
            target
                .draw_parts(&renderer, w, h, 1.0, Color::WHITE, parts, |c, _| c.fill_rect(RectF::new(0.0, 0.0, w as f32, h as f32), 0.0, &(*color).into()))
                .expect("quadro");
            if k > lag {
                let back = target.back_buffer_rgba().expect("o buffer de trás");
                assert!(back == expected[k - lag], "{present:?}, depois do quadro {k}: o buffer de trás não é o quadro {}", k - lag);
            }
        }
        // Redimensionar refaz o quadro de 16 bits (e o buffer de trás é solto antes).
        target.draw(&renderer, w + 16, h + 8, 1.0, Color::WHITE, None, |c, _| c.fill_rect(RectF::new(0.0, 0.0, 10.0, 10.0), 0.0, &Color::BLACK.into())).expect("quadro maior");
        assert_eq!(target.bits(), 10);
        assert!(target.set_color_output(&renderer, ColorOutput::Standard).unwrap(), "trocar recria o alvo");
        assert_eq!(target.bits(), 8);
        target.draw(&renderer, w, h, 1.0, Color::WHITE, None, |c, _| c.fill_rect(RectF::new(0.0, 0.0, 10.0, 10.0), 0.0, &Color::BLACK.into())).expect("quadro de 8 bits");
        assert!(!target.set_color_output(&renderer, ColorOutput::Standard).unwrap(), "o mesmo não recria");
        drop(target);
        // SAFETY: a janela criada acima.
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
    }
}

fn to_linear(c: u8) -> f32 {
    let v = c as f32 / 255.0;
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() <= 0.01 * b.abs().max(0.05)
}

/// A HDR (`color_output = hdr`): o buffer de trás é scRGB linear. Os controles ficam no branco
/// do SDR (aqui 2,5, os 200 nits), e a textura linear (o vídeo HDR) passa pelo caminho de ida e
/// volta e chega com o mesmo valor, inclusive acima do branco.
#[test]
fn hdr_keeps_controls_at_the_sdr_white_and_video_above_it() {
    let r = aylis_d2d::D2dRenderer::new().unwrap();
    let white = 2.5;
    let paint = |c: &mut dyn Canvas| {
        c.fill_rect(RectF::new(0.0, 0.0, 32.0, 16.0), 0.0, &Brush::Solid(Color::WHITE));
        c.fill_rect(RectF::new(32.0, 0.0, 32.0, 16.0), 0.0, &Brush::Solid(Color::rgb(128, 64, 255)));
    };
    let video = [4.0, 2.0, 0.5, 1.0];
    let Some(px) = r.render_hdr_on_gpu(96, 16, 1.0, Color::BLACK, white, Some((RectF::new(64.0, 0.0, 32.0, 16.0), video)), |c| paint(c)) else {
        eprintln!("sem placa de vídeo: o teste não vale aqui");
        return;
    };
    let at = |x: usize| px[8 * 96 + x];
    let w = at(10);
    assert!(close(w[0], white) && close(w[1], white) && close(w[2], white), "o branco dos controles: {w:?}");
    let c = at(40);
    for (k, v) in [128u8, 64, 255].into_iter().enumerate() {
        assert!(close(c[k], to_linear(v) * white), "a cor lisa, canal {k}: {c:?}");
    }
    let v = at(80);
    for k in 0..3 {
        assert!(close(v[k], video[k]), "o vídeo HDR, canal {k}: {v:?}");
    }
    assert!(v[0] > white, "acima do branco do SDR");
}

/// Numa janela com a HDR: a swap chain de meia precisão, a pintura por parte nos três modos e a
/// troca para a de 8 bits.
#[test]
fn an_hdr_window_presents_by_parts() {
    use aylis_core::gpu::{ColorOutput, GpuChoice, PresentMode};
    use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_POPUP, WS_VISIBLE};
    use windows::core::w;

    let (w, h) = (64u32, 48u32);
    let renderer = aylis_d2d::D2dRenderer::new().expect("Direct2D");
    let frames: [(&[RectF], Color); 4] = [
        (&[], Color::WHITE),
        (&[RectF::new(0.0, 0.0, 20.0, 20.0)], Color::rgb(255, 0, 0)),
        (&[RectF::new(30.0, 20.0, 20.0, 20.0)], Color::rgb(0, 0, 255)),
        (&[RectF::new(10.0, 30.0, 10.0, 10.0)], Color::rgb(0, 200, 0)),
    ];
    let mut expected: Vec<Vec<u8>> = Vec::new();
    let mut now = vec![0u8; (w * h * 4) as usize];
    for (areas, color) in &frames {
        for y in 0..h {
            for x in 0..w {
                let hit = areas.is_empty() || areas.iter().any(|a| (x as f32) >= a.x && (x as f32) < a.right() && (y as f32) >= a.y && (y as f32) < a.bottom());
                if hit {
                    let i = ((y * w + x) * 4) as usize;
                    now[i..i + 4].copy_from_slice(&[color.r, color.g, color.b, 255]);
                }
            }
        }
        expected.push(now.clone());
    }
    for (present, lag) in [(PresentMode::Window, 1), (PresentMode::Composition, 1), (PresentMode::Composed, 0)] {
        // SAFETY: uma janela da classe pronta "STATIC", fora da tela, destruída no fim.
        let hwnd = unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!(""), WS_POPUP | WS_VISIBLE, -2000, -2000, w as i32, h as i32, None, None, None, None) }.expect("janela");
        let mut target = renderer.hwnd_target_colored(hwnd.0 as isize, w, h, false, GpuChoice::Auto, present, ColorOutput::Hdr).expect("alvo");
        assert_eq!(target.bits(), 16, "{present:?}: a swap chain de meia precisão");
        for (k, (areas, color)) in frames.iter().enumerate() {
            let parts = (!areas.is_empty()).then_some((&[][..], *areas));
            target
                .draw_parts(&renderer, w, h, 1.0, Color::WHITE, parts, |c, _| c.fill_rect(RectF::new(0.0, 0.0, w as f32, h as f32), 0.0, &(*color).into()))
                .expect("quadro");
            if k > lag {
                let back = target.back_buffer_rgba().expect("o buffer de trás");
                let diff = back.iter().zip(&expected[k - lag]).map(|(a, b)| (*a as i32 - *b as i32).abs()).max().unwrap_or(0);
                assert!(diff <= 1, "{present:?}, depois do quadro {k}: o buffer de trás não é o quadro {} (diferença {diff})", k - lag);
            }
        }
        assert!(target.hdr_headroom() >= 1.0);
        assert!(target.set_color_output(&renderer, ColorOutput::Standard).unwrap());
        assert_eq!(target.bits(), 8);
        drop(target);
        // SAFETY: a janela criada acima.
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
    }
}

/// Uma imagem de 16 bits por canal (`Image::rgba16`, a imagem médica): pelo caminho de 10 bits
/// chega com os tons dela (mais de 900 de 1024); pelo de 8, no máximo 256.
#[test]
fn a_16_bit_image_keeps_its_tones_with_deep_output() {
    let r = aylis_d2d::D2dRenderer::new().unwrap();
    let ramp: Vec<u16> = (0..W as u32).flat_map(|i| {
        let v = (i * 65535 / (W as u32 - 1)) as u16;
        [v, v, v, u16::MAX]
    }).collect();
    let image = aylis_core::Image::rgba16(W, 1, ramp);
    let paint = |c: &mut dyn Canvas| c.draw_image(&image, RectF::new(0.0, 0.0, W as f32, 1.0), RectF::new(0.0, 0.0, W as f32, 4.0), 1.0);
    let Some(deep) = r.render_deep_on_gpu(W, 4, 1.0, Color::BLACK, |c| paint(c)) else {
        eprintln!("sem placa de vídeo: o teste não vale aqui");
        return;
    };
    let tones: BTreeSet<u16> = deep[W as usize..2 * W as usize].iter().map(|p| p[0]).collect();
    assert!(tones.len() > 900, "{} tons da imagem de 16 bits em 10 bits", tones.len());
    let standard = r.render_rgba_on_gpu(W, 4, 1.0, Color::BLACK, |c| paint(c)).unwrap();
    let tones8: BTreeSet<u8> = standard[W as usize * 4..2 * W as usize * 4].chunks(4).map(|p| p[0]).collect();
    assert!(tones8.len() <= 256 && tones8.len() > 200, "{} tons em 8 bits", tones8.len());
}

/// Num monitor HDR de verdade (o HDR ligado no Windows), com alguém mexendo no "Brilho do
/// conteúdo SDR" enquanto roda: mostra a folga lida do monitor e se o Windows avisa a janela
/// (`WM_SETTINGCHANGE`/`WM_DISPLAYCHANGE`) quando o branco muda. `AYLIS_HDR_PROBE_SECS` diz
/// quanto tempo fica aberta (30 s por padrão).
#[test]
#[ignore = "precisa de um monitor com o HDR ligado e de alguém mexendo no brilho do SDR"]
fn hdr_monitor_probe() {
    use aylis_core::gpu::{ColorOutput, GpuChoice, PresentMode};
    use std::sync::atomic::{AtomicU32, Ordering};
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::core::w;

    static NOTICES: AtomicU32 = AtomicU32::new(0);
    extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        if msg == WM_SETTINGCHANGE || msg == WM_DISPLAYCHANGE {
            NOTICES.fetch_add(1, Ordering::Relaxed);
            eprintln!("  aviso do Windows: {}", if msg == WM_SETTINGCHANGE { "WM_SETTINGCHANGE" } else { "WM_DISPLAYCHANGE" });
        }
        // SAFETY: o tratamento padrão, com os argumentos recebidos.
        unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
    }
    let class = WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: w!("AylisHdrProbe"), ..Default::default() };
    // SAFETY: a classe registrada acima; a janela fica no monitor principal e é destruída no fim.
    let hwnd = unsafe {
        RegisterClassW(&class);
        CreateWindowExW(WINDOW_EX_STYLE(0), w!("AylisHdrProbe"), w!("aylis — HDR"), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 100, 100, 320, 200, None, None, None, None)
    }
    .expect("janela");
    let (w, h) = (320u32, 200u32);
    let renderer = aylis_d2d::D2dRenderer::new().expect("Direct2D");
    let mut target = renderer.hwnd_target_colored(hwnd.0 as isize, w, h, false, GpuChoice::Auto, PresentMode::Composition, ColorOutput::Hdr).expect("alvo");
    let draw = |t: &mut aylis_d2d::HwndTarget| {
        t.draw_parts(&renderer, w, h, 1.0, Color::WHITE, None, |c, _| c.fill_rect(RectF::new(0.0, 0.0, w as f32, h as f32), 0.0, &Color::WHITE.into())).expect("quadro");
    };
    draw(&mut target);
    let secs: u64 = std::env::var("AYLIS_HDR_PROBE_SECS").ok().and_then(|s| s.parse().ok()).unwrap_or(30);
    eprintln!("bits {}, folga {:.2} (branco do SDR ≈ {:.0} nits, se o pico é o que o monitor informa)", target.bits(), target.hdr_headroom(), 417.7 / target.hdr_headroom());
    let start = std::time::Instant::now();
    let mut last = target.hdr_headroom();
    let mut seen = 0;
    while start.elapsed().as_secs() < secs {
        let mut m = MSG::default();
        // SAFETY: a fila desta thread; a mensagem é local.
        while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
            unsafe {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
        let notices = NOTICES.load(Ordering::Relaxed);
        if notices != seen {
            seen = notices;
            let changed = target.recheck_hdr();
            eprintln!("  depois do aviso: mudou {changed}, folga {:.2}", target.hdr_headroom());
            draw(&mut target);
        }
        // Sem aviso: o que a leitura direta diz (para saber se o branco mudou sem aviso).
        if start.elapsed().as_millis() % 1000 < 20 {
            target.recheck_hdr();
            let now = target.hdr_headroom();
            if (now - last).abs() > 0.001 {
                eprintln!("{:>5.1} s: a folga mudou para {now:.2} (branco ≈ {:.0} nits); avisos até agora: {notices}", start.elapsed().as_secs_f32(), 417.7 / now);
                last = now;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    eprintln!("avisos recebidos: {}", NOTICES.load(Ordering::Relaxed));
    drop(target);
    // SAFETY: a janela criada acima.
    unsafe {
        let _ = DestroyWindow(hwnd);
    }
}
