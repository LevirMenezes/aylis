//! Componentes de sistema: Timer, OpenDialog/SaveDialog, MessageDialog/MessageDlg e Toast.

use aylis_core::platform::{FileDialogOptions, NotificationPriority};
use aylis_core::{PropEnum, TimerPrecision};
use aylis_core::{
    Align, Brush, Canvas, Color, Component, ComponentId, ControlBase, EventArgs, EventCtx, Key, KeyEvent, LineCap, ModalResult,
    PaintCtx, PointF, RectF, Stroke, TextAlign, Ui, properties,
};

use crate::{Button, Edit, Form, Label, Layout, ScrollBox, leaf_control};

// ---------------------------------------------------------------------------
// Timer

/// Dispara `on_timer` a cada `interval` milissegundos enquanto `enabled`.
/// Não visual. Parado, não gasta nada: a plataforma dorme até o próximo tique.
///
/// `precision` diz quanto pode atrasar: `normal` (o relógio do sistema; no Windows, degraus
/// de ~15,6 ms), `high` (~1 ms) ou `exact` (abaixo de 0,1 ms, esperando ativo no fim).
/// `background` conta numa thread própria, sem esperar o laço da tela (que pode estar
/// ocupado); o `on_timer` continua chegando na tela. `drift` é quanto o último disparo
/// atrasou, em milissegundos. Com o form fechado, o timer para e volta a contar quando o form
/// abre de novo; `run_hidden` faz ele continuar disparando escondido.
pub struct Timer {
    /// O intervalo entre os disparos do `on_timer`, em milissegundos.
    pub interval: u32,
    /// Contando; desligado, parado e sem gastar nada.
    pub enabled: bool,
    /// Quanto o disparo pode atrasar: `normal` (o relógio do sistema, ~15,6 ms no Windows),
    /// `high` (~1 ms) ou `exact` (abaixo de 0,1 ms, gastando CPU no fim da espera).
    pub precision: TimerPrecision,
    /// Conta numa thread própria, sem depender do laço da tela estar livre; o `on_timer`
    /// continua chegando na tela.
    pub background: bool,
    /// Dispara uma vez e se desliga (`enabled` volta a `false`); ligar de novo conta outra vez.
    pub one_shot: bool,
    /// Continua disparando com o form fechado (um relógio de fundo, uma sincronização).
    /// Desligado (o padrão), o timer para quando o form fecha e volta a contar quando ele abre
    /// de novo.
    pub run_hidden: bool,
    drift: f64,
}

impl Default for Timer {
    fn default() -> Self {
        Self::new(1000)
    }
}

impl Timer {
    pub fn new(interval_ms: u32) -> Self {
        Self { interval: interval_ms, enabled: true, precision: TimerPrecision::Normal, background: false, one_shot: false, run_hidden: false, drift: 0.0 }
    }

    /// Recomeça a contar o intervalo a partir de agora (o próximo disparo fica a um intervalo
    /// inteiro), ligando o timer se estava desligado.
    pub fn restart(ui: &mut Ui, id: ComponentId) {
        let _ = ui.set_prop(id, "enabled", true);
        ui.restart_timer(id);
    }

    /// Liga ou desliga pelo código.
    pub fn set_enabled(ui: &mut Ui, id: ComponentId, enabled: bool) {
        let _ = ui.set_prop(id, "enabled", enabled);
    }

    /// Quanto o último disparo atrasou, em milissegundos.
    pub fn drift(&self) -> f64 {
        self.drift
    }

    // Só leitura: o Object Inspector mostra, gravar não muda nada.
    fn set_drift(&mut self, _: f64) {}
}

impl Component for Timer {
    fn timed(&self) -> Option<&dyn aylis_core::Timed> {
        Some(self)
    }

    fn timed_mut(&mut self) -> Option<&mut dyn aylis_core::Timed> {
        Some(self)
    }

    fn class_name(&self) -> &'static str {
        "Timer"
    }

    properties! {
        interval: u32 as Duration => "Behavior",
        enabled: bool => "Behavior",
        precision: TimerPrecision => "Behavior",
        background: bool => "Behavior",
        one_shot: bool => "Behavior",
        run_hidden: bool => "Behavior";
        events: on_timer: ();
        computed: drift: f64 => drift / set_drift
    }

    fn methods(&self) -> &'static [aylis_core::MethodInfo] {
        const METHODS: &[aylis_core::MethodInfo] = &[aylis_core::MethodInfo::new("restart", &[], None)];
        METHODS
    }

    /// `restart()`: recomeça a contar o intervalo agora (o relatório do Tabernáculo, P10).
    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, _args: &[aylis_core::PropValue]) -> Result<aylis_core::PropValue, String> {
        match method {
            "restart" => {
                self.enabled = true;
                // O componente está fora do `Ui` durante o método: o agendamento vem depois.
                let id = ctx.id;
                ctx.ui.poster().post(move |ui| ui.restart_timer(id));
                Ok(aylis_core::PropValue::Null)
            }
            _ => Err(format!("Timer não tem o método '{method}'")),
        }
    }

}

impl aylis_core::Timed for Timer {
    fn timer(&mut self, ctx: &mut EventCtx<'_>) {
        if self.one_shot {
            self.enabled = false;
        }
        ctx.fire("on_timer", EventArgs::None);
    }

    fn timer_interval(&self) -> Option<f64> {
        (self.enabled && self.interval > 0).then(|| f64::from(self.interval) / 1000.0)
    }

    fn timer_precision(&self) -> TimerPrecision {
        self.precision
    }

    fn timer_background(&self) -> bool {
        self.background
    }

    fn timer_stops_when_closed(&self) -> bool {
        !self.run_hidden
    }

    fn timer_late(&mut self, late: f64) {
        self.drift = late * 1000.0;
    }
}

// ---------------------------------------------------------------------------
// FrameTimer

/// Um evento a cada quadro do monitor (`on_frame`, com os segundos desde o anterior), para a
/// animação que o app desenha: como o `Timer`, mas no ritmo da tela, e só enquanto ligado
/// (desligado, o laço dorme; começa desligado). O relatório do Tabernáculo, P05.
#[derive(Default)]
pub struct FrameTimer {
    /// Dispara o `on_frame` a cada quadro; desligado (o começo), o laço dorme.
    pub enabled: bool,
    last: Option<f64>,
}

impl FrameTimer {
    /// Liga pelo código (o primeiro quadro vem a seguir).
    pub fn set_enabled(ui: &mut Ui, id: ComponentId, enabled: bool) {
        let _ = ui.set_prop(id, "enabled", enabled);
    }
}

impl Component for FrameTimer {
    fn timed(&self) -> Option<&dyn aylis_core::Timed> {
        Some(self)
    }

    fn timed_mut(&mut self) -> Option<&mut dyn aylis_core::Timed> {
        Some(self)
    }

    fn class_name(&self) -> &'static str {
        "FrameTimer"
    }

    properties! {
        enabled: bool => "Behavior";
        events: on_frame: f64
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        if name == "enabled" && self.enabled {
            self.last = None;
            ctx.ui.request_frames(ctx.id);
        }
    }

}

impl aylis_core::Timed for FrameTimer {
    fn frame(&mut self, ctx: &mut EventCtx<'_>) -> bool {
        if !self.enabled {
            self.last = None;
            return false;
        }
        let now = ctx.ui.time();
        let dt = self.last.map_or(0.0, |last| (now - last).max(0.0));
        self.last = Some(now);
        ctx.fire("on_frame", EventArgs::Value(aylis_core::PropValue::Float(dt)));
        true
    }
}

// ---------------------------------------------------------------------------
// DataModule

/// Um contêiner só de componentes não visuais e da regra de negócio, fora da tela:
/// conexões, ClientDataSets, Timers, diálogos... É uma raiz
/// como um form, mas nunca abre janela. Os forms que usam um DataModule o declaram em
/// `"uses"` no layout e falam com os componentes dele pelo caminho (`dmDados.cdsClientes`);
/// o aplicativo cria os DataModules antes dos forms. `on_create` dispara depois de carregado.
#[derive(Default)]
pub struct DataModule {
    /// Um número livre para o código.
    pub tag: i64,
}

impl Component for DataModule {
    fn class_name(&self) -> &'static str {
        "DataModule"
    }

    properties! {
        tag: i64 => "Misc";
        events: on_create: ()
    }
}

// ---------------------------------------------------------------------------
// ApplicationEvents

