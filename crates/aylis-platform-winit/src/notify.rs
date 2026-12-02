//! Notificações do Windows (toast), pela API do próprio Windows (WinRT
//! `ToastNotificationManager`).
//!
//! Um app fora da loja só aparece na notificação com o nome dele se o AppUserModelID dele
//! estiver registrado para o usuário (`HKCU\Software\Classes\AppUserModelId\<id>`, com
//! `DisplayName`): é o que um instalador faz; aqui o aylis registra na primeira notificação.
//!
//! O toque volta por dois caminhos: o evento `Activated` do toast, com o app aberto, e o
//! ativador COM (`INotificationActivationCallback`), que o Windows chama também para os botões
//! que não abrem o app (`activationType="background"`) e que abre o app fechado. O ativador é
//! um CLSID derivado do AppUserModelID ([`aylis_core::platform::toast_activator_clsid`]),
//! registrado no `CustomActivator` do id e no `LocalServer32` apontando para este exe com
//! [`TOAST_ACTIVATED_ARG`](aylis_core::platform::TOAST_ACTIVATED_ARG) (aqui, na primeira
//! notificação, e pelo instalador). O app aberto pelo ativador parte sem janela e espera o
//! toque ([`wait_toast_activation`]); o `on_notification` do `ApplicationEvents` decide se a
//! janela abre. Um toque que chega pelos dois caminhos é entregue uma vez só.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use aylis_core::platform::{NotificationActivation, NotificationPriority, NotificationService, SystemNotification, TOAST_ACTIVATED_ARG, clsid_text, toast_activator_clsid};
use aylis_core::Poster;
use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::TypedEventHandler;
use windows::UI::Notifications::{ToastActivatedEventArgs, ToastNotification, ToastNotificationManager};
use windows::Win32::Foundation::CLASS_E_NOAGGREGATION;
use windows::Win32::System::Com::{CLSCTX_LOCAL_SERVER, CoRegisterClassObject, IClassFactory, IClassFactory_Impl, REGCLS_MULTIPLEUSE};
use windows::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey, RegCreateKeyExW, RegSetValueExW};
use windows::Win32::UI::Notifications::{INotificationActivationCallback, INotificationActivationCallback_Impl, NOTIFICATION_USER_INPUT_DATA};
use windows::core::{GUID, HSTRING, IInspectable, IUnknown, Interface, PCWSTR};

/// O grupo das notificações do Aylis no histórico do Windows (o `cancel` acha pela `tag` + grupo).
const GROUP: &str = "aylis";

pub(crate) struct WindowsNotifications {
    registered: HashSet<String>,
    /// Os toques (no corpo ou num botão) voltam para a thread da interface por aqui.
    poster: Poster,
    /// As notificações mostradas (para atualizar e tirar pelo número).
    shown: HashMap<u32, ToastNotification>,
    /// Os ids de app das notificações mostradas (o `cancel_all` limpa o histórico de cada um).
    app_ids: HashSet<String>,
    app_id: String,
}

impl WindowsNotifications {
    pub(crate) fn new(poster: Poster) -> Self {
        attach(poster.clone());
        // O ativador do id do projeto já na partida: um toque numa notificação de antes (o app
        // reaberto) chega a este processo, sem abrir outro.
        if let Some(id) = aylis_core::providers::app_user_model_id() {
            register_activator(&id);
        }
        Self { registered: Default::default(), poster, shown: Default::default(), app_ids: Default::default(), app_id: String::new() }
    }
}

// ---------------------------------------------------------------------------
// A entrega dos toques

/// Para onde vão os toques: o `Poster` do `Ui` (depois do `run`) ou, antes dele, a fila (o app
/// aberto pelo ativador, antes da janela).
static INBOX: Mutex<(Option<Poster>, Vec<NotificationActivation>)> = Mutex::new((None, Vec::new()));

