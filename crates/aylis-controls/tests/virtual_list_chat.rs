//! A `VirtualList` de um chat: abrir e ficar no fim (`anchor: end`), pedir as anteriores
//! (`load_more_at`), inserir no começo sem mexer no que se lê, rolar até um item alinhado (com
//! ou sem animação), o `on_scroll` da pessoa, as linhas medidas pelo conteúdo
//! (`measure_items`), o `auto_size` da lista e o `part` pela identidade.

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls::*;
use aylis_core::*;

/// Form 400 x 400 com a lista (300 de altura, linhas de 50) e o modelo: um painel com o
/// rótulo `lblTexto`, preenchido no `on_bind`.
fn scene(ui: &mut Ui, count: i64) -> (ComponentId, ComponentId) {
    aylis_controls::register(ui);
    let form = ui.add_root(Form::new("frmChat", 400.0, 400.0));
    let list = ui.add(VirtualList::default(), form);
    ui.control_mut(list).unwrap().set_rect(0.0, 0.0, 400.0, 300.0);
    let template = ui.add(Panel::new(400.0, 50.0), list);
    let label = ui.add(Label::new("modelo"), template);
    ui.set_name(label, "lblTexto").unwrap();
    ui.set_prop(list, "item_height", 50.0).unwrap();
    ui.set_prop(list, "item_count", count).unwrap();
    (form, list)
}

fn binds(ui: &mut Ui, list: ComponentId) -> Rc<RefCell<Vec<i64>>> {
    let log = Rc::new(RefCell::new(Vec::new()));
    let l = log.clone();
    ui.on(list, "on_bind", move |ui, list, args| {
        let EventArgs::Value(PropValue::Int(i)) = args else { return };
        l.borrow_mut().push(*i);
        let row = VirtualList::item(ui, list, *i as usize).unwrap();
        let label = ui.find_in(row, "lblTexto").unwrap();
        let _ = ui.set_prop(label, "text", format!("Item {i}"));
    });
    log
}

fn offset(ui: &Ui, list: ComponentId) -> f32 {
    ui.get_prop(list, "scroll_offset").unwrap().to_f64().unwrap() as f32
}

fn wheel(ui: &mut Ui, form: ComponentId, dy: f32) {
    ui.wheel(form, WheelEvent { position: PointF::new(100.0, 100.0), delta: PointF::new(0.0, -dy), ..Default::default() });
    ui.layout();
}

fn row_y(ui: &Ui, list: ComponentId, index: usize) -> f32 {
    ui.control(VirtualList::item(ui, list, index).expect("à vista")).unwrap().bounds().y
}

#[test]
fn anchored_at_the_end_it_opens_and_stays_at_the_end() {
    let mut ui = Ui::new();
    let (form, list) = scene(&mut ui, 100);
    ui.set_prop(list, "anchor", "end").unwrap();
    ui.layout();
    // 100 x 50 - 300: abre no fim.
    assert_eq!(offset(&ui, list), 4700.0);
    assert_eq!(VirtualList::visible(&ui, list).last(), Some(&99));
    // Chega uma mensagem: continua no fim.
    ui.set_prop(list, "item_count", 101).unwrap();
    ui.layout();
    assert_eq!(offset(&ui, list), 4750.0, "no fim, a mensagem nova aparece");
    // A pessoa subiu: a mensagem nova não a leva para o fim.
    wheel(&mut ui, form, -500.0);
    assert_eq!(offset(&ui, list), 4250.0);
    ui.set_prop(list, "item_count", 102).unwrap();
    ui.layout();
    assert_eq!(offset(&ui, list), 4250.0, "lendo acima, fica onde está");
}