/// Os eventos da aplicação inteira, num componente
/// não visual de qualquer form: `on_key_down` e `on_key_press` recebem as teclas antes de todos
/// (antes do form com `key_preview` e do controle com foco; engolir ou trocar a tecla vale
/// como lá), e `on_exception` recebe todo erro de handler e de componente (o
/// [`ExceptionEvent`]): com ele ligado, a caixa de erro padrão não aparece. Com o
/// `single_instance` do projeto, `on_second_instance` recebe a lista de argumentos de outra
/// abertura do app (que sai logo depois) antes de a janela vir para a frente, e pode recusar
/// (o erro do handler): o app trata a abertura sem mostrar nada. O form em que a tecla chegou
/// está no `form` do `KeyEvent`. `on_notification` recebe o toque numa notificação quando o
/// componente que a mostrou não está vivo, ou quando o app abriu pelo toque (sem janela ainda):
/// recusar (ou responder `open_window = false`) faz o app não abrir a janela.
///
/// Os métodos do app inteiro, para todas as linguagens: `start_with_login()` e
/// `set_start_with_login(on, arguments)` (o app abre sozinho quando o usuário entra no sistema,
/// com os argumentos dados; a decisão é do app, que costuma pôr a opção nas preferências),
/// `release_single_instance()` (solta a trava do `single_instance` antes de o app relançar a si
/// mesmo, na atualização) e `send_to_first_instance(arguments)` (na segunda abertura, a lista
/// que vai para a primeira no lugar da linha de comando; no `on_create` de um DataModule do
/// início). Em Rust, também direto: `ui.set_start_with_login_args(on, &args)`,
/// `ui.release_single_instance()`, `aylis_core::platform::send_to_first_instance(args)`.
///
/// O sistema, por aviso (sem intervalo; o que o sistema não informa fica no padrão):
/// - `on_suspend` e `on_resume`: o computador vai dormir e voltou;
/// - `on_idle` (com `idle_threshold`, em segundos): `true` quando o computador fica esse tempo
///   sem uso, em qualquer programa, e `false` quando alguém volta; `idle_seconds()` lê agora;
/// - `on_appearance_change` (`light`/`dark`) e `appearance()`; com `theme_mode: system`, o tema
///   acompanha o sistema (a versão clara ou escura da família do tema);
/// - `reduced_motion` (`system`, o padrão: o que a acessibilidade do sistema pede; `reduced`;
///   `full`): as transições e o `Lottie` do Aylis respeitam; `system_reduced_motion()` lê o do
///   sistema;
/// - `on_do_not_disturb_change` e `do_not_disturb()` (o "não perturbe", o modo de foco);
/// - `on_network_change` e `network_state()` (`none`, `local` ou `internet`);
/// - `on_zoom_change` (o zoom do app mudou: as teclas, a roda, o `set_zoom`) e
///   `set_zoom_limits(min, max)`.
#[derive(Default)]
pub struct ApplicationEvents {
    /// Um número livre para o código (não muda nada).
    pub tag: i64,
    /// Depois de quantos segundos sem uso do computador o `on_idle` avisa (0: desligado).
    pub idle_threshold: f64,
    /// O tema: o do projeto (o padrão), claro, escuro ou o do sistema.
    pub theme_mode: aylis_core::ThemeMode,
    /// O movimento das animações do Aylis: o do sistema (o padrão), reduzido ou completo.
    pub reduced_motion: aylis_core::MotionPreference,
}

impl Component for ApplicationEvents {
    fn class_name(&self) -> &'static str {
        "ApplicationEvents"
    }

    properties! {
        tag: i64 => "Misc",
        idle_threshold: f64 => "Behavior",
        theme_mode: aylis_core::ThemeMode => "Appearance",
        reduced_motion: aylis_core::MotionPreference => "Appearance";
        events: on_key_down: aylis_core::KeyEvent, on_key_press, on_exception: ExceptionEvent, on_terminate: (), on_second_instance: Vec<String>, on_notification: NotificationEvent,
            on_suspend: (), on_resume: (), on_idle: bool, on_appearance_change: String, on_do_not_disturb_change: bool,
            on_network_change: aylis_core::NetworkState, on_zoom_change: f64
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        if ctx.ui.design_mode() {
            return;
        }
        match name {
            "idle_threshold" => ctx.ui.set_idle_threshold(self.idle_threshold),
            "theme_mode" => ctx.ui.set_theme_mode(self.theme_mode),
            "reduced_motion" => ctx.ui.set_motion_preference(self.reduced_motion),
            _ => {}
        }
    }

    fn methods(&self) -> &'static [aylis_core::MethodInfo] {
        use aylis_core::{MethodInfo, PropKind};
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("start_with_login", &[], Some(PropKind::Bool)),
            MethodInfo::new("set_start_with_login", &[PropKind::Bool, PropKind::List], None).params(&["on", "arguments"]),
            MethodInfo::new("release_single_instance", &[], None),
            MethodInfo::new("send_to_first_instance", &[PropKind::List], None).params(&["arguments"]),
            MethodInfo::new("idle_seconds", &[], Some(PropKind::Float)),
            MethodInfo::new("appearance", &[], Some(PropKind::String)),
            MethodInfo::new("system_reduced_motion", &[], Some(PropKind::Bool)),
            MethodInfo::new("do_not_disturb", &[], Some(PropKind::Bool)),
            MethodInfo::new("network_state", &[], Some(PropKind::Enum(<aylis_core::NetworkState as aylis_core::PropEnum>::NAMES))).types(&[], "NetworkState"),
            MethodInfo::new("set_zoom_limits", &[PropKind::Float, PropKind::Float], None).params(&["min", "max"]),
        ];
        METHODS
    }

    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[aylis_core::PropValue]) -> Result<aylis_core::PropValue, String> {
        use aylis_core::PropValue;
        Ok(match method {
            "start_with_login" => PropValue::Bool(ctx.ui.start_with_login()),
            "set_start_with_login" => {
                let on = args.first().and_then(|v| v.to_bool().ok()).ok_or("set_start_with_login pede true ou false")?;
                let arguments = args.get(1).map(list_arg).unwrap_or_default();
                ctx.ui.set_start_with_login_args(on, &arguments)?;
                PropValue::Null
            }
            "send_to_first_instance" => {
                ctx.ui.send_to_first_instance(args.first().map(list_arg).unwrap_or_default());
                PropValue::Null
            }
            "release_single_instance" => {
                ctx.ui.release_single_instance();
                PropValue::Null
            }
            "idle_seconds" => PropValue::Float(ctx.ui.idle_seconds()),
            "appearance" => PropValue::String(aylis_core::system_state::appearance_name(ctx.ui.system_appearance()).into()),
            "system_reduced_motion" => PropValue::Bool(ctx.ui.system_reduced_motion()),
            "do_not_disturb" => PropValue::Bool(ctx.ui.do_not_disturb()),
            "network_state" => PropValue::Enum(aylis_core::PropEnum::name(ctx.ui.network_state()).into()),
            "set_zoom_limits" => {
                let num = |i: usize| args.get(i).and_then(|v| v.to_f64().ok()).ok_or("set_zoom_limits pede o mínimo e o máximo");
                ctx.ui.set_zoom_limits(num(0)? as f32, num(1)? as f32);
                PropValue::Null
            }
            _ => return Err(format!("ApplicationEvents não tem o método '{method}'")),
        })
    }
}

// ---------------------------------------------------------------------------
// ServiceEvents

/// O ciclo de um projeto de serviço (o `kind: service`), num componente não visual do
/// DataModule principal: `on_start` quando o serviço começa (o
/// sistema, ou o Executar da IDE, que roda como console), `on_stop` quando o sistema manda parar
/// (ou Ctrl+C no console; depois dele o programa termina), `on_pause` e `on_continue` quando o
/// sistema pausa e retoma (só com `allow_pause`; o systemd e o launchd não pausam). Recusar no
/// `on_start` (o erro do handler) encerra o serviço com erro. Quem chama é o
/// `aylis::service::run`; num app de janela, nada dispara.
#[derive(Default)]
pub struct ServiceEvents {
    /// Um número livre para o código (não muda nada).
    pub tag: i64,
    /// O serviço aceita pausar e continuar (no Windows; o systemd e o launchd não pausam).
    pub allow_pause: bool,
}

impl Component for ServiceEvents {
    fn class_name(&self) -> &'static str {
        "ServiceEvents"
    }

    properties! {
        tag: i64 => "Misc",
        allow_pause: bool => "Behavior";
        events: on_start: (), on_stop: (), on_pause: (), on_continue: ()
    }
}

/// Uma lista de textos que chega num método: o JSON de uma lista (`["a", "b;c"]`, cada item
/// inteiro, como os clientes mandam) ou o texto separado por `;`.
fn list_arg(value: &aylis_core::PropValue) -> Vec<String> {
    let text = value.to_str().unwrap_or_default();
    let text = text.trim();
    if text.is_empty() {
        return Vec::new();
    }
    if text.starts_with('[') {
        if let Ok(list) = serde_json::from_str::<Vec<String>>(text) {
            return list;
        }
    }
    text.split(';').map(str::to_string).collect()
}

/// O erro que o `on_exception` do `ApplicationEvents` recebe (o [`aylis_core::Exception`]
/// no evento: o núcleo manda o JSON com estes campos).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ExceptionEvent {
    /// A mensagem (a do `panic!`, a da exceção do backend).
    pub message: String,
    /// Onde: o caminho do componente (`frmPedido.btnSalvar`), vazio se não se sabe.
    pub path: String,
    /// O evento ou o método que estava rodando (`on_click`, `paint`), vazio se não se sabe.
    pub event: String,
}

/// O registro do [`ExceptionEvent`] no acesso tipado.
pub const EXCEPTION_EVENT: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "ExceptionEvent",
    fields: &[("message", aylis_core::PropKind::String), ("path", aylis_core::PropKind::String), ("event", aylis_core::PropKind::String)],
};

impl aylis_core::EventValue for ExceptionEvent {
    const ARG: aylis_core::EventArg = aylis_core::EventArg::Value(aylis_core::PropKind::Record(&EXCEPTION_EVENT));
    fn from_args(args: &EventArgs) -> Option<Self> {
        crate::records::from_event(args)
    }
}

impl From<ExceptionEvent> for aylis_core::Exception {
    fn from(e: ExceptionEvent) -> Self {
        aylis_core::Exception { message: e.message, path: e.path, event: e.event }
    }
}

// ---------------------------------------------------------------------------
// EventInterceptor

/// Onde um `EventInterceptor` vale.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InterceptScope {
    /// Só os componentes do form onde ele está.
    #[default]
    Form,
    /// Os componentes de todos os forms.
    Application,
}

