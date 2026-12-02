//! O `Markdown` com `auto_size` fica da altura do texto (sozinho e numa linha de `VirtualList`),
//! a seleção sai quando o foco sai, o `cursor` declarado fica, e a cópia guarda as linhas
//! vazias que aparecem na tela.


use aylis_controls::{Edit, Form, Panel, VirtualList};
use aylis_core::{Align, ComponentId, CursorShape, PointF, PointerEvent, Ui};
use aylis_markdown::{Item, Markdown};

const PARAGRAPHS: &str = "Primeiro parágrafo, com algumas palavras para ocupar a linha.\n\n\
Segundo parágrafo, também com texto suficiente para aparecer.\n\n\
Terceiro parágrafo e o fim.";

fn ui_with_text() -> (Ui, aylis_skia::SkiaRenderer) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    aylis_markdown::register(&mut ui);
    let renderer = aylis_skia::SkiaRenderer::new();
    ui.services_mut().text = Some(Box::new(renderer.text_service()));
    (ui, renderer)
}

fn paint(ui: &mut Ui, renderer: &aylis_skia::SkiaRenderer, form: ComponentId) {
    renderer.render_png(400, 600, 1.0, ui.theme().color("background"), |c| ui.paint(form, c)).unwrap();
}

/// `align: top` e `auto_size`: a altura do texto mais o padding (antes, só o padding: 16).
#[test]
fn auto_size_takes_the_height_of_the_text() {
    let (mut ui, renderer) = ui_with_text();
    let form = ui.add_root(Form::new("md", 400.0, 600.0));
    let md = ui.add(Markdown::new(PARAGRAPHS), form);
    ui.control_mut(md).unwrap().set_align(Align::Top).set_auto_size(true);
    ui.layout();
    let height = ui.control(md).unwrap().height();
    assert!(height > 60.0, "três parágrafos, não só o padding: {height}");
    // A mesma altura que a pintura monta.
    paint(&mut ui, &renderer, form);
    let content = ui.get::<Markdown>(md).unwrap().content_height();
    assert!((height - (content + 16.0)).abs() <= 1.0, "altura {height}, conteúdo {content} + padding 16");
    // Outro texto: outra altura.
    ui.set_prop(md, "text", "Uma linha.").unwrap();
    ui.layout();
    let one = ui.control(md).unwrap().height();
    assert!(one > 16.0 && one < height / 2.0, "uma linha: {one}");
    // Mais estreito: o texto quebra em mais linhas.
    ui.set_prop(md, "text", PARAGRAPHS).unwrap();
    ui.control_mut(form).unwrap().set_rect(0.0, 0.0, 160.0, 600.0);
    ui.layout();
    assert!(ui.control(md).unwrap().height() > height, "mais estreito, mais alto");
}

/// Numa linha de `VirtualList` (o modelo: um painel com o `Markdown` em cima, com `auto_size`):
/// o `Markdown` da linha e o tamanho preferido do painel têm a altura do texto.
#[test]
fn auto_size_inside_a_virtual_list_row() {
    let (mut ui, _renderer) = ui_with_text();
    let form = ui.add_root(Form::new("lista", 400.0, 600.0));
    let list = ui.add(VirtualList::default(), form);
    ui.control_mut(list).unwrap().set_rect(0.0, 0.0, 400.0, 600.0);
    let template = ui.add(Panel::new(400.0, 200.0), list);
    let md = ui.add(Markdown::new(PARAGRAPHS), template);
    ui.set_name(md, "mdTexto").unwrap();
    ui.control_mut(md).unwrap().set_align(Align::Top).set_auto_size(true);
    ui.set_prop(list, "item_height", 200.0).unwrap();
    ui.set_prop(list, "item_count", 3i64).unwrap();
    ui.layout();
    let row = VirtualList::item(&ui, list, 0).unwrap();
    let inner = ui.find_in(row, "mdTexto").unwrap();
    let height = ui.control(inner).unwrap().height();
    assert!(height > 60.0, "o Markdown da linha: {height}");
    let wanted = ui.preferred_size(row).height;
    assert!(wanted > 60.0, "o painel da linha pede a altura do texto: {wanted}");
}

