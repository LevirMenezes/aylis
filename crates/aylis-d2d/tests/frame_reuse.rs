//! O bitmap do quadro anterior reaproveitado como no `VideoPlayer` (30/11): o player solta o
//! quadro anterior no meio da pintura (quando troca para o novo), e não entre uma pintura e
//! outra como o exemplo `camera_frames`. Antes, o `insert` do quadro novo no cache descartava o
//! bitmap do anterior antes de ele virar reserva, e o Direct2D criava um bitmap na placa por
//! quadro (81 vídeos: ~1.200 por segundo). Com o `frame_reuse_kb` em 0, continua criando um por
//! quadro (o jeito de desligar).
//!
//! Um teste só neste arquivo: o contador de bitmaps criados é do processo inteiro.

#[cfg(windows)]
#[test]
fn frames_dropped_during_the_paint_reuse_the_previous_bitmap_and_the_limit_turns_it_off() {
    use aylis_core::{Canvas, Color, Image, RectF};
    use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_POPUP};
    use windows::core::w;

    const PLAYERS: usize = 9;
    const FRAMES: usize = 20;
    let (cw, ch) = (160u32, 90u32);
    // SAFETY: uma janela escondida da classe pronta "STATIC", destruída no fim.
    let hwnd = unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!(""), WS_POPUP, 0, 0, 480, 270, None, None, None, None) }.expect("janela");
    let renderer = aylis_d2d::D2dRenderer::new().expect("Direct2D");
    let mut target = renderer.hwnd_target(hwnd.0 as isize, 480, 270, false).expect("alvo da janela");
    let base: Vec<u8> = (0..cw * ch * 4).map(|i| (i % 251) as u8).collect();

    // Os quadros de cada player: o anterior fica vivo até a pintura seguinte, que o solta antes
    // de desenhar o novo (o `advance` do `VideoPlayer`).
    let run = |target: &mut aylis_d2d::HwndTarget| -> u64 {
        let before = aylis_d2d::pixel_bitmaps_created();
        let mut shown: Vec<Option<Image>> = vec![None; PLAYERS];
        for f in 0..FRAMES {
            let next: Vec<Image> = (0..PLAYERS)
                .map(|p| {
                    let mut pixels = base.clone();
                    pixels[0] = (f * PLAYERS + p) as u8;
                    Image::bgra(cw, ch, pixels)
                })
                .collect();
            target
                .draw(&renderer, 480, 270, 1.0, Color::BLACK, None, |canvas, _| {
                    for (p, image) in next.iter().enumerate() {
                        shown[p] = Some(image.clone()); // o anterior deste player morre aqui
                        let (x, y) = ((p as u32 % 3) * cw, (p as u32 / 3) * ch);
                        let src = RectF::new(0.0, 0.0, cw as f32, ch as f32);
                        canvas.draw_image(image, src, RectF::new(x as f32, y as f32, cw as f32, ch as f32), 1.0);
                    }
                })
                .expect("quadro");
        }
        aylis_d2d::pixel_bitmaps_created() - before
    };

    // Reaproveitando (o padrão do projeto): os bitmaps das duas primeiras pinturas (o soltado
    // só serve a partir da pintura seguinte) e depois nenhum.
    target.set_frame_reuse_kb(None);
    let created = run(&mut target);
    assert!(created <= 3 * PLAYERS as u64, "{created} bitmaps criados para {} quadros de {PLAYERS} players", FRAMES * PLAYERS);

    // Desligado (`frame_reuse_kb` 0 no form): um bitmap por quadro.
    target.set_frame_reuse_kb(Some(0));
    let created = run(&mut target);
    assert_eq!(created, (FRAMES * PLAYERS) as u64, "desligado, cada quadro cria o seu");

    // SAFETY: a janela criada acima.
    unsafe {
        let _ = DestroyWindow(hwnd);
    }
}