impl PropEnum for InterceptScope {
    const NAMES: &'static [&'static str] = &["form", "application"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Form, Self::Application].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Recebe num lugar só os eventos de qualquer componente do form (ou da aplicação, com
/// `scope = application`), antes do handler: `on_intercept` traz o form, o componente, o
/// evento, os argumentos e o handler ligado, e pode cancelar (`ui.cancel_event()`
/// ou a exceção com mensagem); `after_intercept` roda depois do handler.
/// `events` e `classes` filtram (nomes separados por `;`; vazio = todos, menos os contínuos,
/// como mover o mouse). Veja `aylis_core` (`intercept.rs`) para a ordem e o backend remoto.
pub struct EventInterceptor {
    /// Onde vale: `form` (só os componentes do form dele) ou `application` (todos os forms).
    pub scope: InterceptScope,
    /// Os eventos interceptados, separados por `;` (`on_click;on_change`); vazio: todos, menos
    /// os contínuos (como mover o mouse).
    pub events: String,
    /// As classes interceptadas, separadas por `;` (`Button;Edit`); vazio: todas.
    pub classes: String,
    /// Intercepta; desligado, os eventos passam direto.
    pub enabled: bool,
    /// Um número livre para o código (não muda nada).
    pub tag: i64,
}

impl Default for EventInterceptor {
    fn default() -> Self {
        Self { scope: InterceptScope::Form, events: String::new(), classes: String::new(), enabled: true, tag: 0 }
    }
}

impl Component for EventInterceptor {
    fn class_name(&self) -> &'static str {
        "EventInterceptor"
    }

    properties! {
        scope: InterceptScope => "Behavior",
        events: String as List => "Behavior",
        classes: String as List => "Behavior",
        enabled: bool => "Behavior",
        tag: i64 => "Misc";
        events: on_intercept, after_intercept
    }
}

// ---------------------------------------------------------------------------
// BusyWatcher

/// O que a tela mostra enquanto o backend está ocupado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BusyAction {
    /// O cursor de espera e, depois de uns 3 s, o indicador do aylis.
    #[default]
    Default,
    /// O `busy_form` (um form com o progresso, a animação, o que for).
    Form,
    /// Nada visível (a entrada continua recusada, com `block_input`).
    None,
}

impl PropEnum for BusyAction {
    const NAMES: &'static [&'static str] = &["default", "form", "none"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default, Self::Form, Self::None].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// A espera pelo backend em outro processo (não visual, no form principal): o que a tela faz
/// quando um handler do backend passa do `delay` sem terminar. Sem ele, o padrão é o cursor de
/// espera e, depois de uns 3 s, um indicador discreto. Conveniência para quem não pôs o
/// trabalho pesado numa thread (veja `docs/threads.md`). `on_busy_start` roda antes de
/// mostrar (recusar, `ui.refuse("")`, pula o `busy_form`) e `on_busy_end` depois de esconder,
/// do lado da tela (em Rust ou no próprio `busy_form`).
pub struct BusyWatcher {
    /// Quanto esperar antes de mostrar, em milissegundos.
    pub delay: i64,
    /// O que mostrar enquanto espera: `default` (o cursor de espera e, depois de uns 3 s, o
    /// indicador), `form` (o `busy_form`) ou `none` (nada visível).
    pub action: BusyAction,
    /// O form mostrado com `action = form`.
    pub busy_form: Option<ComponentId>,
    /// Recusa o clique (e guarda as teclas) enquanto o backend está ocupado.
    pub block_input: bool,
    /// O `busy_form` fica pelo menos isto à mostra (sem piscar), em milissegundos.
    pub min_visible: i64,
}

impl Default for BusyWatcher {
    fn default() -> Self {
        Self { delay: 1000, action: BusyAction::Default, busy_form: None, block_input: true, min_visible: 300 }
    }
}

impl Component for BusyWatcher {
    fn class_name(&self) -> &'static str {
        "BusyWatcher"
    }

    properties! {
        delay: i64 [min(0.0), max(3600000.0)] => "Behavior",
        action: BusyAction => "Behavior",
        busy_form: Option<ComponentId> => "Behavior",
        block_input: bool => "Behavior",
        min_visible: i64 [min(0.0), max(3600000.0)] => "Behavior";
        events: on_busy_start: (), on_busy_end: ()
    }
}

// ---------------------------------------------------------------------------
// OpenDialog / SaveDialog

/// Lê o filtro (pares de descrição e padrões, separados por `|`): `Imagens|*.png;*.jpg|Todos|*.*`. O `*.*` (ou `*`) vira a
/// extensão `"*"`: todos os arquivos. Só os padrões, sem `|` (`*.png;*.jpg`), valem como um
/// filtro com eles mesmos de descrição.
pub fn parse_filter(filter: &str) -> Vec<(String, Vec<String>)> {
    // Os trechos vazios (um `||` a mais, o `|` no fim) ficam de fora: senão os pares de
    // nome e padrão se deslocavam e o filtro seguinte sumia.
    let mut parts: Vec<&str> = filter.split('|').filter(|p| !p.trim().is_empty()).collect();
    // Sem descrição: antes, o trecho sozinho ficava sem par e o filtro aceitava tudo.
    if parts.len() == 1 && !filter.contains('|') {
        parts.push(parts[0]);
    }
    parts
        .chunks(2)
        .filter_map(|pair| {
            let name = pair.first()?.trim();
            let exts: Vec<String> = pair
                .get(1)?
                .split(';')
                .map(|e| {
                    let e = e.trim().trim_start_matches("*.").trim_start_matches('.');
                    // Um padrão com curinga no nome (`rel_*.pdf`): o diálogo do sistema só
                    // filtra pela extensão.
                    match e.rsplit_once('.') {
                        Some((stem, ext)) if stem.contains(['*', '?']) && !ext.is_empty() => ext.to_string(),
                        _ => e.to_string(),
                    }
                })
                .filter(|e| !e.is_empty())
                .collect();
            Some((name.to_string(), exts))
        })
        .filter(|(_, exts)| !exts.is_empty())
        .collect()
}

/// Diálogo de abrir arquivo do sistema. Assíncrono:
/// [`OpenDialog::execute`] abre e, ao escolher, grava `file_name` e dispara `on_select`
/// (com a lista dos caminhos, um só sem `multiple`). Cancelar dispara
/// `on_cancel`. Em toda plataforma: o diálogo do sistema no desktop, o seletor do navegador,
/// o seletor de documentos do Android e do iOS. Leia e grave o caminho escolhido com
/// [`aylis_core::files`] (no navegador o arquivo fica na memória; salvar baixa).
#[derive(Default)]
pub struct OpenDialog {
    /// O título do diálogo; vazio: o do sistema.
    pub title: String,
    /// `Imagens|*.png;*.jpg|Todos|*.*`
    pub filter: String,
    /// A pasta em que o diálogo abre; vazio: a que o sistema escolher.
    pub initial_dir: String,
    /// O arquivo escolhido (com `multiple`, o primeiro; todos vão no `on_select`); antes de
    /// abrir, o nome sugerido.
    pub file_name: String,
    /// Deixa escolher vários arquivos de uma vez.
    pub multiple: bool,
    /// `file` (o padrão) escolhe arquivos; `folder`, uma pasta (decidido em 21/11). Os filtros
    /// não valem no modo pasta, e no navegador e no celular ele volta como cancelado.
    pub kind: DialogKind,
}

/// O que o [`OpenDialog`] escolhe.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DialogKind {
    #[default]
    File,
    Folder,
}

impl PropEnum for DialogKind {
    const NAMES: &'static [&'static str] = &["file", "folder"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::File, Self::Folder].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}


/// Diálogo de salvar arquivo do sistema. Igual ao [`OpenDialog`].
#[derive(Default)]
pub struct SaveDialog {
    pub dialog: OpenDialog,
}

fn run_file_dialog(ui: &mut Ui, id: ComponentId, options: FileDialogOptions) {
    let poster = ui.poster();
    let done = Box::new(move |paths: Vec<String>| {
        poster.post(move |ui| {
            if paths.is_empty() {
                ui.fire(id, "on_cancel", &EventArgs::None);
            } else {
                // O `file_name` é o primeiro; todos vão no `on_select`, como lista.
                let _ = ui.set_prop(id, "file_name", paths[0].clone());
                ui.fire(id, "on_select", &EventArgs::List(paths));
            }
        });
    });
    match ui.services_mut().file_dialogs.as_mut() {
        Some(service) => service.show(options, done),
        None => done(Vec::new()),
    }
}

impl OpenDialog {
    fn options(&self, save: bool) -> FileDialogOptions {
        FileDialogOptions {
            title: self.title.clone(),
            filters: parse_filter(&self.filter),
            directory: self.initial_dir.clone(),
            file_name: self.file_name.clone(),
            save,
            multiple: self.multiple && !save,
            owner: None,
            folder: self.kind == DialogKind::Folder && !save,
        }
    }

    /// Abre o diálogo (o `OpenDialog` ou o `SaveDialog` de `id`).
    pub fn execute(ui: &mut Ui, id: ComponentId) {
        // O SaveDialog primeiro: o `get::<OpenDialog>` também acha o de dentro dele.
        let options = if let Some(d) = ui.get::<SaveDialog>(id) {
            d.dialog.options(true)
        } else if let Some(d) = ui.get::<OpenDialog>(id) {
            d.options(false)
        } else {
            return;
        };
        // A janela do form do diálogo é a dona (o relatório do Tabernáculo, J02).
        let options = FileDialogOptions { owner: Some(ui.root_of(id)), ..options };
        run_file_dialog(ui, id, options);
    }
}

impl Component for OpenDialog {
    fn class_name(&self) -> &'static str {
        "OpenDialog"
    }

    properties! {
        title: String => "Appearance",
        filter: String => "Behavior",
        initial_dir: String => "Behavior",
        file_name: String => "Data",
        multiple: bool => "Behavior",
        kind: DialogKind => "Behavior";
        events: on_select: Vec<String>, on_cancel: ()
    }
}

