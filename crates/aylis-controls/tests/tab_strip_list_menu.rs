//! TabStrip com muitas abas: a lista de todas (`show_list`, o ▾ na ponta da faixa) e o menu do
//! botão direito numa aba (`tab_menu`: Fechar, Fechar as outras, as da direita e as da
//! esquerda), também pelos métodos `select_tab` e `close_tabs`.

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls::*;
use aylis_core::pages::RecordingCanvas;
use aylis_core::*;

fn setup() -> Ui {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    ui
}

/// Um form com a faixa de cinco abas no topo, cada uma com a sua página.
fn window(ui: &mut Ui, show_list: bool, tab_menu: bool) -> (ComponentId, ComponentId) {
    let form = ui.add_root(Form::new("Teste", 800.0, 400.0));
    let strip = ui.add(TabStrip::new(), form);
    ui.control_mut(strip).unwrap().set_align(Align::Top).set_height(40.0);
    let host = ui.add(Layout::default(), form);
    ui.control_mut(host).unwrap().set_align(Align::Client);
    {
        let s = ui.get_mut::<TabStrip>(strip).unwrap();
        s.page_host = Some(host);
        s.show_list = show_list;
        s.tab_menu = tab_menu;
    }
    for t in ["A", "B", "C", "D", "E"] {
        let page = ui.add(Panel::default(), host);
        TabStrip::add_page(ui, strip, t, "", page);
    }
    ui.show(form).unwrap();
    ui.layout();
    paint(ui, form);
    (form, strip)
}

fn paint(ui: &mut Ui, form: ComponentId) {
    let mut canvas = RecordingCanvas::new(None);
    ui.request_repaint();
    ui.paint(form, &mut canvas);
}

fn titles(ui: &Ui, strip: ComponentId) -> Vec<String> {
    ui.get::<TabStrip>(strip).unwrap().tabs().iter().map(|t| t.title.clone()).collect()
}

/// O ponto de tela no meio da aba `index`.
fn tab_center(ui: &Ui, strip: ComponentId, index: usize) -> PointF {
    let r = ui.absolute_rect(strip).unwrap();
    let n = ui.get::<TabStrip>(strip).unwrap().tabs().len();
    // As abas dividem a faixa (com as larguras naturais, não passam de 240 cada).
    let w = ((r.width - 16.0 - 30.0 - 8.0 - 32.0) / n as f32).min(240.0);
    PointF::new(r.x + 8.0 + w * index as f32 + w / 2.0, r.y + 22.0)
}

#[test]
fn the_tabs_to_close_go_from_the_last_to_the_first() {
    let tabs_to_close = TabStrip::tabs_to_close;
    assert_eq!(tabs_to_close(5, 2, "this").unwrap(), vec![2]);
    assert_eq!(tabs_to_close(5, 2, "others").unwrap(), vec![4, 3, 1, 0]);
    assert_eq!(tabs_to_close(5, 2, "right").unwrap(), vec![4, 3]);
    assert_eq!(tabs_to_close(5, 2, "left").unwrap(), vec![1, 0]);
    assert!(tabs_to_close(5, 4, "right").unwrap().is_empty());
    assert!(tabs_to_close(5, 7, "this").is_err());
    assert!(tabs_to_close(5, 1, "todas").is_err());
}

/// `close_tabs` fecha cada aba pelo `on_close` (com `auto_close`, a aba sai), e a que ficou
/// continua com a página dela.
#[test]
fn close_tabs_closes_the_others_the_right_and_the_left() {
    let mut ui = setup();
    let (_, strip) = window(&mut ui, false, true);
    let closed = Rc::new(RefCell::new(Vec::new()));
    {
        let closed = closed.clone();
        ui.on(strip, "on_close", move |_, _, args| {
            if let EventArgs::Value(v) = args {
                closed.borrow_mut().push(v.to_i64().unwrap());
            }
        });
    }
    ui.invoke(strip, "close_tabs", &[PropValue::Int(3), PropValue::String("right".into())]).unwrap();
    assert_eq!(titles(&ui, strip), ["A", "B", "C", "D"]);
    ui.invoke(strip, "close_tabs", &[PropValue::Int(2), PropValue::String("left".into())]).unwrap();
    assert_eq!(titles(&ui, strip), ["C", "D"]);
    assert_eq!(*closed.borrow(), vec![4, 1, 0], "um on_close por aba, da última para a primeira");
    ui.invoke(strip, "close_tabs", &[PropValue::Int(1), PropValue::String("others".into())]).unwrap();
    assert_eq!(titles(&ui, strip), ["D"]);
    assert!(ui.invoke(strip, "close_tabs", &[PropValue::Int(9), PropValue::String("this".into())]).is_err());
}