#[test]
fn near_the_start_it_asks_for_the_previous_ones_and_inserting_keeps_the_view() {
    let mut ui = Ui::new();
    let (form, list) = scene(&mut ui, 30);
    let bound = binds(&mut ui, list);
    ui.set_prop(list, "anchor", "end").unwrap();
    ui.set_prop(list, "load_more_at", "start").unwrap();
    let asked = Rc::new(RefCell::new(Vec::new()));
    let a = asked.clone();
    ui.on(list, "on_load_previous", move |_, _, args| {
        if let EventArgs::Value(PropValue::Int(n)) = args {
            a.borrow_mut().push(*n);
        }
    });
    let more = Rc::new(RefCell::new(0));
    let m = more.clone();
    ui.on(list, "on_load_more", move |_, _, _| *m.borrow_mut() += 1);
    ui.layout();
    ui.process_events();
    assert!(asked.borrow().is_empty(), "no fim, longe do começo");
    assert_eq!(*more.borrow(), 0, "com `start`, sem o `on_load_more`");
    // Sobe até perto do começo: pede as anteriores, uma vez.
    wheel(&mut ui, form, -1100.0);
    ui.process_events();
    assert_eq!(*asked.borrow(), [30]);
    wheel(&mut ui, form, -10.0);
    ui.process_events();
    assert_eq!(*asked.borrow(), [30], "uma vez por quantidade");

    // As 20 anteriores entram no começo: o item à vista fica no mesmo pixel, e as linhas à
    // vista não são preenchidas de novo.
    let first = VirtualList::visible(&ui, list)[0];
    let y = row_y(&ui, list, first);
    bound.borrow_mut().clear();
    VirtualList::insert_items(&mut ui, list, 0, 20);
    ui.layout();
    ui.process_events();
    assert_eq!(ui.get_prop(list, "item_count").unwrap(), PropValue::Int(50));
    assert_eq!(row_y(&ui, list, first + 20), y, "o mesmo item no mesmo pixel");
    let rebound: Vec<i64> = bound.borrow().iter().copied().filter(|&i| (i as usize) >= first + 20).collect();
    assert!(rebound.is_empty(), "as linhas à vista ficam com os itens delas: {rebound:?}");
}

#[test]
fn scrolling_to_an_item_aligned_and_by_code_does_not_fire_on_scroll() {
    let mut ui = Ui::new();
    let (form, list) = scene(&mut ui, 1000);
    ui.layout();
    let scrolls = Rc::new(RefCell::new(Vec::new()));
    let s = scrolls.clone();
    ui.on(list, "on_scroll", move |_, _, args| {
        if let EventArgs::Value(PropValue::Float(y)) = args {
            s.borrow_mut().push(*y);
        }
    });
    VirtualList::scroll_to_item(&mut ui, list, 100, ScrollAlign::Start, 10.0, false);
    assert_eq!(offset(&ui, list), 4990.0, "o começo do item, 10 para dentro");
    VirtualList::scroll_to_item(&mut ui, list, 100, ScrollAlign::Center, 0.0, false);
    assert_eq!(offset(&ui, list), 5025.0 - 150.0);
    VirtualList::scroll_to_item(&mut ui, list, 100, ScrollAlign::End, 0.0, false);
    assert_eq!(offset(&ui, list), 5050.0 - 300.0);
    ui.invoke(list, "scroll_to_item", &[PropValue::Int(10), PropValue::Enum("start".into()), PropValue::Float(0.0), PropValue::Bool(false)]).unwrap();
    assert_eq!(offset(&ui, list), 500.0);
    VirtualList::scroll_by(&mut ui, list, 25.0);
    assert_eq!(offset(&ui, list), 525.0);
    ui.set_prop(list, "scroll_offset", 1000.0).unwrap();
    ui.layout();
    assert_eq!(offset(&ui, list), 1000.0);
    ui.process_events();
    assert!(scrolls.borrow().is_empty(), "o código posicionando não avisa");
    // A roda avisa.
    wheel(&mut ui, form, 100.0);
    ui.process_events();
    assert_eq!(*scrolls.borrow(), [1100.0]);
    // A largura útil, sem a barra.
    assert_eq!(VirtualList::item_extent(&ui, list), 400.0);
    ui.set_prop(list, "scroll_bar", "always").unwrap();
    ui.layout();
    assert_eq!(ui.invoke(list, "item_extent", &[]).unwrap(), PropValue::Float(390.0));
}

