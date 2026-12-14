//! Os sensores do aparelho (categoria "Device", não visuais): [`Location`], [`Battery`],
//! [`Network`], [`MotionSensor`], [`Compass`], [`ProximitySensor`], [`LightSensor`] e
//! [`Vibration`]; e o controle de jogo, [`Gamepad`]. Quem mede é a plataforma (`Services::sensors`); o componente lê a última
//! medida no seu timer (`interval`, em segundos) e dispara `on_change` quando ela muda.
//! `available` é falso onde o aparelho não tem o sensor (os valores ficam em zero).
//!
//! | Plataforma | O que tem |
//! |---|---|
//! | Android | todos (a localização com a permissão `location`) |
//! | Windows | bateria, rede e localização (a do Windows, com a permissão dele) |
//! | Linux | bateria e rede (`/sys`) |
//! | macOS, iOS, navegador | ainda não (`available` falso) |

use aylis_core::platform::Sensor;
use aylis_core::prop::PropKind;
use aylis_core::{Component, EventArgs, EventCtx, MethodInfo, PropValue, Ui, properties};

/// Lê o sensor; guarda e devolve `true` se mudou. A mudança de `available` também conta: é
/// como o app fica sabendo que a permissão foi negada ou que o sensor sumiu.
fn poll(ui: &mut Ui, sensor: Sensor, last: &mut Vec<f64>, available: &mut bool) -> bool {
    let Some(service) = ui.services_mut().sensors.as_mut() else {
        let changed = *available;
        *available = false;
        return changed;
    };
    let was = std::mem::replace(available, service.available(sensor));
    let availability_changed = was != *available;
    let Some(now) = service.read(sensor) else { return availability_changed };
    let changed = now.len() != last.len() || now.iter().zip(last.iter()).any(|(a, b)| (a - b).abs() > 1e-9);
    if changed {
        *last = now;
    }
    changed || availability_changed
}

fn set_active(ui: &mut Ui, sensor: Sensor, on: bool) {
    if let Some(service) = ui.services_mut().sensors.as_mut() {
        service.set_active(sensor, on);
    }
}

/// O timer e o ligar/desligar, iguais em todos os sensores. `$always`: mede sem precisar de
/// `active` (bateria e rede).
macro_rules! sensor_common {
    ($sensor:expr, $always:expr) => {
        fn timed(&self) -> Option<&dyn aylis_core::Timed> {
            Some(self)
        }

        fn timed_mut(&mut self) -> Option<&mut dyn aylis_core::Timed> {
            Some(self)
        }

        fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
            if name == "active" && !self.active && self.started {
                self.started = false;
                set_active(ctx.ui, $sensor, false);
            }
        }
    };
}

/// O relógio de cada sensor (o `Timed` dele): mede no intervalo e avisa o que mudou.
macro_rules! sensor_timed {
    ($ty:ty, $sensor:expr, $always:expr) => {
        impl aylis_core::Timed for $ty {
            fn timer_interval(&self) -> Option<f64> {
                ($always || self.active).then_some(f64::from(self.interval.max(0.05)))
            }

            fn timer(&mut self, ctx: &mut EventCtx<'_>) {
                if ctx.ui.design_mode() {
                    return;
                }
                if !self.started {
                    self.started = true;
                    set_active(ctx.ui, $sensor, true);
                }
                if poll(ctx.ui, $sensor, &mut self.values, &mut self.available) {
                    ctx.fire("on_change", EventArgs::None);
                }
            }
        }
    };
}

fn at(values: &[f64], i: usize) -> f64 {
    values.get(i).copied().unwrap_or(0.0)
}

/// A localização (GPS, rede): latitude, longitude, precisão (m), altitude e velocidade (m/s).
/// Liga com `active`; a primeira vez pede a permissão (no Android, declare `location` no
/// `Permissions` ou ela é declarada pela publicação ao achar este componente).
pub struct Location {
    /// Mede a localização (a primeira vez pede a permissão); desligado, para.
    pub active: bool,
    /// De quanto em quanto tempo mede, em segundos.
    pub interval: f32,
    values: Vec<f64>,
    available: bool,
    started: bool,
}

impl Default for Location {
    fn default() -> Self {
        Self { active: false, interval: 1.0, values: Vec::new(), available: false, started: false }
    }
}

impl Location {
    pub fn latitude(&self) -> f64 {
        at(&self.values, 0)
    }
    pub fn longitude(&self) -> f64 {
        at(&self.values, 1)
    }
    pub fn accuracy(&self) -> f64 {
        at(&self.values, 2)
    }
    pub fn altitude(&self) -> f64 {
        at(&self.values, 3)
    }
    pub fn speed(&self) -> f64 {
        at(&self.values, 4)
    }
    pub fn available(&self) -> bool {
        self.available
    }
    fn set_f(&mut self, _: f64) {}
    fn set_b(&mut self, _: bool) {}
}

impl Component for Location {
    fn class_name(&self) -> &'static str {
        "Location"
    }

    properties! {
        active: bool => "Behavior",
        interval: f32 => "Behavior";
        events: on_change: ();
        computed: latitude: f64 => latitude / set_f, longitude: f64 => longitude / set_f, accuracy: f64 => accuracy / set_f,
            altitude: f64 => altitude / set_f, speed: f64 => speed / set_f, available: bool => available / set_b
    }

    sensor_common!(Sensor::Location, false);
}

sensor_timed!(Location, Sensor::Location, false);

/// A bateria: `level` (0 a 100) e `charging`. Sempre medindo (a cada `interval`, 5 s).
pub struct Battery {
    /// De quanto em quanto tempo lê a bateria, em segundos.
    pub interval: f32,
    values: Vec<f64>,
    available: bool,
    started: bool,
    active: bool,
}

impl Default for Battery {
    fn default() -> Self {
        Self { interval: 5.0, values: Vec::new(), available: false, started: false, active: true }
    }
}

impl Battery {
    pub fn level(&self) -> f64 {
        (at(&self.values, 0) * 100.0).round()
    }
    pub fn charging(&self) -> bool {
        at(&self.values, 1) > 0.5
    }
    pub fn available(&self) -> bool {
        self.available
    }
    fn set_f(&mut self, _: f64) {}
    fn set_b(&mut self, _: bool) {}
}

impl Component for Battery {
    fn class_name(&self) -> &'static str {
        "Battery"
    }

    properties! {
        interval: f32 => "Behavior";
        events: on_change: ();
        computed: level: f64 => level / set_f, charging: bool => charging / set_b, available: bool => available / set_b
    }

    sensor_common!(Sensor::Battery, true);
}

sensor_timed!(Battery, Sensor::Battery, true);

/// A rede: `connected`, `kind` (`wifi`, `cellular`, `ethernet`, `other` ou `none`) e `state`
/// (`none`, `local`: sem internet, `internet`). Onde o sistema avisa as mudanças (no Windows),
/// lê uma vez e depois só quando ele avisa, sem conferir de tempos em tempos; nos outros, confere
/// a cada `interval`.
pub struct Network {
    /// De quanto em quanto tempo confere a rede, em segundos (onde o sistema não avisa).
    pub interval: f32,
    values: Vec<f64>,
    available: bool,
    started: bool,
    active: bool,
    /// O estado avisado pelo sistema (e que o timer não precisa mais conferir).
    notified: Option<aylis_core::NetworkState>,
}