/// Sem `auto_close`, a faixa só avisa: quem usa decide cada uma (perguntar se salva) e chama
/// `remove`; da última para a primeira, o índice das que faltam não muda.
#[test]
fn without_auto_close_the_app_closes_each_one() {
    let mut ui = setup();
    let (_, strip) = window(&mut ui, false, true);
    ui.get_mut::<TabStrip>(strip).unwrap().auto_close = false;
    ui.on(strip, "on_close", move |ui, sender, args| {
        if let EventArgs::Value(v) = args {
            let i = v.to_i64().unwrap() as usize;
            // Recusa fechar a "D" (como um "Cancelar" do salvar).
            if ui.get::<TabStrip>(sender).unwrap().tabs()[i].title != "D" {
                TabStrip::close_tab(ui, sender, i);
            }
        }
    });
    ui.invoke(strip, "close_tabs", &[PropValue::Int(0), PropValue::String("others".into())]).unwrap();
    assert_eq!(titles(&ui, strip), ["A", "D"]);
}

/// O botão direito numa aba abre o menu dela; os itens fecham pela regra de cada um. Sem
/// `tab_menu`, não há menu.
#[test]
fn the_right_click_on_a_tab_opens_its_close_menu() {
    let mut ui = setup();
    let (form, strip) = window(&mut ui, false, false);
    let p = tab_center(&ui, strip, 2);
    let right = PointerEvent { position: p, button: PointerButton::Secondary, click_count: 1, ..Default::default() };
    ui.pointer_down(form, right);
    ui.pointer_up(form, right);
    let menus = |ui: &Ui| ui.children(strip).iter().copied().filter(|&c| ui.get::<PopupMenu>(c).is_some()).collect::<Vec<_>>();
    assert!(menus(&ui).is_empty(), "sem tab_menu, sem menu");

    ui.get_mut::<TabStrip>(strip).unwrap().tab_menu = true;
    paint(&mut ui, form);
    ui.pointer_down(form, right);
    ui.pointer_up(form, right);
    let menu = *menus(&ui).first().expect("o menu da aba");
    let items: Vec<String> = ui.children(menu).iter().map(|&i| ui.get::<MenuItem>(i).unwrap().text.clone()).collect();
    assert_eq!(items, ["Fechar", "Fechar as outras", "Fechar as da direita", "Fechar as da esquerda"]);
    let right_item = ui.children(menu)[2];
    ui.click(right_item);
    assert_eq!(titles(&ui, strip), ["A", "B", "C"]);
}

/// O ▾ (`show_list`) lista todas as abas, com a escolhida marcada; escolher uma vai até ela.
#[test]
fn the_list_button_shows_every_tab_and_goes_to_the_chosen_one() {
    let mut ui = setup();
    let (form, strip) = window(&mut ui, true, false);
    let r = ui.absolute_rect(strip).unwrap();
    let button = PointerEvent { position: PointF::new(r.right() - 6.0 - 14.0, r.y + 22.0), button: PointerButton::Primary, click_count: 1, ..Default::default() };
    ui.pointer_down(form, button);
    ui.pointer_up(form, button);
    let menu = ui.children(strip).iter().copied().find(|&c| ui.get::<PopupMenu>(c).is_some()).expect("a lista das abas");
    let items: Vec<(String, bool)> = ui.children(menu).iter().map(|&i| {
        let m = ui.get::<MenuItem>(i).unwrap();
        (m.text.clone(), m.checked)
    }).collect();
    assert_eq!(items.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>(), ["A", "B", "C", "D", "E"]);
    let active = ui.get::<TabStrip>(strip).unwrap().tab_index as usize;
    assert_eq!(items.iter().filter(|(_, c)| *c).count(), 1, "só a escolhida marcada");
    assert!(items[active].1, "a escolhida marcada");
    let target = if active == 1 { 3 } else { 1 };
    let changed = Rc::new(RefCell::new(None));
    {
        let changed = changed.clone();
        ui.on(strip, "on_change", move |_, _, args| {
            if let EventArgs::Value(v) = args {
                *changed.borrow_mut() = v.to_i64().ok();
            }
        });
    }
    let item = ui.children(menu)[target];
    ui.click(item);
    assert_eq!(ui.get::<TabStrip>(strip).unwrap().tab_index, target as i64);
    assert_eq!(*changed.borrow(), Some(target as i64), "on_change como o clique na aba");
    // Sem show_list, a faixa não tem o ▾ (o clique ali não abre nada novo).
    assert!(ui.invoke(strip, "select_tab", &[PropValue::Int(9)]).is_err());
}