#[test]
fn the_animated_scroll_glides_and_stops_when_the_person_scrolls() {
    let mut ui = Ui::new();
    let (form, list) = scene(&mut ui, 1000);
    ui.layout();
    VirtualList::scroll_to_item(&mut ui, list, 40, ScrollAlign::Start, 0.0, true);
    assert_eq!(offset(&ui, list), 0.0, "anima: começa de onde está");
    ui.advance(0.1);
    ui.tick();
    let mid = offset(&ui, list);
    assert!(mid > 0.0 && mid < 2000.0, "no caminho: {mid}");
    ui.advance(1.0);
    ui.tick();
    assert_eq!(offset(&ui, list), 2000.0, "chega ao item");
    // Pelo `invoke`, e a roda no meio para o deslize.
    ui.invoke(list, "scroll_to", &[PropValue::Int(0), PropValue::Bool(true)]).unwrap();
    ui.advance(0.1);
    ui.tick();
    wheel(&mut ui, form, 50.0);
    let here = offset(&ui, list);
    ui.advance(1.0);
    ui.tick();
    assert_eq!(offset(&ui, list), here, "a pessoa rolou: o deslize parou");
}

#[test]
fn invalidating_sizes_redoes_only_the_range_and_keeps_the_view() {
    let mut ui = Ui::new();
    let (_form, list) = scene(&mut ui, 1000);
    let sizes = Rc::new(RefCell::new(vec![50.0f32; 1000]));
    let s = sizes.clone();
    VirtualList::set_sizer(&mut ui, list, move |i| s.borrow()[i]);
    ui.layout();
    VirtualList::scroll_to_item(&mut ui, list, 100, ScrollAlign::Start, 0.0, false);
    ui.layout();
    assert_eq!(row_y(&ui, list, 100), 0.0);
    // Itens antes e dentro da vista crescem.
    sizes.borrow_mut()[10] = 150.0;
    sizes.borrow_mut()[101] = 90.0;
    VirtualList::invalidate_sizes(&mut ui, list, 10, 1);
    VirtualList::invalidate_sizes(&mut ui, list, 101, 1);
    ui.layout();
    assert_eq!(row_y(&ui, list, 100), 0.0, "o item à vista no mesmo pixel");
    assert_eq!(VirtualList::item_span(&ui, list, 100), Some((5100.0, 50.0)));
    assert_eq!(VirtualList::item_span(&ui, list, 102), Some((5100.0 + 50.0 + 90.0, 50.0)));
}

/// O modelo do chat: o painel com o texto quebrado encaixado em cima (a altura sai do texto).
fn chat_scene(ui: &mut Ui, texts: Vec<String>) -> (ComponentId, ComponentId) {
    aylis_controls::register(ui);
    let form = ui.add_root(Form::new("frmChat", 400.0, 400.0));
    let list = ui.add(VirtualList::default(), form);
    ui.control_mut(list).unwrap().set_rect(0.0, 0.0, 300.0, 300.0);
    let template = ui.add(Panel::new(300.0, 40.0), list);
    ui.set_prop(template, "padding", Bounds::all(0.0)).unwrap();
    let label = ui.add(Label::new(""), template);
    ui.set_name(label, "lblTexto").unwrap();
    ui.set_prop(label, "align", "top").unwrap();
    ui.set_prop(label, "wrap", true).unwrap();
    ui.set_prop(label, "auto_size", true).unwrap();
    ui.set_prop(label, "margins", Bounds::all(0.0)).unwrap();
    ui.set_prop(list, "item_height", 40.0).unwrap();
    ui.set_prop(list, "measure_items", true).unwrap();
    let count = texts.len() as i64;
    ui.on(list, "on_bind", move |ui, list, args| {
        let EventArgs::Value(PropValue::Int(i)) = args else { return };
        let label = VirtualList::part_named(ui, list, *i as usize, "lblTexto").unwrap();
        let _ = ui.set_prop(label, "text", texts[*i as usize].clone());
    });
    ui.set_prop(list, "item_count", count).unwrap();
    ui.layout();
    ui.tick();
    ui.layout();
    (form, list)
}

