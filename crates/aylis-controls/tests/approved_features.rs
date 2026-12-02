//! Recursos de controles: as iniciais e a foto do `Avatar`, as linhas do `GridLayout`, os
//! textos e o ícone do `MessageDialog`, o `auto_check` do `Button`, o `highlight_mode` do
//! `Label`, a posição `main_form_center` e o cartão de hover (`hover_card`).

use aylis_controls::*;
use aylis_core::*;

fn setup() -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let f = ui.add_root(Form::new("frmTeste", 800.0, 600.0));
    (ui, f)
}

fn place(ui: &mut Ui, id: ComponentId, x: f32, y: f32, w: f32, h: f32) {
    ui.control_mut(id).unwrap().set_rect(x, y, w, h);
}

fn at(x: f32, y: f32) -> PointerEvent {
    PointerEvent { position: PointF::new(x, y), ..Default::default() }
}

// ---------------------------------------------------------------- Avatar

#[test]
fn avatar_initials_one_or_two_by_whole_grapheme() {
    let mut a = Avatar::new("ana souza lima");
    assert_eq!(a.initials(), "AL");
    a.initials = AvatarInitials::One;
    assert_eq!(a.initials(), "A");
    // O grafema inteiro: a letra com o acento combinado, a bandeira, o emoji com tom de pele.
    let mut a = Avatar::new("e\u{301}rico Souza");
    assert_eq!(a.initials(), "E\u{301}S");
    a.display_name = "\u{1F1E7}\u{1F1F7} Brasil".into();
    a.initials = AvatarInitials::One;
    assert_eq!(a.initials(), "\u{1F1E7}\u{1F1F7}");
    a.display_name = "\u{1F44D}\u{1F3FD}".into();
    assert_eq!(a.initials(), "\u{1F44D}\u{1F3FD}");
    a.display_name = "\u{1F469}\u{200D}\u{1F4BB} dev".into();
    a.initials = AvatarInitials::Two;
    assert_eq!(a.initials(), "\u{1F469}\u{200D}\u{1F4BB}D");
    // Por nome.
    let (mut ui, f) = setup();
    let av = ui.add(Avatar::new("Ana Souza"), f);
    ui.set_prop(av, "initials", "one").unwrap();
    assert_eq!(ui.get::<Avatar>(av).unwrap().initials(), "A");
    assert_eq!(ui.get_prop(av, "initials").unwrap(), PropValue::Enum("one".into()));
}

#[test]
fn avatar_has_picture_is_read_only() {
    let (mut ui, f) = setup();
    let av = ui.add(Avatar::new("Ana"), f);
    assert_eq!(ui.get_prop(av, "has_picture").unwrap(), PropValue::Bool(false));
    assert!(ui.set_prop(av, "has_picture", true).is_err(), "só de leitura");
    let info = ui.prop_info(av, "has_picture").unwrap();
    assert!(info.read_only);
    ui.get_mut::<Avatar>(av).unwrap().set_picture(Some(Image::rgba(1, 1, vec![255, 0, 0, 255])));
    assert_eq!(ui.get_prop(av, "has_picture").unwrap(), PropValue::Bool(true));
}

// ---------------------------------------------------------------- GridLayout

fn grid_with(ui: &mut Ui, f: ComponentId, children: usize, heights: f32) -> (ComponentId, Vec<ComponentId>) {
    let g = ui.add(GridLayout::default(), f);
    place(ui, g, 0.0, 0.0, 400.0, 300.0);
    ui.set_prop(g, "columns", 2).unwrap();
    ui.set_prop(g, "gap", 10.0).unwrap();
    let kids = (0..children)
        .map(|_| {
            let p = ui.add(Panel::new(50.0, heights), g);
            ui.set_prop(p, "margins", Bounds::all(0.0)).unwrap();
            p
        })
        .collect();
    (g, kids)
}

#[test]
fn grid_fill_rows_divides_the_height() {
    let (mut ui, f) = setup();
    let (g, kids) = grid_with(&mut ui, f, 4, 20.0);
    ui.layout();
    assert_eq!(ui.control(kids[2]).unwrap().bounds().height, 20.0, "desligado: a altura do conteúdo");
    ui.set_prop(g, "fill_rows", true).unwrap();
    ui.layout();
    // Duas linhas em 300 de altura com 10 de vão: 145 cada.
    let b = ui.control(kids[2]).unwrap().bounds();
    assert_eq!((b.y, b.height), (155.0, 145.0));
}

