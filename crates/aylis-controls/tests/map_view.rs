//! O `MapView`: o mapa como imagem (`interactive` desligado), o cache de blocos comum da thread,
//! as linhas, a gota com a cor e a letra, as camadas, o filtro escuro e o marcador arrastável.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use aylis_controls::MapView;
use aylis_core::pages::{Op, RecordingCanvas};
use aylis_core::platform::HttpService;
use aylis_core::*;

/// Um servidor de blocos de teste: responde na hora e conta os pedidos.
struct FakeTiles(Arc<Mutex<Vec<String>>>);

impl HttpService for FakeTiles {
    fn get(&mut self, url: &str, done: Box<dyn FnOnce(Result<Vec<u8>, String>) + Send>) {
        self.0.lock().unwrap().push(url.to_string());
        done(Ok(vec![0x89, b'P', b'N', b'G']));
    }
}

/// Um form com o mapa (300 × 200) e o servidor de teste.
fn map_ui() -> (Ui, ComponentId, ComponentId, Arc<Mutex<Vec<String>>>) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let requests = Arc::new(Mutex::new(Vec::new()));
    ui.services_mut().http = Some(Box::new(FakeTiles(requests.clone())));
    let form = ui.add_root(aylis_controls::Form::new("frm", 300.0, 200.0));
    let map = ui.add(MapView::default(), form);
    ui.control_mut(map).unwrap().set_rect(0.0, 0.0, 300.0, 200.0);
    ui.layout();
    (ui, form, map, requests)
}

/// Pinta o mapa e roda o que a pintura pediu (os blocos).
fn paint(ui: &mut Ui, map: ComponentId) -> Vec<Op> {
    let mut canvas = RecordingCanvas::new(None);
    ui.paint(map, &mut canvas);
    ui.process_posted();
    ui.process_posted();
    canvas.ops
}

fn press(x: f32, y: f32) -> PointerEvent {
    PointerEvent { position: PointF::new(x, y), button: PointerButton::Primary, click_count: 1, ..Default::default() }
}

#[test]
fn a_non_interactive_map_is_an_image_and_lets_the_wheel_and_the_click_through() {
    let (mut ui, form, map, _) = map_ui();
    assert!(ui.get::<MapView>(map).unwrap().interactive, "interativo por padrão");
    let moves = Rc::new(RefCell::new(0));
    let seen = moves.clone();
    ui.on(map, "on_move", move |_, _, _| *seen.borrow_mut() += 1);
    ui.set_prop(map, "interactive", false).unwrap();
    assert!(!ui.control(map).unwrap().hit_test(), "o clique passa para quem está por baixo");
    let zoom = ui.get::<MapView>(map).unwrap().zoom;
    let modifiers = Modifiers::default();
    ui.wheel(form, WheelEvent { position: PointF::new(150.0, 100.0), delta: PointF::new(0.0, 100.0), modifiers, touch: false, lines: true });
    ui.pointer_down(form, press(150.0, 100.0));
    ui.pointer_move(form, press(200.0, 150.0));
    ui.pointer_up(form, press(200.0, 150.0));
    let m = ui.get::<MapView>(map).unwrap();
    assert_eq!(m.zoom, zoom, "a roda não mexe no mapa");
    assert_eq!((m.latitude, m.longitude), (-23.5505, -46.6333), "nem o arrasto");
    assert_eq!(*moves.borrow(), 0);
    // De volta: interativo de novo.
    ui.set_prop(map, "interactive", true).unwrap();
    assert!(ui.control(map).unwrap().hit_test());
    ui.wheel(form, WheelEvent { position: PointF::new(150.0, 100.0), delta: PointF::new(0.0, 100.0), modifiers, touch: false, lines: true });
    assert!(ui.get::<MapView>(map).unwrap().zoom > zoom);
}

#[test]
fn two_maps_share_the_tile_cache_of_the_thread_and_the_cache_has_a_limit() {
    let (mut ui, form, map, requests) = map_ui();
    paint(&mut ui, map);
    let first = requests.lock().unwrap().len();
    assert!(first > 0, "o primeiro mapa pediu os blocos");
    assert!(requests.lock().unwrap().iter().all(|u| u.contains("openstreetmap")), "{:?}", requests.lock().unwrap());
    // O segundo mapa no mesmo lugar não pede nada: os blocos vêm do cache da thread.
    let other = ui.add(MapView::default(), form);
    ui.control_mut(other).unwrap().set_rect(0.0, 0.0, 300.0, 200.0);
    ui.layout();
    paint(&mut ui, other);
    assert_eq!(requests.lock().unwrap().len(), first, "nenhum pedido a mais");
    let ops = paint(&mut ui, other);
    assert!(ops.iter().any(|op| matches!(op, Op::Image { .. })), "os blocos desenhados do cache");
    let (count, bytes) = aylis_controls::tile_cache_usage();
    assert!(count >= first && bytes > 0);
    // O limite: os usados há mais tempo saem.
    aylis_controls::set_tile_cache_limit(300 * 1024);
    let (_, bytes) = aylis_controls::tile_cache_usage();
    assert!(bytes <= 300 * 1024, "{bytes}");
    aylis_controls::set_tile_cache_limit(0);
}