impl SaveDialog {
    pub fn execute(ui: &mut Ui, id: ComponentId) {
        OpenDialog::execute(ui, id);
    }
}

impl Component for SaveDialog {
    fn class_name(&self) -> &'static str {
        "SaveDialog"
    }

    fn inner(&self) -> Option<&dyn Component> {
        Some(&self.dialog)
    }

    fn inner_mut(&mut self) -> Option<&mut dyn Component> {
        Some(&mut self.dialog)
    }
}

// ---------------------------------------------------------------------------
// MessageDlg

/// Tipo da mensagem (o ícone).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DlgKind {
    #[default]
    Information,
    Warning,
    Error,
    Confirmation,
}

impl PropEnum for DlgKind {
    const NAMES: &'static [&'static str] = &["information", "warning", "error", "confirmation"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Information, Self::Warning, Self::Error, Self::Confirmation].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Caixa de mensagem como componente: fica no form com o texto, o
/// tipo e os botões definidos no Object Inspector, e abre com [`MessageDialog::execute`].
/// Feita com o próprio aylis (igual no desktop, no celular e no navegador). Ao fechar,
/// dispara `on_close` com o botão escolhido (`"yes"`, `"no"`, `"ok"`, `"cancel"`...).
///
/// Com `input`, é a pergunta com um campo de texto (o [`prompt`]): `text` é o rótulo, `value`
/// o texto inicial e, depois do OK, o digitado; `required` não deixa confirmar vazio. `icon` e
/// `icon_color` trocam o ícone e a cor do círculo (vazios: os do tipo).
///
/// O teclado: o Tab anda pelos botões da esquerda para a direita, o Enter aperta o que tem o
/// foco e o Esc fecha com o Cancelar; sem ele, com o Não; sem os dois, com o primeiro botão
/// (em Abortar/Repetir/Ignorar, o Esc é o Abortar, como no Windows).
pub struct MessageDialog {
    /// Título da janela; vazio: o do tipo ("Confirmação", "Aviso"...).
    pub title: String,
    /// A mensagem (com `input`, o rótulo do campo).
    pub text: String,
    /// O tipo, que dá o ícone e o título padrão: `information`, `warning`, `error` ou
    /// `confirmation`.
    pub kind: DlgKind,
    /// Os botões, na ordem em que aparecem, separados por `,` ou `;`: `"yes,no"`,
    /// `"ok,cancel"`, `"yes,no,cancel"`... (um nome repetido conta uma vez).
    pub buttons: String,
    /// O ícone no círculo (um nome de ícone, `"pacote:nome"`); vazio: o do tipo.
    pub icon: String,
    /// A cor do círculo do ícone (um token do tema ou uma cor); vazio: a do tipo.
    pub icon_color: Option<Color>,
    /// Um campo de texto embaixo da mensagem (a pergunta do [`prompt`]).
    pub input: bool,
    /// O texto do campo: o inicial e, depois do OK, o digitado (o Cancelar não muda).
    pub value: String,
    /// Com `input`, o OK fica desligado enquanto o campo está vazio (só espaços contam como
    /// vazio).
    pub required: bool,
    /// Os textos dos botões, na ordem de `buttons`, separados por `;` (`Salvar;Descartar`); o
    /// que faltar ou ficar vazio: o texto padrão do botão.
    pub captions: String,
    /// Mostra o ícone redondo do tipo à esquerda (o padrão); desligado, só o texto.
    pub show_icon: bool,
    /// A confirmação de perigo (excluir, apagar): o primeiro botão em vermelho (o estilo
    /// `danger`), e o Esc e o Enter ficam no outro (não confirma sem querer).
    pub danger: bool,
}

impl Default for MessageDialog {
    fn default() -> Self {
        Self {
            title: String::new(),
            text: String::new(),
            kind: DlgKind::Information,
            buttons: "ok".into(),
            icon: String::new(),
            icon_color: None,
            input: false,
            value: String::new(),
            required: false,
            captions: String::new(),
            show_icon: true,
            danger: false,
        }
    }
}

impl MessageDialog {
    pub fn new(text: impl Into<String>, kind: DlgKind, buttons: &[ModalResult]) -> Self {
        let buttons = buttons.iter().map(|b| b.name()).collect::<Vec<_>>().join(",");
        Self { text: text.into(), kind, buttons, ..Default::default() }
    }

    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Os botões de `buttons`, separados por `,` ou `;` (como o `captions`), cada um uma vez
    /// (nomes desconhecidos ficam de fora; nenhum: OK).
    pub fn button_list(&self) -> Vec<ModalResult> {
        let mut list = Vec::new();
        for b in self.buttons.split([',', ';']) {
            let found = ModalResult::NAMES.iter().position(|n| n.eq_ignore_ascii_case(b.trim())).and_then(ModalResult::from_index);
            if let Some(r) = found.filter(|r| *r != ModalResult::None && !list.contains(r)) {
                list.push(r);
            }
        }
        list
    }

    /// Abre a caixa do componente `id`; a resposta chega em `on_close`.
    pub fn execute(ui: &mut Ui, id: ComponentId) -> Option<ComponentId> {
        Self::execute_then(ui, id, |_, _| {})
    }

    /// Como [`execute`](Self::execute), e também chama `then` com o botão escolhido (para
    /// quem prefere tratar a resposta no lugar em que abriu).
    pub fn execute_then(ui: &mut Ui, id: ComponentId, then: impl FnOnce(&mut Ui, ModalResult) + 'static) -> Option<ComponentId> {
        let d = ui.get::<MessageDialog>(id)?;
        let (title, text, kind) = (d.title.clone(), d.text.clone(), d.kind);
        let mut buttons = d.button_list();
        // A pergunta com campo sem botões escolhidos: OK e Cancelar.
        if d.input && d.buttons.trim() == "ok" {
            buttons = vec![ModalResult::Ok, ModalResult::Cancel];
        }
        let extras = BoxExtras {
            icon: d.icon.clone(),
            icon_color: d.icon_color.map(aylis_core::ColorRef::Value),
            input: d.input.then(|| (d.value.clone(), d.required)),
            hide_icon: !d.show_icon,
        };
        let captions: Vec<String> = if d.captions.trim().is_empty() { Vec::new() } else { d.captions.split(';').map(|c| c.trim().to_string()).collect() };
        let captions: Vec<&str> = captions.iter().map(String::as_str).collect();
        let danger = d.danger;
        Some(message_box(ui, &title, &text, kind, &buttons, &captions, danger, extras, move |ui, result, value| {
            if let (Some(value), true) = (value, matches!(result, ModalResult::Ok | ModalResult::Yes)) {
                if let Some(d) = ui.get_mut::<MessageDialog>(id) {
                    d.value = value;
                }
            }
            ui.fire(id, "on_close", &EventArgs::Text(result.name().to_string()));
            then(ui, result);
        }))
    }
}

impl Component for MessageDialog {
    fn class_name(&self) -> &'static str {
        "MessageDialog"
    }

    properties! {
        title: String => "Appearance",
        text: String => "Appearance",
        kind: DlgKind => "Appearance",
        buttons: String => "Behavior",
        icon: String => "Appearance",
        icon_color: Option<Color> => "Appearance",
        input: bool => "Behavior",
        value: String => "Data",
        required: bool => "Behavior",
        captions: String as List => "Appearance",
        show_icon: bool => "Appearance",
        danger: bool => "Appearance";
        events: on_close: aylis_core::ModalResult
    }
}

/// Uma caixa de mensagem feita com o próprio aylis: funciona igual
/// no desktop, no celular e no navegador. Não bloqueia: `on_close` recebe o botão
/// escolhido (Esc = `Cancel`, ou `No` se não houver Cancelar).
///
/// ```ignore
/// message_dlg(ui, "Excluir o cliente?", DlgKind::Confirmation, &[ModalResult::Yes, ModalResult::No], |ui, r| {
///     if r == ModalResult::Yes { /* ... */ }
/// });
/// ```
pub fn message_dlg(
    ui: &mut Ui,
    text: &str,
    kind: DlgKind,
    buttons: &[ModalResult],
    on_close: impl FnOnce(&mut Ui, ModalResult) + 'static,
) -> ComponentId {
    message_box(ui, "", text, kind, buttons, &[], false, BoxExtras::default(), move |ui, r, _| on_close(ui, r))
}

/// A pergunta com um campo de texto (o `InputQuery`): `title`, o rótulo `label` e o texto
/// inicial `value`, com OK e Cancelar. `on_close` recebe o texto no OK e `None` no Cancelar (ou
/// no Esc). Feita sobre a mesma caixa do [`message_dlg`]; para não aceitar vazio, veja
/// [`set_prompt_required`]; para o ícone, [`set_dialog_icon`]. Um campo só: mais que isso é
/// um form do app.
///
/// ```ignore
/// prompt(ui, "Novo perfil", "Nome do perfil:", "", |ui, nome| {
///     if let Some(nome) = nome { criar_perfil(ui, &nome); }
/// });
/// ```
pub fn prompt(ui: &mut Ui, title: &str, label: &str, value: &str, on_close: impl FnOnce(&mut Ui, Option<String>) + 'static) -> ComponentId {
    let extras = BoxExtras { input: Some((value.to_string(), false)), ..Default::default() };
    message_box(ui, title, label, DlgKind::Confirmation, &[ModalResult::Ok, ModalResult::Cancel], &[], false, extras, move |ui, r, value| {
        on_close(ui, if r == ModalResult::Ok { value } else { None })
    })
}