#[test]
fn grid_min_row_height() {
    let (mut ui, f) = setup();
    let (g, kids) = grid_with(&mut ui, f, 4, 20.0);
    ui.set_prop(g, "min_row_height", 60.0).unwrap();
    ui.layout();
    let b = ui.control(kids[2]).unwrap().bounds();
    assert_eq!((b.y, b.height), (70.0, 60.0));
    // Com `fill_rows` numa grade baixa, o mínimo vence a divisão.
    ui.control_mut(g).unwrap().set_height(80.0);
    ui.set_prop(g, "fill_rows", true).unwrap();
    ui.layout();
    assert_eq!(ui.control(kids[2]).unwrap().bounds().height, 60.0);
}

// ---------------------------------------------------------------- MessageDialog

/// Os textos dos botões da caixa aberta, da esquerda para a direita.
fn dialog_buttons(ui: &Ui, dialog: ComponentId) -> Vec<String> {
    let mut found = Vec::new();
    let mut stack = vec![dialog];
    while let Some(id) = stack.pop() {
        if let Some(b) = ui.get::<Button>(id) {
            found.push((ui.absolute_rect(id).map_or(0.0, |r| r.x), b.text.clone()));
        }
        stack.extend(ui.children(id).iter().copied());
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|(_, t)| t).collect()
}

#[test]
fn message_dialog_captions_in_order_and_in_confirm() {
    let (mut ui, f) = setup();
    let d = ui.add(MessageDialog::new("Salvar?", DlgKind::Confirmation, &[ModalResult::Yes, ModalResult::No, ModalResult::Cancel]), f);
    ui.set_prop(d, "captions", "Salvar;;Voltar").unwrap();
    let dialog = MessageDialog::execute(&mut ui, d).unwrap();
    ui.layout();
    assert_eq!(dialog_buttons(&ui, dialog), ["Salvar", "Não", "Voltar"], "o vazio fica com o padrão");
    let dialog = confirm_with(&mut ui, "Excluir", "Excluir o perfil?", &["Excluir", "Manter"], true, |_, _| {});
    ui.layout();
    assert_eq!(dialog_buttons(&ui, dialog), ["Excluir", "Manter"]);
}

#[test]
fn message_dialog_show_icon() {
    let (mut ui, f) = setup();
    let d = ui.add(MessageDialog::new("Pronto.", DlgKind::Information, &[ModalResult::Ok]), f);
    assert_eq!(ui.get_prop(d, "show_icon").unwrap(), PropValue::Bool(true), "ligado por padrão");
    let with = MessageDialog::execute(&mut ui, d).unwrap();
    ui.set_prop(d, "show_icon", false).unwrap();
    let without = MessageDialog::execute(&mut ui, d).unwrap();
    ui.layout();
    let width = |ui: &Ui, id| ui.control(id).unwrap().width();
    assert!(width(&ui, without) < width(&ui, with), "sem o ícone, a caixa fica mais estreita");
    // O texto começa no padding, sem o lugar do ícone.
    let label = |ui: &Ui, dialog: ComponentId| {
        let mut stack = vec![dialog];
        while let Some(id) = stack.pop() {
            if ui.get::<Label>(id).is_some() {
                return ui.absolute_rect(id).unwrap().x;
            }
            stack.extend(ui.children(id).iter().copied());
        }
        panic!("sem o texto")
    };
    assert!(label(&ui, without) < label(&ui, with));
}

// ---------------------------------------------------------------- Button

#[test]
fn button_auto_check_off_leaves_checked_to_the_app() {
    let (mut ui, f) = setup();
    let b = ui.add(Button::new("Gravar"), f);
    place(&mut ui, b, 10.0, 10.0, 100.0, 30.0);
    ui.set_prop(b, "checkable", true).unwrap();
    assert_eq!(ui.get_prop(b, "auto_check").unwrap(), PropValue::Bool(true), "ligado por padrão");
    ui.set_prop(b, "auto_check", false).unwrap();
    let clicks = std::rc::Rc::new(std::cell::Cell::new(0));
    let c = clicks.clone();
    ui.on(b, "on_click", move |_, _, _| c.set(c.get() + 1));
    ui.layout();
    ui.pointer_down(f, at(20.0, 20.0));
    ui.pointer_up(f, at(20.0, 20.0));
    assert_eq!(clicks.get(), 1);
    assert_eq!(ui.get_prop(b, "checked").unwrap(), PropValue::Bool(false), "o clique não marca");
    ui.set_prop(b, "checked", true).unwrap();
    ui.pointer_down(f, at(20.0, 20.0));
    ui.pointer_up(f, at(20.0, 20.0));
    assert_eq!(ui.get_prop(b, "checked").unwrap(), PropValue::Bool(true), "nem desmarca");
    // Ligado, como sempre.
    ui.set_prop(b, "auto_check", true).unwrap();
    ui.pointer_down(f, at(20.0, 20.0));
    ui.pointer_up(f, at(20.0, 20.0));
    assert_eq!(ui.get_prop(b, "checked").unwrap(), PropValue::Bool(false));
}

