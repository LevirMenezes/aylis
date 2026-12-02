//! Apertar um controle com o `can_focus` desligado (o botão de barra, o ícone) deixa o foco
//! onde está: não tira o foco do campo nem o passa ao pai. O fundo de um painel sobe como sempre.

use aylis_controls::*;
use aylis_core::*;

fn at(x: f32, y: f32) -> PointerEvent {
    PointerEvent { position: PointF::new(x, y), ..Default::default() }
}

fn click(ui: &mut Ui, form: ComponentId, x: f32, y: f32) {
    ui.pointer_move(form, at(x, y));
    ui.pointer_down(form, at(x, y));
    ui.pointer_up(form, at(x, y));
    ui.process_events();
}

#[test]
fn pressing_a_control_without_can_focus_keeps_the_focus() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("frmBarra", 400.0, 300.0));
    let edit = ui.add(Edit::new(""), form);
    ui.control_mut(edit).unwrap().set_rect(10.0, 10.0, 200.0, 30.0);
    // A barra aceita o foco (o fundo dela o recebe); o botão dela, não.
    let bar = ui.add(Panel::new(300.0, 60.0), form);
    ui.control_mut(bar).unwrap().set_rect(10.0, 100.0, 300.0, 60.0);
    ui.set_prop(bar, "can_focus", true).unwrap();
    let button = ui.add(Button::new("Salvar"), bar);
    ui.control_mut(button).unwrap().set_rect(10.0, 10.0, 80.0, 40.0);
    ui.set_prop(button, "can_focus", false).unwrap();
    let icon = ui.add(Rectangle::default(), button);
    ui.control_mut(icon).unwrap().set_rect(4.0, 4.0, 16.0, 16.0);
    let clicks = std::rc::Rc::new(std::cell::Cell::new(0));
    let seen = clicks.clone();
    ui.on(button, "on_click", move |_, _, _| seen.set(seen.get() + 1));
    ui.show(form).unwrap();
    ui.layout();

    assert!(ui.set_focus(edit));
    click(&mut ui, form, 60.0, 130.0);
    assert_eq!(ui.focused(form), Some(edit), "o botão sem foco não tira o foco do campo");
    assert_eq!(clicks.get(), 1, "o clique continua chegando ao botão");
    click(&mut ui, form, 30.0, 120.0);
    assert_eq!(ui.focused(form), Some(edit), "nem pelo ícone dentro do botão");

    // O fundo da barra recebe o foco, como antes.
    click(&mut ui, form, 250.0, 130.0);
    assert_eq!(ui.focused(form), Some(bar));
}