#[test]
fn the_rows_that_appear_are_measured_by_their_content() {
    let mut ui = Ui::new();
    let long = "uma mensagem comprida que quebra em várias linhas ".repeat(6);
    let texts: Vec<String> = (0..1000).map(|i| if i % 2 == 0 { format!("oi {i}") } else { long.clone() }).collect();
    let (form, list) = chat_scene(&mut ui, texts);
    let (s0, h0) = VirtualList::item_span(&ui, list, 0).unwrap();
    let (s1, h1) = VirtualList::item_span(&ui, list, 1).unwrap();
    assert_eq!(s0, 0.0);
    assert!(h0 < 40.0, "a curta mede menos que a estimativa: {h0}");
    assert!(h1 > 60.0, "a comprida quebra em várias linhas: {h1}");
    assert_eq!(s1, h0);
    let row = VirtualList::item(&ui, list, 1).unwrap();
    assert_eq!(ui.control(row).unwrap().bounds().height, h1, "a linha tem a altura medida");
    // Os que não apareceram ficam com a estimativa.
    assert_eq!(VirtualList::item_span(&ui, list, 900).unwrap().1, 40.0);
    // Rolar mede as que aparecem, e o item à vista não pula.
    wheel(&mut ui, form, 600.0);
    ui.tick();
    ui.layout();
    let first = VirtualList::visible(&ui, list)[0];
    let y = row_y(&ui, list, first + 1);
    ui.tick();
    ui.layout();
    assert_eq!(row_y(&ui, list, first + 1), y, "medir de novo não mexe no que se lê");
}

/// Uma linha à vista, com o topo cortado no alto em mais que a estimativa, muda de altura (o
/// "expandir" de uma bolha): ela continua no mesmo lugar até a medida nova, e a lista não pula
/// para os itens de depois.
#[test]
fn a_row_cut_at_the_top_that_changes_size_keeps_the_list_in_place() {
    let mut ui = Ui::new();
    let long = "uma mensagem comprida que quebra em várias linhas ".repeat(30);
    let texts = Rc::new(RefCell::new((0..50).map(|i| if i == 1 { long.clone() } else { format!("oi {i}") }).collect::<Vec<_>>()));
    let t = texts.clone();
    let (form, list) = chat_scene(&mut ui, texts.borrow().clone());
    ui.on(list, "on_bind", move |ui, list, args| {
        let EventArgs::Value(PropValue::Int(i)) = args else { return };
        let label = VirtualList::part_named(ui, list, *i as usize, "lblTexto").unwrap();
        let _ = ui.set_prop(label, "text", t.borrow()[*i as usize].clone());
    });
    let (s1, h1) = VirtualList::item_span(&ui, list, 1).unwrap();
    assert!(h1 > 200.0, "a linha comprida: {h1}");
    // O topo dela 150 px acima da área (mais que a estimativa de 40).
    let dy = s1 + 150.0 - offset(&ui, list);
    wheel(&mut ui, form, dy);
    ui.tick();
    ui.layout();
    let y = row_y(&ui, list, 1);
    assert!(y < -100.0, "cortada no alto: {y}");
    let below = row_y(&ui, list, 2);
    // Ela cresce: o app muda a linha à vista e avisa a lista.
    texts.borrow_mut()[1] = long.repeat(2);
    let label = VirtualList::part_named(&ui, list, 1, "lblTexto").unwrap();
    ui.set_prop(label, "text", long.repeat(2)).unwrap();
    VirtualList::invalidate_sizes(&mut ui, list, 1, 1);
    ui.layout();
    assert!(VirtualList::visible(&ui, list).contains(&1), "a linha que mudou saiu da vista: {:?}", VirtualList::visible(&ui, list));
    assert_eq!(row_y(&ui, list, 1), y, "antes da medida nova, no mesmo lugar");
    ui.tick();
    ui.layout();
    let h2 = VirtualList::item_span(&ui, list, 1).unwrap().1;
    assert!(h2 > h1, "mediu a altura nova");
    // O que a pessoa vê fica parado; a cortada cresce para cima (decidido em 12/12).
    assert_eq!(row_y(&ui, list, 2), below, "a linha de baixo, à vista, no mesmo lugar");
    assert!((row_y(&ui, list, 1) - (y - (h2 - h1))).abs() < 0.5, "a cortada cresceu para cima: {} {y}", row_y(&ui, list, 1));
}