// ---------------------------------------------------------------- Label

#[test]
fn label_highlight_words_marks_each_term() {
    let line = "Árvore de Natal: a árvore grande";
    assert_eq!(highlight_ranges(line, "árvore natal", HighlightMode::Phrase), Vec::<(usize, usize)>::new());
    assert_eq!(highlight_ranges(line, "arvore natal", HighlightMode::Words), [(0, 6), (10, 15), (19, 25)]);
    // Termos que se cruzam viram um trecho só.
    assert_eq!(highlight_ranges("abcdef", "abc cde", HighlightMode::Words), [(0, 5)]);
    let (mut ui, f) = setup();
    let l = ui.add(Label::new(line), f);
    assert_eq!(ui.get_prop(l, "highlight_mode").unwrap(), PropValue::Enum("phrase".into()), "o padrão é o de hoje");
    ui.set_prop(l, "highlight_mode", "words").unwrap();
    assert_eq!(ui.get::<Label>(l).unwrap().highlight_mode, HighlightMode::Words);
}

// ---------------------------------------------------------------- Posição

#[test]
fn form_position_main_form_center_has_a_name() {
    let (mut ui, _) = setup();
    let other = ui.add_root(Form::new("frmOutro", 300.0, 200.0));
    ui.set_prop(other, "position", "main_form_center").unwrap();
    assert_eq!(ui.get_prop(other, "position").unwrap(), PropValue::Enum("main_form_center".into()));
    assert_eq!(<FormPosition as PropEnum>::from_name("main_form_center"), Some(FormPosition::MainFormCenter));
}

// ---------------------------------------------------------------- Cartão de hover

fn hover_setup() -> (Ui, ComponentId, ComponentId, ComponentId, ComponentId) {
    let (mut ui, f) = setup();
    ui.show(f).unwrap();
    let edit = ui.add(Edit::new(""), f);
    place(&mut ui, edit, 400.0, 400.0, 200.0, 30.0);
    let anchor = ui.add(Button::new("Ana"), f);
    place(&mut ui, anchor, 10.0, 10.0, 100.0, 30.0);
    let card = ui.add(Popover::default(), f);
    place(&mut ui, card, 0.0, 0.0, 200.0, 120.0);
    ui.set_prop(anchor, "hover_card", PropValue::Component(Some(card))).unwrap();
    ui.layout();
    ui.set_focus(edit);
    (ui, f, anchor, card, edit)
}

/// Uma volta do laço da plataforma: os timers e o que foi postado.
fn tick(ui: &mut Ui, time: f64) {
    ui.set_time(time);
    ui.run_timers();
    ui.process_posted();
    ui.layout();
}

#[test]
fn hover_card_opens_after_the_delay_without_taking_focus() {
    let (mut ui, f, anchor, card, edit) = hover_setup();
    assert_eq!(ui.get_prop(anchor, "hover_card").unwrap(), PropValue::Component(Some(card)));
    ui.set_time(0.0);
    ui.pointer_move(f, at(50.0, 20.0));
    tick(&mut ui, 0.0);
    tick(&mut ui, 0.5);
    assert!(!Popover::is_open(&ui, card), "antes do atraso");
    assert!(ui.next_wake().is_some_and(|t| (t - 1.0).abs() < 1e-6), "acorda quando o atraso vence");
    tick(&mut ui, 1.05);
    assert!(Popover::is_open(&ui, card), "abriu com o mouse parado");
    assert_eq!(ui.focused(f), Some(edit), "o foco ficou no campo");
    // Ao lado da âncora (embaixo, com o vão do popover).
    let r = ui.absolute_rect(card).unwrap();
    assert_eq!((r.x, r.y), (10.0, 46.0));
}

#[test]
fn hover_card_delay_is_per_anchor() {
    let (mut ui, f, anchor, card, _) = hover_setup();
    ui.set_prop(anchor, "hover_delay", 2000.0).unwrap();
    ui.set_time(0.0);
    ui.pointer_move(f, at(50.0, 20.0));
    tick(&mut ui, 0.0);
    tick(&mut ui, 1.05);
    assert!(!Popover::is_open(&ui, card), "o atraso da âncora é maior que o da dica");
    tick(&mut ui, 2.05);
    assert!(Popover::is_open(&ui, card));
}

