//! Taskbar: o botão do app na barra de tarefas do Windows. Progresso, indicador (número,
//! como os apps de mensagem), botões na miniatura (ao passar o mouse, como os de tocar e
//! pausar dos players) e tarefas no clique direito.

use std::any::Any;
use std::cell::RefCell;
use std::sync::Arc;

use aylis_core::{Color, Component, EventArgs, EventCtx, JumpTask, TaskbarEvent, TaskbarProgress, TaskbarSpec, ThumbButton, properties};

/// O botão do form na barra de tarefas. Não visual: fica no form, e vale para a janela dele.
pub struct Taskbar {
    /// A barra de progresso no botão: `none` (sem barra), `normal` (verde), `paused`
    /// (amarela), `error` (vermelha) ou `indeterminate` (anda sozinha, sem valor).
    pub progress: TaskbarProgress,
    /// 0 a 100.
    pub value: f32,
    /// Indicador sobre o ícone: vazio, `•` ou um número.
    pub badge: String,
    /// O que o leitor de tela diz do indicador (`3 mensagens novas`; vazio: o próprio `badge`).
    pub badge_description: String,
    /// A cor do fundo do indicador.
    pub badge_color: Color,
    /// Botões da miniatura (até 7), em JSON: `[{"icon": "play.png", "hint": "Tocar"}]`. O
    /// `icon` é um arquivo (dos assets ou do disco) ou um ícone do catálogo
    /// (`material:play_arrow`), desenhado no tamanho do sistema; `hidden` esconde o botão e
    /// `enabled: false` deixa cinza, sem clique.
    pub buttons: String,
    /// Tarefas do clique direito, em JSON: `[{"name": "Nova janela", "arguments": "--new"}]`.
    /// Abrem o próprio app com os argumentos (veja `std::env::args`).
    pub tasks: String,
    icons: RefCell<(String, Vec<Option<Arc<Vec<u8>>>>)>,
}

impl Default for Taskbar {
    fn default() -> Self {
        Self {
            progress: TaskbarProgress::None,
            value: 0.0,
            badge: String::new(),
            badge_description: String::new(),
            badge_color: Color::rgb(0xE5, 0x39, 0x35),
            buttons: String::new(),
            tasks: String::new(),
            icons: RefCell::default(),
        }
    }
}

/// Um botão da miniatura no JSON do `buttons` (o [`THUMB_BUTTON`]).
#[derive(serde::Deserialize)]
#[serde(default)]
struct ThumbButtonRecord {
    icon: String,
    hint: String,
    hidden: bool,
    enabled: bool,
}

impl Default for ThumbButtonRecord {
    fn default() -> Self {
        Self { icon: String::new(), hint: String::new(), hidden: false, enabled: true }
    }
}

/// Uma tarefa no JSON do `tasks` (o [`JUMP_TASK`]).
#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct JumpTaskRecord {
    name: String,
    arguments: String,
}

/// Um botão da miniatura do `Taskbar`: o ícone (um arquivo PNG ou um ícone do catálogo), a
/// dica, se está escondido e se aceita o clique.
pub const THUMB_BUTTON: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "ThumbButton",
    fields: &[("icon", aylis_core::PropKind::String), ("hint", aylis_core::PropKind::String), ("hidden", aylis_core::PropKind::Bool), ("enabled", aylis_core::PropKind::Bool)],
};

/// Uma tarefa do clique direito do `Taskbar`: o nome e os argumentos com que o app abre.
pub const JUMP_TASK: aylis_core::RecordInfo = aylis_core::RecordInfo { name: "JumpTask", fields: &[("name", aylis_core::PropKind::String), ("arguments", aylis_core::PropKind::String)] };

impl Taskbar {
    /// Lê os ícones dos botões (dos assets do app ou do disco), se o `buttons` mudou.
    fn load(&self, ui: Option<&aylis_core::Ui>) {
        if self.icons.borrow().0 == self.buttons {
            return;
        }
        let icons = crate::records::parse_list::<ThumbButtonRecord>(&self.buttons)
            .iter()
            .map(|b| {
                let file = b.icon.trim();
                if file.is_empty() {
                    return None;
                }
                ui.and_then(|ui| ui.services().resources.as_ref().and_then(|r| r.read(file))).or_else(|| std::fs::read(file).ok()).map(Arc::new)
            })
            .collect();
        *self.icons.borrow_mut() = (self.buttons.clone(), icons);
    }
}

impl Component for Taskbar {
    fn class_name(&self) -> &'static str {
        "Taskbar"
    }

    properties! {
        progress: TaskbarProgress => "Behavior",
        value: f32 => "Behavior",
        badge: String => "Appearance",
        badge_description: String => "Appearance",
        badge_color: Color => "Appearance",
        buttons: String as RecordList(&THUMB_BUTTON) => "Behavior",
        tasks: String as RecordList(&JUMP_TASK) => "Behavior";
        events: on_button: i64
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        if name == "buttons" {
            self.load(Some(ctx.ui));
        }
    }

    fn platform_hooks(&self) -> Option<&dyn aylis_core::PlatformHooks> {
        Some(self)
    }

    fn platform_hooks_mut(&mut self) -> Option<&mut dyn aylis_core::PlatformHooks> {
        Some(self)
    }

    fn message(&mut self, ctx: &mut EventCtx<'_>, message: &dyn Any) {
        if let Some(e) = message.downcast_ref::<TaskbarEvent>() {
            ctx.fire("on_button", EventArgs::Value((e.button as i64).into()));
        }
    }
}

impl aylis_core::PlatformHooks for Taskbar {
    fn taskbar(&self) -> Option<TaskbarSpec> {
        let buttons: Vec<ThumbButtonRecord> = crate::records::parse_list(&self.buttons);
        self.load(None);
        let icons = self.icons.borrow();
        Some(TaskbarSpec {
            progress: self.progress,
            value: self.value.clamp(0.0, 100.0),
            badge: self.badge.clone(),
            badge_description: self.badge_description.clone(),
            badge_color: self.badge_color,
            buttons: buttons
                .into_iter()
                .take(7)
                .enumerate()
                .map(|(i, b)| {
                    let icon = icons.1.get(i).cloned().flatten();
                    // Sem o arquivo, o nome vale como ícone do catálogo (`material:play_arrow`).
                    let icon_name = if icon.is_none() { b.icon.trim().to_string() } else { String::new() };
                    ThumbButton { icon, icon_name, tooltip: b.hint, hidden: b.hidden, enabled: b.enabled }
                })
                .collect(),
            tasks: crate::records::parse_list::<JumpTaskRecord>(&self.tasks)
                .into_iter()
                .filter(|t| !t.name.trim().is_empty())
                .map(|t| JumpTask { title: t.name, arguments: t.arguments })
                .collect(),
        })
    }
}
