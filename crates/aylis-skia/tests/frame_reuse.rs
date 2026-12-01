//! O Skia lê os quadros em pixels sem cópia (30/11), no fluxo do `VideoPlayer`: o player solta
//! o quadro anterior no meio da pintura, ao trocar para o novo. Antes, cada quadro era copiado
//! para um `sk::Data` novo (81 vídeos: ~1.200 cópias de 230 KB por segundo). Com o
//! `frame_reuse_kb` em 0, uma cópia por quadro (o jeito de desligar). E cada pintura mostra o
//! quadro novo de cada player.
//!
//! Um teste só neste arquivo: o contador de cópias e o limite são do processo inteiro.

use aylis_core::{Canvas, Color, Image, RectF};

const PLAYERS: usize = 9;
const FRAMES: usize = 20;
const W: u32 = 32;
const H: u32 = 24;

/// A cor (B, G, R) do quadro `f` do player `p`: diferente em cada um.
fn color(f: usize, p: usize) -> [u8; 3] {
    let n = f * PLAYERS + p;
    [(n * 37 % 256) as u8, (n * 11 % 256) as u8, (255 - n * 5 % 256) as u8]
}

/// Pinta os `FRAMES` quadros dos players e confere a cor de cada um na pintura; devolve
/// quantas cópias de pixels o Skia fez.
fn run(renderer: &aylis_skia::SkiaRenderer) -> u64 {
    let before = aylis_skia::pixel_copies();
    let mut shown: Vec<Option<Image>> = vec![None; PLAYERS];
    for f in 0..FRAMES {
        let next: Vec<Image> = (0..PLAYERS)
            .map(|p| {
                let [b, g, r] = color(f, p);
                Image::bgra(W, H, (0..W * H).flat_map(|_| [b, g, r, 255]).collect())
            })
            .collect();
        let rgba = renderer
            .render_rgba(W * 3, H * 3, 1.0, Color::BLACK, |canvas| {
                for (p, image) in next.iter().enumerate() {
                    shown[p] = Some(image.clone()); // o anterior deste player morre aqui
                    let (x, y) = ((p as u32 % 3 * W) as f32, (p as u32 / 3 * H) as f32);
                    canvas.draw_image(image, RectF::new(0.0, 0.0, W as f32, H as f32), RectF::new(x, y, W as f32, H as f32), 1.0);
                }
            })
            .expect("pintura");
        for p in 0..PLAYERS {
            let (x, y) = (p as u32 % 3 * W + W / 2, p as u32 / 3 * H + H / 2);
            let i = ((y * W * 3 + x) * 4) as usize;
            let [b, g, r] = color(f, p);
            assert_eq!(&rgba[i..i + 3], &[r, g, b], "quadro {f}, player {p}: a cor do quadro novo");
        }
    }
    aylis_skia::pixel_copies() - before
}

#[test]
fn frames_are_read_without_a_copy_and_the_limit_turns_it_off() {
    let renderer = aylis_skia::SkiaRenderer::new();
    aylis_core::image_cache::set_frame_reuse_kb(aylis_core::image_cache::DEFAULT_FRAME_REUSE_KB);
    let copies = run(&renderer);
    assert_eq!(copies, 0, "{copies} cópias para {} quadros de {PLAYERS} players", FRAMES * PLAYERS);

    aylis_core::image_cache::set_frame_reuse_kb(0);
    let copies = run(&renderer);
    aylis_core::image_cache::set_frame_reuse_kb(aylis_core::image_cache::DEFAULT_FRAME_REUSE_KB);
    assert_eq!(copies, (FRAMES * PLAYERS) as u64, "desligado, cada quadro é copiado");
}
