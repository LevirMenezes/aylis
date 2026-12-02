//! Os cabeçalhos do pacote de ícones: `# stroke:` (caminhos em traço), `# fill-rule: evenodd`,
//! a terceira coluna (a espessura de um ícone só) e o `subset` que os mantém.

use aylis_core::icons::{Icon, parse_pack};
use aylis_core::*;

/// Guarda o que o ícone pede ao canvas: os preenchimentos (com a regra) e as espessuras.
#[derive(Default)]
struct Calls {
    fills: Vec<bool>,
    strokes: Vec<f32>,
}

impl Canvas for Calls {
    fn save(&mut self) {}
    fn restore(&mut self) {}
    fn translate(&mut self, _: f32, _: f32) {}
    fn scale(&mut self, _: f32, _: f32) {}
    fn rotate(&mut self, _: f32) {}
    fn clip_rect(&mut self, _: RectF) {}
    fn save_layer(&mut self, _: f32) {}
    fn fill_rect(&mut self, _: RectF, _: f32, _: &Brush) {}
    fn stroke_rect(&mut self, _: RectF, _: f32, _: &Stroke) {}
    fn fill_ellipse(&mut self, _: RectF, _: &Brush) {}
    fn stroke_ellipse(&mut self, _: RectF, _: &Stroke) {}
    fn draw_line(&mut self, _: PointF, _: PointF, _: &Stroke) {}
    fn draw_text(&mut self, _: &str, _: RectF, _: &TextStyle) {}
    fn measure_text(&mut self, _: &str, _: &TextStyle) -> SizeF {
        SizeF::new(0.0, 0.0)
    }
    fn fill_path(&mut self, path: &Path, _: &Brush) {
        self.fills.push(path.even_odd);
    }
    fn stroke_path(&mut self, _: &Path, stroke: &Stroke) {
        self.strokes.push(stroke.width);
    }
}

fn draw(icon: &Icon, side: f32, width: f32) -> Calls {
    let mut c = Calls::default();
    icon.draw_with_width(&mut c, RectF::new(0.0, 0.0, side, side), Color::BLACK, width);
    c
}

const STROKE_PACK: &str = "# aylis-icons 1\n# title: Traço\n# license: MIT\n# view: 0 0 24 24\n# stroke: 1.5\n#| a licença\nseta\tM5 12h14M13 6l6 6-6 6\nfina\tM4 4L20 20\t0.5\ncheio\tM4 4h16v16H4Z\t0\n";

#[test]
fn a_stroke_pack_draws_its_paths_as_strokes_with_the_header_width() {
    let pack = parse_pack(STROKE_PACK).unwrap();
    assert_eq!(pack.stroke, Some(1.5));
    let seta = pack.icon("seta").unwrap();
    assert!(seta.fill.is_empty() && !seta.stroke.is_empty());
    assert_eq!(seta.stroke_width, 1.5);
    // Em 48 pixels (o dobro da grade), o traço de 1,5 vira 3.
    let calls = draw(&seta, 48.0, 0.0);
    assert_eq!(calls.strokes, [3.0]);
    assert!(calls.fills.is_empty());
}

#[test]
fn the_third_column_gives_the_width_of_one_icon_and_zero_keeps_it_filled() {
    let pack = parse_pack(STROKE_PACK).unwrap();
    let fina = pack.icon("fina").unwrap();
    assert_eq!(fina.stroke_width, 0.5);
    assert_eq!(draw(&fina, 48.0, 0.0).strokes, [1.0]);
    let cheio = pack.icon("cheio").unwrap();
    assert!(cheio.stroke.is_empty() && !cheio.fill.is_empty(), "0 na coluna: preenchido");
    // Num pacote preenchido (sem `# stroke:`), a coluna também faz um ícone de traço.
    let filled = parse_pack("# aylis-icons 1\n# view: 0 0 24 24\nx\tM4 4L20 20\t2.5\ny\tM4 4h16v16H4Z\n").unwrap();
    assert_eq!(filled.icon("x").unwrap().stroke_width, 2.5);
    assert!(filled.icon("y").unwrap().stroke.is_empty());
    // A coluna que não é número não monta o ícone.
    assert!(filled.build("M4 4L20 20\tlargo").is_none());
}

#[test]
fn the_view_box_scales_the_stroke_width_with_the_icon() {
    // Num `viewBox` de 960, a espessura 80 é 2 na grade de 24.
    let pack = parse_pack("# aylis-icons 1\n# view: 0 -960 960 960\n# stroke: 80\nl\tM100-100L860-860\n").unwrap();
    let icon = pack.icon("l").unwrap();
    assert_eq!(icon.size, 960.0);
    assert_eq!(draw(&icon, 24.0, 0.0).strokes, [2.0]);
}

