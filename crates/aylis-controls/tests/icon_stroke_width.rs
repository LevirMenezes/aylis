//! O `stroke_width` do controle `Icon` e o `Ui::icon_rgba` (também pelo `invoke`), desenhados
//! fora da tela pelo Skia e, no Windows, pelo Direct2D: os dois dão o mesmo ícone.

use aylis_controls::{Form, IconView};
use aylis_core::platform::OffscreenService;
use aylis_core::*;

struct SkiaOffscreen;

impl OffscreenService for SkiaOffscreen {
    fn render_png(&self, _: u32, _: u32, _: f32, _: Color, _: &mut dyn FnMut(&mut dyn Canvas)) -> Option<Vec<u8>> {
        None
    }

    fn render_rgba(&self, width: u32, height: u32, scale: f32, background: Color, paint: &mut dyn FnMut(&mut dyn Canvas)) -> Option<Vec<u8>> {
        aylis_skia::SkiaRenderer::new().render_rgba(width, height, scale, background, |c| paint(c))
    }
}

#[cfg(windows)]
struct D2dOffscreen;

#[cfg(windows)]
impl OffscreenService for D2dOffscreen {
    fn render_png(&self, _: u32, _: u32, _: f32, _: Color, _: &mut dyn FnMut(&mut dyn Canvas)) -> Option<Vec<u8>> {
        None
    }

    fn render_rgba(&self, width: u32, height: u32, scale: f32, background: Color, paint: &mut dyn FnMut(&mut dyn Canvas)) -> Option<Vec<u8>> {
        aylis_d2d::D2dRenderer::new().ok()?.render_rgba(width, height, scale, background, |c| paint(c))
    }
}

/// Um pacote de traço (`# stroke: 2`) e um preenchido com a regra par-ímpar.
const STROKE_PACK: &str = "# aylis-icons 1\n# view: 0 0 24 24\n# stroke: 2\nlinha\tM4 12H20\nfina\tM4 12H20\t1\n";
const RING_PACK: &str = "# aylis-icons 1\n# view: 0 0 24 24\n# fill-rule: evenodd\nanel\tM2 2H22V22H2ZM7 7H17V17H7Z\n";

fn ui_with(offscreen: Box<dyn OffscreenService>) -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    ui.services_mut().offscreen = Some(offscreen);
    ui.register_icon_pack("traco", STROKE_PACK).unwrap();
    ui.register_icon_pack("par", RING_PACK).unwrap();
    let form = ui.add_root(Form::new("f", 100.0, 100.0));
    ui.show(form).unwrap();
    (ui, form)
}

/// Quantos pixels têm alguma tinta (alfa > 0).
fn inked(rgba: &[u8]) -> usize {
    rgba.chunks(4).filter(|p| p[3] > 0).count()
}

/// O alfa do pixel (x, y) de uma imagem `side` × `side`.
fn alpha(rgba: &[u8], side: u32, x: u32, y: u32) -> u8 {
    rgba[((y * side + x) * 4 + 3) as usize]
}

#[test]
fn the_icon_stroke_width_property_is_registered_by_name_in_appearance() {
    let (mut ui, form) = ui_with(Box::new(SkiaOffscreen));
    let icon = ui.add(IconView::new("traco:linha"), form);
    let info = ui.prop_infos(icon).into_iter().find(|p| p.name == "stroke_width").expect("stroke_width no registro");
    assert_eq!((info.kind, info.category), (PropKind::Float, "Appearance"));
    assert_eq!(ui.get_prop(icon, "stroke_width").unwrap().to_f64().unwrap(), 0.0);
    ui.set_prop(icon, "stroke_width", 1.5).unwrap();
    assert_eq!(ui.get_prop(icon, "stroke_width").unwrap().to_f64().unwrap(), 1.5);
}

