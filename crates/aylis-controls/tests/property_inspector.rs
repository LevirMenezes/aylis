//! O `PropertyInspector` (11/12): as propriedades de outro componente com o editor de cada tipo
//! (lista de opções no enum, caixa de marcação no lógico, número com a faixa, texto no resto), a
//! mudança gravada no componente com `on_change`, o recusado com `on_error`, o filtro e a
//! releitura depois de cada mexida no app.

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls::{CheckBox, Form, Label, PropertyInspector};
use aylis_core::*;

type Log = Rc<RefCell<Vec<String>>>;

/// Um form com um rótulo e o inspetor dele, que anota os `on_change` e `on_error`.
fn setup() -> (Ui, ComponentId, ComponentId, Log) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("frmTeste", 600.0, 800.0));
    ui.set_name(form, "frmTeste").unwrap();
    let label = ui.add(Label::new("Olá"), form);
    ui.set_name(label, "lblTitulo").unwrap();
    let inspector = ui.add(PropertyInspector::default(), form);
    let log: Log = Rc::default();
    for event in ["on_change", "on_error"] {
        let l = log.clone();
        ui.on(inspector, event, move |_, _, args| l.borrow_mut().push(format!("{event} {}", args.text().unwrap_or_default())));
    }
    ui.set_prop(inspector, "target", PropValue::Component(Some(label))).unwrap();
    ui.layout();
    (ui, label, inspector, log)
}

/// A linha de `name`: o rótulo com o nome e o editor ao lado.
fn row(ui: &Ui, inspector: ComponentId, name: &str) -> Option<(ComponentId, ComponentId)> {
    ui.children(inspector).iter().copied().find_map(|r| {
        let kids = ui.children(r);
        let label = *kids.first()?;
        (ui.get_prop(label, "text").ok()?.to_str().ok()? == name).then(|| (r, kids[1]))
    })
}

fn editor(ui: &Ui, inspector: ComponentId, name: &str) -> ComponentId {
    row(ui, inspector, name).unwrap_or_else(|| panic!("sem a linha {name}")).1
}

#[test]
fn each_kind_gets_its_editor_and_writes_to_the_component() {
    let (mut ui, label, inspector, log) = setup();
    // O lógico: a caixa de marcação.
    let bold = editor(&ui, inspector, "bold");
    assert_eq!(ui.class_name(bold), Some("CheckBox"));
    ui.set_prop(bold, "checked", true).unwrap();
    ui.fire(bold, "on_change", &EventArgs::Value(true.into()));
    assert_eq!(ui.get_prop(label, "bold").unwrap(), PropValue::Bool(true));
    // O enum: a lista com as opções da propriedade.
    let align = editor(&ui, inspector, "h_align");
    assert_eq!(ui.class_name(align), Some("ComboBox"));
    let items = ui.get_prop(align, "items").unwrap().to_str().unwrap().to_string();
    let center = items.split(';').position(|i| i == "center").expect(&items);
    ui.set_prop(align, "item_index", center as i64).unwrap();
    ui.fire(align, "on_change", &EventArgs::None);
    assert_eq!(ui.get_prop(label, "h_align").unwrap(), PropValue::Enum("center".into()));
    // O número: com a faixa da propriedade.
    let width = editor(&ui, inspector, "width");
    assert_eq!(ui.class_name(width), Some("NumberBox"));
    ui.set_prop(width, "value", 210.0).unwrap();
    ui.fire(width, "on_change", &EventArgs::None);
    assert_eq!(ui.get_prop(label, "width").unwrap().to_f64().unwrap(), 210.0);
    // O texto: grava ao sair do campo.
    let text = editor(&ui, inspector, "text");
    assert_eq!(ui.class_name(text), Some("Edit"));
    ui.set_prop(text, "text", "Bom dia").unwrap();
    ui.fire(text, "on_exit", &EventArgs::None);
    assert_eq!(ui.get_prop(label, "text").unwrap(), PropValue::String("Bom dia".into()));
    // A cor sem valor (a do tema): o campo vazio, não o seletor com uma cor inventada.
    let fill = editor(&ui, inspector, "fill");
    assert_eq!(ui.class_name(fill), Some("Edit"));
    assert_eq!(ui.get_prop(fill, "text").unwrap(), PropValue::String(String::new()));
    assert_eq!(*log.borrow(), ["on_change bold", "on_change h_align", "on_change width", "on_change text"]);
}

