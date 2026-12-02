//! A tecla Menu e o Shift+F10 abrem o menu de contexto do controle com o foco: embaixo do
//! cursor de texto num campo, no canto nos outros. O app recusa tratando a tecla antes.

use std::cell::Cell;
use std::rc::Rc;

use aylis_controls::*;
use aylis_core::pages::RecordingCanvas;
use aylis_core::*;

fn press(ui: &mut Ui, form: ComponentId, key: Key, shift: bool) {
    let mut e = KeyEvent { key, ..Default::default() };
    e.modifiers.shift = shift;
    ui.key_down(form, e);
    ui.key_up(form, e);
    ui.process_events();
}

fn overlay(ui: &Ui, f: ComponentId) -> Option<ComponentId> {
    ui.children(f).iter().copied().find(|&c| ui.class_name(c) == Some("MenuOverlay"))
}

fn close_menus(ui: &mut Ui, f: ComponentId) {
    press(ui, f, Key::Escape, false);
    ui.process_posted();
    assert!(overlay(ui, f).is_none());
}

#[test]
fn the_menu_key_and_shift_f10_open_the_context_menu_of_the_focused_control() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("frmMenu", 500.0, 300.0));
    let menu = ui.add(PopupMenu::default(), form);
    ui.add(MenuItem::new("Copiar"), menu);
    let opened = Rc::new(Cell::new(0));
    let o = opened.clone();
    ui.on(menu, "on_popup", move |_, _, _| o.set(o.get() + 1));
    let button = ui.add(Button::new("Ok"), form);
    ui.control_mut(button).unwrap().set_rect(20.0, 200.0, 80.0, 30.0);
    ui.set_prop(button, "popup_menu", PropValue::Component(Some(menu))).unwrap();
    let edit = ui.add(Edit::new("abcdef"), form);
    ui.control_mut(edit).unwrap().set_rect(20.0, 20.0, 300.0, 32.0);
    ui.set_prop(edit, "popup_menu", PropValue::Component(Some(menu))).unwrap();
    let plain = ui.add(Edit::new("texto"), form);
    ui.control_mut(plain).unwrap().set_rect(20.0, 100.0, 300.0, 32.0);
    ui.show(form).unwrap();
    ui.layout();
    let mut c = RecordingCanvas::new(None);
    ui.paint(form, &mut c);

    // Num botão: a tecla Menu, no canto do controle.
    ui.set_focus(button);
    assert_eq!(ui.context_menu_point(button), PointF::new(20.0, 200.0));
    press(&mut ui, form, Key::ContextMenu, false);
    assert_eq!(opened.get(), 1, "a tecla Menu abre o menu do controle");
    close_menus(&mut ui, form);

    // Num campo: o Shift+F10, embaixo do cursor (no fim do texto, à direita do começo).
    ui.set_focus(edit);
    let at = ui.context_menu_point(edit);
    assert!(at.x > 40.0 && at.x < 200.0 && at.y > 20.0 && at.y <= 52.0, "embaixo do cursor: {at:?}");
    press(&mut ui, form, Key::F(10), true);
    assert_eq!(opened.get(), 2, "o Shift+F10 também");
    close_menus(&mut ui, form);
    // O F10 sozinho, não.
    press(&mut ui, form, Key::F(10), false);
    assert_eq!(opened.get(), 2);

    // Sem `popup_menu`, o menu próprio do campo (o de texto).
    ui.set_focus(plain);
    press(&mut ui, form, Key::ContextMenu, false);
    assert!(overlay(&ui, form).is_some(), "o menu de texto do campo");
    close_menus(&mut ui, form);

    // O app recusa tratando a tecla antes.
    ui.on(form, "on_key_down", |ui, _, args| {
        if matches!(args, EventArgs::Key(e) if e.key == Key::ContextMenu) {
            ui.suppress_key();
        }
    });
    ui.set_prop(form, "key_preview", true).unwrap();
    ui.set_focus(button);
    press(&mut ui, form, Key::ContextMenu, false);
    assert_eq!(opened.get(), 2, "recusada pelo app");
    assert!(overlay(&ui, form).is_none());
}

#[test]
fn the_menu_key_has_a_name() {
    assert_eq!(aylis_core::keys::parse_shortcut("Menu"), Some((Modifiers::default(), Key::ContextMenu)));
    assert_eq!(aylis_core::keys::shortcut_text("menu"), "Menu");
}