#[test]
fn hover_card_closes_when_the_mouse_leaves_both_with_a_grace() {
    let (mut ui, f, _, card, _) = hover_setup();
    ui.set_time(0.0);
    ui.pointer_move(f, at(50.0, 20.0));
    tick(&mut ui, 0.0);
    tick(&mut ui, 1.0);
    assert!(Popover::is_open(&ui, card));
    // Atravessa o vão (entre a âncora, que acaba em 40, e o cartão, que começa em 46) e entra
    // no cartão: continua aberto.
    ui.pointer_move(f, at(50.0, 43.0));
    tick(&mut ui, 1.1);
    ui.pointer_move(f, at(50.0, 100.0));
    tick(&mut ui, 1.2);
    assert!(Popover::is_open(&ui, card), "no cartão");
    // Fora dos dois: fecha depois da tolerância.
    ui.pointer_move(f, at(700.0, 300.0));
    tick(&mut ui, 1.3);
    assert!(Popover::is_open(&ui, card), "dentro da tolerância");
    tick(&mut ui, 1.3 + 0.3 + 0.05);
    assert!(!Popover::is_open(&ui, card), "fechou");
}

#[test]
fn hover_card_works_on_a_virtual_list_row_copy() {
    let (mut ui, f) = setup();
    let card = ui.add(Popover::default(), f);
    place(&mut ui, card, 0.0, 0.0, 200.0, 120.0);
    let list = ui.add(VirtualList::default(), f);
    place(&mut ui, list, 0.0, 0.0, 300.0, 400.0);
    let row = ui.add(Panel::new(300.0, 40.0), list);
    ui.set_name(row, "pnlLinha").unwrap();
    let name = ui.add(Label::new("nome"), row);
    ui.set_name(name, "lblNome").unwrap();
    place(&mut ui, name, 0.0, 0.0, 150.0, 40.0);
    ui.set_prop(name, "hover_card", PropValue::Component(Some(card))).unwrap();
    ui.show(f).unwrap();
    ui.set_prop(row, "visible", false).unwrap();
    ui.set_prop(list, "item_height", 40.0).unwrap();
    ui.set_prop(list, "item_count", 5).unwrap();
    ui.layout();
    VirtualList::refresh(&mut ui, list);
    ui.layout();
    let copy = VirtualList::part_named(&ui, list, 2, "lblNome").expect("a cópia da linha 3");
    assert_eq!(ui.get_prop(copy, "hover_card").unwrap(), PropValue::Component(Some(card)), "a cópia aponta para o mesmo popover");
    let r = ui.absolute_rect(copy).unwrap();
    ui.set_time(0.0);
    ui.pointer_move(f, at(r.x + 10.0, r.y + 10.0));
    tick(&mut ui, 0.0);
    tick(&mut ui, 1.0);
    assert!(Popover::is_open(&ui, card));
    let c = ui.absolute_rect(card).unwrap();
    // Embaixo da cópia da linha 3, com o vão do popover (e não da linha do modelo).
    assert_eq!(c.y, r.bottom() + 6.0, "ao lado da cópia");
}

#[test]
fn popover_popup_at_a_point() {
    let (mut ui, f) = setup();
    ui.show(f).unwrap();
    let card = ui.add(Popover::default(), f);
    place(&mut ui, card, 0.0, 0.0, 200.0, 120.0);
    Popover::popup_at(&mut ui, card, PointF::new(300.0, 250.0)).unwrap();
    ui.layout();
    assert!(Popover::is_open(&ui, card));
    let r = ui.absolute_rect(card).unwrap();
    assert_eq!((r.x, r.y), (300.0, 250.0));
    // Sem sair do form.
    Popover::popup_at(&mut ui, card, PointF::new(780.0, 590.0)).unwrap();
    ui.layout();
    let r = ui.absolute_rect(card).unwrap();
    assert!(r.right() <= 800.0 && r.bottom() <= 600.0, "{r:?}");
    // Pelo nome (o protocolo).
    ui.invoke(card, "popup_at", &[PropValue::Float(10.0), PropValue::Float(20.0)]).unwrap();
    ui.process_posted();
    ui.layout();
    let r = ui.absolute_rect(card).unwrap();
    assert_eq!((r.x, r.y), (10.0, 20.0));
}