/// Liga ou desliga o "não aceita vazio" no campo de um [`prompt`] aberto: o OK só fica ligado
/// com algum texto (só espaços contam como vazio). `dialog` é o que o `prompt` devolveu.
pub fn set_prompt_required(ui: &mut Ui, dialog: ComponentId, required: bool) {
    let Some(input) = dialog_part::<DlgInput>(ui, dialog) else { return };
    if let Some(i) = ui.get_mut::<DlgInput>(input) {
        i.required = required;
    }
    update_ok(ui, dialog);
}

/// Troca o ícone e a cor do círculo de uma caixa aberta (o [`message_dlg`], o [`confirm`], o
/// [`show_message`], o [`prompt`]; `dialog` é o que eles devolvem): `icon` é um nome de ícone
/// (vazio: o do tipo) e `color` um token do tema ou uma cor (`None`: a do tipo).
///
/// ```ignore
/// let caixa = confirm(ui, "Excluir", "Excluir o perfil?", "Excluir", true, |_, _| {});
/// set_dialog_icon(ui, caixa, "delete", Some(ColorRef::Token("danger".into())));
/// ```
pub fn set_dialog_icon(ui: &mut Ui, dialog: ComponentId, icon: &str, color: Option<aylis_core::ColorRef>) {
    let Some(id) = dialog_part::<DlgIcon>(ui, dialog) else { return };
    if let Some(i) = ui.get_mut::<DlgIcon>(id) {
        i.icon = icon.to_string();
        i.color = color;
    }
}

/// O pedaço da caixa (o ícone, o campo) do tipo `T`.
fn dialog_part<T: Component + 'static>(ui: &Ui, dialog: ComponentId) -> Option<ComponentId> {
    let mut stack = ui.children(dialog).to_vec();
    while let Some(id) = stack.pop() {
        if ui.get::<T>(id).is_some() {
            return Some(id);
        }
        stack.extend(ui.children(id).iter().copied());
    }
    None
}

/// Liga o OK da pergunta só quando o campo pode ser aceito (o `required`).
fn update_ok(ui: &mut Ui, dialog: ComponentId) {
    let Some(input) = dialog_part::<DlgInput>(ui, dialog) else { return };
    let Some(i) = ui.get::<DlgInput>(input) else { return };
    let (edit, Some(ok), required) = (i.edit, i.ok, i.required) else { return };
    let text = ui.get_prop(edit, "text").ok().and_then(|v| v.to_str().ok().map(str::to_string)).unwrap_or_default();
    let _ = ui.set_prop(ok, "enabled", !required || !text.trim().is_empty());
}

/// Pergunta de sim ou não com os textos do app: `title`, `text`, o botão `ok` (ao lado do
/// "Cancelar"); `danger` pinta o botão de vermelho (excluir, apagar). `on_close` recebe
/// `true` no OK.
pub fn confirm(ui: &mut Ui, title: &str, text: &str, ok: &str, danger: bool, on_close: impl FnOnce(&mut Ui, bool) + 'static) -> ComponentId {
    confirm_with(ui, title, text, &[ok], danger, on_close)
}

/// O [`confirm`] com os textos dos dois botões na ordem (`["Excluir", "Manter"]`): o que
/// faltar ou vier vazio fica com o padrão (OK e Cancelar). `on_close` recebe `true` no primeiro.
pub fn confirm_with(ui: &mut Ui, title: &str, text: &str, captions: &[&str], danger: bool, on_close: impl FnOnce(&mut Ui, bool) + 'static) -> ComponentId {
    confirm_with_icon(ui, title, text, captions, danger, true, on_close)
}

/// O [`confirm_with`] escolhendo se o ícone redondo aparece (`show_icon` desligado: só o
/// texto e os botões, como numa folha de confirmação do celular).
pub fn confirm_with_icon(
    ui: &mut Ui,
    title: &str,
    text: &str,
    captions: &[&str],
    danger: bool,
    show_icon: bool,
    on_close: impl FnOnce(&mut Ui, bool) + 'static,
) -> ComponentId {
    let kind = if danger { DlgKind::Warning } else { DlgKind::Confirmation };
    let extras = BoxExtras { hide_icon: !show_icon, ..Default::default() };
    message_box(ui, title, text, kind, &[ModalResult::Ok, ModalResult::Cancel], captions, danger, extras, move |ui, r, _| {
        on_close(ui, r == ModalResult::Ok)
    })
}

/// O que a caixa tem além do texto e dos botões: o ícone e a cor escolhidos pelo app, o
/// campo da pergunta (o texto inicial e se é obrigatório) e a caixa sem o ícone.
#[derive(Default)]
struct BoxExtras {
    icon: String,
    icon_color: Option<aylis_core::ColorRef>,
    input: Option<(String, bool)>,
    hide_icon: bool,
}

/// O campo da pergunta: o `Edit` e o OK que ele liga e desliga (o `required`). Não pinta nada.
struct DlgInput {
    base: ControlBase,
    edit: ComponentId,
    ok: Option<ComponentId>,
    required: bool,
}

impl Component for DlgInput {
    leaf_control!("DlgInput");
}

/// A caixa de mensagem (do [`message_dlg`] e do [`MessageDialog`]); `title` vazio: o do tipo.
fn message_box(
    ui: &mut Ui,
    title: &str,
    text: &str,
    kind: DlgKind,
    buttons: &[ModalResult],
    captions: &[&str],
    danger: bool,
    extras: BoxExtras,
    on_close: impl FnOnce(&mut Ui, ModalResult, Option<String>) + 'static,
) -> ComponentId {
    let title = if title.is_empty() {
        aylis_core::messages::t(match kind {
            DlgKind::Information => "Informação",
            DlgKind::Warning => "Aviso",
            DlgKind::Error => "Erro",
            DlgKind::Confirmation => "Confirmação",
        })
        .to_string()
    } else {
        title.to_string()
    };
    let form = ui.add_root(Form::new(title.clone(), 440.0, 200.0));
    let _ = ui.set_prop(form, "border_style", "single");
    if let Some(cb) = ui.control_mut(form) {
        cb.set_padding(BOX_PADDING);
    }
    // O rodapé pelo estilo `MessageDialog.footer` do tema, quando houver: `gap` é o espaço
    // entre o texto e os botões (14 sem o tema) e `padding`, o de dentro do rodapé (a altura é
    // a dos botões, 36, mais o de cima e o de baixo). O relatório do Tabernáculo, L15: o rodapé
    // tinha 50 px fixos (36 + 14), e o HTML do console, 44,7.
    let (footer_gap, footer_padding) = footer_metrics(ui.theme());
    let footer_height = FOOTER_HEIGHT + footer_padding.top + footer_padding.bottom;
    let footer = ui.add(Layout::default(), form);
    if let Some(cb) = ui.control_mut(footer) {
        cb.set_align(Align::Bottom).set_height(footer_height).set_margins([0.0, footer_gap, 0.0, 0.0]).set_padding(footer_padding);
    }
    let buttons: Vec<ModalResult> = if buttons.is_empty() { vec![ModalResult::Ok] } else { buttons.to_vec() };
    // O Esc: o Cancelar, o Não ou, sem eles, o único botão (o mesmo que fechar pelo X).
    let escape = if buttons.contains(&ModalResult::Cancel) {
        ModalResult::Cancel
    } else if buttons.contains(&ModalResult::No) {
        ModalResult::No
    } else {
        buttons[0]
    };
    // Os botões numa fileira à direita, na ordem da lista da esquerda para a direita: a ordem
    // dos filhos é a do Tab (com `align: right` direto no rodapé, a ordem dos filhos ficava ao
    // contrário da que se vê, e o Tab andava de trás para a frente).
    let row = ui.add(Layout::default(), footer);
    if let Some(cb) = ui.control_mut(row) {
        cb.set_align(Align::Right).set_width(buttons.len() as f32 * (BUTTON_WIDTH + BUTTON_GAP));
    }
    let mut button_captions = Vec::with_capacity(buttons.len());
    let mut ok_button = None;
    let mut focus_escape = None;
    for (index, result) in buttons.iter().enumerate() {
        // `i` conta do último para o primeiro: o primeiro da lista é o principal.
        let i = buttons.len() - 1 - index;
        let caption = captions
            .get(index)
            .filter(|c| !c.trim().is_empty())
            .map_or_else(|| aylis_core::messages::t(button_text(*result)).to_string(), |c| c.to_string());
        button_captions.push(caption.clone());
        let b = ui.add(Button::new(caption), row);
        if let Some(cb) = ui.control_mut(b) {
            cb.set_align(Align::Left).set_width(BUTTON_WIDTH).set_margins([BUTTON_GAP, 0.0, 0.0, 0.0]);
        }
        let _ = ui.set_prop(b, "modal_result", result.name());
        // O botão do Esc é o `cancel_button` do diálogo: sem ele, o Esc não fechava o `confirm`.
        if *result == escape {
            let _ = ui.set_prop(b, "cancel_button", true);
        }
        // Com o campo, o Enter nele confirma (o OK, ou o Sim, é o botão padrão).
        if extras.input.is_some() && matches!(result, ModalResult::Ok | ModalResult::Yes) && ok_button.is_none() {
            let _ = ui.set_prop(b, "default_button", true);
            ok_button = Some(b);
        }
        if i + 1 < buttons.len() {
            let _ = ui.set_prop(b, "style", "flat");
        } else {
            if danger {
                let _ = ui.set_prop(b, "style", "danger");
            }
            ui.set_focus(b);
        }
        // Na caixa perigosa (excluir, apagar), o foco começa no botão do Esc: o Enter sem
        // pensar não confirma.
        if danger && *result == escape && buttons.len() > 1 {
            focus_escape = Some(b);
        }
    }
    if let Some(b) = focus_escape {
        ui.set_focus(b);
    }
    // O Ctrl+C copia a caixa inteira, no formato do Windows (o ícone atende o atalho).
    let rule = "---------------------------";
    let copy = format!("{rule}\n{title}\n{rule}\n{text}\n{rule}\n{}\n{rule}\n", button_captions.join("   "));
    let icon = ui.add(DlgIcon { base: ControlBase::new(ICON_SIZE, ICON_SIZE), kind, copy, icon: extras.icon, color: extras.icon_color }, form);
    // Sem o ícone, a peça continua (ela atende o Ctrl+C), sem largura e sem pintar.
    let icon_width = if extras.hide_icon { 0.0 } else { ICON_SIZE + ICON_GAP };
    if let Some(cb) = ui.control_mut(icon) {
        cb.set_align(Align::Left);
        if extras.hide_icon {
            cb.set_width(0.0);
        } else {
            cb.set_margins([0.0, 0.0, ICON_GAP, 0.0]);
        }
    }
    // A pergunta: o campo embaixo do rótulo, ao lado do ícone, com o foco.
    let input = extras.input.map(|(value, required)| {
        let edit = ui.add(Edit::new(value), form);
        if let Some(cb) = ui.control_mut(edit) {
            cb.set_align(Align::Bottom).set_height(INPUT_HEIGHT).set_margins([0.0, INPUT_GAP, 0.0, 0.0]);
        }
        let marker = ui.add(DlgInput { base: ControlBase::new(0.0, 0.0), edit, ok: ok_button, required }, form);
        if let Some(cb) = ui.control_mut(marker) {
            cb.set_visible(false);
        }
        ui.on(edit, "on_change", move |ui, _, _| update_ok(ui, form));
        update_ok(ui, form);
        ui.set_focus(edit);
        edit
    });
    // A janela no tamanho do texto: a largura da linha mais comprida (até um máximo, depois
    // quebra) e a altura das linhas; passou da altura máxima, o texto rola.
    let label = ui.add(Label::new(text), form);
    let _ = ui.set_prop(label, "wrap", true);
    let _ = ui.set_prop(label, "v_align", "leading");
    let style = aylis_core::TextStyle { font: ui.font_of(label), wrap: true, ..Default::default() };
    let text_width = (ui.measure_text_wrapped(text, &style, TEXT_MAX_WIDTH).width.ceil() + 2.0).clamp(TEXT_MIN_WIDTH, TEXT_MAX_WIDTH);
    let text_height = ui.measure_text_wrapped(text, &style, text_width).height.ceil() + 2.0;
    let mut client_width = text_width;
    if text_height > TEXT_MAX_HEIGHT {
        let scroller = ui.add(ScrollBox::default(), form);
        let bar = ui.control(scroller).map_or(0.0, |cb| cb.padding().right);
        if let Some(cb) = ui.control_mut(scroller) {
            cb.set_align(Align::Client);
        }
        let _ = ui.set_parent(label, Some(scroller));
        if let Some(cb) = ui.control_mut(label) {
            cb.set_align(Align::Top).set_height(text_height);
        }
        client_width += bar;
    } else if let Some(cb) = ui.control_mut(label) {
        cb.set_align(Align::Client);
    }
    let buttons_width = buttons.len() as f32 * (BUTTON_WIDTH + BUTTON_GAP);
    let width = (BOX_PADDING * 2.0 + icon_width + client_width).max(BOX_PADDING * 2.0 + buttons_width);
    let input_height = if input.is_some() { INPUT_HEIGHT + INPUT_GAP } else { 0.0 };
    let icon_height = if extras.hide_icon { 0.0 } else { ICON_SIZE };
    let text_area = (text_height.min(TEXT_MAX_HEIGHT) + input_height).max(icon_height);
    let height = BOX_PADDING * 2.0 + text_area + footer_gap + footer_height;
    if let Some(cb) = ui.control_mut(form) {
        cb.set_width(width.ceil()).set_height(height.ceil());
    }
    let _ = ui.show_modal(form, move |ui, result| {
        let result = if result == ModalResult::None { escape } else { result };
        let value = input.and_then(|edit| ui.get_prop(edit, "text").ok()).and_then(|v| v.to_str().ok().map(str::to_string));
        ui.free(form);
        on_close(ui, result, value);
    });
    form
}