/// As linhas recicladas com conteúdo de altura muito diferente (uma de 600 px, as outras
/// curtas), com as anteriores entrando por cima várias vezes: a altura guardada de cada linha
/// à vista é a do conteúdo dela (a medida logo depois do `on_bind` pegava o layout do conteúdo
/// anterior da linha reciclada).
#[test]
fn recycled_rows_keep_the_height_of_their_new_content() {
    let mut ui = Ui::new();
    let long = "uma mensagem comprida que quebra em várias linhas ".repeat(40);
    let text = move |i: usize| if i % 7 == 0 { long.clone() } else { format!("oi {i}") };
    let total = Rc::new(std::cell::Cell::new(40usize));
    let (form, list) = chat_scene(&mut ui, (0..40).map(&text).collect());
    let t = total.clone();
    let text2 = text.clone();
    ui.on(list, "on_bind", move |ui, list, args| {
        let EventArgs::Value(PropValue::Int(i)) = args else { return };
        // O item i conta de trás para a frente: o 0 é o mais antigo inserido.
        let label = VirtualList::part_named(ui, list, *i as usize, "lblTexto").unwrap();
        let _ = ui.set_prop(label, "text", text2(t.get() - *i as usize));
    });
    for _ in 0..5 {
        VirtualList::insert_items(&mut ui, list, 0, 59);
        total.set(total.get() + 59);
        for _ in 0..3 {
            ui.tick();
            ui.layout();
        }
        for i in VirtualList::visible(&ui, list) {
            let row = VirtualList::item(&ui, list, i).unwrap();
            let width = ui.control(row).unwrap().bounds().width;
            let content = ui.content_height(row, width).unwrap();
            let span = VirtualList::item_span(&ui, list, i).unwrap().1;
            assert!((span - content).abs() < 1.0, "item {i}: guardado {span}, conteúdo {content}");
        }
    }
    let _ = form;
}

#[test]
fn auto_size_sums_the_rows_within_the_limits() {
    let mut ui = Ui::new();
    let (form, list) = scene(&mut ui, 4);
    ui.set_prop(list, "sizes", "10;20;30").unwrap();
    ui.set_prop(list, "padding", Bounds::all(5.0)).unwrap();
    ui.set_prop(list, "auto_size", true).unwrap();
    ui.layout();
    // 10 + 20 + 30 + 50 (o quarto, com o item_height) + 10 de padding.
    assert_eq!(ui.control(list).unwrap().bounds().height, 120.0);
    assert_eq!(ui.content_height(list, 400.0), Some(120.0));
    ui.set_prop(list, "max_height", 80.0).unwrap();
    ui.layout();
    assert_eq!(ui.control(list).unwrap().bounds().height, 80.0, "dentro do max_height");
    // A grade: por linha.
    ui.set_prop(list, "sizes", "").unwrap();
    ui.set_prop(list, "max_height", 0.0).unwrap();
    ui.set_prop(list, "columns", 3).unwrap();
    ui.layout();
    assert_eq!(ui.control(list).unwrap().bounds().height, 2.0 * 50.0 + 10.0);
    let _ = form;
}

#[test]
fn the_part_of_a_row_is_found_by_identity() {
    let mut ui = Ui::new();
    let (_form, list) = scene(&mut ui, 10);
    let template = ui.children(list)[0];
    let model_label = ui.find_in(template, "lblTexto").unwrap();
    // O app põe um selo no começo de cada linha: a posição dos filhos muda.
    ui.on(list, "on_bind", |ui, list, args| {
        let EventArgs::Value(PropValue::Int(i)) = args else { return };
        let row = VirtualList::item(ui, list, *i as usize).unwrap();
        if ui.children(row).len() == 1 {
            let badge = ui.add(Rectangle::default(), row);
            ui.set_child_index(badge, 0).unwrap();
        }
    });
    ui.layout();
    ui.process_events();
    for i in 0..3 {
        let part = VirtualList::part(&ui, list, i, model_label).expect("a cópia do rótulo");
        assert_eq!(ui.class_name(part), Some("Label"), "a peça certa na linha {i}");
        assert_eq!(ui.name(part), Some("lblTexto"));
    }
}

