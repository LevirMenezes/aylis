//! O sistema contado ao app (dormir, ocioso, "não perturbe", rede, tema, movimento reduzido), as
//! permissões, os arquivos na área de transferência, o arrasto para fora, o `accepts_files`, a
//! visibilidade do form, o zoom, o Ctrl+roda do controle e a composição do IME, sem janela.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use aylis_controls::*;
use aylis_core::platform::{Appearance, DesktopService, Permission, PermissionService, PermissionState};
use aylis_core::*;

type Log = Rc<RefCell<Vec<(String, EventArgs)>>>;

/// Um `ApplicationEvents` num form, com os eventos anotados.
fn app(events: &[&'static str]) -> (Ui, ComponentId, ComponentId, Log) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("frmApp", 400.0, 300.0));
    let app = ui.add(ApplicationEvents::default(), form);
    let log: Log = Rc::default();
    for &e in events {
        let l = log.clone();
        ui.on(app, e, move |_, _, args| l.borrow_mut().push((e.to_string(), args.clone())));
    }
    ui.show(form).unwrap();
    ui.layout();
    (ui, form, app, log)
}

fn names(log: &Log) -> Vec<String> {
    log.borrow().iter().map(|(n, _)| n.clone()).collect()
}

/// O "desktop" do teste: o tempo sem uso e o arrasto para fora.
#[derive(Clone, Default)]
struct FakeDesktop {
    idle: Arc<Mutex<f64>>,
    dragged: Arc<Mutex<Vec<String>>>,
}

impl DesktopService for FakeDesktop {
    fn idle_seconds(&self) -> Option<f64> {
        Some(*self.idle.lock().unwrap())
    }
    fn do_not_disturb(&self) -> Option<bool> {
        None
    }
    fn drag_files(&mut self, _form: ComponentId, paths: &[String]) -> Result<bool, String> {
        self.dragged.lock().unwrap().extend(paths.iter().cloned());
        Ok(true)
    }
}

#[test]
fn suspend_resume_dnd_and_network_fire_once_per_change() {
    let (mut ui, _form, _app, log) = app(&["on_suspend", "on_resume", "on_do_not_disturb_change", "on_network_change"]);
    ui.system_event(SystemEvent::Suspend);
    ui.system_event(SystemEvent::Suspend);
    assert!(ui.suspended());
    ui.system_event(SystemEvent::Resume);
    assert_eq!(names(&log), ["on_suspend", "on_resume"], "uma vez por mudança");
    log.borrow_mut().clear();
    // O primeiro estado (ao abrir) não avisa; a mudança, sim.
    ui.system_event(SystemEvent::DoNotDisturb(false));
    ui.system_event(SystemEvent::DoNotDisturb(true));
    ui.system_event(SystemEvent::Network(NetworkState::Internet));
    ui.system_event(SystemEvent::Network(NetworkState::Local));
    assert_eq!(names(&log), ["on_do_not_disturb_change", "on_network_change"]);
    assert_eq!(log.borrow()[1].1, EventArgs::Value(PropValue::Enum("local".into())));
    assert_eq!(ui.network_state(), NetworkState::Local);
    assert!(ui.network_notified());
}

#[test]
fn the_network_component_follows_the_notice_without_polling() {
    let (mut ui, form, _app, _log) = app(&[]);
    let net = ui.add(Network::default(), form);
    let changes = Rc::new(RefCell::new(0));
    let c = changes.clone();
    ui.on(net, "on_change", move |_, _, _| *c.borrow_mut() += 1);
    ui.system_event(SystemEvent::Network(NetworkState::Internet));
    ui.system_event(SystemEvent::Network(NetworkState::None));
    assert_eq!(*changes.borrow(), 1, "o aviso chega ao componente");
    assert_eq!(ui.get_prop(net, "state").unwrap(), PropValue::Enum("none".into()));
}

#[test]
fn on_idle_fires_when_the_computer_is_left_and_when_someone_comes_back() {
    let (mut ui, _form, app, log) = app(&["on_idle"]);
    let desktop = FakeDesktop::default();
    ui.services_mut().desktop = Some(Box::new(desktop.clone()));
    ui.set_prop(app, "idle_threshold", 60.0).unwrap();
    *desktop.idle.lock().unwrap() = 30.0;
    ui.advance(31.0);
    assert!(log.borrow().is_empty(), "ainda não passou do limite");
    *desktop.idle.lock().unwrap() = 61.0;
    ui.advance(31.0);
    ui.process_events();
    *desktop.idle.lock().unwrap() = 0.5;
    ui.advance(1.0);
    ui.process_events();
    let got: Vec<EventArgs> = log.borrow().iter().map(|(_, a)| a.clone()).collect();
    assert_eq!(got, [EventArgs::Value(PropValue::Bool(true)), EventArgs::Value(PropValue::Bool(false))]);
    assert_eq!(ui.invoke(app, "idle_seconds", &[]).unwrap(), PropValue::Float(0.5));
}

#[test]
fn the_theme_follows_the_system_with_theme_mode_system() {
    let (mut ui, _form, app, log) = app(&["on_appearance_change"]);
    ui.system_event(SystemEvent::Appearance(Appearance::Light));
    assert!(!ui.theme().dark);
    ui.set_prop(app, "theme_mode", "system").unwrap();
    ui.system_event(SystemEvent::Appearance(Appearance::Dark));
    assert!(ui.theme().dark, "o sistema ficou escuro: o tema também");
    assert_eq!(names(&log), ["on_appearance_change"]);
    assert_eq!(ui.invoke(app, "appearance", &[]).unwrap(), PropValue::String("dark".into()));
    // De volta ao do projeto.
    ui.set_prop(app, "theme_mode", "project").unwrap();
    assert!(!ui.theme().dark);
}

#[test]
fn reduced_motion_makes_the_transitions_instant_unless_the_app_forces_full() {
    let make = |pref: &str, system: bool| {
        let mut ui = Ui::new();
        aylis_controls::register(&mut ui);
        ui.set_stacked_forms(true);
        let main = ui.add_root(Form::new("frmPrincipal", 400.0, 300.0));
        let app = ui.add(ApplicationEvents::default(), main);
        ui.set_prop(app, "reduced_motion", pref).unwrap();
        ui.system_event(SystemEvent::ReducedMotion(system));
        ui.show(main).unwrap();
        let second = ui.add_root(Form::new("frmSegundo", 400.0, 300.0));
        ui.set_prop(second, "transition", "fade").unwrap();
        ui.show(second).unwrap();
        ui.in_transition(second)
    };
    assert!(make("system", false), "sem movimento reduzido, anima");
    assert!(!make("system", true), "o sistema pede menos: a troca é na hora");
    assert!(!make("reduced", false), "o app força reduzido");
    assert!(make("full", true), "o app força completo");
}

/// O serviço de permissões do teste: o que foi aberto e quem negou.
struct FakePermissions(Arc<Mutex<Vec<Permission>>>);

impl PermissionService for FakePermissions {
    fn state(&self, _permission: Permission) -> PermissionState {
        PermissionState::Denied
    }
    fn request(&mut self, _permissions: Vec<Permission>, _done: Box<dyn FnOnce(Vec<(Permission, PermissionState)>) + Send>) {}
    fn denied_by_policy(&self, permission: Permission) -> Option<bool> {
        Some(permission == Permission::Camera)
    }
    fn open_settings(&mut self, permission: Permission) -> Result<(), String> {
        self.0.lock().unwrap().push(permission);
        Ok(())
    }
}

#[test]
fn permissions_say_who_denied_and_open_the_settings() {
    let (mut ui, form, _app, _log) = app(&[]);
    let opened = Arc::new(Mutex::new(Vec::new()));
    ui.services_mut().permissions = Some(Box::new(FakePermissions(opened.clone())));
    let p = ui.add(Permissions::default(), form);
    assert_eq!(ui.invoke(p, "denied_by_policy", &[PropValue::Enum("camera".into())]).unwrap(), PropValue::Bool(true));
    assert_eq!(ui.invoke(p, "denied_by_policy", &[PropValue::Enum("microphone".into())]).unwrap(), PropValue::Bool(false));
    ui.invoke(p, "open_settings", &[PropValue::Enum("microphone".into())]).unwrap();
    assert_eq!(*opened.lock().unwrap(), [Permission::Microphone]);
}

#[test]
fn copied_files_go_as_a_uri_list_and_come_back_as_paths() {
    let paths = vec![r"C:\Fotos\praia e sol.jpg".to_string(), r"C:\Fotos\ação;1.png".to_string(), "/home/eu/notas.txt".to_string()];
    let list = clipboard::uri_list(&paths);
    assert!(list.starts_with("file:///C:/Fotos/praia%20e%20sol.jpg\r\n"), "{list}");
    assert_eq!(clipboard::paths_from_uri_list(&list), paths);
    let mut ui = Ui::new();
    clipboard::set_files(&mut ui, &paths);
    assert!(clipboard::has(&mut ui, clipboard::FILES));
    assert_eq!(clipboard::files(&mut ui), paths);
}

#[test]
fn dragging_files_out_starts_when_asked_and_reports_the_end() {
    let (mut ui, form, _app, _log) = app(&[]);
    let desktop = FakeDesktop::default();
    ui.services_mut().desktop = Some(Box::new(desktop.clone()));
    let card = ui.add(Panel::new(100.0, 100.0), form);
    let ended = Rc::new(RefCell::new(Vec::new()));
    let e = ended.clone();
    ui.on(card, "on_drag_end", move |_, _, args| e.borrow_mut().push(args.clone()));
    // O botão sobe dentro da janela: o pedido acaba.
    ui.begin_drag_files(card, vec!["C:\\a.txt".into()]);
    assert!(ui.files_drag_pending(form));
    ui.pointer_up(form, PointerEvent::default());
    assert!(!ui.files_drag_pending(form));
    // Pelo `invoke` (as outras linguagens), e o mouse saiu: o arrasto do sistema.
    ui.invoke(card, "begin_drag_files", &[PropValue::String(r#"["C:\\a.txt","C:\\b;c.txt"]"#.into())]).unwrap();
    let (source, paths) = ui.take_files_drag(form).expect("pedido");
    assert_eq!(source, card);
    assert_eq!(ui.drag_files_now(source, &paths), Ok(true));
    assert_eq!(*desktop.dragged.lock().unwrap(), ["C:\\a.txt", "C:\\b;c.txt"]);
    assert_eq!(*ended.borrow(), [EventArgs::Value(PropValue::Bool(true))]);
}

#[test]
fn any_control_with_accepts_files_gets_the_files_events() {
    let (mut ui, form, _app, _log) = app(&[]);
    let zone = ui.add(Panel::new(200.0, 200.0), form);
    ui.control_mut(zone).unwrap().set_rect(0.0, 0.0, 200.0, 200.0);
    ui.set_prop(zone, "accepts_files", true).unwrap();
    let log: Log = Rc::default();
    for e in ["on_files_enter", "on_files_over", "on_files_leave", "on_files_drop"] {
        let l = log.clone();
        ui.on(zone, e, move |_, _, args| l.borrow_mut().push((e.to_string(), args.clone())));
    }
    ui.layout();
    let paths = vec!["C:\\x;y.txt".to_string()];
    ui.files_hover(form, PointF::new(10.0, 10.0), Some(paths.clone()));
    ui.files_hover(form, PointF::new(20.0, 30.0), Some(paths.clone()));
    ui.files_hover(form, PointF::new(300.0, 250.0), Some(paths.clone()));
    ui.files_hover(form, PointF::new(20.0, 30.0), Some(paths.clone()));
    assert!(ui.drop_files(form, PointF::new(20.0, 30.0), paths.clone()));
    ui.process_events();
    let got = log.borrow();
    assert_eq!(got.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), ["on_files_enter", "on_files_over", "on_files_over", "on_files_leave", "on_files_enter", "on_files_over", "on_files_drop"]);
    assert_eq!(got[0].1, EventArgs::List(paths.clone()));
    assert!(matches!(&got[2].1, EventArgs::Pointer(p) if p.position == PointF::new(20.0, 30.0)));
    assert_eq!(got[6].1, EventArgs::List(paths));
}

#[test]
fn the_form_tells_its_visibility_and_stops_animating_while_covered() {
    let (mut ui, form, _app, _log) = app(&[]);
    let seen = Rc::new(RefCell::new(Vec::new()));
    let s = seen.clone();
    ui.on(form, "on_visibility_change", move |_, _, args| s.borrow_mut().push(args.clone()));
    ui.set_form_occluded(form, true);
    assert!(!ui.form_shown(form), "encoberta: não anima");
    ui.set_form_occluded(form, false);
    ui.set_form_minimized(form, true);
    ui.set_form_minimized(form, false);
    ui.process_events();
    let names: Vec<String> = seen.borrow().iter().map(|a| match a {
        EventArgs::Value(PropValue::Enum(n)) => n.clone(),
        other => format!("{other:?}"),
    }).collect();
    assert_eq!(names, ["occluded", "visible", "minimized", "visible"]);
    assert_eq!(ui.form_visibility(form), FormVisibility::Visible);
}

#[test]
fn zoom_limits_and_on_zoom_change() {
    let (mut ui, _form, app, log) = app(&["on_zoom_change"]);
    ui.invoke(app, "set_zoom_limits", &[PropValue::Float(0.5), PropValue::Float(2.0)]).unwrap();
    ui.set_zoom(3.0);
    assert_eq!(ui.zoom(), 2.0, "dentro do máximo");
    ui.zoom_step(-1);
    assert!((ui.zoom() - 1.9).abs() < 1e-4);
    ui.zoom_step(0);
    ui.process_events();
    assert_eq!(ui.zoom(), 1.0);
    let zooms: Vec<EventArgs> = log.borrow().iter().map(|(_, a)| a.clone()).collect();
    assert_eq!(zooms.len(), 3);
    assert_eq!(zooms[0], EventArgs::Value(PropValue::Float(2.0)));
}

#[test]
fn ctrl_wheel_goes_first_to_the_control_that_asks_for_it() {
    let (mut ui, form, _app, _log) = app(&[]);
    ui.set_zoom_keys(true);
    let image = ui.add(ImageView::default(), form);
    ui.control_mut(image).unwrap().set_rect(0.0, 0.0, 100.0, 100.0);
    ui.set_prop(image, "zoomable", true).unwrap();
    let got = Rc::new(RefCell::new(Vec::new()));
    let g = got.clone();
    ui.on(image, "on_wheel", move |_, _, args| {
        if let EventArgs::Wheel(w) = args {
            g.borrow_mut().push(w.modifiers.ctrl);
        }
    });
    ui.layout();
    let wheel = |x: f32| WheelEvent { position: PointF::new(x, 50.0), delta: PointF::new(0.0, 1.0), ..Default::default() };
    assert!(ui.zoom_wheel(form, wheel(50.0)));
    ui.process_events();
    assert_eq!(*got.borrow(), [true], "a imagem recebe a roda com o Ctrl");
    assert_eq!(ui.zoom(), 1.0, "o app não amplia");
    assert!(ui.zoom_wheel(form, wheel(300.0)));
    assert!((ui.zoom() - 1.1).abs() < 1e-4, "fora dela, o zoom do app");
}

#[test]
fn the_ime_composition_belongs_to_the_focused_field() {
    let (mut ui, form, _app, _log) = app(&[]);
    let edit = ui.add(Edit::new("abc"), form);
    ui.control_mut(edit).unwrap().set_rect(10.0, 10.0, 200.0, 32.0);
    ui.set_prop(edit, "auto_select", false).unwrap();
    ui.layout();
    ui.set_focus(edit);
    ui.get_mut::<Edit>(edit).unwrap().set_sel_start(3);
    assert!(ui.wants_text_input(form), "o IME liga com o campo em foco");
    ui.ime_preedit(form, "にほ", Some((2, 2)));
    assert_eq!(ui.ime_preedit_of(edit), Some("にほ"));
    let caret = ui.text_caret_rect(edit).expect("o cursor do campo, para a janela de candidatos");
    assert!(caret.x >= 10.0 && caret.y >= 10.0, "{caret:?}");
    let mut canvas = aylis_core::pages::RecordingCanvas::new(None);
    ui.paint(form, &mut canvas);
    ui.ime_preedit(form, "", None);
    ui.text_input(form, "日本");
    assert_eq!(ui.ime_preedit_of(edit), None);
    assert_eq!(ui.get_prop(edit, "text").unwrap(), PropValue::String("abc日本".into()));
}