impl Default for Network {
    fn default() -> Self {
        Self { interval: 2.0, values: Vec::new(), available: false, started: false, active: true, notified: None }
    }
}

impl Network {
    pub fn connected(&self) -> bool {
        at(&self.values, 0) > 0.5
    }
    /// `none`, `local` (rede sem internet) ou `internet`.
    pub fn state(&self) -> aylis_core::NetworkState {
        self.notified.unwrap_or(if self.connected() { aylis_core::NetworkState::Internet } else { aylis_core::NetworkState::None })
    }
    fn set_state(&mut self, _: aylis_core::NetworkState) {}
    pub fn kind(&self) -> aylis_core::NetworkKind {
        use aylis_core::NetworkKind;
        match at(&self.values, 1) as i64 {
            1 => NetworkKind::Wifi,
            2 => NetworkKind::Cellular,
            3 => NetworkKind::Ethernet,
            4 => NetworkKind::Other,
            _ => NetworkKind::None,
        }
    }
    fn set_kind(&mut self, _: aylis_core::NetworkKind) {}
    pub fn available(&self) -> bool {
        self.available
    }
    fn set_b(&mut self, _: bool) {}
}

impl Component for Network {
    fn class_name(&self) -> &'static str {
        "Network"
    }

    properties! {
        interval: f32 => "Behavior";
        events: on_change: ();
        computed: connected: bool => connected / set_b, kind: aylis_core::NetworkKind => kind / set_kind, state: aylis_core::NetworkState => state / set_state, available: bool => available / set_b
    }

    sensor_common!(Sensor::Network, true);

    /// A rede mudou (o aviso do sistema): relê o tipo e avisa.
    fn message(&mut self, ctx: &mut EventCtx<'_>, message: &dyn std::any::Any) {
        let Some(aylis_core::system_state::NetworkChanged(state)) = message.downcast_ref() else { return };
        self.notified = Some(*state);
        poll(ctx.ui, Sensor::Network, &mut self.values, &mut self.available);
        ctx.fire("on_change", EventArgs::None);
    }
}

impl aylis_core::Timed for Network {
    /// Confere a cada `interval` só onde o sistema não avisa; onde avisa, a primeira leitura
    /// basta.
    fn timer_interval(&self) -> Option<f64> {
        self.notified.is_none().then_some(f64::from(self.interval.max(0.05)))
    }

    fn timer(&mut self, ctx: &mut EventCtx<'_>) {
        if ctx.ui.design_mode() {
            return;
        }
        if !self.started {
            self.started = true;
            set_active(ctx.ui, Sensor::Network, true);
        }
        if ctx.ui.network_notified() {
            self.notified = Some(ctx.ui.network_state());
        }
        if poll(ctx.ui, Sensor::Network, &mut self.values, &mut self.available) {
            ctx.fire("on_change", EventArgs::None);
        }
    }
}

/// O acelerômetro (com a gravidade), em m/s²: `x`, `y` e `z`.
pub struct MotionSensor {
    /// Lê o acelerômetro; desligado, para.
    pub active: bool,
    /// De quanto em quanto tempo lê, em segundos.
    pub interval: f32,
    values: Vec<f64>,
    available: bool,
    started: bool,
}

impl Default for MotionSensor {
    fn default() -> Self {
        Self { active: false, interval: 0.1, values: Vec::new(), available: false, started: false }
    }
}

impl MotionSensor {
    pub fn x(&self) -> f64 {
        at(&self.values, 0)
    }
    pub fn y(&self) -> f64 {
        at(&self.values, 1)
    }
    pub fn z(&self) -> f64 {
        at(&self.values, 2)
    }
    pub fn available(&self) -> bool {
        self.available
    }
    fn set_f(&mut self, _: f64) {}
    fn set_b(&mut self, _: bool) {}
}

impl Component for MotionSensor {
    fn class_name(&self) -> &'static str {
        "MotionSensor"
    }

    properties! {
        active: bool => "Behavior",
        interval: f32 => "Behavior";
        events: on_change: ();
        computed: x: f64 => x / set_f, y: f64 => y / set_f, z: f64 => z / set_f, available: bool => available / set_b
    }

    sensor_common!(Sensor::Motion, false);
}

sensor_timed!(MotionSensor, Sensor::Motion, false);

/// A bússola: `heading` em graus (0 = norte, 90 = leste).
pub struct Compass {
    /// Lê a bússola; desligado, para.
    pub active: bool,
    /// De quanto em quanto tempo lê, em segundos.
    pub interval: f32,
    values: Vec<f64>,
    available: bool,
    started: bool,
}

impl Default for Compass {
    fn default() -> Self {
        Self { active: false, interval: 0.2, values: Vec::new(), available: false, started: false }
    }
}

impl Compass {
    /// Sempre em 0..360 (a plataforma pode mandar 370 ou -10).
    pub fn heading(&self) -> f64 {
        let h = at(&self.values, 0).rem_euclid(360.0);
        if h.is_finite() { h } else { 0.0 }
    }
    pub fn available(&self) -> bool {
        self.available
    }
    fn set_f(&mut self, _: f64) {}
    fn set_b(&mut self, _: bool) {}
}

impl Component for Compass {
    fn class_name(&self) -> &'static str {
        "Compass"
    }

    properties! {
        active: bool => "Behavior",
        interval: f32 => "Behavior";
        events: on_change: ();
        computed: heading: f64 => heading / set_f, available: bool => available / set_b
    }

    sensor_common!(Sensor::Compass, false);
}

sensor_timed!(Compass, Sensor::Compass, false);

/// O sensor de proximidade (o rosto encostado no telefone): `near` e `distance` (cm).
pub struct ProximitySensor {
    /// Lê o sensor de proximidade; desligado, para.
    pub active: bool,
    /// De quanto em quanto tempo lê, em segundos.
    pub interval: f32,
    values: Vec<f64>,
    available: bool,
    started: bool,
}

impl Default for ProximitySensor {
    fn default() -> Self {
        Self { active: false, interval: 0.2, values: Vec::new(), available: false, started: false }
    }
}

impl ProximitySensor {
    pub fn near(&self) -> bool {
        at(&self.values, 1) > 0.5
    }
    pub fn distance(&self) -> f64 {
        at(&self.values, 0)
    }
    pub fn available(&self) -> bool {
        self.available
    }
    fn set_f(&mut self, _: f64) {}
    fn set_b(&mut self, _: bool) {}
}

impl Component for ProximitySensor {
    fn class_name(&self) -> &'static str {
        "ProximitySensor"
    }

    properties! {
        active: bool => "Behavior",
        interval: f32 => "Behavior";
        events: on_change: ();
        computed: near: bool => near / set_b, distance: f64 => distance / set_f, available: bool => available / set_b
    }

    sensor_common!(Sensor::Proximity, false);
}

