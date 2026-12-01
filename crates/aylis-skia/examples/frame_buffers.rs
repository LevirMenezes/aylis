//! Mede o custo de mostrar quadros em pixels novos (câmera, vídeo) no Skia da CPU, no fluxo do
//! `VideoPlayer` (o quadro anterior solto dentro da pintura seguinte), com e sem a leitura sem
//! cópia (o `frame_reuse_kb`; `0` desliga).
//!
//! `cargo run --release -p aylis-skia --example frame_buffers [quadros] [largura] [altura] [vídeos] [limite_kb]`
//!
//! A última linha, `AYLIS_SKIA_FRAMES`, tem o tempo médio por pintura e as cópias feitas.

use aylis_core::{Canvas, Color, Image, RectF};

fn main() {
    let args: Vec<u32> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    let frames = args.first().copied().unwrap_or(300).max(2);
    let (width, height) = (args.get(1).copied().unwrap_or(1440), args.get(2).copied().unwrap_or(720));
    let videos = args.get(3).copied().unwrap_or(81).max(1);
    if let Some(&kb) = args.get(4) {
        aylis_core::image_cache::set_frame_reuse_kb(kb);
    }
    let cols = (videos as f32).sqrt().ceil() as u32;
    let rows = videos.div_ceil(cols);
    let (cw, ch) = (width / cols, height / rows);
    let renderer = aylis_skia::SkiaRenderer::new();
    let mut target = vec![0u32; (width * height) as usize];
    // Um conteúdo diferente por quadro, sem pagar a geração dentro da medida.
    let base: Vec<u8> = (0..cw * ch * 4).map(|i| (i % 251) as u8).collect();
    let mut shown: Vec<Option<Image>> = vec![None; videos as usize];
    let mut total = std::time::Duration::ZERO;
    for f in 0..frames {
        let next: Vec<Image> = (0..videos)
            .map(|v| {
                let mut pixels = base.clone();
                pixels[0] = (f + v) as u8;
                Image::bgra(cw, ch, pixels)
            })
            .collect();
        let start = std::time::Instant::now();
        renderer.render_to_pixels(&mut target, width, height, 1.0, Color::BLACK, |canvas| {
            for (i, image) in next.iter().enumerate() {
                shown[i] = Some(image.clone()); // o anterior deste vídeo morre aqui
                let (x, y) = ((i as u32 % cols * cw) as f32, (i as u32 / cols * ch) as f32);
                canvas.draw_image(image, RectF::new(0.0, 0.0, cw as f32, ch as f32), RectF::new(x, y, cw as f32, ch as f32), 1.0);
            }
        });
        // A primeira pintura paga a criação de tudo: fica fora da média.
        if f > 0 {
            total += start.elapsed();
        }
    }
    let per = total.as_secs_f64() * 1000.0 / (frames - 1) as f64;
    println!("{frames} pinturas {width}x{height}, {videos} vídeo(s) de {cw}x{ch}: {per:.3} ms por pintura");
    println!("AYLIS_SKIA_FRAMES ms={per:.4} copias={}", aylis_skia::pixel_copies());
}
