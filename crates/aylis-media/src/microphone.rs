//! O componente [`Microphone`]: liga o microfone, mostra o nível do som e grava (WAV, M4A ou
//! Opus).

use std::cell::RefCell;

use aylis_core::{Brush, Canvas, Color, Component, ComponentId, ControlBase, EventArgs, EventCtx, MethodInfo, PaintCtx, PointF, PropKind, PropValue, RectF, Ui, properties};

use crate::capture::{AudioInput, RecordFormat, RecordOptions};

/// Microfone com medidor de nível (a barra acende com o som). `active` liga;
/// `Microphone::record`/`stop_recording` gravam no `format` (WAV, M4A ou Opus) e nos `channels`
/// pedidos, com `pause_recording`/`resume_recording` no meio.
pub struct Microphone {
    pub base: ControlBase,
    /// A entrada: o nome ou o `id` de uma da lista `devices` (vazio: a padrão do sistema).
    pub device: String,
    /// Liga o microfone (a barra mostra o nível do som); desligado, ele fecha.
    pub active: bool,
    /// Manda a entrada para uma ou mais saídas (o formato do `output` dos players, com volume
    /// e atraso por saída); vazio: não manda.
    pub monitor: String,
    /// Os canais da gravação: 0 os da entrada, 1 mono, 2 estéreo.
    pub channels: u32,
    /// O formato da gravação: `wav` (sem perda), `m4a` (AAC do sistema; no Windows) ou `opus`
    /// (o menor; a feature `opus` do aylis-media).
    pub format: RecordFormat,
    input: RefCell<Option<AudioInput>>,
    error: RefCell<Option<String>>,
    /// A lista das entradas, lida na primeira vez que alguém pede (`devices`).
    devices: RefCell<Option<String>>,
}

impl Default for Microphone {
    fn default() -> Self {
        Self {
            base: ControlBase::new(200.0, 24.0),
            device: String::new(),
            active: false,
            monitor: String::new(),
            channels: 0,
            format: RecordFormat::Wav,
            input: RefCell::default(),
            error: RefCell::default(),
            devices: RefCell::default(),
        }
    }
}

impl Microphone {
    /// O nível do som agora (0 a 1); 0 com o microfone desligado.
    pub fn level(ui: &Ui, id: ComponentId) -> f32 {
        ui.get::<Microphone>(id).and_then(|m| m.input.borrow().as_ref().map(AudioInput::level)).unwrap_or(0.0)
    }

    /// O microfone aberto, para o [`AudioMixer`](crate::AudioMixer) escutar.
    pub(crate) fn tap(ui: &Ui, id: ComponentId) -> Option<crate::output::Tap> {
        ui.get::<Microphone>(id).and_then(|m| m.input.borrow().as_ref().map(AudioInput::tap))
    }

    /// O som que entra, aos pedaços (48 kHz, estéreo), para quem grava ou manda pela rede no
    /// próprio ritmo: `limit` é quanto guarda no máximo em segundos (`None`: tudo, até tirar).
    /// `None` com o microfone desligado.
    pub fn audio_tap(ui: &Ui, id: ComponentId, limit: Option<f64>) -> Option<crate::output::Tap> {
        ui.get::<Microphone>(id).and_then(|m| m.input.borrow().as_ref().map(|i| i.tap_with_limit(limit)))
    }

    /// As entradas do sistema (os microfones e os loopbacks), com a padrão e a de comunicação
    /// marcadas (lidas de novo a cada chamada).
    pub fn devices(ui: &Ui, id: ComponentId) -> Vec<crate::capture::InputDevice> {
        if let Some(m) = ui.get::<Microphone>(id) {
            *m.devices.borrow_mut() = None;
        }
        crate::capture::input_devices()
    }

    fn devices_json(&self) -> String {
        self.devices.borrow_mut().get_or_insert_with(|| crate::capture::format_input_devices(&crate::capture::input_devices())).clone()
    }

    fn set_devices_json(&mut self, _: String) {}

    fn options(&self) -> RecordOptions {
        RecordOptions { format: self.format, channels: self.channels.min(2) as u16 }
    }