sensor_timed!(ProximitySensor, Sensor::Proximity, false);

/// O sensor de luz ambiente: `lux`.
pub struct LightSensor {
    /// Lê a luz ambiente; desligado, para.
    pub active: bool,
    /// De quanto em quanto tempo lê, em segundos.
    pub interval: f32,
    values: Vec<f64>,
    available: bool,
    started: bool,
}

impl Default for LightSensor {
    fn default() -> Self {
        Self { active: false, interval: 0.5, values: Vec::new(), available: false, started: false }
    }
}

impl LightSensor {
    pub fn lux(&self) -> f64 {
        at(&self.values, 0)
    }
    pub fn available(&self) -> bool {
        self.available
    }
    fn set_f(&mut self, _: f64) {}
    fn set_b(&mut self, _: bool) {}
}

impl Component for LightSensor {
    fn class_name(&self) -> &'static str {
        "LightSensor"
    }

    properties! {
        active: bool => "Behavior",
        interval: f32 => "Behavior";
        events: on_change: ();
        computed: lux: f64 => lux / set_f, available: bool => available / set_b
    }

    sensor_common!(Sensor::Light, false);
}

sensor_timed!(LightSensor, Sensor::Light, false);

/// Vibra o aparelho: `vibrate(ms)` (no Android, a publicação declara a permissão `VIBRATE`).
#[derive(Default)]
pub struct Vibration;

impl Vibration {
    /// Vibra por `ms` milissegundos; `false` onde não há vibração.
    pub fn vibrate(ui: &mut Ui, ms: u32) -> bool {
        ui.services_mut().sensors.as_mut().is_some_and(|s| s.vibrate(ms))
    }
}

// Sem propriedades, só o método: o `get_prop` gerado não tem casos.
#[allow(unreachable_code)]
impl Component for Vibration {
    fn class_name(&self) -> &'static str {
        "Vibration"
    }

    properties! {
        ;
        events: on_error: String
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const METHODS: &[MethodInfo] = &[MethodInfo::new("vibrate", &[PropKind::Int], Some(PropKind::Bool)).params(&["ms"])];
        METHODS
    }

    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        match method {
            "vibrate" => {
                let ms = match args.first() {
                    None | Some(PropValue::Null) => 200,
                    Some(v) => v.to_i64().map_err(|_| aylis_core::messages::tf("vibrate: a duração tem de ser um número de milissegundos (veio {0})", &[&format!("{v:?}")]))?,
                }
                .clamp(1, 10_000) as u32;
                let done = Vibration::vibrate(ctx.ui, ms);
                if !done {
                    ctx.fire("on_error", EventArgs::Text(aylis_core::messages::t("este aparelho não vibra")));
                }
                Ok(PropValue::Bool(done))
            }
            _ => Err(format!("Vibration não tem o método '{method}'")),
        }
    }
}

/// O serviço em segundo plano: a lógica sem tela do projeto (`src/background.rs`, com
/// `pub fn run(service: aylis::background::Service)`) roda numa thread que continua com a tela
/// fechada; no Android, num serviço em primeiro plano com a notificação fixa (`title`,
/// `text`) do tipo `kind` (o que o Android 14+ exige: `dataSync`, `location`,
/// `mediaPlayback`, `connectedDevice`...). Com `keep_alive`, o sistema reinicia o serviço (e no
/// boot) e o app pede para sair da otimização de bateria; alguns fabricantes têm listas
/// próprias (veja `docs/segundo-plano.md`). `send` manda texto à lógica; o que ela manda chega
/// em `on_message` (guardado enquanto a tela estava fechada). No iOS não há serviço assim: a
/// lógica roda com o app aberto.
pub struct BackgroundService {
    /// Liga o serviço e a lógica do projeto; desligado, para os dois.
    pub active: bool,
    /// O título da notificação fixa do serviço; vazio: "Rodando em segundo plano".
    pub title: String,
    /// O texto da notificação fixa do serviço.
    pub text: String,
    /// O tipo do serviço no Android 14+ (`dataSync`, `location`, `mediaPlayback`,
    /// `connectedDevice`...).
    pub kind: String,
    /// O sistema reinicia o serviço (e no boot) e o app pede para sair da otimização de bateria.
    pub keep_alive: bool,
    started: bool,
}

impl Default for BackgroundService {
    fn default() -> Self {
        Self { active: false, title: String::new(), text: String::new(), kind: "dataSync".into(), keep_alive: false, started: false }
    }
}

impl BackgroundService {
    /// Liga: o serviço do sistema (onde houver) e a lógica do projeto.
    fn begin(&mut self, ctx: &mut EventCtx<'_>) {
        self.started = true;
        let title = if self.title.is_empty() { aylis_core::messages::t("Rodando em segundo plano") } else { self.title.clone() };
        let (text, kind, keep) = (self.text.clone(), self.kind.clone(), self.keep_alive);
        if let Some(host) = ctx.ui.services_mut().background.as_mut() {
            if let Err(e) = host.start(&title, &text, &kind, keep) {
                ctx.fire("on_error", EventArgs::Text(e));
            }
        }
        if !aylis_core::background::start(None) {
            ctx.fire("on_error", EventArgs::Text(aylis_core::messages::t("o projeto não tem a unidade background (src/background.rs)")));
        }
    }
}

impl Component for BackgroundService {
    fn timed(&self) -> Option<&dyn aylis_core::Timed> {
        Some(self)
    }

    fn timed_mut(&mut self) -> Option<&mut dyn aylis_core::Timed> {
        Some(self)
    }

    fn class_name(&self) -> &'static str {
        "BackgroundService"
    }

    properties! {
        active: bool => "Behavior",
        title: String => "Behavior",
        text: String => "Behavior",
        kind: String => "Behavior",
        keep_alive: bool => "Behavior";
        events: on_message: String, on_error: String
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const METHODS: &[MethodInfo] = &[MethodInfo::new("send", &[PropKind::String], None), MethodInfo::new("running", &[], Some(PropKind::Bool))];
        METHODS
    }

    fn invoke(&mut self, _ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        match method {
            "send" => {
                aylis_core::background::send_to_service(args.first().and_then(|v| v.to_str().ok()).unwrap_or_default());
                Ok(PropValue::Null)
            }
            "running" => Ok(PropValue::Bool(aylis_core::background::running())),
            _ => Err(format!("BackgroundService não tem o método '{method}'")),
        }
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        if name == "active" && !self.active && self.started {
            self.started = false;
            aylis_core::background::stop();
            if let Some(host) = ctx.ui.services_mut().background.as_mut() {
                host.stop();
            }
        }
    }
}

impl aylis_core::Timed for BackgroundService {
    /// Só enquanto ligado (desligado, parado não gasta).
    fn timer_interval(&self) -> Option<f64> {
        (self.active || self.started).then_some(0.25)
    }

