//! CodeEditor: o editor de código. É o [`Memo`] com o que um
//! editor de programação tem: as cores da linguagem, a calha com os números e os pontos de
//! parada, as sugestões e as dicas de um servidor de linguagem, desfazer e refazer, as
//! operações de linha do VS Code, vários cursores, dobrar blocos e o minimapa.
//!
//! O `Memo` comum fica só caixa de texto; o que é de código liga aqui. Por código, o texto, o
//! cursor e a seleção são os do `Memo` de dentro (`editor.memo`, ou `ui.get::<Memo>(id)`).
//!
//! Eventos próprios (além dos do `Memo`): `on_complete_request` (pediu sugestões: o índice
//! do cursor), `on_signature_request` (abriu um parêntese), `on_hover_index` (a palavra sob
//! o mouse; -1 fora) e `on_word_click` (Ctrl+clique numa palavra).

use aylis_core::{Component, properties};

use crate::Memo;

/// O prazo padrão para colorir uma linha longa: uns 10 ms, perto de meio quadro a 60 Hz.
pub const DEFAULT_LINE_BUDGET_MS: f64 = 10.0;

pub struct CodeEditor {
    pub memo: Memo,
    /// O prazo, em ms, para colorir cada linha longa (mais de 1024 bytes); passou, a linha fica
    /// na cor do texto e não é tentada de novo até mudar bastante (como no VS Code). A máquina
    /// lenta para antes da rápida. 0: sem prazo (o mesmo resultado em qualquer máquina, como
    /// nos testes de imagem).
    pub highlight_line_budget_ms: f64,
}

impl Default for CodeEditor {
    fn default() -> Self {
        let mut memo = Memo::default();
        memo.code_editing = true;
        memo.line_numbers = true;
        memo.want_tabs = true;
        memo.wrap = false;
        memo.folding = true;
        memo.minimap = true;
        Self { memo, highlight_line_budget_ms: DEFAULT_LINE_BUDGET_MS }
    }
}

impl CodeEditor {
    pub fn new(text: impl Into<String>) -> Self {
        let mut editor = Self::default();
        editor.memo.text = crate::TextBuffer::from(text.into());
        editor
    }

    /// A linguagem das cores (`rust`, `python`, `pascal`...; o `syntax` do `Memo`).
    pub fn with_syntax(mut self, syntax: &str) -> Self {
        self.memo.syntax = syntax.to_string();
        self
    }

    pub fn minimap(&self) -> bool {
        self.memo.minimap
    }

    pub fn set_minimap(&mut self, on: bool) {
        self.memo.minimap = on;
    }

    /// O tema de cores do código (`Dark+`, `Light+`, `Monokai`, `Dracula`, `One Dark`,
    /// `Solarized Dark`, `Solarized Light`, `GitHub Light`, `GitHub Dark`, `Nord`); vazio:
    /// segue o tema do app.
    pub fn color_theme(&self) -> String {
        self.memo.color_theme.clone()
    }

    pub fn set_color_theme(&mut self, name: String) {
        self.memo.color_theme = name;
    }

    pub fn folding(&self) -> bool {
        self.memo.folding
    }

    pub fn set_folding(&mut self, on: bool) {
        self.memo.folding = on;
        if !on {
            self.memo.unfold_all();
        }
    }

    /// O prazo de cada linha longa passa ao `Memo` de dentro (e o realce recomeça).
    fn sync_budget(&mut self, name: &str) {
        if name == "highlight_line_budget_ms" {
            self.memo.set_line_budget_ms(self.highlight_line_budget_ms);
        }
    }
}

impl Component for CodeEditor {
    fn class_name(&self) -> &'static str {
        "CodeEditor"
    }

    fn inner(&self) -> Option<&dyn Component> {
        Some(&self.memo)
    }

    fn inner_mut(&mut self) -> Option<&mut dyn Component> {
        Some(&mut self.memo)
    }

    properties! {
        highlight_line_budget_ms: f64 => "Behavior"
        ; events: on_word_click: String, on_complete_request: i64, on_signature_request: i64, on_hover_index: i64
        ; computed: minimap: bool => minimap / set_minimap,
            folding: bool => folding / set_folding,
            color_theme: String => color_theme / set_color_theme
        ; on_set: sync_budget
    }
}