/// Duas caixas de texto: selecionar numa e passar o foco para outro controle limpa a seleção
/// (antes, as duas ficavam selecionadas).
#[test]
fn the_selection_goes_away_with_the_focus() {
    let (mut ui, renderer) = ui_with_text();
    let form = ui.add_root(Form::new("md", 400.0, 600.0));
    let md = ui.add(Markdown::new(PARAGRAPHS), form);
    ui.control_mut(md).unwrap().set_rect(0.0, 0.0, 400.0, 300.0);
    let other = ui.add(Edit::default(), form);
    ui.control_mut(other).unwrap().set_rect(0.0, 320.0, 200.0, 30.0);
    ui.layout();
    paint(&mut ui, &renderer, form);
    let at = |x: f32, y: f32| PointerEvent { position: PointF::new(x, y), ..Default::default() };
    // Duplo clique numa palavra do primeiro parágrafo.
    for _ in 0..2 {
        ui.pointer_down(form, at(30.0, 20.0));
        ui.pointer_up(form, at(30.0, 20.0));
    }
    ui.set_focus(md);
    assert!(!ui.get::<Markdown>(md).unwrap().selected_text().is_empty(), "selecionou");
    let before = renderer.render_png(400, 600, 1.0, ui.theme().color("background"), |c| ui.paint(form, c)).unwrap();
    ui.set_focus(other);
    assert_eq!(ui.get::<Markdown>(md).unwrap().selected_text(), "", "o foco saiu: sem seleção");
    let after = renderer.render_png(400, 600, 1.0, ui.theme().color("background"), |c| ui.paint(form, c)).unwrap();
    assert_ne!(before, after, "a seleção sumiu da tela");
}

/// O `cursor` do form (`hand`) vale fora do texto e dos links; antes, o primeiro movimento do
/// mouse o trocava pelo `Default` para sempre.
#[test]
fn the_declared_cursor_stays() {
    let (mut ui, renderer) = ui_with_text();
    let form = ui.add_root(Form::new("md", 400.0, 600.0));
    let md = ui.add(Markdown::new("Uma linha."), form);
    ui.control_mut(md).unwrap().set_rect(0.0, 0.0, 400.0, 300.0);
    ui.control_mut(md).unwrap().set_cursor(CursorShape::Pointer);
    ui.layout();
    paint(&mut ui, &renderer, form);
    let at = |x: f32, y: f32| PointerEvent { position: PointF::new(x, y), ..Default::default() };
    // Fora do texto: o declarado.
    ui.pointer_move(form, at(200.0, 250.0));
    assert_eq!(ui.control(md).unwrap().cursor(), CursorShape::Pointer);
    // Sobre o texto: o de texto; e fora de novo, o declarado.
    ui.pointer_move(form, at(20.0, 18.0));
    assert_eq!(ui.control(md).unwrap().cursor(), CursorShape::Text);
    ui.pointer_move(form, at(200.0, 250.0));
    assert_eq!(ui.control(md).unwrap().cursor(), CursorShape::Pointer);
    // Sem cursor declarado, fora do texto fica o padrão.
    ui.control_mut(md).unwrap().set_cursor(CursorShape::Default);
    ui.pointer_move(form, at(20.0, 18.0));
    ui.pointer_move(form, at(200.0, 250.0));
    assert_eq!(ui.control(md).unwrap().cursor(), CursorShape::Default);
}

/// O texto copiado com tudo selecionado, com o padding de 8.
fn copy_all(text: &str) -> String {
    let (mut ui, renderer) = ui_with_text();
    let form = ui.add_root(Form::new("md", 400.0, 600.0));
    let md = ui.add(Markdown::new(text), form);
    ui.control_mut(md).unwrap().set_align(Align::Client);
    ui.layout();
    paint(&mut ui, &renderer, form);
    ui.get_mut::<Markdown>(md).unwrap().select_all();
    ui.get::<Markdown>(md).unwrap().selected_text()
}

/// Duas quebras de linha seguidas (e a linha só com U+00A0, o `&nbsp;`) mostram uma linha
/// vazia; a cópia também tem a linha vazia (antes, as duas viravam um `\n` só).
#[test]
fn the_copy_keeps_the_empty_lines() {
    assert_eq!(copy_all("um\\\n\\\ndois"), "um\n\ndois");
    assert_eq!(copy_all("um  \n\u{00A0}  \ndois"), "um\n\ndois");
    assert_eq!(copy_all("um  \n&nbsp;  \ndois"), "um\n\ndois");
    // A quebra simples continua um `\n`.
    assert_eq!(copy_all("um  \ndois"), "um\ndois");
}

/// O layout mostra a linha vazia: o `dois` fica duas linhas abaixo do `um`.
#[test]
fn the_empty_line_is_on_the_screen() {
    let doc = aylis_markdown::parse("um\\\n\\\ndois");
    let pal = aylis_markdown::Palette::from_theme(Ui::new().theme(), 0.0);
    let mut measure = |s: &str, st: &aylis_core::TextStyle| s.chars().count() as f32 * st.font.size * 0.5;
    let mut images = |_: &str| None;
    let layout = aylis_markdown::Layout::build(&doc, 300.0, &pal, &mut measure, &mut images);
    let ys: Vec<f32> = layout.items.iter().filter_map(|i| if let Item::Text { rect, .. } = i { Some(rect.y) } else { None }).collect();
    assert_eq!(ys.len(), 2, "{ys:?}");
    let line = ys[1] - ys[0];
    assert!(line > pal.body.size * 2.5, "duas linhas abaixo: {ys:?}");
}