#[test]
fn lines_markers_with_letters_and_layers_are_drawn() {
    let (mut ui, _, map, requests) = map_ui();
    let lines = r#"[{"points": [{"latitude": -23.55, "longitude": -46.64}, {"latitude": -23.56, "longitude": -46.62}], "color": "success", "width": 6, "opacity": 0.5, "dashed": true}]"#;
    ui.set_prop(map, "lines", lines).unwrap();
    ui.set_prop(map, "markers", r#"[{"latitude": -23.5505, "longitude": -46.6333, "label": "", "color": "warning", "text": "A"}]"#).unwrap();
    ui.set_prop(map, "layers", r#"[{"url": "https://camada.exemplo.com/{z}/{x}/{y}.png", "max_zoom": 14, "attribution": "Camada Exemplo"}]"#).unwrap();
    let theme = ui.theme().clone();
    paint(&mut ui, map);
    let ops = paint(&mut ui, map);
    // A linha tracejada, na cor da paleta com a opacidade.
    let success = theme.color("success").with_opacity(0.5);
    assert!(
        ops.iter().any(|op| matches!(op, Op::StrokePath { color, width, dash, .. } if *color == success && *width == 6.0 && !dash.is_empty())),
        "a linha: {ops:?}"
    );
    // A gota da cor com a letra.
    let warning = theme.color("warning");
    assert!(ops.iter().any(|op| matches!(op, Op::FillPath { color, .. } if *color == warning)), "a gota");
    assert!(ops.iter().any(|op| matches!(op, Op::Text { text, .. } if text == "A")), "a letra");
    // A camada pedida até o zoom dela, e o crédito junto.
    assert!(requests.lock().unwrap().iter().any(|u| u.starts_with("https://camada.exemplo.com/12/")), "{:?}", requests.lock().unwrap());
    assert!(ops.iter().any(|op| matches!(op, Op::Text { text, .. } if text.contains("OpenStreetMap") && text.contains("Camada Exemplo"))));
    // Acima do zoom da camada, ela some.
    requests.lock().unwrap().clear();
    ui.set_prop(map, "zoom", 16.0).unwrap();
    paint(&mut ui, map);
    assert!(!requests.lock().unwrap().iter().any(|u| u.contains("camada.exemplo.com")));
}

#[test]
fn the_dark_filter_only_works_in_the_dark_theme() {
    let full_white = |ops: &[Op]| ops.iter().any(|op| matches!(op, Op::FillRect { rect, color, .. } if *color == Color::WHITE && rect.width >= 300.0));
    let images = |ops: &[Op]| ops.iter().filter(|op| matches!(op, Op::Image { .. })).count();
    let (mut ui, _, map, _) = map_ui();
    paint(&mut ui, map);
    let plain = paint(&mut ui, map);
    ui.set_prop(map, "dark_filter", true).unwrap();
    let light = paint(&mut ui, map);
    assert!(!full_white(&light) && images(&light) == images(&plain), "no tema claro, como o servidor manda");
    ui.set_theme(Theme::dark());
    let dark = paint(&mut ui, map);
    assert!(full_white(&dark), "o negativo");
    assert_eq!(images(&dark), 2 * images(&plain), "os blocos de novo, para o matiz voltar");
}

#[test]
fn a_draggable_marker_moves_instead_of_the_map() {
    let (mut ui, form, map, _) = map_ui();
    ui.set_prop(map, "markers", r#"[{"latitude": -23.5505, "longitude": -46.6333, "label": "Loja", "draggable": true}, {"latitude": -23.5, "longitude": -46.6, "label": "Fixo"}]"#).unwrap();
    let events = Rc::new(RefCell::new(Vec::new()));
    for name in ["on_marker_drag", "on_marker_move", "on_move"] {
        let seen = events.clone();
        ui.on(map, name, move |_, _, args| seen.borrow_mut().push(format!("{name}: {}", args.text().unwrap_or_default())));
    }
    // A ponta do alfinete fica no centro (o marcador está no centro do mapa): pega pelo meio dele.
    ui.pointer_down(form, press(150.0, 90.0));
    ui.pointer_move(form, press(180.0, 120.0));
    ui.pointer_move(form, press(200.0, 130.0));
    ui.pointer_up(form, press(200.0, 130.0));
    let m = ui.get::<MapView>(map).unwrap();
    assert_eq!((m.latitude, m.longitude), (-23.5505, -46.6333), "o mapa não andou");
    let markers = m.marker_list();
    assert!(markers[0].longitude > -46.6333 && markers[0].latitude < -23.5505, "o marcador foi para a direita e para baixo: {markers:?}");
    assert_eq!((markers[1].latitude, markers[1].longitude), (-23.5, -46.6), "o outro ficou");
    let got = events.borrow().clone();
    assert_eq!(got.iter().filter(|e| e.starts_with("on_marker_drag")).count(), 2, "{got:?}");
    let moved: Vec<&String> = got.iter().filter(|e| e.starts_with("on_marker_move")).collect();
    assert_eq!(moved.len(), 1, "{got:?}");
    assert!(moved[0].contains("\"index\":0") && moved[0].contains("\"label\":\"Loja\""), "{moved:?}");
    assert!(!got.iter().any(|e| e.starts_with("on_move")), "{got:?}");
    // O marcador sem `draggable` não se arrasta: o mapa anda.
    ui.pointer_down(form, press(40.0, 40.0));
    ui.pointer_move(form, press(80.0, 60.0));
    ui.pointer_up(form, press(80.0, 60.0));
    assert_ne!(ui.get::<MapView>(map).unwrap().longitude, -46.6333);
}