    fn apply_monitor(&self) {
        if let Some(input) = self.input.borrow().as_ref() {
            let specs = if self.monitor.trim().is_empty() { Vec::new() } else { crate::output::parse_outputs(&self.monitor) };
            input.set_monitor(specs);
        }
    }

    /// Liga (ou religa, se o dispositivo mudou) ou desliga, conforme `active`.
    fn sync(&mut self, ctx: &mut EventCtx<'_>) {
        *self.input.borrow_mut() = None;
        *self.devices.borrow_mut() = None;
        *self.error.borrow_mut() = None;
        if self.active && !ctx.ui.design_mode() {
            // Android: sem a permissão, pede (sem travar a tela) e religa quando o usuário
            // responder.
            #[cfg(target_os = "android")]
            if !crate::android_camera::has_permission("android.permission.RECORD_AUDIO") {
                let (poster, id) = (ctx.ui.poster(), ctx.id);
                *self.error.borrow_mut() = Some(aylis_core::messages::t("aguardando a permissão do microfone"));
                std::thread::spawn(move || {
                    if crate::android_camera::ensure_permission("android.permission.RECORD_AUDIO") {
                        poster.post(move |ui| {
                            let _ = ui.set_prop(id, "active", false);
                            let _ = ui.set_prop(id, "active", true);
                        });
                    }
                });
                ctx.repaint();
                return;
            }
            match AudioInput::open(&self.device) {
                Ok(input) => {
                    *self.input.borrow_mut() = Some(input);
                    self.apply_monitor();
                }
                Err(e) => {
                    ctx.fire("on_error", EventArgs::Text(e.clone()));
                    *self.error.borrow_mut() = Some(e);
                }
            }
        }
        ctx.repaint();
    }

    /// Começa a gravar (liga o microfone, se preciso).
    pub fn record(ui: &mut Ui, id: ComponentId) -> Result<(), String> {
        if !ui.get::<Microphone>(id).is_some_and(|m| m.active) {
            let _ = ui.set_prop(id, "active", true);
        }
        let m = ui.get::<Microphone>(id).ok_or("não é um Microphone")?;
        if let Some(e) = m.error.borrow().clone() {
            return Err(e);
        }
        m.input.borrow().as_ref().ok_or("microfone desligado")?.start_recording();
        Ok(())
    }

    /// Para de gravar e salva em `path`, no `format` e nos `channels` do componente; devolve a
    /// duração (s).
    pub fn stop_recording(ui: &Ui, id: ComponentId, path: &std::path::Path) -> Result<f64, String> {
        ui.get::<Microphone>(id).ok_or("não é um Microphone")?.stop_into(path)
    }

    /// Pausa a gravação: o que entrar até o `resume_recording` não fica.
    pub fn pause_recording(ui: &Ui, id: ComponentId) -> Result<(), String> {
        ui.get::<Microphone>(id).ok_or("não é um Microphone")?.with_input(AudioInput::pause_recording)
    }

    /// Continua a gravação pausada.
    pub fn resume_recording(ui: &Ui, id: ComponentId) -> Result<(), String> {
        ui.get::<Microphone>(id).ok_or("não é um Microphone")?.with_input(AudioInput::resume_recording)
    }

    pub fn is_recording(ui: &Ui, id: ComponentId) -> bool {
        ui.get::<Microphone>(id).is_some_and(|m| m.input.borrow().as_ref().is_some_and(AudioInput::is_recording))
    }

    /// A gravação está pausada.
    pub fn is_recording_paused(ui: &Ui, id: ComponentId) -> bool {
        ui.get::<Microphone>(id).is_some_and(|m| m.input.borrow().as_ref().is_some_and(AudioInput::is_recording_paused))
    }

    fn with_input(&self, f: impl FnOnce(&AudioInput) -> Result<(), String>) -> Result<(), String> {
        let input = self.input.borrow();
        f(input.as_ref().ok_or_else(|| aylis_core::messages::t("microfone desligado"))?)
    }

