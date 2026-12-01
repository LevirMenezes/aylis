//! O Skia na GPU lê os quadros em pixels sem cópia (30/11): ele sobe a textura só no `flush`,
//! no fim da pintura, e o app pode soltar o quadro antes disso (o `VideoPlayer` solta o
//! anterior no meio da pintura). Confere, no OpenGL fora da tela, que cada pintura mostra o
//! quadro novo de cada player e que nenhum quadro é copiado.

use aylis_core::{Canvas, Color, Image, RectF};

const PLAYERS: usize = 9;
const FRAMES: usize = 20;
const W: u32 = 32;
const H: u32 = 24;

fn color(f: usize, p: usize) -> [u8; 3] {
    let n = f * PLAYERS + p;
    [(n * 37 % 256) as u8, (n * 11 % 256) as u8, (255 - n * 5 % 256) as u8]
}

/// A cor da imagem temporária da pintura `f`.
fn temporary(f: usize) -> [u8; 3] {
    [(200 - f * 3) as u8, (f * 9) as u8, 77]
}

fn main() {
    let result = aylis_platform_winit::with_offscreen_gl(|gl| {
        let renderer = aylis_skia::SkiaRenderer::new();
        let before = aylis_skia::pixel_copies();
        let mut shown: Vec<Option<Image>> = vec![None; PLAYERS];
        let mut wrong = Vec::new();
        for f in 0..FRAMES {
            let next: Vec<Image> = (0..PLAYERS)
                .map(|p| {
                    let [b, g, r] = color(f, p);
                    Image::bgra(W, H, (0..W * H).flat_map(|_| [b, g, r, 255]).collect())
                })
                .collect();
            let Some(rgba) = gl.render_rgba(&renderer, W * 3, H * 3, 1.0, Color::BLACK, |canvas: &mut aylis_skia::SkiaCanvas<'_>| {
                for (p, image) in next.iter().enumerate() {
                    shown[p] = Some(image.clone()); // o anterior deste player morre aqui
                    let (x, y) = ((p as u32 % 3 * W) as f32, (p as u32 / 3 * H) as f32);
                    canvas.draw_image(image, RectF::new(0.0, 0.0, W as f32, H as f32), RectF::new(x, y, W as f32, H as f32), 1.0);
                }
                // O pior caso: uma imagem criada, desenhada e solta dentro da pintura, antes do
                // `flush` (por cima do player 0).
                let [b, g, r] = temporary(f);
                let temp = Image::bgra(W, H, (0..W * H).flat_map(|_| [b, g, r, 255]).collect());
                canvas.draw_image(&temp, RectF::new(0.0, 0.0, W as f32, H as f32), RectF::new(0.0, 0.0, W as f32, H as f32), 1.0);
                drop(temp);
            }) else {
                return Err("a pintura na GPU falhou".to_string());
            };
            for p in 0..PLAYERS {
                let (x, y) = (p as u32 % 3 * W + W / 2, p as u32 / 3 * H + H / 2);
                let i = ((y * W * 3 + x) * 4) as usize;
                let [b, g, r] = if p == 0 { temporary(f) } else { color(f, p) };
                if rgba[i..i + 3] != [r, g, b] {
                    wrong.push(format!("quadro {f}, player {p}: {:?} em vez de {:?}", &rgba[i..i + 3], [r, g, b]));
                }
            }
        }
        Ok((aylis_skia::pixel_copies() - before, wrong))
    });
    let (copies, wrong) = match result {
        Ok(Ok(r)) => r,
        Ok(Err(e)) => panic!("{e}"),
        Err(e) => {
            // Sem OpenGL (uma sessão sem placa): nada a conferir.
            println!("skia_frame_reuse: pulou ({e})");
            return;
        }
    };
    assert!(wrong.is_empty(), "cores erradas: {wrong:?}");
    assert_eq!(copies, 0, "{copies} cópias para {} quadros de {PLAYERS} players", FRAMES * PLAYERS);
    println!("skia_frame_reuse: ok ({} quadros sem cópia)", FRAMES * PLAYERS);
}
