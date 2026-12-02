//! O `auto_width` de um contêiner (desligado por padrão): a largura sai dos filhos, como a
//! altura do `auto_size`. E o `Ui::content_height`: a altura que o conteúdo pede numa largura.

use aylis_controls::*;
use aylis_core::*;

fn width(ui: &Ui, id: ComponentId) -> f32 {
    ui.control(id).unwrap().bounds().width
}

#[test]
fn a_container_with_auto_width_takes_the_width_of_its_children() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("frmLados", 800.0, 400.0));
    let side = ui.add(Panel::new(300.0, 200.0), form);
    ui.set_prop(side, "align", "left").unwrap();
    ui.set_prop(side, "padding", Bounds::all(4.0)).unwrap();
    for (align, w) in [("left", 50.0), ("right", 30.0), ("top", 100.0), ("bottom", 60.0)] {
        let c = ui.add(Panel::new(w, 20.0), side);
        ui.set_prop(c, "align", align).unwrap();
        ui.set_prop(c, "margins", Bounds::all(2.0)).unwrap();
    }
    ui.show(form).unwrap();
    ui.layout();
    assert_eq!(width(&ui, side), 300.0, "desligado: a largura de sempre");

    ui.set_prop(side, "auto_width", true).unwrap();
    ui.layout();
    // (50 + 4) + (30 + 4) à esquerda e à direita, o maior de cima e de baixo (100 + 4), mais 8
    // de padding.
    assert_eq!(width(&ui, side), 54.0 + 34.0 + 104.0 + 8.0);
    ui.set_prop(side, "max_width", 150.0).unwrap();
    ui.layout();
    assert_eq!(width(&ui, side), 150.0, "dentro do max_width");

    // Solto, também; esticando na faixa (em cima), não.
    let free = ui.add(Panel::new(10.0, 10.0), form);
    ui.set_prop(free, "auto_width", true).unwrap();
    ui.set_prop(free, "padding", Bounds::all(0.0)).unwrap();
    let inner = ui.add(Panel::new(70.0, 10.0), free);
    ui.control_mut(inner).unwrap().set_position(5.0, 0.0);
    ui.layout();
    assert_eq!(width(&ui, free), 75.0 + ui.control(inner).unwrap().margins().right);
}

#[test]
fn content_height_measures_without_the_layout() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("frmMedir", 400.0, 400.0));
    let card = ui.add(Panel::new(300.0, 10.0), form);
    ui.set_prop(card, "padding", Bounds::all(0.0)).unwrap();
    let text = ui.add(Label::new(&"texto comprido que quebra ".repeat(10)), card);
    ui.set_prop(text, "align", "top").unwrap();
    ui.set_prop(text, "wrap", true).unwrap();
    ui.set_prop(text, "auto_size", true).unwrap();
    ui.set_prop(text, "margins", Bounds::all(0.0)).unwrap();
    let narrow = ui.content_height(card, 120.0).unwrap();
    let wide = ui.content_height(card, 600.0).unwrap();
    assert!(narrow > wide, "mais estreito, mais alto: {narrow} x {wide}");
    // Pelo `invoke`, e dentro do max_height.
    assert_eq!(ui.invoke(card, "content_height", &[PropValue::Float(120.0)]).unwrap(), PropValue::Float(f64::from(narrow)));
    ui.set_prop(card, "max_height", 30.0).unwrap();
    assert_eq!(ui.content_height(card, 120.0), Some(30.0));
}