    fn stop_into(&self, path: &std::path::Path) -> Result<f64, String> {
        let input = self.input.borrow();
        input.as_ref().ok_or_else(|| aylis_core::messages::t("microfone desligado"))?.stop_recording_as(path, self.options())
    }
}

impl Component for Microphone {
    fn class_name(&self) -> &'static str {
        "Microphone"
    }

    fn control(&self) -> Option<&ControlBase> {
        Some(&self.base)
    }

    fn control_mut(&mut self) -> Option<&mut ControlBase> {
        Some(&mut self.base)
    }

    properties! {
        device: String => "Behavior",
        active: bool => "Behavior",
        monitor: String as RecordList(&crate::OUTPUT_SPEC_RECORD) => "Behavior",
        channels: u32 => "Behavior",
        format: RecordFormat => "Behavior";
        events: on_error: String;
        computed: devices: String as RecordList(&crate::capture::INPUT_DEVICE_RECORD) => devices_json / set_devices_json
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("record", &[], None),
            MethodInfo::new("stop_recording", &[PropKind::String], Some(PropKind::Float)).params(&["path"]),
            MethodInfo::new("pause_recording", &[], None),
            MethodInfo::new("resume_recording", &[], None),
            MethodInfo::new("is_recording", &[], Some(PropKind::Bool)),
        ];
        METHODS
    }

    /// Pelo protocolo e nas outras linguagens (o Rust usa as funções do tipo).
    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        match method {
            "record" => {
                if !self.active {
                    self.active = true;
                    self.sync(ctx);
                }
                if let Some(e) = self.error.borrow().clone() {
                    return Err(e);
                }
                self.with_input(|i| {
                    i.start_recording();
                    Ok(())
                })?;
                ctx.repaint();
                Ok(PropValue::Null)
            }
            "stop_recording" => {
                let path = args.first().and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
                let seconds = self.stop_into(std::path::Path::new(&path))?;
                ctx.repaint();
                Ok(PropValue::Float(seconds))
            }
            "pause_recording" => self.with_input(AudioInput::pause_recording).map(|_| PropValue::Null),
            "resume_recording" => self.with_input(AudioInput::resume_recording).map(|_| PropValue::Null),
            "is_recording" => Ok(PropValue::Bool(self.input.borrow().as_ref().is_some_and(AudioInput::is_recording))),
            _ => Err(format!("Microphone não tem o método '{method}'")),
        }
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        match name {
            "active" | "device" => self.sync(ctx),
            "monitor" => self.apply_monitor(),
            _ => {}
        }
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let theme = ctx.theme;
        canvas.fill_rect(r, r.height / 2.0, &Brush::Solid(theme.color("background")));
        let level = self.input.borrow().as_ref().map_or(0.0, AudioInput::level);
        // Escala logarítmica: a fala comum fica no meio da barra.
        let shown = if level <= 0.0 { 0.0 } else { (1.0 + (level.max(0.001).log10() / 3.0)).clamp(0.0, 1.0) };
        let color = if shown > 0.9 { theme.color("danger") } else if shown > 0.7 { Color::rgb(0xF5, 0x9E, 0x0B) } else { theme.color("success") };
        if shown > 0.0 {
            canvas.fill_rect(RectF::new(r.x, r.y, r.width * shown, r.height), r.height / 2.0, &Brush::Solid(color));
        }
        let recording = self.input.borrow().as_ref().is_some_and(AudioInput::is_recording);
        if recording {
            canvas.fill_ellipse(RectF::new(r.right() - r.height + 6.0, r.y + 6.0, r.height - 12.0, r.height - 12.0), &Brush::Solid(theme.color("danger")));
        }
        if let Some(e) = self.error.borrow().as_ref() {
            let mut t = ctx.text_style();
            t.color = theme.color("danger");
            t.font.size = (t.font.size - 2.0).max(9.0);
            canvas.draw_text(&format!("⚠ {e}"), r.inflate(-6.0), &t);
        }
        // Ligado: o medidor anda (30 quadros por segundo bastam).
        if self.input.borrow().is_some() {
            ctx.request_frame_at(ctx.time + 1.0 / 30.0);
        }
        let _ = PointF::ZERO;
    }
}