/// O espaço acima do rodapé da caixa de mensagem e o de dentro dele: o `gap` e o `padding`
/// do estilo `MessageDialog.footer` do tema, ou 14 e nada.
fn footer_metrics(theme: &aylis_core::Theme) -> (f32, aylis_core::Bounds) {
    if !theme.styles.contains_key("MessageDialog.footer") {
        return (FOOTER_GAP, aylis_core::Bounds::ZERO);
    }
    let look = theme.resolve(&["MessageDialog.footer"], "", aylis_core::ControlState::default());
    (look.gap.unwrap_or(FOOTER_GAP).max(0.0), look.padding)
}

/// Mensagem simples com OK.
pub fn show_message(ui: &mut Ui, text: &str) -> ComponentId {
    message_dlg(ui, text, DlgKind::Information, &[ModalResult::Ok], |_, _| {})
}

fn button_text(result: ModalResult) -> &'static str {
    match result {
        ModalResult::Ok => "OK",
        ModalResult::Cancel => "Cancelar",
        ModalResult::Yes => "Sim",
        ModalResult::No => "Não",
        ModalResult::Abort => "Abortar",
        ModalResult::Retry => "Repetir",
        ModalResult::Ignore => "Ignorar",
        ModalResult::Close => "Fechar",
        ModalResult::None => "",
    }
}

// As medidas da caixa de mensagem.
const BOX_PADDING: f32 = 18.0;
const ICON_SIZE: f32 = 36.0;
const ICON_GAP: f32 = 14.0;
const FOOTER_HEIGHT: f32 = 36.0;
const FOOTER_GAP: f32 = 14.0;
const BUTTON_WIDTH: f32 = 100.0;
const BUTTON_GAP: f32 = 8.0;
/// O campo da pergunta ([`prompt`]) e o espaço entre ele e o rótulo.
const INPUT_HEIGHT: f32 = 32.0;
const INPUT_GAP: f32 = 10.0;
const TEXT_MIN_WIDTH: f32 = 240.0;
const TEXT_MAX_WIDTH: f32 = 520.0;
/// Acima disto o texto rola (a caixa de pânico mostra a mensagem inteira).
const TEXT_MAX_HEIGHT: f32 = 360.0;

/// O ícone redondo da caixa de mensagem. Atende também o Ctrl+C da caixa (`copy`). `icon` e
/// `color` são os escolhidos pelo app ([`set_dialog_icon`]); vazios, os do tipo.
struct DlgIcon {
    base: ControlBase,
    kind: DlgKind,
    copy: String,
    icon: String,
    color: Option<aylis_core::ColorRef>,
}

impl Component for DlgIcon {
    leaf_control!("DlgIcon");

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let (token, on, glyph) = match self.kind {
            DlgKind::Information => ("primary", "on_primary", "i"),
            DlgKind::Warning => ("warning", "on_warning", "!"),
            DlgKind::Error => ("danger", "on_danger", ""),
            DlgKind::Confirmation => ("primary", "on_primary", "?"),
        };
        // O círculo ocupa o controle inteiro (sem sobra em volta).
        let side = ctx.rect.width.min(ctx.rect.height);
        let r = RectF::new(ctx.rect.x + (ctx.rect.width - side) / 2.0, ctx.rect.y + (ctx.rect.height - side) / 2.0, side, side);
        let fill = self.color.as_ref().map_or_else(|| ctx.theme.color(token), |c| ctx.theme.color_of(c));
        canvas.fill_ellipse(r, &Brush::Solid(fill));
        // A cor sobre o círculo; o tema sem ela usa a do texto sobre o primário. Com a cor do
        // app, o `on_` do token escolhido ou, numa cor solta, o texto claro ou escuro do tema
        // pelo brilho dela.
        let color = match &self.color {
            None => ctx.theme.colors.get(on).copied().unwrap_or_else(|| ctx.theme.color("on_primary")),
            Some(aylis_core::ColorRef::Token(t)) if ctx.theme.colors.contains_key(&format!("on_{t}")) => ctx.theme.color(&format!("on_{t}")),
            Some(_) => readable_on(ctx, fill),
        };
        if !self.icon.is_empty() {
            let inner = side * 0.56;
            ctx.draw_icon(canvas, &self.icon, RectF::new(r.x + (side - inner) / 2.0, r.y + (side - inner) / 2.0, inner, inner), color);
            return;
        }
        if glyph.is_empty() {
            // O X em dois traços, no centro exato do círculo (o "✕" da fonte fica fora do
            // centro, e cada fonte num lugar).
            let (c, arm) = (r.center(), side * 0.2);
            let stroke = Stroke { cap: LineCap::Round, ..Stroke::new(color, (side * 0.09).max(2.0)) };
            canvas.draw_line(PointF::new(c.x - arm, c.y - arm), PointF::new(c.x + arm, c.y + arm), &stroke);
            canvas.draw_line(PointF::new(c.x - arm, c.y + arm), PointF::new(c.x + arm, c.y - arm), &stroke);
            return;
        }
        let mut text = ctx.text_style();
        text.h_align = TextAlign::Center;
        text.v_align = TextAlign::Center;
        text.color = color;
        text.font.size = (side * 0.56).round();
        text.font.weight = aylis_core::FontWeight::Bold;
        canvas.draw_text(glyph, r, &text);
    }

    fn shortcut(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        let ctrl = event.modifiers.ctrl || event.modifiers.meta;
        if ctrl && !event.modifiers.alt && matches!(event.key, Key::Char('c' | 'C')) {
            aylis_core::clipboard::set_text(ctx.ui, &self.copy);
            ctx.set_handled();
        }
    }
}