/// Os toques entregues há pouco (o mesmo toque pelo `Activated` e pelo ativador sai uma vez).
static RECENT: Mutex<Vec<(NotificationActivation, Instant)>> = Mutex::new(Vec::new());

/// O `Ui` passa a receber os toques: os que chegaram antes saem agora.
fn attach(poster: Poster) {
    let Ok(mut inbox) = INBOX.lock() else { return };
    for a in std::mem::take(&mut inbox.1) {
        poster.post(move |ui| {
            ui.fire_notification(&a, false);
        });
    }
    inbox.0 = Some(poster);
}

/// `true` se o toque é novo (não chegou pelo outro caminho nos últimos 3 s).
fn first_time(a: &NotificationActivation) -> bool {
    let Ok(mut recent) = RECENT.lock() else { return true };
    recent.retain(|(_, at)| at.elapsed() < Duration::from_secs(3));
    if recent.iter().any(|(r, _)| r == a) {
        return false;
    }
    recent.push((a.clone(), Instant::now()));
    true
}

/// Um toque chegou (do `Activated` ou do ativador).
fn deliver(a: NotificationActivation) {
    if !first_time(&a) {
        return;
    }
    let Ok(mut inbox) = INBOX.lock() else { return };
    match &inbox.0 {
        Some(poster) => poster.post(move |ui| {
            ui.fire_notification(&a, false);
        }),
        None => inbox.1.push(a),
    }
}