#[test]
fn a_refused_value_fires_on_error_and_the_editor_goes_back() {
    let (mut ui, label, inspector, log) = setup();
    let margins = editor(&ui, inspector, "margins");
    ui.set_prop(margins, "text", "1, 2, 3").unwrap();
    ui.fire(margins, "on_exit", &EventArgs::None);
    assert!(log.borrow().iter().any(|l| l.starts_with("on_error margins")), "{:?}", log.borrow());
    assert_eq!(ui.get_prop(margins, "text").unwrap(), PropValue::String("0".into()), "voltou ao valor do componente");
    assert_eq!(ui.get_prop(label, "margins").unwrap(), PropValue::Bounds(Bounds::all(0.0)));
}

#[test]
fn the_filter_hides_the_other_rows_and_their_titles() {
    let (mut ui, _, inspector, _) = setup();
    ui.set_prop(inspector, "filter", "wid").unwrap();
    let visible = |ui: &Ui, name: &str| ui.control(row(ui, inspector, name).unwrap().0).unwrap().visible();
    assert!(visible(&ui, "width") && visible(&ui, "min_width"));
    assert!(!visible(&ui, "text") && !visible(&ui, "height"));
    ui.set_prop(inspector, "filter", "").unwrap();
    assert!(visible(&ui, "text"));
}

#[test]
fn it_follows_the_component_after_each_activity() {
    let (mut ui, label, inspector, _) = setup();
    let check = ui.add(CheckBox::new("Liga"), ui.root_of(label));
    ui.set_prop(inspector, "target", PropValue::Component(Some(check))).unwrap();
    let checked = editor(&ui, inspector, "checked");
    assert_eq!(ui.get_prop(checked, "checked").unwrap(), PropValue::Bool(false));
    // O componente muda sozinho (o clique do usuário); o evento dele é a mexida que o inspetor
    // ouve, e a releitura vem pela fila da tela.
    ui.on(check, "on_change", |_, _, _| {});
    ui.set_prop(check, "checked", true).unwrap();
    ui.fire(check, "on_change", &EventArgs::Value(true.into()));
    ui.process_posted();
    assert_eq!(ui.get_prop(checked, "checked").unwrap(), PropValue::Bool(true));
    // O `refresh` relê na hora, sem mexida nenhuma.
    ui.set_prop(check, "checked", false).unwrap();
    ui.invoke(inspector, "refresh", &[]).unwrap();
    assert_eq!(ui.get_prop(checked, "checked").unwrap(), PropValue::Bool(false));
    // Sem alvo, as linhas saem.
    ui.set_prop(inspector, "target", PropValue::Component(None)).unwrap();
    assert!(ui.children(inspector).is_empty());
}

/// O número sem valor (o tamanho da fonte, que vem do tema) fica vazio, não com o mínimo da
/// faixa; o valor digitado grava, e apagar volta ao do tema.
#[test]
fn a_number_without_value_stays_empty_and_clearing_goes_back_to_the_theme() {
    let (mut ui, label, inspector, log) = setup();
    assert_eq!(ui.get_prop(label, "font_size").unwrap(), PropValue::Null);
    let size = editor(&ui, inspector, "font_size");
    assert_eq!(ui.class_name(size), Some("Edit"));
    assert_eq!(ui.get_prop(size, "text").unwrap(), PropValue::String(String::new()));
    // Sair do campo sem digitar não grava nada.
    ui.fire(size, "on_exit", &EventArgs::None);
    assert_eq!(ui.get_prop(label, "font_size").unwrap(), PropValue::Null);
    assert!(log.borrow().is_empty(), "{:?}", log.borrow());
    ui.set_prop(size, "text", "18").unwrap();
    ui.fire(size, "on_exit", &EventArgs::None);
    assert_eq!(ui.get_prop(label, "font_size").unwrap().to_f64().unwrap(), 18.0);
    ui.set_prop(size, "text", "").unwrap();
    ui.fire(size, "on_exit", &EventArgs::None);
    assert_eq!(ui.get_prop(label, "font_size").unwrap(), PropValue::Null);
    assert_eq!(*log.borrow(), ["on_change font_size", "on_change font_size"]);
}