/// A cor do tema que se lê sobre `fill`: o `on_primary` sobre uma cor escura, o `text` (do
/// tema claro) sobre uma clara.
fn readable_on(ctx: &PaintCtx<'_>, fill: Color) -> Color {
    let luminance = (0.299 * fill.r as f32 + 0.587 * fill.g as f32 + 0.114 * fill.b as f32) / 255.0;
    let (light, dark) = (ctx.theme.color("on_primary"), ctx.theme.color("text"));
    let lum = |c: Color| (0.299 * c.r as f32 + 0.587 * c.g as f32 + 0.114 * c.b as f32) / 255.0;
    // As duas candidatas, a que mais se afasta do fundo.
    if (lum(light) - luminance).abs() >= (lum(dark) - luminance).abs() { light } else { dark }
}

// ---------------------------------------------------------------------------
// Toast

/// Aviso rápido no rodapé da tela, que some sozinho (como o toast do Android). Funciona
/// em qualquer plataforma; não rouba o foco.
pub fn toast(ui: &mut Ui, text: &str) {
    let Some(form) = ui.open_forms().last().copied().or_else(|| ui.roots().first().copied()) else { return };
    let size = ui.bounds(form).map_or((360.0, 640.0), |b| (b.width, b.height));
    let width = (text.chars().count() as f32 * 8.0 + 48.0).clamp(160.0, (size.0 - 32.0).max(160.0));
    // O texto longo quebra em linhas (até a altura caber no form), em vez de cortar.
    let font = ui.theme().resolve(&["Toast"], "", aylis_core::ControlState::default()).font;
    let mut style = aylis_core::TextStyle { font, wrap: true, ..Default::default() };
    style.h_align = TextAlign::Center;
    let text_height = ui.measure_text_wrapped(text, &style, width - TOAST_PAD * 2.0).height;
    let height = (text_height + TOAST_PAD * 2.0).clamp(TOAST_HEIGHT, (size.1 / 2.0).max(TOAST_HEIGHT));
    // Os avisos que ainda estão na tela ficam embaixo: o novo sobe acima deles.
    let shown: Vec<ComponentId> = ui.children(form).iter().copied().filter(|&c| ui.get::<Toast>(c).is_some()).collect();
    let above: f32 = shown.into_iter().filter_map(|c| ui.bounds(c)).map(|b| b.height + TOAST_GAP).sum();
    let mut base = ControlBase::new(width, height);
    base.set_rect((size.0 - width) / 2.0, (size.1 - height - 32.0 - above).max(0.0), width, height).set_hit_test(false);
    ui.add(Toast { base, text: text.to_string() }, form);
}

/// A altura mínima do aviso, o espaço de dentro e o vão entre dois avisos na tela.
const TOAST_HEIGHT: f32 = 44.0;
const TOAST_PAD: f32 = 12.0;
const TOAST_GAP: f32 = 8.0;

struct Toast {
    base: ControlBase,
    text: String,
}

impl Component for Toast {
    fn timed(&self) -> Option<&dyn aylis_core::Timed> {
        Some(self)
    }

    fn timed_mut(&mut self) -> Option<&mut dyn aylis_core::Timed> {
        Some(self)
    }

    leaf_control!("Toast");

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        // As cores do tema, invertidas (o fundo na cor do texto e o texto na da superfície),
        // como o toast do sistema: lê-se no tema claro e no escuro.
        let radius = (r.height / 2.0).min(TOAST_HEIGHT / 2.0);
        canvas.fill_rect(r.offset(0.0, 2.0), radius, &Brush::Solid(ctx.theme.color("text").with_opacity(0.18)));
        canvas.fill_rect(r, radius, &Brush::Solid(ctx.theme.color("text").with_opacity(0.94)));
        let mut text = ctx.text_style();
        text.h_align = TextAlign::Center;
        text.v_align = TextAlign::Center;
        text.wrap = true;
        text.color = ctx.theme.color("surface");
        canvas.draw_text(&self.text, r.inflate(-TOAST_PAD), &text);
    }
}

impl aylis_core::Timed for Toast {
    fn timer_interval(&self) -> Option<f64> {
        Some(2.5)
    }

    fn timer(&mut self, ctx: &mut EventCtx<'_>) {
        let id = ctx.id;
        ctx.ui.poster().post(move |ui| {
            ui.free(id);
        });
    }
}

// ---------------------------------------------------------------------------
// Notification

/// Notificação do sistema (o toast do Windows, que fica na central de notificações). Não
/// visual: `Notification::show(ui, id)` mostra. Onde o sistema não oferece (navegador),
/// vira um aviso dentro do app ([`toast`]).
///
/// No Android: canal, prioridade, botões (`on_action`), toque (`on_click`), progresso,
/// fixa, imagem grande e até um form inteiro desenhado como imagem (`form`).
///
/// Os métodos: `show()` mostra e devolve o id (o `notification_id`; com ele em 0, um novo a
/// cada vez), `cancel(id)` tira uma da lista e `cancel_all()` tira todas as do app. O
/// `on_click` e o `on_action` recebem o [`NotificationEvent`]: o id, a `tag`, o botão e os
/// campos (`inputs`) preenchidos. No Windows, um botão com `background` não abre o app: o toque
/// chega ao app aberto, ou abre o app sem janela pelo ativador do toast (o `on_notification` do
/// `ApplicationEvents` decide se a janela abre). O resto degrada: no navegador, um aviso dentro
/// do app, sem campos.
pub struct Notification {
    /// O título da notificação.
    pub title: String,
    /// O texto da notificação, embaixo do título.
    pub text: String,
    /// Imagem (PNG) ao lado do texto, opcional: arquivo ou asset do projeto.
    pub image: String,
    /// Um form inteiro desenhado como a imagem grande da notificação (o nome dele; criado
    /// se preciso), no tamanho `form_width` x `form_height`.
    pub form: String,
    /// A largura com que o `form` é desenhado na imagem, em pontos.
    pub form_width: f32,
    /// A altura com que o `form` é desenhado na imagem, em pontos.
    pub form_height: f32,
    /// O nome do app na notificação (vazio: o título do form principal).
    pub app_name: String,
    /// O identificador do app no sistema (`empresa.app`; vazio: derivado do nome).
    pub app_id: String,
    /// Mostrar de novo com o mesmo número atualiza a notificação em vez de criar outra.
    pub notification_id: u32,
    /// Canal do Android (o usuário configura som e destaque por canal).
    pub channel: String,
    /// O nome do canal que o usuário vê nas configurações do Android.
    pub channel_name: String,
    /// `low` (silenciosa, só na lista), `default` ou `high` (aparece por cima do app, com som).
    pub priority: NotificationPriority,
    /// Botões, em JSON (o registro [`NOTIFICATION_ACTION`]):
    /// `[{"id": "responder", "text": "Responder"}]`; o toque chega em `on_action` com o `id`.
    pub actions: String,
    /// Fixa (o usuário não descarta), como um download em andamento.
    pub ongoing: bool,
    /// Barra de progresso de 0 a 1; negativo: sem barra.
    pub progress: f32,
    /// Android: abre o app por cima de tudo, até da tela de bloqueio (ligações, alarmes).
    pub full_screen: bool,
    /// Um texto do app que volta no `on_click` e no `on_action` (qual pedido, qual conversa).
    pub tag: String,
    /// Os campos de texto, em JSON (o registro [`NOTIFICATION_INPUT`]):
    /// `[{"id": "resposta", "hint": "Escreva a resposta"}]`. No Windows, o `<input>` do toast;
    /// o valor volta no `inputs` do evento. Nas outras plataformas, sem campos.
    pub inputs: String,
}

impl Default for Notification {
    fn default() -> Self {
        Self {
            title: String::new(),
            text: String::new(),
            image: String::new(),
            form: String::new(),
            form_width: 360.0,
            form_height: 180.0,
            app_name: String::new(),
            app_id: String::new(),
            notification_id: 1,
            channel: "geral".into(),
            channel_name: "Geral".into(),
            priority: NotificationPriority::Default,
            actions: String::new(),
            ongoing: false,
            progress: -1.0,
            full_screen: false,
            tag: String::new(),
            inputs: String::new(),
        }
    }
}

/// Um botão da `Notification`: o identificador (o que chega no `on_action`), o texto (vazio:
/// o identificador), o campo ao lado dele (`input`, o id de um dos `inputs`) e se não abre o
/// app (`background`, no Windows).
pub const NOTIFICATION_ACTION: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "NotificationAction",
    fields: &[("id", aylis_core::PropKind::String), ("text", aylis_core::PropKind::String), ("input", aylis_core::PropKind::String), ("background", aylis_core::PropKind::Bool)],
};

/// Um botão no JSON do `actions` (o [`NOTIFICATION_ACTION`]).
#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct NotificationActionRecord {
    id: String,
    text: String,
    input: String,
    background: bool,
}

/// Um campo de texto da `Notification`: o id (o que volta no `inputs` do evento) e a dica.
pub const NOTIFICATION_INPUT: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "NotificationInput",
    fields: &[("id", aylis_core::PropKind::String), ("hint", aylis_core::PropKind::String)],
};

/// Um campo no JSON do `inputs` (o [`NOTIFICATION_INPUT`]).
#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct NotificationInputRecord {
    id: String,
    hint: String,
}

/// O valor de um campo no [`NotificationEvent`].
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct NotificationInputValue {
    pub id: String,
    pub value: String,
}

/// O registro do [`NotificationInputValue`].
pub const NOTIFICATION_INPUT_VALUE: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "NotificationInputValue",
    fields: &[("id", aylis_core::PropKind::String), ("value", aylis_core::PropKind::String)],
};

