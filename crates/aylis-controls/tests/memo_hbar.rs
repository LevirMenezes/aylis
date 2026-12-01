//! O Memo sem quebra com uma linha mais larga que a caixa: a barra de rolagem horizontal ocupa
//! a faixa de baixo, e a rolagem vertical conta só a altura acima dela. No fim do texto (pelo
//! `go_to_line` ou pela roda), a última linha aparece inteira acima da barra, com a faixa
//! reservada (`scroll_gutter`, o padrão) ou com a barra por cima do texto.

use aylis_controls::{Form, Memo};
use aylis_core::pages::{Op, RecordingCanvas};
use aylis_core::*;

const LAST: &str = "== ÚLTIMA LINHA ==";

fn memo_with_long_line(ui: &mut Ui, gutter: bool) -> (ComponentId, ComponentId) {
    aylis_controls::register(ui);
    let form = ui.add_root(Form::new("f", 400.0, 220.0));
    let mut lines: Vec<String> = (1..=40).map(|i| format!("linha {i}")).collect();
    lines.push("uma linha bem longa ".repeat(20));
    lines.push(LAST.into());
    let mut memo = Memo::new(lines.join("\n"));
    // Fora do foco, as linhas longas terminam em "…" e não rolam de lado: sem o corte, rolam.
    memo.trimming = Trimming::None;
    memo.scroll_gutter = gutter;
    let memo = ui.add(memo, form);
    ui.control_mut(memo).unwrap().set_rect(10.0, 10.0, 380.0, 200.0);
    ui.layout();
    (form, memo)
}

struct Painted {
    /// A base da última linha (`INFINITY` se ela não foi pintada).
    last_bottom: f32,
    /// O topo do trilho da barra horizontal (o polegar fica 2 px abaixo dele).
    bar_top: f32,
    /// O recorte do texto.
    clip: RectF,
}

fn paint(ui: &mut Ui, form: ComponentId) -> Painted {
    let mut canvas = RecordingCanvas::new(None);
    ui.request_repaint();
    ui.paint(form, &mut canvas);
    let last = canvas.ops.iter().find_map(|op| if let Op::Text { text, rect, .. } = op { (text == LAST).then_some(rect.bottom()) } else { None });
    // O polegar da horizontal: largo e baixo, o mais embaixo de todos.
    let thumb = canvas
        .ops
        .iter()
        .filter_map(|op| if let Op::FillRect { rect, .. } = op { (rect.height <= 10.0 && rect.width >= 20.0).then_some(*rect) } else { None })
        .max_by(|a, b| a.y.total_cmp(&b.y))
        .expect("a barra horizontal aparece");
    // O recorte do texto: o último antes da primeira linha pintada.
    let clip = canvas
        .ops
        .iter()
        .take_while(|op| !matches!(op, Op::Text { text, .. } if text.starts_with("linha") || text == LAST))
        .filter_map(|op| if let Op::Clip(r) = op { Some(*r) } else { None })
        .last()
        .expect("o texto é recortado");
    Painted { last_bottom: last.unwrap_or(f32::INFINITY), bar_top: thumb.y - 2.0, clip }
}

fn scroll_to_end_with_the_wheel(ui: &mut Ui, form: ComponentId) {
    for _ in 0..40 {
        ui.wheel(form, WheelEvent { position: PointF::new(100.0, 100.0), delta: PointF::new(0.0, -120.0), ..Default::default() });
        let mut canvas = RecordingCanvas::new(None);
        ui.request_repaint();
        ui.paint(form, &mut canvas);
    }
}

#[test]
fn go_to_line_shows_the_last_line_above_the_horizontal_bar() {
    for gutter in [true, false] {
        let mut ui = Ui::new();
        let (form, memo) = memo_with_long_line(&mut ui, gutter);
        ui.get_mut::<Memo>(memo).unwrap().go_to_line(41);
        let p = paint(&mut ui, form);
        assert!(p.last_bottom <= p.bar_top + 0.5, "scroll_gutter {gutter}: a última linha (base em {}) passou do topo da barra ({})", p.last_bottom, p.bar_top);
    }
}

#[test]
fn the_wheel_to_the_end_shows_the_last_line_above_the_horizontal_bar() {
    for gutter in [true, false] {
        let mut ui = Ui::new();
        let (form, _) = memo_with_long_line(&mut ui, gutter);
        scroll_to_end_with_the_wheel(&mut ui, form);
        let p = paint(&mut ui, form);
        assert!(p.last_bottom <= p.bar_top + 0.5, "scroll_gutter {gutter}: a última linha (base em {}) passou do topo da barra ({})", p.last_bottom, p.bar_top);
    }
}

/// Um log rolado até o fim sem o foco (as linhas longas em "…", sem a barra horizontal): ao
/// receber o foco, a barra aparece, e a vista continua no fim, com a última linha acima dela.
#[test]
fn the_view_at_the_end_stays_at_the_end_when_the_bar_appears() {
    for gutter in [true, false] {
        let mut ui = Ui::new();
        let (form, memo) = memo_with_long_line(&mut ui, gutter);
        ui.get_mut::<Memo>(memo).unwrap().trimming = Trimming::Character;
        ui.get_mut::<Memo>(memo).unwrap().go_to_line(41);
        let mut canvas = RecordingCanvas::new(None);
        ui.request_repaint();
        ui.paint(form, &mut canvas);
        ui.set_focus(memo);
        let p = paint(&mut ui, form);
        assert!(p.last_bottom <= p.bar_top + 0.5, "scroll_gutter {gutter}: a última linha (base em {}) ficou embaixo da barra ({})", p.last_bottom, p.bar_top);
    }
}

/// Com a faixa reservada, o texto é recortado antes da barra: nada passa por baixo dela. Com a
/// barra por cima, o recorte vai até a borda de baixo da área do texto.
#[test]
fn the_reserved_strip_keeps_the_text_out_of_the_bar() {
    let mut ui = Ui::new();
    let (form, _) = memo_with_long_line(&mut ui, true);
    let p = paint(&mut ui, form);
    assert!(p.clip.bottom() <= p.bar_top + 0.5, "o recorte ({}) passa do topo da barra ({})", p.clip.bottom(), p.bar_top);

    let mut ui = Ui::new();
    let (form, _) = memo_with_long_line(&mut ui, false);
    let p = paint(&mut ui, form);
    assert!(p.clip.bottom() > p.bar_top + 1.0, "por cima: o texto vai até embaixo da barra");
}
