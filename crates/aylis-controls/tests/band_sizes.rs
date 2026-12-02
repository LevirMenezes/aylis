//! O tamanho de quem encaixa numa faixa (em cima, embaixo): o lido em execução e o da cópia
//! respeitam o `self_align` e os pais escondidos; o `auto_size` mede os encaixados no topo de
//! tudo (`most_top`, `most_bottom`) e a largura de quem não estica na faixa.

use aylis_controls::{Button, Form, Panel, VirtualList};
use aylis_core::*;

fn float(ui: &Ui, id: ComponentId, prop: &str) -> f64 {
    ui.get_prop(id, prop).unwrap().to_f64().unwrap()
}

/// Um painel de 96 × 96 em cima, no começo da faixa, dentro de `parent`, já passado pelo layout.
fn band_child(ui: &mut Ui, parent: ComponentId) -> ComponentId {
    let child = ui.add(Panel::new(96.0, 96.0), parent);
    ui.set_prop(child, "align", "top").unwrap();
    ui.set_prop(child, "self_align", "start").unwrap();
    ui.layout();
    assert_eq!(ui.control(child).unwrap().bounds().width, 96.0);
    child
}

#[test]
fn the_size_read_and_copied_is_the_declared_one_outside_the_layout() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("frmLista", 400.0, 300.0));
    let holder = ui.add(Panel::new(300.0, 200.0), form);
    ui.set_prop(holder, "align", "top").unwrap();
    ui.show(form).unwrap();
    let child = band_child(&mut ui, holder);

    // Visível, sem esticar: a largura nova vale antes do próximo layout.
    ui.set_prop(child, "width", 160.0).unwrap();
    assert_eq!(float(&ui, child, "width"), 160.0, "o `self_align: start` não estica a largura");

    // Dentro de um painel escondido, o layout não passa: o declarado.
    ui.set_prop(holder, "visible", false).unwrap();
    ui.layout();
    ui.set_prop(child, "width", 180.0).unwrap();
    ui.set_prop(child, "height", 160.0).unwrap();
    assert_eq!(float(&ui, child, "width"), 180.0);
    let copy = ui.clone_component(child, Some(form)).unwrap();
    assert_eq!(ui.get_declared_prop(copy, "width").unwrap().to_f64().unwrap(), 180.0, "a cópia sai com o tamanho declarado");
    assert_eq!(ui.get_declared_prop(copy, "height").unwrap().to_f64().unwrap(), 160.0);

    // Esticando na faixa, o tamanho do layout continua valendo (a largura de quem encaixa).
    let stretched = ui.add(Panel::new(50.0, 20.0), form);
    ui.set_prop(stretched, "align", "top").unwrap();
    ui.layout();
    assert_eq!(float(&ui, stretched, "width"), 400.0);
}

#[test]
fn the_rows_of_a_list_copy_the_declared_size_of_a_hidden_template() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("frmLista", 300.0, 400.0));
    let list = ui.add(VirtualList::default(), form);
    ui.control_mut(list).unwrap().set_width(300.0).set_height(400.0);
    let row = ui.add(Panel::new(300.0, 170.0), list);
    ui.set_name(row, "pnlLinha").unwrap();
    ui.show(form).unwrap();
    let icon = band_child(&mut ui, row);
    ui.set_name(icon, "pnlIcone").unwrap();
    // O modelo é escondido pela lista; o tamanho muda depois (como ao carregar o form).
    ui.set_prop(row, "visible", false).unwrap();
    ui.set_prop(icon, "width", 160.0).unwrap();
    ui.set_prop(icon, "height", 160.0).unwrap();
    ui.set_prop(list, "item_height", 170.0).unwrap();
    ui.set_prop(list, "item_count", 3).unwrap();
    ui.layout();
    VirtualList::refresh(&mut ui, list);
    ui.layout();
    let first = VirtualList::item(&ui, list, 0).expect("a primeira linha");
    let copy = ui.find_in(first, "pnlIcone").unwrap();
    let b = ui.control(copy).unwrap().bounds();
    assert_eq!((b.width, b.height), (160.0, 160.0), "a cópia do ícone com o tamanho do modelo");
}

#[test]
fn auto_height_counts_the_most_top_and_most_bottom_children() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("frmCartao", 400.0, 600.0));
    let card = ui.add(Panel::new(300.0, 10.0), form);
    ui.set_prop(card, "align", "top").unwrap();
    ui.set_prop(card, "padding", Bounds::all(0.0)).unwrap();
    ui.set_prop(card, "auto_size", true).unwrap();
    for (align, height) in [("most_top", 30.0), ("top", 40.0), ("bottom", 20.0), ("most_bottom", 10.0)] {
        let part = ui.add(Panel::new(100.0, height), card);
        ui.set_prop(part, "align", align).unwrap();
        ui.set_prop(part, "margins", Bounds::all(0.0)).unwrap();
    }
    ui.show(form).unwrap();
    ui.layout();
    assert_eq!(ui.control(card).unwrap().bounds().height, 100.0, "os quatro encaixados em cima e embaixo");
}

#[test]
fn an_auto_size_button_on_top_keeps_the_measured_width_when_it_does_not_stretch() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("frmBotoes", 400.0, 300.0));
    let wide = ui.add(Button::new("Ok"), form);
    ui.set_prop(wide, "width", 250.0).unwrap();
    ui.set_prop(wide, "align", "top").unwrap();
    ui.set_prop(wide, "self_align", "start").unwrap();
    ui.set_prop(wide, "auto_size", true).unwrap();
    // O mesmo botão solto: a largura que o `auto_size` mede.
    let free = ui.add(Button::new("Ok"), form);
    ui.set_prop(free, "width", 250.0).unwrap();
    ui.set_prop(free, "auto_size", true).unwrap();
    // Esticando na faixa, a largura é a da faixa.
    let stretched = ui.add(Button::new("Ok"), form);
    ui.set_prop(stretched, "align", "bottom").unwrap();
    ui.set_prop(stretched, "auto_size", true).unwrap();
    ui.show(form).unwrap();
    ui.layout();
    let measured = ui.control(free).unwrap().bounds().width;
    assert!(measured < 250.0, "o solto mede o texto: {measured}");
    assert_eq!(ui.control(wide).unwrap().bounds().width, measured, "em cima, sem esticar, a largura medida");
    assert_eq!(ui.control(stretched).unwrap().bounds().width, 400.0 - ui.control(stretched).unwrap().margins().horizontal());
}