/// O toque numa notificação (o `on_click` e o `on_action` da `Notification`, o
/// `on_notification` do `ApplicationEvents`): qual notificação (`id`, o que o `show` devolveu, e
/// a `tag` do app), o botão (`action`; vazio no corpo), o caminho do componente que mostrou e
/// os campos preenchidos.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct NotificationEvent {
    pub id: i64,
    pub tag: String,
    pub action: String,
    pub component: String,
    pub inputs: Vec<NotificationInputValue>,
}

impl NotificationEvent {
    /// O valor do campo `id` (vazio se não veio).
    pub fn input(&self, id: &str) -> &str {
        self.inputs.iter().find(|i| i.id == id).map_or("", |i| i.value.as_str())
    }
}

/// O registro do [`NotificationEvent`] no acesso tipado.
pub const NOTIFICATION_EVENT: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "NotificationEvent",
    fields: &[
        ("id", aylis_core::PropKind::Int),
        ("tag", aylis_core::PropKind::String),
        ("action", aylis_core::PropKind::String),
        ("component", aylis_core::PropKind::String),
        ("inputs", aylis_core::PropKind::RecordList(&NOTIFICATION_INPUT_VALUE)),
    ],
};

impl aylis_core::EventValue for NotificationEvent {
    const ARG: aylis_core::EventArg = aylis_core::EventArg::Value(aylis_core::PropKind::Record(&NOTIFICATION_EVENT));
    fn from_args(args: &EventArgs) -> Option<Self> {
        crate::records::from_event(args)
    }
}

/// O próximo id das notificações com `notification_id` 0 (um novo a cada `show`).
static NEXT_NOTIFICATION: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x4000_0000);

impl Notification {
    /// O nome do app nas notificações: o `app_name`, ou o título do form principal.
    fn app_name(ui: &Ui, explicit: &str) -> String {
        if !explicit.is_empty() {
            return explicit.to_string();
        }
        let main_caption = ui.main_form().and_then(|f| match ui.get_prop(f, "caption") {
            Ok(aylis_core::PropValue::String(c)) => Some(c),
            _ => None,
        });
        main_caption.unwrap_or_else(|| "aylis".into())
    }

    /// O identificador do app desta notificação no sistema (o `app_id`; vazio, o AppUserModelID
    /// do projeto ou o derivado do nome): o que o ativador do toast registra.
    pub fn effective_app_id(ui: &Ui, id: ComponentId) -> Option<String> {
        let n = ui.get::<Notification>(id)?;
        Some(aylis_core::platform::notification_app_id(&n.app_id, &Self::app_name(ui, &n.app_name)))
    }

    /// Mostra a notificação e devolve o id dela (o `notification_id`; com ele em 0, um novo a
    /// cada vez): o mesmo que volta no `on_click`/`on_action` e que o `cancel` tira.
    pub fn show(ui: &mut Ui, id: ComponentId) -> Result<u32, String> {
        let Some(n) = ui.get::<Notification>(id) else { return Err("não é uma Notification".into()) };
        let prepared = n.prepare(ui, id);
        Self::send(ui, prepared)
    }

    /// A mensagem para a plataforma, com o form e a imagem que o `send` ainda lê.
    fn prepare(&self, ui: &Ui, id: ComponentId) -> (aylis_core::platform::SystemNotification, String, (f32, f32), String) {
        let n = self;
        let app_name = Self::app_name(ui, &n.app_name);
        let app_id = aylis_core::platform::notification_app_id(&n.app_id, &app_name);
        let records = crate::records::parse_list::<NotificationActionRecord>(&n.actions);
        let records: Vec<NotificationActionRecord> = records.into_iter().filter(|a| !a.id.trim().is_empty()).collect();
        let actions = records
            .iter()
            .map(|a| {
                let text = if a.text.trim().is_empty() { a.id.trim().to_string() } else { a.text.trim().to_string() };
                (a.id.trim().to_string(), text)
            })
            .collect();
        let action_inputs = records.iter().filter(|a| !a.input.trim().is_empty()).map(|a| (a.id.trim().to_string(), a.input.trim().to_string())).collect();
        let background_actions = records.iter().filter(|a| a.background).map(|a| a.id.trim().to_string()).collect();
        let inputs = crate::records::parse_list::<NotificationInputRecord>(&n.inputs)
            .into_iter()
            .filter(|i| !i.id.trim().is_empty())
            .map(|i| aylis_core::platform::NotificationInput { id: i.id.trim().to_string(), hint: i.hint })
            .collect();
        let shown_id = if n.notification_id == 0 { NEXT_NOTIFICATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed) } else { n.notification_id };
        let tag = n.tag.clone();
        let message = aylis_core::platform::SystemNotification {
            app_id,
            app_name,
            title: n.title.clone(),
            body: n.text.clone(),
            image: n.image.clone(),
            id: shown_id,
            channel: n.channel.clone(),
            channel_name: n.channel_name.clone(),
            priority: n.priority,
            actions,
            ongoing: n.ongoing,
            progress: (n.progress >= 0.0).then(|| n.progress.min(1.0)),
            full_screen: n.full_screen,
            component: Some(id),
            component_path: ui.path_of(id),
            tag,
            inputs,
            action_inputs,
            background_actions,
            ..Default::default()
        };
        (message, n.form.clone(), (n.form_width, n.form_height), n.image.clone())
    }

    /// Mostra a mensagem preparada e devolve o id dela.
    fn send(ui: &mut Ui, prepared: (aylis_core::platform::SystemNotification, String, (f32, f32), String)) -> Result<u32, String> {
        let (mut message, form, form_size, image) = prepared;
        let shown_id = message.id;
        // A imagem: um form desenhado, ou o arquivo/asset (no celular, os assets vêm de
        // dentro do app, sem arquivo).
        if !form.is_empty() {
            let f = ui.create_form(&form).map_err(|e| e.to_string())?;
            message.image_png = ui.render_png(f, form_size.0, form_size.1, 2.0).unwrap_or_default();
            message.big_image = true;
        } else if !image.is_empty() && !std::path::Path::new(&image).is_file() {
            message.image_png = ui.services().resources.as_ref().and_then(|r| r.read(&image)).unwrap_or_default();
        }
        match ui.services_mut().notifications.as_mut() {
            Some(service) => service.notify(&message)?,
            None => {
                let text = if message.body.is_empty() { message.title.clone() } else { format!("{}: {}", message.title, message.body) };
                toast(ui, &text);
            }
        }
        Ok(shown_id)
    }
}

impl Notification {
    /// Tira a notificação do componente (o `notification_id`) da lista do sistema.
    pub fn cancel(ui: &mut Ui, id: ComponentId) -> Result<(), String> {
        let n = ui.get::<Notification>(id).ok_or("não é uma Notification")?.notification_id;
        Self::cancel_id(ui, n)
    }

    /// Tira a notificação `shown` (o id que o `show` devolveu) da lista do sistema.
    pub fn cancel_id(ui: &mut Ui, shown: u32) -> Result<(), String> {
        match ui.services_mut().notifications.as_mut() {
            Some(service) => service.cancel(shown),
            None => Ok(()),
        }
    }

    /// Tira todas as notificações do app da lista do sistema.
    pub fn cancel_all(ui: &mut Ui) -> Result<(), String> {
        match ui.services_mut().notifications.as_mut() {
            Some(service) => service.cancel_all(),
            None => Ok(()),
        }
    }
}

impl Component for Notification {
    fn class_name(&self) -> &'static str {
        "Notification"
    }

    properties! {
        title: String => "Behavior",
        text: String => "Behavior",
        image: String => "Appearance",
        form: String as FormName => "Appearance",
        form_width: f32 => "Appearance",
        form_height: f32 => "Appearance",
        app_name: String => "Behavior",
        app_id: String => "Behavior",
        notification_id: u32 => "Behavior",
        channel: String => "Behavior",
        channel_name: String => "Behavior",
        priority: NotificationPriority => "Behavior",
        actions: String as RecordList(&NOTIFICATION_ACTION) => "Behavior",
        ongoing: bool => "Behavior",
        progress: f32 => "Behavior",
        full_screen: bool => "Behavior",
        tag: String => "Behavior",
        inputs: String as RecordList(&NOTIFICATION_INPUT) => "Behavior";
        events: on_click: NotificationEvent, on_action: NotificationEvent
    }

    fn methods(&self) -> &'static [aylis_core::MethodInfo] {
        use aylis_core::{MethodInfo, PropKind};
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("show", &[], Some(PropKind::Int)),
            MethodInfo::new("cancel", &[PropKind::Int], None).params(&["id"]),
            MethodInfo::new("cancel_all", &[], None),
        ];
        METHODS
    }

    /// `show()` devolve o id; `cancel(id)` (0: o `notification_id` deste) e `cancel_all()`.
    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[aylis_core::PropValue]) -> Result<aylis_core::PropValue, String> {
        use aylis_core::PropValue;
        match method {
            // O componente está fora do `Ui` durante o método: a mensagem sai dele mesmo.
            "show" => {
                let prepared = self.prepare(ctx.ui, ctx.id);
                Ok(PropValue::Int(i64::from(Notification::send(ctx.ui, prepared)?)))
            }
            "cancel" => {
                let shown = args.first().and_then(|v| v.to_i64().ok()).unwrap_or(0);
                let shown = if shown <= 0 { self.notification_id } else { u32::try_from(shown).map_err(|_| "cancel: id fora do intervalo")? };
                Notification::cancel_id(ctx.ui, shown)?;
                Ok(PropValue::Null)
            }
            "cancel_all" => {
                Notification::cancel_all(ctx.ui)?;
                Ok(PropValue::Null)
            }
            _ => Err(format!("Notification não tem o método '{method}'")),
        }
    }
}