    fn timer(&mut self, ctx: &mut EventCtx<'_>) {
        if ctx.ui.design_mode() {
            return;
        }
        if self.active && !self.started {
            self.begin(ctx);
        }
        for message in aylis_core::background::take_messages() {
            ctx.fire("on_message", EventArgs::Text(message));
        }
    }
}

/// O tipo de uma chamada do histórico (o `kind` do [`CallRecord`]).
const CALL_KINDS: &[&str] = &["incoming", "outgoing", "missed", "other"];

/// O registro de uma chamada do histórico (o resultado do `Phone.history`).
pub const CALL_RECORD: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "CallRecord",
    fields: &[("number", PropKind::String), ("kind", PropKind::Enum(CALL_KINDS)), ("date", PropKind::DateTime), ("duration", PropKind::Int)],
};

/// Uma chamada do histórico: o número, o tipo (`incoming`, `outgoing`, `missed` ou `other`),
/// quando (no horário local) e quanto durou (segundos).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct CallRecord {
    pub number: String,
    pub kind: String,
    /// Dia e hora em ISO, sem fuso (`2026-11-19T14:30:00`).
    pub date: String,
    pub duration: i64,
}

/// O histórico como a plataforma dá (`número|tipo|quando em ms|segundos` por linha, o tipo em
/// português: `recebida`, `feita`, `perdida`, `outra`) em JSON ([`CALL_RECORD`]).
fn call_history_json(text: &str) -> String {
    let calls: Vec<CallRecord> = text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|line| {
            let f: Vec<&str> = line.split('|').collect();
            let kind = match f.get(1).map(|k| k.trim()) {
                Some("recebida") => "incoming",
                Some("feita") => "outgoing",
                Some("perdida") => "missed",
                _ => "other",
            };
            let ms = f.get(2).and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or(0);
            let date = aylis_core::DateTime::from_unix_local(ms.div_euclid(1000), ms.rem_euclid(1000) as u16).map(|d| d.to_string()).unwrap_or_default();
            CallRecord {
                number: f.first().map(|n| n.trim().to_string()).unwrap_or_default(),
                kind: kind.into(),
                date,
                duration: f.get(3).and_then(|v| v.trim().parse().ok()).unwrap_or(0),
            }
        })
        .collect();
    serde_json::to_string(&calls).unwrap_or_default()
}

/// O telefone: `dial` (abre o discador com o número), `call` (liga direto; com
/// `direct_call`, a publicação declara `CALL_PHONE`) e o estado das chamadas (`state`:
/// `idle`, `ringing`, `dialing`, `active`, `holding`; `number`), com `watch_state` (declara
/// `READ_PHONE_STATE` e `READ_CALL_LOG`, para o número). `on_call_state` a cada mudança.
///
/// `dialer_app`: o modo "app de telefone" (o app vira o discador padrão com
/// `request_dialer`, recebe as chamadas e atende, recusa e desliga; `history` lista as
/// últimas). A Play Store só aceita essas permissões em apps de telefone. Hoje, o Android.
#[derive(Default)]
pub struct Phone {
    /// Acompanha o estado das chamadas (`state`, `number` e o `on_call_state`); a publicação
    /// declara `READ_PHONE_STATE` e `READ_CALL_LOG`.
    pub watch_state: bool,
    /// O `call` liga direto, sem passar pelo discador; a publicação declara `CALL_PHONE`.
    pub direct_call: bool,
    /// O modo "app de telefone": o app pode virar o discador padrão, receber as chamadas e
    /// atender, recusar e desligar.
    pub dialer_app: bool,
    state: String,
    number: String,
    watching: bool,
    /// Sem o serviço do telefone: o `on_error` já disse, e o timer para.
    unsupported: bool,
}

impl Phone {
    pub fn state(&self) -> String {
        if self.state.is_empty() { "idle".into() } else { self.state.clone() }
    }
    pub fn number(&self) -> String {
        self.number.clone()
    }
    fn set_s(&mut self, _: String) {}

    fn service(ui: &mut Ui) -> Result<&mut Box<dyn aylis_core::platform::PhoneService>, String> {
        ui.services_mut().phone.as_mut().ok_or_else(|| aylis_core::messages::t("este aparelho não faz ligações"))
    }
}

impl Component for Phone {
    fn timed(&self) -> Option<&dyn aylis_core::Timed> {
        Some(self)
    }

    fn timed_mut(&mut self) -> Option<&mut dyn aylis_core::Timed> {
        Some(self)
    }

    fn class_name(&self) -> &'static str {
        "Phone"
    }

    properties! {
        watch_state: bool => "Behavior",
        direct_call: bool => "Behavior",
        dialer_app: bool => "Behavior";
        events: on_call_state: String, on_error: String;
        computed: state: String => state / set_s, number: String => number / set_s
    }

    fn methods(&self) -> &'static [MethodInfo] {
        use PropKind::{Bool, Int, String};
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("dial", &[String], Some(Bool)).params(&["number"]),
            MethodInfo::new("call", &[String], Some(Bool)).params(&["number"]),
            MethodInfo::new("answer", &[], Some(Bool)),
            MethodInfo::new("reject", &[], Some(Bool)),
            MethodInfo::new("hang_up", &[], Some(Bool)),
            MethodInfo::new("request_dialer", &[], Some(Bool)),
            MethodInfo::new("history", &[Int], Some(PropKind::RecordList(&CALL_RECORD))).params(&["limit"]),
        ];
        METHODS
    }

    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        if !self.methods().iter().any(|m| m.name == method) {
            return Err(format!("Phone não tem o método '{method}'"));
        }
        let text = args.first().and_then(|v| v.to_str().ok()).unwrap_or_default().trim().to_string();
        if matches!(method, "dial" | "call") && text.is_empty() {
            return Err(aylis_core::messages::tf("{0}: informe o número", &[&method]));
        }
        let s = Self::service(ctx.ui)?;
        let ok = |r: Result<(), String>| r.map(|_| PropValue::Bool(true));
        match method {
            "dial" => ok(s.dial(&text)),
            "call" => ok(s.call(&text)),
            "answer" => Ok(PropValue::Bool(s.answer())),
            "reject" => Ok(PropValue::Bool(s.reject())),
            "hang_up" => Ok(PropValue::Bool(s.hang_up())),
            "request_dialer" => ok(s.request_dialer()),
            "history" => s.history(args.first().and_then(|v| v.to_i64().ok()).unwrap_or(20).clamp(1, 500) as u32).map(|t| PropValue::String(call_history_json(&t))),
            _ => Err(format!("Phone não tem o método '{method}'")),
        }
    }

    /// Desligou a vigia: a plataforma solta o ouvinte (e a permissão).
    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        if matches!(name, "watch_state" | "dialer_app") && !self.watch_state && !self.dialer_app && self.watching {
            self.watching = false;
            if let Ok(s) = Self::service(ctx.ui) {
                s.watch(false);
            }
        }
    }
}

impl aylis_core::Timed for Phone {
    fn timer_interval(&self) -> Option<f64> {
        ((self.watch_state || self.dialer_app) && !self.unsupported).then_some(0.25)
    }