/// A linha horizontal de `traco:linha` desenhada pelo controle num quadrado de 48: a altura
/// da faixa pintada na coluna do meio.
fn painted_height(offscreen: Box<dyn OffscreenService>, stroke_width: f32) -> usize {
    let (mut ui, form) = ui_with(offscreen);
    let icon = ui.add(IconView::new("traco:linha"), form);
    ui.control_mut(icon).unwrap().set_position(0.0, 0.0).set_size(48.0, 48.0);
    ui.set_prop(icon, "color", Color::BLACK).unwrap();
    ui.set_prop(icon, "stroke_width", stroke_width as f64).unwrap();
    let (w, h, rgba) = ui.render_rgba(icon, RectF::new(0.0, 0.0, 48.0, 48.0), 1.0).expect("desenho fora da tela");
    assert_eq!((w, h), (48, 48));
    (0..48).filter(|y| alpha(&rgba, 48, 24, *y) > 128).count()
}

#[test]
fn the_icon_control_draws_the_stroke_with_its_stroke_width() {
    // 0: a do pacote (2 na grade de 24 = 4 pixels em 48); 1 → 2 pixels; 4 → 8 pixels.
    assert_eq!(painted_height(Box::new(SkiaOffscreen), 0.0), 4);
    assert_eq!(painted_height(Box::new(SkiaOffscreen), 1.0), 2);
    assert_eq!(painted_height(Box::new(SkiaOffscreen), 4.0), 8);
    #[cfg(windows)]
    {
        assert_eq!(painted_height(Box::new(D2dOffscreen), 0.0), 4);
        assert_eq!(painted_height(Box::new(D2dOffscreen), 4.0), 8);
    }
}

fn check_icon_rgba(offscreen: Box<dyn OffscreenService>) -> Vec<u8> {
    let (mut ui, form) = ui_with(offscreen);
    // Nome que não existe: None.
    assert!(ui.icon_rgba("traco:nenhum", Color::BLACK, 24).is_none());
    assert!(ui.icon_rgba("plus", Color::BLACK, 0).is_none());

    let red = Color::rgb(255, 0, 0);
    let rgba = ui.icon_rgba("plus", red, 24).expect("o ícone do Aylis");
    assert_eq!(rgba.len(), 24 * 24 * 4);
    // O centro do "+" é pintado na cor pedida, sem pré-multiplicar; o canto fica transparente.
    let center = &rgba[((12 * 24 + 12) * 4) as usize..][..4];
    assert_eq!(center, [255, 0, 0, 255], "o centro");
    assert_eq!(alpha(&rgba, 24, 0, 0), 0, "o canto");

    // A coluna de espessura: a linha fina pinta menos que a do pacote.
    let thick = ui.icon_rgba("traco:linha", Color::BLACK, 48).unwrap();
    let thin = ui.icon_rgba("traco:fina", Color::BLACK, 48).unwrap();
    assert!(inked(&thin) < inked(&thick), "{} {}", inked(&thin), inked(&thick));

    // A regra par-ímpar: o meio do anel fica vazado; a borda, pintada.
    let ring = ui.icon_rgba("par:anel", Color::BLACK, 24).unwrap();
    assert_eq!(alpha(&ring, 24, 12, 12), 0, "o furo");
    assert_eq!(alpha(&ring, 24, 4, 12), 255, "a borda");

    // Pelo `invoke` de um `Icon` (o protocolo): os mesmos pixels em base64.
    let icon = ui.add(IconView::new("star"), form);
    let args = [PropValue::String("plus".into()), PropValue::String("#FF0000".into()), PropValue::Int(24)];
    assert_eq!(ui.invoke(icon, "icon_rgba", &args), Ok(PropValue::String(image::encode_base64(&rgba))));
    assert!(ui.invoke(icon, "icon_rgba", &[PropValue::String("nenhum:x".into()), PropValue::Color(red), PropValue::Int(24)]).is_err());
    assert!(ui.invoke(icon, "icon_rgba", &[PropValue::String("plus".into())]).is_err());
    let method = ui.component(icon).unwrap().methods().iter().find(|m| m.name == "icon_rgba").expect("declarado em methods");
    assert_eq!(method.args, [PropKind::String, PropKind::Color, PropKind::Int]);
    ring
}

#[test]
fn icon_rgba_draws_a_named_icon_offscreen() {
    let skia = check_icon_rgba(Box::new(SkiaOffscreen));
    #[cfg(windows)]
    {
        // O anel par-ímpar (só retas) sai igual nos dois renderizadores.
        let d2d = check_icon_rgba(Box::new(D2dOffscreen));
        assert_eq!(skia, d2d);
    }
    let _ = skia;
}
