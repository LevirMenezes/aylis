//! O `Popover` fechado continua fechado: aberto por `Popover::popup`, ele acompanha a âncora,
//! e nenhum jeito de fechar (`close`, o clique fora, o `Esc`) pode deixar a passada de layout
//! seguinte mostrá-lo de novo. Aberto, ele continua acompanhando a âncora na rolagem.

use aylis_controls_base::{Button, Form, Popover, ScrollBox};
use aylis_core::*;

struct Setup {
    ui: Ui,
    form: ComponentId,
    button: ComponentId,
    popover: ComponentId,
}

/// Um form com um `Button` e um `Popover`, sem janela.
fn setup() -> Setup {
    let mut ui = Ui::new();
    let form = ui.add_root(Form::new("frmTeste", 600.0, 400.0));
    ui.show(form).unwrap();
    let button = ui.add(Button::default(), form);
    ui.control_mut(button).unwrap().set_rect(20.0, 20.0, 100.0, 30.0);
    let popover = ui.add(Popover::default(), form);
    ui.update_layout();
    Setup { ui, form, button, popover }
}

fn open(s: &mut Setup) {
    Popover::popup(&mut s.ui, s.popover, s.button).unwrap();
    s.ui.update_layout();
    assert!(Popover::is_open(&s.ui, s.popover), "abriu");
}

#[test]
fn a_popover_closed_by_close_stays_closed_after_the_layout() {
    let mut s = setup();
    open(&mut s);
    Popover::close(&mut s.ui, s.popover);
    s.ui.update_layout();
    assert!(!Popover::is_open(&s.ui, s.popover), "fechado pelo close() continua fechado");
}

#[test]
fn a_popover_closed_by_a_press_outside_stays_closed_after_the_layout() {
    let mut s = setup();
    open(&mut s);
    let e = PointerEvent { position: PointF::new(500.0, 350.0), button: PointerButton::Primary, click_count: 1, ..Default::default() };
    s.ui.pointer_down(s.form, e);
    s.ui.pointer_up(s.form, e);
    s.ui.update_layout();
    assert!(!Popover::is_open(&s.ui, s.popover), "fechado pelo clique fora continua fechado");
}

#[test]
fn a_popover_closed_by_escape_stays_closed_after_the_layout() {
    let mut s = setup();
    open(&mut s);
    let esc = KeyEvent { key: Key::Escape, ..Default::default() };
    s.ui.key_down(s.form, esc);
    s.ui.key_up(s.form, esc);
    s.ui.update_layout();
    assert!(!Popover::is_open(&s.ui, s.popover), "fechado pelo Esc continua fechado");
}

#[test]
fn a_popover_reopens_after_being_closed() {
    let mut s = setup();
    open(&mut s);
    Popover::close(&mut s.ui, s.popover);
    s.ui.update_layout();
    open(&mut s);
}

#[test]
fn an_open_popover_follows_its_anchor_when_scrolled() {
    let mut ui = Ui::new();
    let form = ui.add_root(Form::new("frmTeste", 600.0, 400.0));
    ui.show(form).unwrap();
    let scroll = ui.add(ScrollBox::default(), form);
    ui.control_mut(scroll).unwrap().set_rect(0.0, 0.0, 300.0, 200.0);
    let button = ui.add(Button::default(), scroll);
    ui.control_mut(button).unwrap().set_rect(20.0, 20.0, 100.0, 30.0);
    // Um filho lá embaixo, para haver o que rolar.
    let far = ui.add(Button::default(), scroll);
    ui.control_mut(far).unwrap().set_rect(20.0, 1000.0, 100.0, 30.0);
    let popover = ui.add(Popover::default(), form);
    ui.update_layout();
    Popover::popup(&mut ui, popover, button).unwrap();
    ui.update_layout();
    let at = ui.absolute_rect(popover).unwrap();
    let anchor = ui.absolute_rect(button).unwrap();

    // Rola um pouco: a âncora continua à vista, e o popover anda junto.
    ui.control_mut(scroll).unwrap().set_scroll_offset(PointF::new(0.0, 10.0));
    ui.update_layout();
    let moved = ui.absolute_rect(button).unwrap();
    assert_eq!(moved.y, anchor.y - 10.0, "a âncora rolou");
    assert!(Popover::is_open(&ui, popover), "a âncora à vista: continua aberto");
    assert_eq!(ui.absolute_rect(popover).unwrap().y, at.y - 10.0, "andou com a âncora");

    // A âncora sai da vista: some; volta: aparece de novo, no lugar.
    ui.control_mut(scroll).unwrap().set_scroll_offset(PointF::new(0.0, 500.0));
    ui.update_layout();
    assert!(!Popover::is_open(&ui, popover), "a âncora fora da vista: escondido");
    ui.control_mut(scroll).unwrap().set_scroll_offset(PointF::ZERO);
    ui.update_layout();
    assert!(Popover::is_open(&ui, popover), "a âncora de volta: aparece de novo");
    assert_eq!(ui.absolute_rect(popover).unwrap().y, at.y, "no lugar de antes");

    // Fechado enquanto a âncora está fora da vista, não volta com ela.
    ui.control_mut(scroll).unwrap().set_scroll_offset(PointF::new(0.0, 500.0));
    ui.update_layout();
    Popover::close(&mut ui, popover);
    ui.control_mut(scroll).unwrap().set_scroll_offset(PointF::ZERO);
    ui.update_layout();
    assert!(!Popover::is_open(&ui, popover), "fechado não volta com a rolagem");
}

/// A defesa no núcleo: um seguidor que o dono fecha sem soltar (`set_visible(false)`) não é
/// reaberto pelo layout; o que o próprio seguimento escondeu volta.
#[test]
fn the_layout_never_reopens_a_follower_its_owner_hid() {
    let mut ui = Ui::new();
    let form = ui.add_root(Form::new("frmTeste", 600.0, 400.0));
    ui.show(form).unwrap();
    let button = ui.add(Button::default(), form);
    ui.control_mut(button).unwrap().set_rect(20.0, 20.0, 100.0, 30.0);
    let card = ui.add(Popover::default(), form);
    ui.control_mut(card).unwrap().set_rect(20.0, 56.0, 200.0, 100.0).set_visible(true);
    ui.follow(card, button);
    ui.update_layout();
    assert!(ui.control(card).unwrap().visible(), "seguindo, à vista");
    ui.control_mut(card).unwrap().set_visible(false);
    ui.update_layout();
    assert!(!ui.control(card).unwrap().visible(), "o dono fechou: o layout não reabre");
}