/// O app aberto pelo ativador ([`TOAST_ACTIVATED_ARG`]), antes da janela: registra o ativador
/// dos `app_ids` e espera o toque que o abriu (até `timeout`), atendendo as chamadas do COM nesta
/// thread. `None`: o toque não veio (o app segue como numa abertura comum).
pub fn wait_toast_activation(app_ids: &[String], timeout: Duration) -> Option<NotificationActivation> {
    use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, MSG, MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, PM_REMOVE, PeekMessageW, QS_ALLINPUT, TranslateMessage};
    // SAFETY: inicia o OLE na thread que vai ser a da tela (o winit inicia de novo, e a segunda
    // vez só soma uma referência).
    unsafe {
        let _ = windows::Win32::System::Ole::OleInitialize(None);
    }
    for id in app_ids {
        register_activator(id);
    }
    let started = Instant::now();
    loop {
        if let Some(a) = INBOX.lock().ok().and_then(|mut inbox| (!inbox.1.is_empty()).then(|| inbox.1.remove(0))) {
            return Some(a);
        }
        let left = timeout.checked_sub(started.elapsed())?;
        // SAFETY: espera e despacha as mensagens desta thread (as chamadas do COM vêm por elas);
        // `msg` vive durante cada chamada.
        unsafe {
            let _ = MsgWaitForMultipleObjectsEx(None, left.as_millis().min(u128::from(u32::MAX)) as u32, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// O ativador COM

/// Os ativadores registrados neste processo (um por id de app).
static ACTIVATORS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Registra no COM, neste processo, a fábrica do ativador do id `app_id` (uma vez por id): o
/// Windows entrega aqui o toque das notificações do id enquanto o app está aberto.
fn register_activator(app_id: &str) {
    let Ok(mut done) = ACTIVATORS.lock() else { return };
    if done.iter().any(|d| d == app_id) {
        return;
    }
    let clsid = GUID::from_u128(toast_activator_clsid(app_id));
    let factory: IClassFactory = Factory.into();
    // SAFETY: a fábrica é um objeto COM deste processo, mantido pelo COM até o fim (o registro
    // não é desfeito); a thread é a da tela, com o OLE iniciado.
    match unsafe { CoRegisterClassObject(&clsid, &factory, CLSCTX_LOCAL_SERVER, REGCLS_MULTIPLEUSE) } {
        Ok(_) => done.push(app_id.to_string()),
        Err(e) => aylis_core::stderr_line!("aylis: o ativador das notificações não foi registrado: {}", e.message()),
    }
}

/// A fábrica que o COM chama para criar o ativador.
#[windows_core::implement(IClassFactory)]
struct Factory;

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(&self, outer: windows_core::Ref<IUnknown>, riid: *const GUID, object: *mut *mut core::ffi::c_void) -> windows_core::Result<()> {
        if outer.as_ref().is_some() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        let activator: INotificationActivationCallback = Activator.into();
        // SAFETY: o `riid` e o `object` vêm do COM, válidos durante a chamada; o `query` só
        // escreve no `object` a interface pedida (com uma referência a mais).
        unsafe { activator.query(riid, object).ok() }
    }

    fn LockServer(&self, _lock: windows_core::BOOL) -> windows_core::Result<()> {
        Ok(())
    }
}

/// O ativador: recebe o texto do toque (o [`NotificationActivation::encode`]) e os campos.
#[windows_core::implement(INotificationActivationCallback)]
struct Activator;

impl INotificationActivationCallback_Impl for Activator_Impl {
    fn Activate(&self, _app_id: &PCWSTR, arguments: &PCWSTR, data: *const NOTIFICATION_USER_INPUT_DATA, count: u32) -> windows_core::Result<()> {
        // SAFETY: o Windows passa textos terminados em zero e `count` pares em `data`, válidos
        // durante a chamada; tudo é copiado antes de voltar.
        let (text, inputs) = unsafe {
            let text = if arguments.is_null() { String::new() } else { arguments.to_string().unwrap_or_default() };
            let pairs = if data.is_null() { &[][..] } else { std::slice::from_raw_parts(data, count as usize) };
            let inputs = pairs.iter().map(|d| (d.Key.to_string().unwrap_or_default(), d.Value.to_string().unwrap_or_default())).collect::<Vec<_>>();
            (text, inputs)
        };
        if let Some(mut a) = NotificationActivation::decode(&text) {
            a.inputs = inputs;
            deliver(a);
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// O registro e o XML

fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Grava um valor texto em `HKCU\<path>` (`name` vazio: o valor padrão).
fn set_value(path: &str, name: &str, value: &str) -> Result<(), String> {
    let mut key = HKEY::default();
    // SAFETY: chamadas do registro com ponteiros válidos; a chave é fechada no fim, e os bytes
    // são os do `wide`, que vive até o fim do bloco.
    unsafe {
        RegCreateKeyExW(HKEY_CURRENT_USER, &HSTRING::from(path), None, PCWSTR::null(), REG_OPTION_NON_VOLATILE, KEY_WRITE, None, &mut key, None)
            .ok()
            .map_err(|e| e.message())?;
        let wide: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes = std::slice::from_raw_parts(wide.as_ptr().cast::<u8>(), wide.len() * 2);
        let result = RegSetValueExW(key, &HSTRING::from(name), None, REG_SZ, Some(bytes)).ok().map_err(|e| e.message());
        let _ = RegCloseKey(key);
        result
    }
}

/// Registra o AppUserModelID (nome que aparece na notificação) para o usuário atual, com o
/// ativador: o `CustomActivator` do id e o `LocalServer32` do CLSID apontando para este exe.
fn register(app_id: &str, app_name: &str) -> Result<(), String> {
    let key = format!("Software\\Classes\\AppUserModelId\\{app_id}");
    set_value(&key, "DisplayName", app_name)?;
    let clsid = clsid_text(toast_activator_clsid(app_id));
    // O ativador é um extra: sem ele, o toque com o app aberto ainda chega pelo `Activated`.
    if let Ok(exe) = std::env::current_exe() {
        let command = format!("\"{}\" {TOAST_ACTIVATED_ARG}", exe.display());
        let _ = set_value(&format!("Software\\Classes\\CLSID\\{clsid}\\LocalServer32"), "", &command).and_then(|_| set_value(&key, "CustomActivator", &clsid));
    }
    Ok(())
}

/// O texto que volta no toque do corpo (`action` vazio) ou de um botão.
fn activation(n: &SystemNotification, action: &str) -> NotificationActivation {
    NotificationActivation {
        id: n.id,
        tag: n.tag.clone(),
        action: action.to_string(),
        inputs: Vec::new(),
        component: n.component_path.clone(),
        component_id: n.component.map_or(0, |c| c.to_u64()),
        background: !action.is_empty() && n.background_actions.iter().any(|b| b == action),
    }
}

/// O XML do toast. `image` é o `<image>` já montado (ou vazio).
fn toast_xml(n: &SystemNotification, image: &str) -> String {
    let progress = n
        .progress
        .map(|p| format!(r#"<progress value="{p:.3}" status="{}"/>"#, xml_escape(&format!("{:.0}%", p * 100.0))))
        .unwrap_or_default();
    // Os campos vêm antes dos botões (o `<actions>` do toast).
    let inputs: String = n
        .inputs
        .iter()
        .map(|i| format!(r#"<input id="{}" type="text" placeHolderContent="{}"/>"#, xml_escape(&i.id), xml_escape(&i.hint)))
        .collect();
    let buttons: String = n
        .actions
        .iter()
        .map(|(id, text)| {
            let a = activation(n, id);
            let kind = if a.background { "background" } else { "foreground" };
            let input = n.action_inputs.iter().find(|(action, _)| action == id).map(|(_, input)| format!(r#" hint-inputId="{}""#, xml_escape(input))).unwrap_or_default();
            format!(r#"<action content="{}" arguments="{}" activationType="{kind}"{input}/>"#, xml_escape(text), xml_escape(&a.encode()))
        })
        .collect();
    let actions = if inputs.is_empty() && buttons.is_empty() { String::new() } else { format!("<actions>{inputs}{buttons}</actions>") };
    let scenario = if n.ongoing { r#" scenario="reminder""# } else { "" };
    // A prioridade baixa é silenciosa (como no Android): sem som, só na lista.
    let audio = if n.priority == NotificationPriority::Low { r#"<audio silent="true"/>"# } else { "" };
    format!(
        r#"<toast launch="{}"{scenario}><visual><binding template="ToastGeneric"><text>{}</text><text>{}</text>{image}{progress}</binding></visual>{actions}{audio}</toast>"#,
        xml_escape(&activation(n, "").encode()),
        xml_escape(&n.title),
        xml_escape(&n.body)
    )
}

/// Os campos do toque que veio pelo `Activated` (o `UserInput` do Windows 10 1903 em diante).
fn user_input(args: &ToastActivatedEventArgs) -> Vec<(String, String)> {
    let Ok(set) = args.UserInput() else { return Vec::new() };
    let Ok(items) = set.First() else { return Vec::new() };
    let mut out = Vec::new();
    for pair in items {
        let (Ok(key), Ok(value)) = (pair.Key(), pair.Value()) else { continue };
        let value = value.cast::<windows::Foundation::IReference<HSTRING>>().and_then(|r| r.Value()).map(|v| v.to_string()).unwrap_or_default();
        out.push((key.to_string(), value));
    }
    out
}

impl NotificationService for WindowsNotifications {
    fn notify(&mut self, n: &SystemNotification) -> Result<(), String> {
        if !self.registered.contains(&n.app_id) {
            register(&n.app_id, &n.app_name)?;
            register_activator(&n.app_id);
            self.registered.insert(n.app_id.clone());
        }
        // A imagem já lida (asset, form desenhado) vai para um arquivo temporário: o toast
        // só lê imagem de arquivo.
        let file = if n.image_png.is_empty() {
            n.image.clone()
        } else {
            let path = std::env::temp_dir().join(format!("aylis-notificacao-{}-{}.png", std::process::id(), n.id));
            std::fs::write(&path, &n.image_png).map_err(|e| format!("notificação: {e}"))?;
            path.display().to_string()
        };
        let image = if file.is_empty() {
            String::new()
        } else {
            let path = std::fs::canonicalize(&file).map(|p| p.display().to_string()).unwrap_or(file);
            let placement = if n.big_image { "hero" } else { "appLogoOverride" };
            format!(r#"<image placement="{placement}" src="file:///{}"/>"#, xml_escape(&path.trim_start_matches(r"\\?\").replace('\\', "/")))
        };
        let xml = toast_xml(n, &image);
        let err = |e: windows::core::Error| format!("notificação: {}", e.message());
        let doc = XmlDocument::new().map_err(err)?;
        doc.LoadXml(&HSTRING::from(xml)).map_err(err)?;
        let toast = ToastNotification::CreateToastNotification(&doc).map_err(err)?;
        // Mesmo número: substitui a anterior (e o `cancel` acha no histórico).
        toast.SetTag(&HSTRING::from(n.id.to_string())).map_err(err)?;
        toast.SetGroup(&HSTRING::from(GROUP)).map_err(err)?;
        if n.component.is_some() {
            let handler = TypedEventHandler::<ToastNotification, IInspectable>::new(move |_, args| {
                let Some(args) = args.as_ref().and_then(|a| a.cast::<ToastActivatedEventArgs>().ok()) else { return Ok(()) };
                let text = args.Arguments().map(|s| s.to_string()).unwrap_or_default();
                if let Some(mut a) = NotificationActivation::decode(&text) {
                    a.inputs = user_input(&args);
                    deliver(a);
                }
                Ok(())
            });
            toast.Activated(&handler).map_err(err)?;
        }
        let notifier = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(&n.app_id)).map_err(err)?;
        if let Some(old) = self.shown.remove(&n.id) {
            let _ = notifier.Hide(&old);
        }
        notifier.Show(&toast).map_err(err)?;
        self.app_id = n.app_id.clone();
        self.app_ids.insert(n.app_id.clone());
        self.shown.insert(n.id, toast);
        let _ = &self.poster;
        Ok(())
    }

    fn cancel(&mut self, id: u32) -> Result<(), String> {
        let err = |e: windows::core::Error| format!("notificação: {}", e.message());
        if let Some(toast) = self.shown.remove(&id) {
            let notifier = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(&self.app_id)).map_err(err)?;
            let _ = notifier.Hide(&toast);
        }
        // Também a que já foi para a central (ou de uma abertura anterior do app).
        let history = ToastNotificationManager::History().map_err(err)?;
        for app_id in &self.app_ids {
            let _ = history.RemoveGroupedTagWithId(&HSTRING::from(id.to_string()), &HSTRING::from(GROUP), &HSTRING::from(app_id));
        }
        Ok(())
    }

    fn cancel_all(&mut self) -> Result<(), String> {
        let err = |e: windows::core::Error| format!("notificação: {}", e.message());
        let notifier = (!self.app_id.is_empty()).then(|| ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(&self.app_id)).ok()).flatten();
        for (_, toast) in self.shown.drain() {
            if let Some(n) = &notifier {
                let _ = n.Hide(&toast);
            }
        }
        let history = ToastNotificationManager::History().map_err(err)?;
        let mut ids: Vec<String> = self.app_ids.iter().cloned().collect();
        ids.extend(aylis_core::providers::app_user_model_id());
        for app_id in ids {
            let _ = history.ClearWithId(&HSTRING::from(app_id));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aylis_core::platform::NotificationInput;

    #[test]
    fn the_low_priority_toast_is_silent() {
        let low = SystemNotification { title: "t".into(), priority: NotificationPriority::Low, ..Default::default() };
        assert!(toast_xml(&low, "").contains(r#"<audio silent="true"/>"#));
        let normal = SystemNotification { title: "t".into(), ..Default::default() };
        assert!(!toast_xml(&normal, "").contains("<audio"));
        let high = SystemNotification { priority: NotificationPriority::High, ..normal };
        assert!(!toast_xml(&high, "").contains("<audio"));
    }

    /// O campo de texto no toast (o `<input>` com a dica, e o `hint-inputId` no botão), o botão
    /// que não abre o app (`background`) e o texto do toque com o id, a `tag` e o componente.
    #[test]
    fn the_toast_has_the_input_the_background_button_and_the_id() {
        let n = SystemNotification {
            title: "Mensagem".into(),
            id: 7,
            tag: "conversa 12".into(),
            component_path: "frmPrincipal.aviso".into(),
            actions: vec![("responder".into(), "Responder".into()), ("ver".into(), "Ver".into())],
            inputs: vec![NotificationInput { id: "texto".into(), hint: "Escreva \"aqui\"".into() }],
            action_inputs: vec![("responder".into(), "texto".into())],
            background_actions: vec!["responder".into()],
            ..Default::default()
        };
        let xml = toast_xml(&n, "");
        assert!(xml.contains(r#"<input id="texto" type="text" placeHolderContent="Escreva &quot;aqui&quot;"/>"#), "{xml}");
        assert!(xml.contains(r#"activationType="background" hint-inputId="texto"/>"#), "{xml}");
        assert!(xml.contains(r#"content="Ver" arguments="aylis-notification?id=7&amp;tag=conversa%2012&amp;action=ver&amp;c=frmPrincipal.aviso" activationType="foreground"/>"#), "{xml}");
        assert!(xml.find("<input").unwrap() < xml.find("<action ").unwrap(), "os campos antes dos botões");
        // O texto do corpo volta com o id e a tag.
        let launch = activation(&n, "");
        assert_eq!(NotificationActivation::decode(&launch.encode()), Some(launch.clone()));
        assert_eq!((launch.id, launch.tag.as_str(), launch.background), (7, "conversa 12", false));
        assert!(activation(&n, "responder").background);
    }

    /// O ativador COM de verdade, no mesmo processo: registrado pelo CLSID do id, criado pelo
    /// COM (`CoCreateInstance`, como o Windows faz) e chamado com o texto e os campos, entrega o
    /// toque uma vez só (o mesmo pelo `Activated` não repete).
    #[test]
    fn the_com_activator_hands_the_tap_and_the_inputs_over() {
        use windows::Win32::System::Com::{CLSCTX_LOCAL_SERVER, CoCreateInstance};
        // SAFETY: o OLE na thread do teste (apartamento de thread única), como na da tela.
        unsafe {
            let _ = windows::Win32::System::Ole::OleInitialize(None);
        }
        let app = format!("dev.aylis.toast-test-{}", std::process::id());
        register_activator(&app);
        let clsid = GUID::from_u128(toast_activator_clsid(&app));
        // SAFETY: cria o ativador pela fábrica registrada acima.
        let activator: INotificationActivationCallback = unsafe { CoCreateInstance(&clsid, None, CLSCTX_LOCAL_SERVER) }.expect("o COM cria o ativador");
        let tap = NotificationActivation { id: 9, tag: "pedido 42".into(), action: "responder".into(), component: "frm.n".into(), ..Default::default() };
        let text = HSTRING::from(tap.encode());
        let (key, value) = (HSTRING::from("texto"), HSTRING::from("Chego às 10h"));
        let data = [NOTIFICATION_USER_INPUT_DATA { Key: PCWSTR(key.as_ptr()), Value: PCWSTR(value.as_ptr()) }];
        // SAFETY: os textos e o vetor vivem até o fim das chamadas.
        unsafe {
            activator.Activate(&HSTRING::from(&app), &text, &data).unwrap();
            activator.Activate(&HSTRING::from(&app), &text, &data).unwrap();
        }
        let got: Vec<NotificationActivation> = INBOX.lock().map(|mut i| std::mem::take(&mut i.1)).unwrap();
        let expected = NotificationActivation { inputs: vec![("texto".into(), "Chego às 10h".into())], ..tap };
        assert_eq!(got, vec![expected], "uma vez só, com o campo");
    }
}