    fn timer(&mut self, ctx: &mut EventCtx<'_>) {
        if ctx.ui.design_mode() {
            return;
        }
        let s = match Self::service(ctx.ui) {
            Ok(s) => s,
            Err(e) => {
                self.unsupported = true;
                ctx.fire("on_error", EventArgs::Text(e));
                return;
            }
        };
        if !self.watching {
            self.watching = true;
            s.watch(true);
        }
        let (state, number) = s.state();
        if state != self.state() || (!number.is_empty() && number != self.number) {
            self.state = state.clone();
            if !number.is_empty() {
                self.number = number;
            }
            ctx.fire("on_call_state", EventArgs::Text(state));
        }
    }
}

/// O form sobre a tela de bloqueio (`show_when_locked`), acendendo a tela ao abrir
/// (`turn_screen_on`), e `dismiss` para pedir o desbloqueio. Com uma `Notification` de
/// `full_screen`, o app abre por cima do bloqueio (uma ligação, um alarme). Hoje, o Android.
#[derive(Default)]
pub struct LockScreen {
    /// O form aparece por cima da tela de bloqueio.
    pub show_when_locked: bool,
    /// Acende a tela quando o form abre.
    pub turn_screen_on: bool,
    applied: Option<(bool, bool)>,
}

impl Component for LockScreen {
    fn timed(&self) -> Option<&dyn aylis_core::Timed> {
        Some(self)
    }

    fn timed_mut(&mut self) -> Option<&mut dyn aylis_core::Timed> {
        Some(self)
    }

    fn class_name(&self) -> &'static str {
        "LockScreen"
    }

    properties! {
        show_when_locked: bool => "Behavior",
        turn_screen_on: bool => "Behavior";
        events: on_error: String
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const METHODS: &[MethodInfo] = &[MethodInfo::new("dismiss", &[], None)];
        METHODS
    }

    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, _args: &[PropValue]) -> Result<PropValue, String> {
        match method {
            "dismiss" => {
                if let Some(s) = ctx.ui.services_mut().phone.as_mut() {
                    s.dismiss_keyguard();
                }
                Ok(PropValue::Null)
            }
            _ => Err(format!("LockScreen não tem o método '{method}'")),
        }
    }

    // Aplica no primeiro timer e quando as propriedades mudam.

}

impl aylis_core::Timed for LockScreen {
    /// Só até aplicar: mudar uma propriedade liga de novo.
    fn timer_interval(&self) -> Option<f64> {
        (self.applied != Some((self.show_when_locked, self.turn_screen_on))).then_some(0.5)
    }

    fn timer(&mut self, ctx: &mut EventCtx<'_>) {
        let want = (self.show_when_locked, self.turn_screen_on);
        if ctx.ui.design_mode() || self.applied == Some(want) {
            return;
        }
        self.applied = Some(want);
        match ctx.ui.services_mut().phone.as_mut() {
            Some(s) => s.lock_screen(want.0, want.1),
            None if want.0 || want.1 => {
                ctx.fire("on_error", EventArgs::Text(aylis_core::messages::t("este aparelho não abre o app sobre a tela de bloqueio")));
            }
            None => {}
        }
    }
}

/// Um controle de jogo (Xbox, PlayStation, genérico): o `index` (0 = o primeiro conectado),
/// os analógicos (`left_x`, `left_y`, `right_x`, `right_y`, de -1 a 1, y positivo para baixo)
/// e os gatilhos (`left_trigger`, `right_trigger`, de 0 a 1), lidos a cada quadro com a
/// `dead_zone` aplicada. `on_button_down`/`on_button_up` trazem o nome do botão (`a`, `b`,
/// `x`, `y`, `lb`, `rb`, `lt`, `rt`, `back`, `start`, `l3`, `r3`, `up`, `down`, `left`,
/// `right`, `guide`; no PlayStation, `a` = ✕); `on_change`, os analógicos mexeram;
/// `on_connect`/`on_disconnect` (`device_name`, o nome do controle). Métodos:
/// `pressed(nome)`, `rumble(força, ms)` e `axis(n)`.
///
/// Um joystick, um volante, uma pedaleira ou um painel de botões (o que não é um controle
/// padrão) também serve: os botões que não têm nome chegam como `button_1`, `button_2`... nos
/// mesmos eventos, e os eixos pelo `axis(n)` (de 1 a `axis_count`, de -1 a 1). O
/// `pressed_buttons` lista os apertados agora (`a;button_3`).
///
/// | Plataforma | O que tem |
/// |---|---|
/// | Windows, Linux, macOS, navegador | tudo (pelo `gilrs`; vibração no Windows e no Linux) |
/// | Android | botões, direcional e o analógico esquerdo (o winit descarta o direito e os gatilhos analógicos) |
/// | iOS | ainda não (`connected` falso) |
pub struct Gamepad {
    /// Qual controle conectado ler (0 = o primeiro).
    pub index: u32,
    /// Lê o controle a cada quadro e dispara os eventos; desligado, para.
    pub active: bool,
    /// A zona morta dos analógicos e gatilhos, de 0 a 1: abaixo dela é 0 (a folga do
    /// controle parado).
    pub dead_zone: f32,
    state: Option<aylis_core::platform::GamepadState>,
    axes: [f32; 6],
    /// Os eixos fora do controle padrão (o joystick), com a zona morta.
    other_axes: Vec<f32>,
    count: u32,
    /// O nome do controle que acabou de sair: o `device_name` durante o `on_disconnect`.
    departed: Option<String>,
    /// A plataforma não tem controles (`Services::gamepads`): o timer para.
    no_service: bool,
}

impl Default for Gamepad {
    fn default() -> Self {
        Self { index: 0, active: true, dead_zone: 0.15, state: None, axes: [0.0; 6], other_axes: Vec::new(), count: 0, departed: None, no_service: false }
    }
}

/// Zona morta: abaixo dela é 0 e o resto vai de 0 a 1 (nos analógicos, pela distância do centro).
fn dead(x: f32, y: f32, zone: f32) -> (f32, f32) {
    let len = (x * x + y * y).sqrt();
    if len <= zone || len == 0.0 {
        return (0.0, 0.0);
    }
    let scale = ((len - zone) / (1.0 - zone).max(1e-3)).min(1.0) / len;
    (x * scale, y * scale)
}

