//! A integração com o sistema pelos componentes, com uma plataforma falsa: o id, a `tag`, os
//! campos e o `cancel`/`cancel_all` da `Notification`, o toque que volta pelo caminho do
//! componente (e o `on_notification` que decide a janela), o piscar com número e o parar, os
//! botões da miniatura do `Taskbar` (escondido, cinza, ícone do catálogo) e o selo descrito.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use aylis_core::platform::{NotificationActivation, NotificationService, SystemNotification};
use aylis_core::*;

fn ui() -> Ui {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    ui
}

#[derive(Clone, Default)]
struct FakeNotifications {
    shown: Arc<Mutex<Vec<SystemNotification>>>,
    calls: Arc<Mutex<Vec<String>>>,
}

impl NotificationService for FakeNotifications {
    fn notify(&mut self, n: &SystemNotification) -> Result<(), String> {
        self.shown.lock().unwrap().push(n.clone());
        Ok(())
    }
    fn cancel(&mut self, id: u32) -> Result<(), String> {
        self.calls.lock().unwrap().push(format!("cancel {id}"));
        Ok(())
    }
    fn cancel_all(&mut self) -> Result<(), String> {
        self.calls.lock().unwrap().push("cancel_all".into());
        Ok(())
    }
}

/// O `show` devolve o id (o `notification_id`, ou um novo a cada vez com ele em 0), a mensagem
/// leva a `tag`, o caminho do componente, os campos e os botões que não abrem o app, e o
/// `cancel(id)`/`cancel_all()` chegam à plataforma.
#[test]
fn the_notification_shows_with_an_id_tag_and_inputs_and_cancels() {
    let mut ui = ui();
    let fake = FakeNotifications::default();
    ui.services_mut().notifications = Some(Box::new(fake.clone()));
    let form = ui.create("Form", None).unwrap();
    ui.set_name(form, "frmPrincipal").unwrap();
    let n = ui.create("Notification", Some(form)).unwrap();
    ui.set_name(n, "aviso").unwrap();
    ui.set_prop(n, "title", "Mensagem").unwrap();
    ui.set_prop(n, "tag", "conversa 12").unwrap();
    ui.set_prop(n, "inputs", r#"[{"id":"texto","hint":"Responda"}]"#).unwrap();
    ui.set_prop(n, "actions", r#"[{"id":"responder","text":"Responder","input":"texto","background":true},{"id":"ver"}]"#).unwrap();
    assert_eq!(ui.invoke(n, "show", &[]).unwrap(), PropValue::Int(1), "o notification_id padrão");
    ui.set_prop(n, "notification_id", 0).unwrap();
    let a = ui.invoke(n, "show", &[]).unwrap();
    let b = ui.invoke(n, "show", &[]).unwrap();
    assert_ne!(a, b, "com 0, um id novo a cada show");
    let shown = fake.shown.lock().unwrap().clone();
    let first = &shown[0];
    assert_eq!((first.id, first.tag.as_str(), first.component_path.as_str()), (1, "conversa 12", "frmPrincipal.aviso"));
    assert_eq!(first.inputs, vec![aylis_core::platform::NotificationInput { id: "texto".into(), hint: "Responda".into() }]);
    assert_eq!(first.action_inputs, vec![("responder".to_string(), "texto".to_string())]);
    assert_eq!(first.background_actions, vec!["responder".to_string()]);
    assert_eq!(first.actions, vec![("responder".to_string(), "Responder".to_string()), ("ver".to_string(), "ver".to_string())]);
    let PropValue::Int(a) = a else { panic!("o id") };
    ui.invoke(n, "cancel", &[a.into()]).unwrap();
    ui.invoke(n, "cancel_all", &[]).unwrap();
    assert_eq!(*fake.calls.lock().unwrap(), vec![format!("cancel {a}"), "cancel_all".to_string()]);
}

fn record(ui: &mut Ui, id: ComponentId, event: &'static str) -> Rc<RefCell<Vec<aylis_controls::NotificationEvent>>> {
    let log: Rc<RefCell<Vec<aylis_controls::NotificationEvent>>> = Rc::default();
    let sink = log.clone();
    ui.on(id, event, move |_, _, args| {
        let text = args.text().unwrap_or_default();
        sink.borrow_mut().push(serde_json::from_str(text).expect("o NotificationEvent"));
    });
    log
}

/// O toque volta pelo caminho do componente: o corpo no `on_click`, o botão no `on_action`, com o
/// id, a `tag` e os campos. Sem o componente (o form fechou) e na partida pelo toque, o
/// `on_notification` do `ApplicationEvents` recebe e decide a janela (recusar: não abre; o botão
/// que não abre o app: fechada por padrão).
#[test]
fn the_tap_comes_back_by_the_component_path_and_the_app_decides_the_window() {
    let mut ui = ui();
    let form = ui.create("Form", None).unwrap();
    ui.set_name(form, "frmPrincipal").unwrap();
    let n = ui.create("Notification", Some(form)).unwrap();
    ui.set_name(n, "aviso").unwrap();
    let app = ui.create("ApplicationEvents", Some(form)).unwrap();
    let clicks = record(&mut ui, n, "on_click");
    let actions = record(&mut ui, n, "on_action");
    let app_log = record(&mut ui, app, "on_notification");
    let tap = NotificationActivation { id: 5, tag: "pedido 42".into(), component: "frmPrincipal.aviso".into(), ..Default::default() };
    assert!(ui.fire_notification(&tap, false));
    let reply = NotificationActivation { action: "responder".into(), inputs: vec![("texto".into(), "Chego às 10h".into())], ..tap.clone() };
    ui.fire_notification(&reply, false);
    assert_eq!(clicks.borrow().len(), 1);
    assert_eq!((clicks.borrow()[0].id, clicks.borrow()[0].tag.as_str(), clicks.borrow()[0].action.as_str()), (5, "pedido 42", ""));
    assert_eq!(actions.borrow()[0].action, "responder");
    assert_eq!(actions.borrow()[0].input("texto"), "Chego às 10h");
    assert!(app_log.borrow().is_empty(), "com o componente vivo, só ele");
    // Na partida pelo toque, o app decide: aqui recusa a janela.
    ui.on(app, "on_notification", |ui, _, _| ui.refuse(""));
    assert!(!ui.fire_notification(&tap, true), "recusado: sem janela");
    // Sem o componente, o app recebe (o botão que não abre o app: fechada por padrão).
    let mut ui2 = self::ui();
    let form2 = ui2.create("Form", None).unwrap();
    let app2 = ui2.create("ApplicationEvents", Some(form2)).unwrap();
    let log2 = record(&mut ui2, app2, "on_notification");
    let background = NotificationActivation { action: "arquivar".into(), component: "frmFechado.aviso".into(), background: true, ..Default::default() };
    assert!(!ui2.fire_notification(&background, false), "o botão que não abre o app");
    assert_eq!(log2.borrow()[0].component, "frmFechado.aviso");
    // O texto que vai e volta na notificação.
    assert_eq!(NotificationActivation::decode(&reply.encode()).map(|a| a.action), Some("responder".to_string()));
}

/// O `flash(critical, count)` e o `stop_attention()` do form chegam à janela.
#[test]
fn the_form_flashes_with_a_count_and_stops() {
    let mut ui = ui();
    let form = ui.create("Form", None).unwrap();
    ui.show(form).unwrap();
    ui.take_window_commands();
    ui.invoke(form, "flash", &[true.into(), 3.into()]).unwrap();
    ui.invoke(form, "stop_attention", &[]).unwrap();
    assert_eq!(ui.take_window_commands(), vec![(form, WindowCommand::Flash { critical: true, count: 3 }), (form, WindowCommand::StopAttention)]);
}

/// Os botões da miniatura escondidos e cinza pelo registro, o ícone do catálogo pelo nome (sem
/// arquivo) e a descrição do selo.
#[test]
fn the_taskbar_buttons_can_be_hidden_disabled_and_use_catalog_icons() {
    let mut ui = ui();
    let form = ui.create("Form", None).unwrap();
    let taskbar = ui.create("Taskbar", Some(form)).unwrap();
    ui.set_prop(taskbar, "buttons", r#"[{"icon":"material:play_arrow","hint":"Tocar"},{"icon":"","hint":"Pausa","hidden":true},{"hint":"Próxima","enabled":false}]"#).unwrap();
    ui.set_prop(taskbar, "badge", "3").unwrap();
    ui.set_prop(taskbar, "badge_description", "3 mensagens novas").unwrap();
    let specs = ui.taskbars();
    let (_, _, spec) = specs.iter().find(|(id, _, _)| *id == taskbar).expect("o Taskbar");
    assert_eq!(spec.badge_description, "3 mensagens novas");
    let b = &spec.buttons;
    assert_eq!((b[0].icon_name.as_str(), b[0].hidden, b[0].enabled), ("material:play_arrow", false, true));
    assert!(b[0].icon.is_none());
    assert!(b[1].hidden);
    assert!(!b[2].enabled, "enabled: false");
}

/// O `send_to_first_instance` do `ApplicationEvents` (as outras linguagens): a lista em JSON,
/// cada item inteiro.
#[test]
fn the_app_events_send_another_list_to_the_first_instance() {
    let mut ui = ui();
    let form = ui.create("Form", None).unwrap();
    let app = ui.create("ApplicationEvents", Some(form)).unwrap();
    ui.invoke(app, "send_to_first_instance", &[PropValue::String(r#"["abrir", "a;b.txt"]"#.into())]).unwrap();
    assert_eq!(aylis_core::platform::first_instance_args(), Some(vec!["abrir".to_string(), "a;b.txt".to_string()]));
    // Sem a plataforma do desktop, iniciar com o sistema com argumentos dá o erro.
    assert!(ui.invoke(app, "set_start_with_login", &[true.into(), PropValue::String(r#"["--minimizado"]"#.into())]).is_err());
}
