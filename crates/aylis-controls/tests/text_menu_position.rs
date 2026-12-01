//! O menu de texto (Recortar, Copiar, Colar, Selecionar tudo) do Memo e do Edit abre no ponto
//! do clique, com o campo longe do canto do form e dentro de um form embutido por `Frame`.
//! Antes, o menu abria no ponto do clique contado do canto do campo, posto no form.

use aylis_controls::{Edit, Form, Frame, Memo, Panel};
use aylis_core::*;

/// Clique direito a (100, 30) do canto do campo: o canto de cima à esquerda do menu.
fn menu_corner(ui: &mut Ui, root: ComponentId, field: ComponentId) -> (PointF, PointF) {
    let r = ui.absolute_rect(field).unwrap();
    let at = PointF::new(r.x + 100.0, r.y + 30.0);
    let event = PointerEvent { position: at, button: PointerButton::Secondary, click_count: 1, ..Default::default() };
    ui.pointer_down(root, event);
    ui.pointer_up(root, event);
    ui.layout();
    let overlay = *ui.children(root).iter().find(|&&c| ui.class_name(c) == Some("MenuOverlay")).expect("o menu abriu");
    let first = ui.access_items(overlay).into_iter().find_map(|i| i.rect).expect("o menu tem itens");
    (at, first.origin())
}

fn assert_near(at: PointF, corner: PointF, what: &str) {
    assert!((corner.x - at.x).abs() <= 8.0 && (corner.y - at.y).abs() <= 8.0, "{what}: clique em {at:?}, menu em {corner:?}");
}

/// Um form com um painel à esquerda e o campo no resto; `framed`: o campo num form embutido
/// por um `Frame`, abaixo de um painel no alto.
fn setup(framed: bool, memo: bool) -> (Ui, ComponentId, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let root = ui.add_root(Form::new("frmPrincipal", 900.0, 600.0));
    ui.show(root).unwrap();
    let side = ui.add(Panel::default(), root);
    ui.control_mut(side).unwrap().set_align(Align::Left).set_width(280.0);
    let host = if framed {
        let frame = ui.add(Frame::new("frmPagina"), root);
        ui.control_mut(frame).unwrap().set_align(Align::Client);
        let inner = ui.add(Form::new("frmPagina", 600.0, 600.0), frame);
        ui.set_name_scope(inner, true);
        ui.control_mut(inner).unwrap().set_align(Align::Client);
        let top = ui.add(Panel::default(), inner);
        ui.control_mut(top).unwrap().set_align(Align::Top).set_height(300.0);
        inner
    } else {
        root
    };
    let field = if memo { ui.add(Memo::new("linha 1\nlinha 2\nlinha 3"), host) } else { ui.add(Edit::new("um texto"), host) };
    ui.control_mut(field).unwrap().set_align(Align::Client);
    ui.layout();
    (ui, root, field)
}

#[test]
fn the_text_menu_opens_where_the_field_was_clicked() {
    for framed in [false, true] {
        for memo in [true, false] {
            let (mut ui, root, field) = setup(framed, memo);
            let (at, corner) = menu_corner(&mut ui, root, field);
            assert_near(at, corner, &format!("{} {}", if memo { "Memo" } else { "Edit" }, if framed { "no Frame" } else { "no form" }));
        }
    }
}