#[test]
fn a_million_items_cost_per_frame_what_appears() {
    // O mesmo rolar com mil e com um milhão de itens (tamanhos pelo código, a soma em árvore):
    // o custo por passo não cresce com o total.
    let step = |count: i64| {
        let mut ui = Ui::new();
        let (form, list) = scene(&mut ui, count);
        VirtualList::set_sizer(&mut ui, list, |i| 40.0 + (i % 7) as f32 * 5.0);
        ui.layout();
        VirtualList::scroll_to_item(&mut ui, list, (count / 2) as usize, ScrollAlign::Center, 0.0, false);
        ui.layout();
        let t = std::time::Instant::now();
        for _ in 0..200 {
            wheel(&mut ui, form, 37.0);
        }
        let per = t.elapsed().as_secs_f64() / 200.0;
        // Inserir no meio e trocar um tamanho: a soma em árvore.
        let t = std::time::Instant::now();
        for k in 0..50 {
            VirtualList::invalidate_sizes(&mut ui, list, (count / 3) as usize + k, 1);
        }
        let inval = t.elapsed().as_secs_f64() / 50.0;
        (per, inval)
    };
    let (small, small_inval) = step(1_000);
    let (big, big_inval) = step(1_000_000);
    eprintln!("rolar um passo: mil {:.3} ms, um milhão {:.3} ms; invalidar um item: mil {:.3} ms, um milhão {:.3} ms", small * 1e3, big * 1e3, small_inval * 1e3, big_inval * 1e3);
    assert!(big < small * 4.0 + 0.0005, "rolar não cresce com o total ({small} → {big})");
    assert!(big_inval < small_inval * 4.0 + 0.0005, "trocar um tamanho não refaz a soma ({small_inval} → {big_inval})");
}

#[test]
fn a_million_measured_items_cost_per_frame_what_appears() {
    // Com `measure_items`: cada passo mede só as linhas que aparecem e troca o tamanho delas na
    // soma (sem refazer a soma inteira).
    let step = |count: usize| {
        let mut ui = Ui::new();
        let texts: Vec<String> = (0..count).map(|i| if i % 3 == 0 { "uma mensagem comprida que quebra em várias linhas ".repeat(4) } else { format!("oi {i}") }).collect();
        let (form, list) = chat_scene(&mut ui, texts);
        VirtualList::scroll_to_item(&mut ui, list, count / 2, ScrollAlign::Start, 0.0, false);
        ui.tick();
        ui.layout();
        let t = std::time::Instant::now();
        for _ in 0..200 {
            wheel(&mut ui, form, 37.0);
            ui.tick();
        }
        t.elapsed().as_secs_f64() / 200.0
    };
    let small = step(1_000);
    let big = step(1_000_000);
    eprintln!("rolar medindo as linhas, um passo: mil {:.3} ms, um milhão {:.3} ms", small * 1e3, big * 1e3);
    assert!(big < small * 4.0 + 0.0005, "medir não cresce com o total ({small} → {big})");
}

/// O `scroll_bar: always` guarda o lugar da barra (a largura das linhas não muda quando ela
/// aparece), mas só a desenha com o que rolar: com uma mensagem só, nada de barra vazia
/// (item 109 de um app).
#[test]
fn always_keeps_the_bar_room_but_draws_it_only_with_something_to_scroll() {
    let mut ui = Ui::new();
    let (form, list) = scene(&mut ui, 1);
    ui.set_prop(list, "scroll_bar", "always").unwrap();
    ui.layout();
    let thumbs = |ui: &mut Ui| {
        let mut canvas = pages::RecordingCanvas::new(None);
        ui.paint(form, &mut canvas);
        let muted = ui.theme().color("text_muted").with_opacity(0.45);
        canvas.ops.iter().filter(|op| matches!(op, pages::Op::FillRect { color, .. } if *color == muted)).count()
    };
    assert_eq!(VirtualList::item_extent(&ui, list), 390.0, "o lugar da barra fica guardado");
    assert_eq!(thumbs(&mut ui), 0, "uma linha só: sem barra");
    ui.set_prop(list, "item_count", 100i64).unwrap();
    ui.layout();
    assert_eq!(VirtualList::item_extent(&ui, list), 390.0, "a largura não muda");
    assert_eq!(thumbs(&mut ui), 1, "com o que rolar, a barra aparece");
}

#[test]
fn a_new_width_measures_the_rows_again() {
    let mut ui = Ui::new();
    let long = "uma mensagem comprida que quebra em várias linhas ".repeat(3);
    let (_, list) = chat_scene(&mut ui, vec![long; 50]);
    let (_, wide) = VirtualList::item_span(&ui, list, 0).unwrap();
    // A lista mais estreita: o texto quebra em mais linhas e a altura medida acompanha.
    ui.control_mut(list).unwrap().set_width(150.0);
    for _ in 0..2 {
        ui.layout();
        ui.tick();
    }
    ui.layout();
    let (_, narrow) = VirtualList::item_span(&ui, list, 0).unwrap();
    assert!(narrow > wide + 10.0, "medida de novo na largura nova: {wide} -> {narrow}");
    let row = VirtualList::item(&ui, list, 0).unwrap();
    assert_eq!(ui.control(row).unwrap().bounds().height, narrow);
}

