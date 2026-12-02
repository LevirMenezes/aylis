//! O U+FE0F (o pedido de emoji colorido) depois de um caractere que a fonte do texto também
//! tem (`❤`, U+2764): o emoji sai colorido no Direct2D e no Skia, como no navegador. Antes, a
//! fonte pedida desenhava o coração dela, preto.
#![cfg(windows)]

use aylis_core::{Canvas, Color, FontSpec, RectF, TextStyle};

/// Pixels com cor de verdade (o preto sobre branco só dá cinzas, mesmo na borda das letras).
fn colored(px: &[u8]) -> usize {
    px.chunks(4)
        .filter(|p| {
            let (r, g, b) = (p[0] as i32, p[1] as i32, p[2] as i32);
            (r - g).abs() + (g - b).abs() + (r - b).abs() > 60
        })
        .count()
}

fn style(font: &FontSpec) -> TextStyle {
    let mut s = TextStyle::default();
    s.font = font.clone();
    s.font.size = 32.0;
    s.color = Color::BLACK;
    s
}

/// A fonte padrão do tema (a de um `Label`), a do `TextStyle`, a Segoe UI e uma fonte que tem o
/// `❤` sem cor (a Segoe UI Symbol).
fn fonts() -> Vec<FontSpec> {
    let ui = aylis_core::Ui::new();
    let mut theme = ui.theme().fonts.get("default").cloned().unwrap_or_default();
    theme.family = ui.resolve_font(&theme.family);
    vec![theme, FontSpec::default(), FontSpec::new("Segoe UI", 32.0), FontSpec::new("Segoe UI Symbol", 32.0)]
}

#[test]
fn the_emoji_variation_selector_draws_in_color() {
    let d2d = aylis_d2d::D2dRenderer::new().unwrap();
    let skia = aylis_skia::SkiaRenderer::new();
    for font in fonts() {
        for text in ["\u{2764}\u{FE0F}", "A \u{2764}\u{FE0F} B", "\u{263A}\u{FE0F}"] {
            let a = d2d.render_rgba(200, 60, 1.0, Color::WHITE, |c| c.draw_text(text, RectF::new(4.0, 0.0, 192.0, 60.0), &style(&font))).unwrap();
            let b = skia.render_rgba(200, 60, 1.0, Color::WHITE, |c| c.draw_text(text, RectF::new(4.0, 0.0, 192.0, 60.0), &style(&font))).unwrap();
            for (name, px) in [("Direct2D", &a), ("Skia", &b)] {
                assert!(colored(px) > 100, "{name}, fonte {:?}: {text:?} colorido ({} pixels)", font.family, colored(px));
            }
        }
        // Sem o U+FE0F, o `❤` segue na apresentação de texto (sem cor).
        for (name, px) in [
            ("Direct2D", d2d.render_rgba(200, 60, 1.0, Color::WHITE, |c| c.draw_text("\u{2764}", RectF::new(4.0, 0.0, 192.0, 60.0), &style(&font))).unwrap()),
            ("Skia", skia.render_rgba(200, 60, 1.0, Color::WHITE, |c| c.draw_text("\u{2764}", RectF::new(4.0, 0.0, 192.0, 60.0), &style(&font))).unwrap()),
        ] {
            assert_eq!(colored(&px), 0, "{name}, fonte {:?}: o coração sem U+FE0F na cor do texto", font.family);
        }
    }
}