#[test]
fn the_width_passed_to_draw_replaces_the_icon_width_and_zero_keeps_today() {
    // O de sempre: `size / 12` (2 na grade de 24), escalado.
    let builtin = icons::builtin("plus").unwrap();
    assert_eq!(builtin.stroke_width, 0.0);
    assert_eq!(draw(builtin, 24.0, 0.0).strokes, [2.0]);
    assert_eq!(draw(builtin, 48.0, 0.0).strokes, [4.0]);
    assert_eq!(draw(builtin, 48.0, 1.0).strokes, [2.0]);
    // Nunca mais fino que 1 pixel.
    assert_eq!(draw(builtin, 12.0, 0.5).strokes, [1.0]);
    // O do pacote também é trocado.
    let pack = parse_pack(STROKE_PACK).unwrap();
    assert_eq!(draw(&pack.icon("seta").unwrap(), 24.0, 3.0).strokes, [3.0]);
}

#[test]
fn fill_rule_evenodd_reaches_the_filled_paths() {
    let ring = "M2 2h20v20H2ZM7 7h10v10H7Z";
    let pack = parse_pack(&format!("# aylis-icons 1\n# view: 0 0 24 24\n# fill-rule: evenodd\nanel\t{ring}\n")).unwrap();
    assert!(pack.even_odd);
    assert_eq!(draw(&pack.icon("anel").unwrap(), 24.0, 0.0).fills, [true]);
    // O padrão continua o de hoje (nonzero), e `nonzero` escrito também vale.
    let plain = parse_pack(&format!("# aylis-icons 1\nanel\t{ring}\n")).unwrap();
    assert_eq!(draw(&plain.icon("anel").unwrap(), 24.0, 0.0).fills, [false]);
    assert!(!parse_pack("# aylis-icons 1\n# fill-rule: nonzero\n").unwrap().even_odd);
}

#[test]
fn bad_headers_are_errors() {
    assert!(parse_pack("# aylis-icons 1\n# stroke: grosso\n").is_err());
    assert!(parse_pack("# aylis-icons 1\n# stroke: 0\n").is_err());
    assert!(parse_pack("# aylis-icons 1\n# fill-rule: winding\n").is_err());
}

#[test]
fn the_subset_keeps_the_headers_and_the_width_column() {
    let pack = parse_pack(STROKE_PACK).unwrap();
    let text = pack.subset(&["fina", "cheio"]);
    assert!(text.contains("# stroke: 1.5\n"), "{text}");
    assert!(text.contains("fina\tM4 4L20 20\t0.5\n"), "{text}");
    assert!(text.contains("cheio\tM4 4h16v16H4Z\t0\n"), "{text}");
    assert!(!text.contains("seta"), "{text}");
    assert!(text.contains("#| a licença"));
    let back = parse_pack(&text).unwrap();
    assert_eq!(back.stroke, Some(1.5));
    assert_eq!(back.icon("fina").unwrap().stroke_width, 0.5);

    let even = parse_pack("# aylis-icons 1\n# fill-rule: evenodd\na\tM2 2h20v20H2Z\nb\tM2 2h2v2H2Z\n").unwrap();
    let text = even.subset(&["a"]);
    assert!(text.contains("# fill-rule: evenodd\n") && !text.contains("# stroke:"), "{text}");
    assert!(parse_pack(&text).unwrap().even_odd);
    // Sem os cabeçalhos novos, o subconjunto não ganha nenhum.
    let plain = parse_pack("# aylis-icons 1\na\tM2 2h20v20H2Z\n").unwrap().subset(&["a"]);
    assert!(!plain.contains("# stroke") && !plain.contains("# fill-rule"), "{plain}");
}

#[test]
fn a_ui_registers_a_stroke_pack() {
    let mut ui = Ui::new();
    assert_eq!(ui.register_icon_pack("traco", STROKE_PACK).unwrap(), 3);
    assert_eq!(ui.icon("traco:seta").unwrap().stroke_width, 1.5);
    assert!(ui.icon("traco:cheio").unwrap().stroke.is_empty());
    // Sem o desenho fora da tela, o `icon_rgba` não tem como desenhar.
    assert!(ui.icon_rgba("traco:seta", Color::BLACK, 16).is_none());
}