#[test]
fn the_scroll_to_an_item_is_redone_after_the_rows_are_measured() {
    let mut ui = Ui::new();
    let long = "uma mensagem comprida que quebra em várias linhas ".repeat(4);
    let (_, list) = chat_scene(&mut ui, vec![long; 2000]);
    // Rolar até um item longe: a conta usa a estimativa (40) e a medida chega depois.
    VirtualList::scroll_to_item(&mut ui, list, 1000, ScrollAlign::Start, 0.0, false);
    for _ in 0..3 {
        ui.layout();
        ui.tick();
    }
    ui.layout();
    assert_eq!(row_y(&ui, list, 1000), 0.0, "o item pedido fica no topo depois da medida");
    VirtualList::scroll_to_item(&mut ui, list, 1500, ScrollAlign::End, 8.0, false);
    for _ in 0..3 {
        ui.layout();
        ui.tick();
    }
    ui.layout();
    let row = VirtualList::item(&ui, list, 1500).unwrap();
    assert_eq!(ui.control(row).unwrap().bounds().bottom(), 292.0, "no fim, a 8 da borda");
}

#[test]
fn inserting_at_the_start_keeps_the_first_row_in_place_after_measuring() {
    let mut ui = Ui::new();
    let long = "uma mensagem comprida que quebra em várias linhas ".repeat(4);
    let texts: Vec<String> = (0..400).map(|i| if i % 3 == 0 { format!("oi {i}") } else { long.clone() }).collect();
    let (form, list) = chat_scene(&mut ui, texts);
    wheel(&mut ui, form, 900.0);
    ui.tick();
    ui.layout();
    let first = VirtualList::visible(&ui, list)[1];
    let y = row_y(&ui, list, first);
    // Vinte itens novos no começo (a fonte já os tem: os textos são os mesmos por índice).
    VirtualList::insert_items(&mut ui, list, 0, 20);
    for _ in 0..3 {
        ui.layout();
        ui.tick();
    }
    ui.layout();
    assert_eq!(row_y(&ui, list, first + 20), y, "o que se lia fica no mesmo pixel");
}

#[test]
fn the_template_max_width_keeps_the_rows_in_a_centered_column() {
    let mut ui = Ui::new();
    let (_, list) = scene(&mut ui, 50);
    ui.set_prop(list, "scroll_bar", "always").unwrap();
    let template = ui.children(list)[0];
    ui.set_prop(template, "max_width", 200.0).unwrap();
    // A primeira arrumação cria as linhas; a segunda as põe no lugar.
    ui.layout();
    ui.layout();
    let row = VirtualList::item(&ui, list, 0).unwrap();
    // 400 menos a barra (10) = 390 de faixa; a coluna de 200 no meio dela, a barra na borda.
    assert_eq!(ui.control(row).unwrap().bounds(), RectF::new(95.0, 0.0, 200.0, 50.0));
    assert_eq!(VirtualList::item_extent(&ui, list), 200.0, "a largura útil é a da coluna");
}

#[test]
fn the_index_at_a_point_is_public_and_by_name() {
    let mut ui = Ui::new();
    let (_, list) = scene(&mut ui, 50);
    ui.layout();
    assert_eq!(VirtualList::index_at_point(&ui, list, PointF::new(10.0, 120.0)), Some(2));
    assert_eq!(ui.invoke(list, "index_at_point", &[PropValue::Float(10.0), PropValue::Float(120.0)]).unwrap(), PropValue::Int(2));
    VirtualList::scroll_by(&mut ui, list, 75.0);
    ui.layout();
    assert_eq!(VirtualList::index_at_point(&ui, list, PointF::new(10.0, 0.0)), Some(1));
    // Fora das linhas: nenhum.
    ui.set_prop(list, "item_count", 2i64).unwrap();
    ui.layout();
    assert_eq!(VirtualList::index_at_point(&ui, list, PointF::new(10.0, 250.0)), None);
    assert_eq!(ui.invoke(list, "index_at_point", &[PropValue::Float(10.0), PropValue::Float(250.0)]).unwrap(), PropValue::Int(-1));
}