impl Gamepad {
    pub fn connected(&self) -> bool {
        self.state.is_some()
    }
    /// O nome do controle no sistema ("Xbox Wireless Controller"...). No `on_disconnect`, o do
    /// controle que saiu.
    pub fn device_name(&self) -> String {
        self.state.as_ref().map(|s| s.name.clone()).or_else(|| self.departed.clone()).unwrap_or_default()
    }
    /// Quantos controles estão conectados.
    pub fn count(&self) -> u32 {
        self.count
    }
    pub fn left_x(&self) -> f64 {
        f64::from(self.axes[0])
    }
    pub fn left_y(&self) -> f64 {
        f64::from(self.axes[1])
    }
    pub fn right_x(&self) -> f64 {
        f64::from(self.axes[2])
    }
    pub fn right_y(&self) -> f64 {
        f64::from(self.axes[3])
    }
    pub fn left_trigger(&self) -> f64 {
        f64::from(self.axes[4])
    }
    pub fn right_trigger(&self) -> f64 {
        f64::from(self.axes[5])
    }
    /// O botão está apertado agora (pelo nome, como em `on_button_down`; `button_3` num
    /// joystick).
    pub fn pressed(&self, button: &str) -> bool {
        self.state.as_ref().is_some_and(|s| s.pressed(button))
    }
    /// Os botões apertados agora, separados por `;` (`a;button_3`).
    pub fn pressed_buttons(&self) -> String {
        self.state.as_ref().map(|s| s.pressed_names().join(";")).unwrap_or_default()
    }
    /// Quantos eixos fora do controle padrão o aparelho tem (o joystick, o volante).
    pub fn axis_count(&self) -> u32 {
        self.other_axes.len() as u32
    }
    /// O eixo `n` (de 1 em diante) fora do controle padrão, de -1 a 1 com a zona morta; 0
    /// se não há.
    pub fn axis(&self, n: u32) -> f64 {
        n.checked_sub(1).and_then(|i| self.other_axes.get(i as usize)).map_or(0.0, |v| f64::from(*v))
    }
    /// Vibra o controle (força de 0 a 1); `false` se ele não vibra.
    pub fn rumble(&self, ui: &mut Ui, strength: f32, ms: u32) -> bool {
        let index = self.index as usize;
        ui.services_mut().gamepads.as_mut().is_some_and(|g| g.rumble(index, strength, ms))
    }
    fn set_s(&mut self, _: String) {}
    fn set_u(&mut self, _: u32) {}
    fn set_f(&mut self, _: f64) {}
    fn set_b(&mut self, _: bool) {}

    /// Lê o controle e dispara os eventos do que mudou.
    fn poll(&mut self, ctx: &mut EventCtx<'_>) {
        let Some(service) = ctx.ui.services_mut().gamepads.as_mut() else {
            self.no_service = true;
            return;
        };
        let pads = service.pads();
        self.count = pads.len() as u32;
        self.departed = None;
        let now = pads.into_iter().nth(self.index as usize);
        let before = std::mem::replace(&mut self.state, now);
        match (&before, &self.state) {
            (None, Some(_)) => ctx.fire("on_connect", EventArgs::None),
            (Some(gone), None) => {
                self.departed = Some(gone.name.clone());
                ctx.fire("on_disconnect", EventArgs::None);
            }
            _ => {}
        }
        let (old, new) = (before.as_ref().map_or(0, |s| s.buttons), self.state.as_ref().map_or(0, |s| s.buttons));
        for (i, name) in aylis_core::platform::GAMEPAD_BUTTONS.iter().enumerate() {
            let bit = 1u32 << i;
            if new & bit != 0 && old & bit == 0 {
                ctx.fire("on_button_down", EventArgs::Value((*name).into()));
            } else if old & bit != 0 && new & bit == 0 {
                ctx.fire("on_button_up", EventArgs::Value((*name).into()));
            }
        }
        // Os botões fora do controle padrão (o joystick): `button_<número>`.
        let (old_other, new_other) = (before.as_ref().map(|s| s.other_buttons.clone()).unwrap_or_default(), self.state.as_ref().map(|s| s.other_buttons.clone()).unwrap_or_default());
        for &n in new_other.iter().filter(|n| !old_other.contains(n)) {
            ctx.fire("on_button_down", EventArgs::Value(aylis_core::platform::other_button_name(n).into()));
        }
        for &n in old_other.iter().filter(|n| !new_other.contains(n)) {
            ctx.fire("on_button_up", EventArgs::Value(aylis_core::platform::other_button_name(n).into()));
        }
        let raw = self.state.as_ref().map_or([0.0; 6], |s| s.axes);
        let zone = self.dead_zone.clamp(0.0, 0.95);
        let (lx, ly) = dead(raw[0], raw[1], zone);
        let (rx, ry) = dead(raw[2], raw[3], zone);
        let trigger = |t: f32| if t <= zone / 2.0 { 0.0 } else { t.min(1.0) };
        let axes = [lx, ly, rx, ry, trigger(raw[4]), trigger(raw[5])];
        let other: Vec<f32> = self.state.as_ref().map(|s| s.other_axes.iter().map(|&v| if v.abs() <= zone { 0.0 } else { v.clamp(-1.0, 1.0) }).collect()).unwrap_or_default();
        let other_moved = other.len() != self.other_axes.len() || other.iter().zip(self.other_axes.iter()).any(|(a, b)| (a - b).abs() > 1e-3);
        if axes.iter().zip(self.axes.iter()).any(|(a, b)| (a - b).abs() > 1e-3) || other_moved {
            self.axes = axes;
            self.other_axes = other;
            ctx.fire("on_change", EventArgs::None);
        }
    }
}

impl Component for Gamepad {
    fn timed(&self) -> Option<&dyn aylis_core::Timed> {
        Some(self)
    }

    fn timed_mut(&mut self) -> Option<&mut dyn aylis_core::Timed> {
        Some(self)
    }

    fn class_name(&self) -> &'static str {
        "Gamepad"
    }

    properties! {
        index: u32 => "Behavior",
        active: bool => "Behavior",
        dead_zone: f32 => "Behavior";
        events: on_button_down: String, on_button_up: String, on_change: (), on_connect: (), on_disconnect: ();
        computed: connected: bool => connected / set_b, device_name: String => device_name / set_s, count: u32 => count / set_u,
            left_x: f64 => left_x / set_f, left_y: f64 => left_y / set_f, right_x: f64 => right_x / set_f,
            right_y: f64 => right_y / set_f, left_trigger: f64 => left_trigger / set_f, right_trigger: f64 => right_trigger / set_f,
            pressed_buttons: String => pressed_buttons / set_s, axis_count: u32 => axis_count / set_u
    }

    // A cada quadro (60 por segundo) enquanto `active` e com um controle; sem controle,
    // confere a cada meio segundo; sem a plataforma de controles, para.

    fn methods(&self) -> &'static [MethodInfo] {
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("pressed", &[PropKind::String], Some(PropKind::Bool)).params(&["button"]),
            MethodInfo::new("rumble", &[PropKind::Float, PropKind::Int], Some(PropKind::Bool)).params(&["strength", "ms"]),
            MethodInfo::new("axis", &[PropKind::Int], Some(PropKind::Float)).params(&["n"]),
        ];
        METHODS
    }

    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        match method {
            "pressed" => {
                let button = args.first().and_then(|v| v.to_str().ok()).unwrap_or_default();
                Ok(PropValue::Bool(self.pressed(button)))
            }
            "rumble" => {
                let strength = args.first().and_then(|v| v.to_f64().ok()).unwrap_or(1.0) as f32;
                let ms = args.get(1).and_then(|v| v.to_i64().ok()).unwrap_or(200).clamp(1, 10_000) as u32;
                Ok(PropValue::Bool(self.rumble(ctx.ui, strength, ms)))
            }
            "axis" => {
                let n = args.first().and_then(|v| v.to_i64().ok()).unwrap_or(0).clamp(0, i64::from(u32::MAX)) as u32;
                Ok(PropValue::Float(self.axis(n)))
            }
            _ => Err(format!("Gamepad não tem o método '{method}'")),
        }
    }
}

