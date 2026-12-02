//! As cores do PDF no `DocViewer` vêm do tema (o fundo atrás das páginas e a pílula da página
//! atual), como as da planilha e do texto.

use aylis_core::pages::{Op, RecordingCanvas};
use aylis_core::*;
use aylis_docview::DocViewer;

/// Pinta o PDF de teste no tema dado e devolve os preenchimentos e a cor do texto da pílula.
fn paint(theme: Theme) -> (Vec<Color>, Option<Color>) {
    let mut ui = Ui::new();
    ui.set_theme(theme);
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/sample.pdf");
    let viewer = ui.add_root(DocViewer::new(file.display().to_string()));
    ui.control_mut(viewer).unwrap().set_rect(0.0, 0.0, 600.0, 400.0);
    // Lido na hora, para pintar o PDF já aberto.
    ui.set_prop(viewer, "async_load", false).unwrap();
    DocViewer::load(&mut ui, viewer);
    ui.layout();
    let mut canvas = RecordingCanvas::new(None);
    ui.paint(viewer, &mut canvas);
    let fills = canvas.ops.iter().filter_map(|op| if let Op::FillRect { color, .. } = op { Some(*color) } else { None }).collect();
    let pill = canvas.ops.iter().find_map(|op| match op {
        Op::Text { text, style, .. } if text.contains(" / ") => Some(style.color),
        _ => None,
    });
    (fills, pill)
}

#[test]
fn the_pdf_backdrop_and_page_pill_follow_the_theme() {
    for theme in [Theme::light(), Theme::dark()] {
        let (background, text, surface, surface_2) = (theme.color("background"), theme.color("text"), theme.color("surface"), theme.color("surface_2"));
        let dark = theme.dark;
        let (fills, pill) = paint(theme);
        assert!(!fills.contains(&Color::rgb(0x52, 0x56, 0x5D)), "sem o cinza fixo: {fills:?}");
        assert_eq!(fills.first(), Some(&background), "o fundo atrás das páginas");
        let (pill_fill, pill_text) = if dark { (surface_2, text) } else { (text, surface) };
        assert!(fills.contains(&pill_fill), "o fundo da pílula: {fills:?}");
        assert_eq!(pill, Some(pill_text), "o texto da pílula");
    }
}
