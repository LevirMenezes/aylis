//! O `auto_select` do Edit vale ao entrar no campo (Tab, clique, código), não quando o foco só
//! volta a ele: o menu que fecha e o modal que fecha deixam a seleção e o cursor de antes.

use aylis_controls::*;
use aylis_core::*;

fn selection(ui: &Ui, edit: ComponentId) -> (usize, usize) {
    let e = ui.get::<Edit>(edit).unwrap();
    (e.sel_start(), e.sel_length())
}

fn place_caret(ui: &mut Ui, edit: ComponentId) {
    let e = ui.get_mut::<Edit>(edit).unwrap();
    e.set_sel_start(2);
    e.set_sel_length(1);
}

#[test]
fn returning_from_a_menu_or_a_modal_keeps_the_selection() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let main = ui.add_root(Form::new("Principal", 800.0, 600.0));
    let page = ui.add(Panel::default(), main);
    ui.control_mut(page).unwrap().set_align(Align::Left).set_width(400.0);
    let edit = ui.add(Edit::new("abcdef"), page);
    let other = ui.add(Edit::new("xyz"), main);
    ui.control_mut(other).unwrap().set_rect(500.0, 10.0, 100.0, 30.0);
    let menu = ui.add(PopupMenu::default(), main);
    ui.add(MenuItem::new("Copiar"), menu);
    let dialog = ui.add_root(Form::new("Pergunta", 300.0, 160.0));
    let ok = ui.add(Button::new("OK"), dialog);
    ui.set_prop(ok, "modal_result", "ok").unwrap();
    ui.show(main).unwrap();
    ui.layout();

    // Entrar: seleciona tudo.
    assert!(ui.set_focus(edit));
    assert_eq!(selection(&ui, edit), (0, 6), "ao entrar, tudo");
    assert_eq!(ui.focus_reason(), FocusReason::Enter);

    // O menu abre e fecha: o foco volta com a seleção de antes.
    place_caret(&mut ui, edit);
    PopupMenu::popup(&mut ui, menu, PointF::new(20.0, 20.0));
    assert_ne!(ui.focused(main), Some(edit), "o menu tem o foco");
    ui.invoke(menu, "close", &[]).unwrap();
    ui.process_posted();
    assert_eq!(ui.focused(main), Some(edit), "o foco volta ao campo");
    assert_eq!(selection(&ui, edit), (2, 1), "a volta do menu mantém a seleção");

    // O modal da página abre e fecha: idem.
    ui.show_modal_in(dialog, page, |_, _| {}).unwrap();
    ui.layout();
    assert_ne!(ui.focused(main), Some(edit));
    ui.click(ok);
    ui.process_events();
    ui.process_posted();
    assert_eq!(ui.focused(main), Some(edit), "o foco volta ao campo");
    assert_eq!(selection(&ui, edit), (2, 1), "a volta do modal mantém a seleção");

    // Sair e entrar de novo: tudo outra vez.
    assert!(ui.set_focus(other));
    assert!(ui.set_focus(edit));
    assert_eq!(selection(&ui, edit), (0, 6));
}