impl aylis_core::Timed for Gamepad {
    fn timer_interval(&self) -> Option<f64> {
        if !self.active || self.no_service {
            None
        } else if self.state.is_none() {
            Some(0.5)
        } else {
            Some(1.0 / 60.0)
        }
    }

    fn timer(&mut self, ctx: &mut EventCtx<'_>) {
        if !ctx.ui.design_mode() {
            self.poll(ctx);
        }
    }
}

/// Os monitores, para todas as linguagens: `count()`, `primary()`
/// (o índice do principal), `monitors()` (a lista em JSON: nome do aparelho, nome do sistema,
/// principal, posição e tamanho, área útil sem a barra de tarefas, escala, taxa de
/// atualização e modos de vídeo), `monitor(i)`, `refresh_rate(i)` e `form_monitor(form)` (em
/// qual está a janela do form); `on_change` quando um monitor entra, sai ou muda de
/// resolução. Em Rust, também direto: `ui.monitors()` e `ui.form_monitor(form)`. Para abrir
/// num monitor, o `monitor` do form; para mudar, o `move_to_monitor` dele. No celular,
/// `orientation()` (a orientação pedida agora) e `set_orientation(nome)` (a do app todo, a do
/// projeto em execução; cada form pode ter a sua pela propriedade `orientation`).
///
/// Fora das janelas: `cursor_position()` (o mouse na tela, em pixels físicos e em dp no
/// monitor; `null` no Wayland, no celular e na web), `form_at(x, y)` (o form do app à vista no
/// ponto da tela, pela ordem real das janelas; vazio fora delas), `system_transparency()` (os
/// "Efeitos de transparência"; `true` onde o sistema não diz) e o `on_transparency_change`
/// quando mudam, e `capture_monitor(i, max_width)`, que tira a imagem do monitor (só com o
/// `allow_screen_capture` do projeto) e responde no `on_capture`.
///
/// O teclado e o mouse: `lock_keys()` (o Caps Lock, o Num Lock e o Scroll Lock agora, fora de
/// um evento de tecla), `set_cursor_image(component, rgba, width, height, hot_x, hot_y)` (o
/// cursor sobre o controle ou o form vira a imagem: os pixels RGBA em base64, em pixels de tela,
/// e o ponto de clique) e `clear_cursor_image(component)` (volta o `cursor` dele). Em Rust,
/// `ui.lock_keys()`, `ui.set_cursor_image(..)` e `ui.clear_cursor_image(..)`.
///
/// A sessão do usuário: `session_locked()` (bloqueada: Win+L, a proteção de tela com senha) e
/// `session_connected()` (`false` com a sessão remota desconectada ou deixada de lado pela troca
/// de usuário), e o `on_session_change` quando um dos dois muda. Só o Windows informa; nos
/// outros sistemas, desbloqueada, conectada e sem o evento.
#[derive(Default)]
pub struct Screen {
    version: Option<u64>,
    transparency: Option<u64>,
    session: Option<u64>,
}

// Sem propriedades, só os métodos: o `get_prop` gerado não tem casos.
#[allow(unreachable_code)]
impl Component for Screen {
    fn timed(&self) -> Option<&dyn aylis_core::Timed> {
        Some(self)
    }

    fn timed_mut(&mut self) -> Option<&mut dyn aylis_core::Timed> {
        Some(self)
    }