#[test]
fn a_refresh_asked_while_the_list_is_busy_runs_when_it_is_free() {
    let mut ui = Ui::new();
    let (_, list) = scene(&mut ui, 20);
    let version = Rc::new(std::cell::Cell::new(1));
    let v = version.clone();
    ui.on(list, "on_bind", move |ui, list, args| {
        let EventArgs::Value(PropValue::Int(i)) = args else { return };
        let label = VirtualList::part_named(ui, list, *i as usize, "lblTexto").unwrap();
        let _ = ui.set_prop(label, "text", format!("v{} {i}", v.get()));
    });
    ui.layout();
    ui.layout();
    // Um handler que roda com a lista no meio de um método dela (o caso de um evento de uma
    // linha entregue durante a medida): os dados mudaram e ele pede o refresh.
    version.set(2);
    let refused = ui
        .with_component(list, |_, ctx| {
            let busy = ctx.ui.is_busy(ctx.id);
            VirtualList::refresh(ctx.ui, ctx.id);
            busy
        })
        .unwrap();
    assert!(refused, "a lista estava ocupada");
    // Na próxima volta da tela, livre, o refresh roda: as linhas à vista com os dados novos.
    ui.process_posted();
    ui.layout();
    let visible = VirtualList::visible(&ui, list);
    assert!(!visible.is_empty());
    for i in visible {
        let label = VirtualList::part_named(&ui, list, i, "lblTexto").unwrap();
        assert_eq!(ui.get_prop(label, "text").unwrap(), PropValue::String(format!("v2 {i}")));
    }
}

/// A coluna presa no `max_width` do modelo: com a lista mais larga, a altura medida de novo sai
/// igual, mas a soma das posições, que voltou às estimativas, é refeita (as linhas não se
/// sobrepõem).
#[test]
fn a_new_width_within_the_template_max_width_keeps_the_rows_apart() {
    let mut ui = Ui::new();
    let long = "uma mensagem comprida que quebra em várias linhas ".repeat(3);
    let (_, list) = chat_scene(&mut ui, vec![long; 50]);
    let template = ui.children(list).iter().copied().find(|&c| VirtualList::item(&ui, list, 0) != Some(c)).unwrap();
    ui.set_prop(template, "max_width", 200.0).unwrap();
    for _ in 0..2 {
        ui.layout();
        ui.tick();
    }
    ui.layout();
    // Mais larga, sem passar do `max_width`: a coluna continua com 200.
    ui.control_mut(list).unwrap().set_width(380.0);
    for _ in 0..3 {
        ui.layout();
        ui.tick();
    }
    ui.layout();
    let visible = VirtualList::visible(&ui, list);
    assert!(visible.len() > 2);
    for pair in visible.windows(2) {
        let a = ui.control(VirtualList::item(&ui, list, pair[0]).unwrap()).unwrap().bounds();
        let b = ui.control(VirtualList::item(&ui, list, pair[1]).unwrap()).unwrap().bounds();
        assert_eq!(b.y, a.bottom(), "a linha {} começa onde a {} acaba", pair[1], pair[0]);
    }
}

/// Um modelo novo, acrescentado depois que a lista já fez as linhas (o app monta um por tipo de
/// item, quando aparece o primeiro), vale no `set_kind`.
#[test]
fn a_template_added_after_the_first_rows_becomes_a_template() {
    let mut ui = Ui::new();
    let (_, list) = scene(&mut ui, 20);
    ui.layout();
    ui.layout();
    assert!(VirtualList::item(&ui, list, 1).is_some());
    let other = ui.add(Panel::new(400.0, 80.0), list);
    ui.set_name(other, "tplImagem").unwrap();
    let label = ui.add(Label::new("imagem"), other);
    ui.set_name(label, "lblImagem").unwrap();
    VirtualList::set_kind(&mut ui, list, |i| if i % 2 == 1 { "tplImagem".into() } else { String::new() });
    for _ in 0..2 {
        ui.layout();
        ui.tick();
    }
    ui.layout();
    assert!(VirtualList::part_named(&ui, list, 1, "lblImagem").is_some(), "o item 1 é cópia do modelo novo");
    assert!(VirtualList::part_named(&ui, list, 0, "lblTexto").is_some(), "o item 0 continua com o primeiro");
    assert!(!ui.control(other).unwrap().visible(), "o modelo novo fica escondido, como os outros");
}