    fn class_name(&self) -> &'static str {
        "Screen"
    }

    properties! {
        ;
        events: on_change: (), on_transparency_change: bool, on_capture: String, on_session_change: ()
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("cursor_position", &[], Some(PropKind::Record(&aylis_core::monitors::CURSOR_POSITION_RECORD))),
            MethodInfo::new("form_at", &[PropKind::Int, PropKind::Int], Some(PropKind::Component)).params(&["x", "y"]),
            MethodInfo::new("system_transparency", &[], Some(PropKind::Bool)),
            MethodInfo::new("session_locked", &[], Some(PropKind::Bool)),
            MethodInfo::new("session_connected", &[], Some(PropKind::Bool)),
            MethodInfo::new("capture_monitor", &[PropKind::Int, PropKind::Int], None).params(&["index", "max_width"]),
            MethodInfo::new("lock_keys", &[], Some(PropKind::Record(&aylis_core::system_keys::LOCK_KEYS_RECORD))),
            MethodInfo::new("set_cursor_image", &[PropKind::Component, PropKind::String, PropKind::Int, PropKind::Int, PropKind::Int, PropKind::Int], None)
                .params(&["component", "rgba", "width", "height", "hot_x", "hot_y"]),
            MethodInfo::new("clear_cursor_image", &[PropKind::Component], None).params(&["component"]),
            MethodInfo::new("count", &[], Some(PropKind::Int)),
            MethodInfo::new("primary", &[], Some(PropKind::Int)),
            MethodInfo::new("monitors", &[], Some(PropKind::RecordList(&aylis_core::monitors::MONITOR_RECORD))),
            MethodInfo::new("monitor", &[PropKind::Int], Some(PropKind::Record(&aylis_core::monitors::MONITOR_RECORD))).params(&["index"]),
            MethodInfo::new("refresh_rate", &[PropKind::Int], Some(PropKind::Float)).params(&["index"]),
            MethodInfo::new("form_monitor", &[PropKind::String], Some(PropKind::Int)).params(&["form"]),
            MethodInfo::new("orientation", &[], Some(PropKind::Enum(<aylis_core::ScreenOrientation as aylis_core::PropEnum>::NAMES))).types(&[], "ScreenOrientation"),
            MethodInfo::new("set_orientation", &[PropKind::Enum(<aylis_core::ScreenOrientation as aylis_core::PropEnum>::NAMES)], None).params(&["orientation"]).types(&["ScreenOrientation"], ""),
        ];
        METHODS
    }

    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        let monitors = ctx.ui.monitors();
        let index = || args.first().and_then(|v| v.to_i64().ok()).filter(|i| *i >= 0).map(|i| i as usize);
        Ok(match method {
            "cursor_position" => PropValue::String(ctx.ui.cursor_position().map_or_else(|| "null".into(), |c| c.to_json())),
            "form_at" => {
                let int = |i: usize| args.get(i).and_then(|v| v.to_i64().ok()).map(|v| v.clamp(i32::MIN as i64, i32::MAX as i64) as i32);
                PropValue::Component(match (int(0), int(1)) {
                    (Some(x), Some(y)) => ctx.ui.form_at_screen(x, y),
                    _ => None,
                })
            }
            "system_transparency" => PropValue::Bool(ctx.ui.system_transparency()),
            "session_locked" => PropValue::Bool(ctx.ui.session_locked()),
            "session_connected" => PropValue::Bool(ctx.ui.session_connected()),
            // A resposta no `on_capture`: `{"monitor", "width", "height", "rgba"}` (os pixels em
            // base64) ou `{"monitor", "error"}`.
            "capture_monitor" => {
                let monitor = index().ok_or("capture_monitor pede o índice do monitor")?;
                let max_width = args.get(1).and_then(|v| v.to_i64().ok()).unwrap_or(0).clamp(0, u32::MAX as i64) as u32;
                let id = ctx.id;
                ctx.ui.capture_monitor(monitor, max_width, move |ui, result| {
                    let json = match result.and_then(|image| capture_json(&image)) {
                        Ok(json) => format!("{{\"monitor\":{monitor},{json}}}"),
                        Err(e) => format!("{{\"monitor\":{monitor},\"error\":{}}}", aylis_core::platform::json_quote(&e)),
                    };
                    ui.fire(id, "on_capture", &EventArgs::Text(json));
                });
                PropValue::Null
            }
            "lock_keys" => PropValue::String(ctx.ui.lock_keys().to_json()),
            // O cursor de imagem: o componente (o caminho, o nome ou o id), os pixels RGBA em
            // base64, o tamanho e o ponto de clique.
            "set_cursor_image" => {
                let target = cursor_target(args)?;
                let rgba = args.get(1).and_then(|v| v.to_str().ok()).and_then(aylis_core::image::decode_base64).ok_or("set_cursor_image pede os pixels RGBA em base64")?;
                let int = |i: usize| args.get(i).and_then(|v| v.to_i64().ok()).filter(|v| (0..=i64::from(u32::MAX)).contains(v)).map(|v| v as u32);
                let (Some(width), Some(height), Some(hot_x), Some(hot_y)) = (int(2), int(3), int(4), int(5)) else {
                    return Err("set_cursor_image pede component, rgba, width, height, hot_x e hot_y".into());
                };
                if rgba.len() != width as usize * height as usize * 4 {
                    return Err(format!("set_cursor_image: {width} × {height} pede {} bytes de RGBA (vieram {})", width as usize * height as usize * 4, rgba.len()));
                }
                ctx.ui.set_cursor_image(target, &aylis_core::Image::rgba(width, height, rgba), hot_x, hot_y)?;
                PropValue::Null
            }
            "clear_cursor_image" => {
                let target = cursor_target(args)?;
                ctx.ui.clear_cursor_image(target);
                PropValue::Null
            }
            "count" => PropValue::Int(monitors.len() as i64),
            "primary" => PropValue::Int(monitors.iter().position(|m| m.primary).map_or(-1, |i| i as i64)),
            "monitors" => PropValue::String(format!("[{}]", monitors.iter().enumerate().map(|(i, m)| m.to_json(i)).collect::<Vec<_>>().join(","))),
            "monitor" => PropValue::String(index().and_then(|i| monitors.get(i).map(|m| m.to_json(i))).unwrap_or_else(|| "null".into())),
            "refresh_rate" => PropValue::Float(index().and_then(|i| monitors.get(i)).map_or(0.0, |m| m.refresh_hz)),
            "form_monitor" => {
                let name = args.first().and_then(|v| v.to_str().ok()).unwrap_or_default();
                let form = ctx.ui.find_path(name);
                PropValue::Int(form.and_then(|f| ctx.ui.form_monitor(f)).map_or(-1, |i| i as i64))
            }
            // A orientação pedida agora (a do form à frente ou a do app) e a do app todo, que
            // vale nos forms com `orientation = project` (a do projeto, em execução).
            "orientation" => PropValue::String(aylis_core::PropEnum::name(ctx.ui.requested_orientation()).to_string()),
            "set_orientation" => {
                let name = args.first().and_then(|v| v.to_str().ok()).unwrap_or_default();
                let orientation = aylis_core::ScreenOrientation::parse(name)
                    .ok_or_else(|| format!("orientação '{name}' não existe (any, portrait, landscape, sensor_portrait, sensor_landscape)"))?;
                ctx.ui.set_app_orientation(orientation);
                PropValue::Null
            }
            _ => return Err(format!("Screen não tem o método '{method}'")),
        })
    }
}

impl aylis_core::Timed for Screen {
    fn timer_interval(&self) -> Option<f64> {
        Some(1.0)
    }

    fn timer(&mut self, ctx: &mut EventCtx<'_>) {
        let now = ctx.ui.monitors_version();
        if self.version.is_some_and(|v| v != now) {
            ctx.fire("on_change", EventArgs::None);
        }
        self.version = Some(now);
        let now = ctx.ui.system_transparency_version();
        if self.transparency.is_some_and(|v| v != now) {
            let on = ctx.ui.system_transparency();
            ctx.fire("on_transparency_change", EventArgs::Value(PropValue::Bool(on)));
        }
        self.transparency = Some(now);
        // A sessão bloqueou, desbloqueou, conectou ou desconectou: o app lê o estado novo no
        // `session_locked()` e no `session_connected()`.
        let now = ctx.ui.system_session_version();
        if self.session.is_some_and(|v| v != now) {
            ctx.fire("on_session_change", EventArgs::None);
        }
        self.session = Some(now);
    }
}

/// O componente do cursor de imagem (o `Ui::invoke` já trocou o caminho ou o id pelo componente).
fn cursor_target(args: &[PropValue]) -> Result<aylis_core::ComponentId, String> {
    match args.first() {
        Some(PropValue::Component(Some(id))) => Ok(*id),
        _ => Err("o cursor de imagem pede o componente (o caminho, o nome ou o id)".into()),
    }
}

/// A imagem capturada para o `on_capture`: largura, altura e os pixels RGBA em base64.
fn capture_json(image: &aylis_core::Image) -> Result<String, String> {
    let (width, height, rgba) = image.source().to_rgba8().ok_or("a imagem capturada não veio em pixels")?;
    let rgba: std::borrow::Cow<'_, [u8]> = rgba;
    Ok(format!("\"width\":{width},\"height\":{height},\"rgba\":\"{}\"", aylis_core::image::encode_base64(&rgba)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_call_history_becomes_records() {
        // Sem a plataforma, o local é o UTC: 1.700.000.000.000 ms = 2023-11-14T22:13:20.
        let json = call_history_json("+5511999|recebida|1700000000000|42\n123|perdida|0|0\n\n456|xyz|bad|\n");
        let calls: Vec<CallRecord> = serde_json::from_str(&json).unwrap();
        assert_eq!(calls.len(), 3);
        assert_eq!(calls[0], CallRecord { number: "+5511999".into(), kind: "incoming".into(), date: "2023-11-14T22:13:20".into(), duration: 42 });
        assert_eq!((calls[1].kind.as_str(), calls[2].kind.as_str(), calls[2].duration), ("missed", "other", 0));
        assert_eq!(call_history_json(""), "[]");
    }
}
