//! O `BlockEditor`: texto com objetos entre os parágrafos (o cartão de um link, uma imagem, um
//! anexo). É uma composição: uma coluna que alterna trechos de `Memo` e cartões, e o `Memo`
//! de sempre não muda.
//!
//! - O cartão é um componente qualquer do app, ligado a uma chave (`insert_object`): sempre
//!   um bloco, sozinho na linha, entre dois trechos (que podem estar vazios).
//! - As setas passam de um trecho para o outro; o Backspace no começo de um trecho apaga o
//!   cartão de cima, e o Delete no fim apaga o de baixo (o `on_object_remove` avisa).
//! - A seleção atravessa os trechos (Shift com as setas, o arrasto do mouse, Ctrl+A); copiar
//!   leva só o texto.
//! - O desfazer (Ctrl+Z, Ctrl+Y) vale para o conjunto: o texto e os cartões.
//! - O cartão se arrasta para outro lugar entre os parágrafos.
//!
//! Os trechos e os cartões são filhos de verdade (o leitor de tela lê cada cartão pelo nome
//! dele, ou pela chave). No designer, o componente fica vazio: os trechos nascem em execução.

use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;

use aylis_core::{Align, Brush, Canvas, Component, ComponentId, ControlBase, EventArgs, EventCtx, Key, KeyEvent, PaintCtx, PointF, PointerEvent, PropValue, RectF, Stroke, TextAlign, Ui, properties};

use crate::{Memo, leaf_control};

/// O começo do `drag_data` de um cartão (o resto é a chave).
const DRAG_PREFIX: &str = "aylis-block:";
/// O espaço em cima e embaixo de cada cartão.
const CARD_GAP: f32 = 6.0;
/// Digitações separadas por mais que isto (em segundos) viram passos diferentes do desfazer.
const UNDO_PAUSE: f64 = 1.0;
/// Quantos passos o desfazer guarda.
const UNDO_LIMIT: usize = 200;

/// Uma parte do documento, na ordem: o texto de um trecho ou a chave de um cartão.
#[derive(Clone, Debug, PartialEq)]
enum Part {
    Text(String),
    Object(String),
}

/// Um bloco à vista: um trecho (`Memo`) ou um cartão (o componente do app).
#[derive(Clone, Debug)]
enum Block {
    Text(ComponentId),
    Object(String),
}

/// Um lugar no documento: o bloco (um trecho) e o caractere nele.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Pos {
    block: usize,
    index: usize,
}

/// Um passo do desfazer: as partes e onde estava o cursor.
#[derive(Clone, Debug, PartialEq)]
struct Snapshot {
    parts: Vec<Part>,
    caret: Pos,
}

/// Uma parte do documento no `document()`: `kind` é `text` (com o `text`) ou `object` (com a
/// `key`).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct BlockPart {
    pub kind: String,
    pub text: String,
    pub key: String,
}

/// O registro do [`BlockPart`] no acesso tipado.
pub const BLOCK_PART: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "BlockPart",
    fields: &[("kind", aylis_core::PropKind::String), ("text", aylis_core::PropKind::String), ("key", aylis_core::PropKind::String)],
};

/// Texto com objetos entre os parágrafos (veja o módulo).
pub struct BlockEditor {
    base: ControlBase,
    /// O texto apagado no documento vazio.
    pub placeholder: String,
    /// Só leitura: sem editar, apagar nem arrastar os cartões (copiar e selecionar valem).
    pub read_only: bool,
    blocks: Vec<Block>,
    /// Os cartões pela chave: o componente e a altura. Os apagados pelo teclado continuam
    /// aqui (escondidos), para o desfazer trazer de volta.
    objects: HashMap<String, (ComponentId, f32)>,
    /// A seleção que atravessa os trechos (âncora, cursor); `None`: a de dentro de um trecho.
    span: Option<(Pos, Pos)>,
    /// O trecho onde o botão do mouse apertou (o arrasto da seleção).
    pressed: Option<usize>,
    /// O último trecho com o cursor.
    last_block: usize,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    /// O documento depois da última mudança guardada (o que o próximo passo do desfazer volta).
    current: Option<Snapshot>,
    last_typing: f64,
    /// Onde os cartões selecionados estão (pintados por cima) e a linha de onde o cartão
    /// arrastado vai cair.
    marks: RefCell<Vec<RectF>>,
    drop_line: Option<f32>,
}

impl Default for BlockEditor {
    fn default() -> Self {
        let mut base = ControlBase::new(360.0, 200.0);
        base.set_auto_size(true).set_clip_children(true);
        BlockEditor {
            base,
            placeholder: String::new(),
            read_only: false,
            blocks: Vec::new(),
            objects: HashMap::new(),
            span: None,
            pressed: None,
            last_block: 0,
            undo: Vec::new(),
            redo: Vec::new(),
            current: None,
            last_typing: f64::NEG_INFINITY,
            marks: RefCell::new(Vec::new()),
            drop_line: None,
        }
    }
}

/// Roda `f` no `BlockEditor` `id` (de dentro dos eventos dos trechos). `None` se ele não
/// existe ou está ocupado (o próprio editor mexendo nos trechos).
fn with_editor<R>(ui: &mut Ui, id: ComponentId, f: impl FnOnce(&mut BlockEditor, &mut EventCtx<'_>) -> R) -> Option<R> {
    ui.with_component(id, |c, ctx| {
        let any: &mut dyn Any = c;
        any.downcast_mut::<BlockEditor>().map(|e| f(e, ctx))
    })
    .flatten()
}

fn memo_text(ui: &Ui, memo: ComponentId) -> String {
    ui.get::<Memo>(memo).map(|m| m.text.to_string()).unwrap_or_default()
}

/// Os caracteres de `a` a `b` do texto.
fn chars(text: &str, a: usize, b: usize) -> String {
    text.chars().skip(a).take(b.saturating_sub(a)).collect()
}

/// As partes sem dois textos seguidos (juntados como parágrafos), começando e terminando em
/// texto e com um texto entre dois objetos.
fn normalize(parts: Vec<Part>) -> Vec<Part> {
    let mut out: Vec<Part> = Vec::new();
    for part in parts {
        match (out.last_mut(), part) {
            // Um parágrafo vazio some na junta (sem linha em branco a mais).
            (Some(Part::Text(prev)), Part::Text(t)) => {
                if prev.is_empty() {
                    *prev = t;
                } else if !t.is_empty() {
                    prev.push('\n');
                    prev.push_str(&t);
                }
            }
            (Some(Part::Object(_)) | None, Part::Object(k)) => {
                out.push(Part::Text(String::new()));
                out.push(Part::Object(k));
            }
            (_, part) => out.push(part),
        }
    }
    if !matches!(out.last(), Some(Part::Text(_))) {
        out.push(Part::Text(String::new()));
    }
    out
}

impl BlockEditor {
    pub fn new() -> Self {
        Self::default()
    }

    // ------------------------------------------------------------------ o documento

    /// As partes como estão agora.
    fn parts(&self, ui: &Ui) -> Vec<Part> {
        self.blocks
            .iter()
            .map(|b| match b {
                Block::Text(m) => Part::Text(memo_text(ui, *m)),
                Block::Object(k) => Part::Object(k.clone()),
            })
            .collect()
    }

    fn memo(&self, block: usize) -> Option<ComponentId> {
        match self.blocks.get(block) {
            Some(Block::Text(m)) => Some(*m),
            _ => None,
        }
    }

    /// O trecho de `memo`.
    fn block_of(&self, memo: ComponentId) -> Option<usize> {
        self.blocks.iter().position(|b| matches!(b, Block::Text(m) if *m == memo))
    }

    fn last_text(&self) -> usize {
        self.blocks.len().saturating_sub(1)
    }

    /// O cursor: o do trecho com o foco, ou o do último que teve.
    fn caret(&self, ui: &Ui, id: ComponentId) -> Pos {
        let focused = ui.focused(ui.root_of(id)).and_then(|f| self.block_of(f));
        let block = focused.unwrap_or(self.last_block).min(self.last_text());
        let index = self.memo(block).and_then(|m| ui.get::<Memo>(m)).map_or(0, |m| m.anchor_caret().1);
        Pos { block, index }
    }

    fn snapshot(&self, ui: &Ui, id: ComponentId) -> Snapshot {
        Snapshot { parts: self.parts(ui), caret: self.caret(ui, id) }
    }

    /// Os trechos na primeira vez (em execução; no designer o componente fica vazio).
    fn ensure(&mut self, ctx: &mut EventCtx<'_>) {
        if self.blocks.is_empty() {
            self.apply(ctx, vec![Part::Text(String::new())], Pos::default(), false);
            self.current = Some(self.snapshot(ctx.ui, ctx.id));
        }
    }

    /// Um trecho novo, com os eventos que o editor acompanha.
    fn new_memo(&self, ctx: &mut EventCtx<'_>) -> ComponentId {
        let editor = ctx.id;
        let memo = ctx.ui.add(Memo::new(""), editor);
        let ui = &mut *ctx.ui;
        for (name, value) in [("wrap", PropValue::Bool(true)), ("plain", PropValue::Bool(true)), ("border", PropValue::Bool(false)), ("auto_size", PropValue::Bool(true))] {
            let _ = ui.set_prop(memo, name, value);
        }
        if let Some(cb) = ui.control_mut(memo) {
            cb.set_align(Align::Top);
        }
        ui.on(memo, "on_key_down", move |ui, sender, args| {
            let EventArgs::Key(event) = args else { return };
            let event = *event;
            if with_editor(ui, editor, |e, ctx| e.memo_key(ctx, sender, &event)).unwrap_or(false) {
                ui.refuse("");
            }
        });
        ui.on(memo, "on_key_press", move |ui, sender, args| {
            let Some(text) = args.text().map(str::to_string) else { return };
            if with_editor(ui, editor, |e, ctx| e.memo_press(ctx, sender, &text)).unwrap_or(false) {
                ui.refuse("");
            }
        });
        ui.on(memo, "on_change", move |ui, sender, _| {
            with_editor(ui, editor, |e, ctx| e.memo_changed(ctx, sender));
        });
        ui.on(memo, "on_pointer_down", move |ui, sender, _| {
            with_editor(ui, editor, |e, ctx| e.memo_pressed(ctx, sender));
        });
        ui.on(memo, "on_pointer_move", move |ui, sender, args| {
            let EventArgs::Pointer(event) = args else { return };
            let at = event.position;
            with_editor(ui, editor, |e, ctx| e.memo_dragged(ctx, sender, at));
        });
        ui.on(memo, "on_pointer_up", move |ui, _, _| {
            with_editor(ui, editor, |e, _| e.pressed = None);
        });
        memo
    }

    /// Monta os blocos das `parts` (os trechos que já existem são aproveitados) e põe o
    /// cursor em `caret`; `focus`: o trecho do cursor recebe o foco.
    fn apply(&mut self, ctx: &mut EventCtx<'_>, parts: Vec<Part>, caret: Pos, focus: bool) {
        let parts = normalize(parts.into_iter().filter(|p| !matches!(p, Part::Object(k) if !self.objects.contains_key(k))).collect());
        let mut memos: Vec<ComponentId> = self.blocks.iter().filter_map(|b| if let Block::Text(m) = b { Some(*m) } else { None }).collect();
        memos.reverse();
        let mut blocks = Vec::with_capacity(parts.len());
        let mut order = Vec::with_capacity(parts.len());
        for part in &parts {
            match part {
                Part::Text(text) => {
                    let memo = memos.pop().unwrap_or_else(|| self.new_memo(ctx));
                    if memo_text(ctx.ui, memo) != *text {
                        let _ = ctx.ui.set_prop(memo, "text", text.as_str());
                    }
                    blocks.push(Block::Text(memo));
                    order.push(memo);
                }
                Part::Object(key) => {
                    let (card, _) = self.objects[key];
                    if let Some(cb) = ctx.ui.control_mut(card) {
                        cb.set_visible(true);
                    }
                    blocks.push(Block::Object(key.clone()));
                    order.push(card);
                }
            }
        }
        for memo in memos {
            ctx.ui.free(memo);
        }
        // Os cartões que saíram ficam escondidos (o desfazer traz de volta).
        for (key, &(card, _)) in &self.objects {
            if !parts.iter().any(|p| matches!(p, Part::Object(k) if k == key)) {
                if let Some(cb) = ctx.ui.control_mut(card) {
                    cb.set_visible(false);
                }
            }
        }
        for (i, &child) in order.iter().enumerate() {
            let _ = ctx.ui.set_child_index(child, i);
        }
        self.blocks = blocks;
        self.span = None;
        self.sync_placeholder(ctx.ui);
        let caret = Pos { block: caret.block.min(self.last_text()), index: caret.index };
        let caret = if self.memo(caret.block).is_some() { caret } else { Pos { block: caret.block + 1, index: 0 } };
        self.last_block = caret.block;
        if let Some(memo) = self.memo(caret.block) {
            if let Some(m) = ctx.ui.get_mut::<Memo>(memo) {
                let index = caret.index.min(m.char_count());
                m.select(index, index);
            }
            if focus {
                ctx.ui.set_focus(memo);
            }
        }
        self.show_span(ctx.ui);
        ctx.invalidate();
        ctx.repaint();
    }

    /// O `placeholder` só no documento vazio (um trecho só), e o `read_only` em todos.
    fn sync_placeholder(&self, ui: &mut Ui) {
        let alone = self.blocks.len() == 1;
        for (i, block) in self.blocks.iter().enumerate() {
            if let Block::Text(m) = block {
                let text = if alone && i == 0 { self.placeholder.as_str() } else { "" };
                let _ = ui.set_prop(*m, "placeholder", text);
                let _ = ui.set_prop(*m, "read_only", self.read_only);
            }
        }
    }

    /// Uma mudança na estrutura (cartão entrou, saiu, mudou de lugar; texto apagado entre
    /// trechos): o estado de antes vai para o desfazer, e o app é avisado.
    fn change(&mut self, ctx: &mut EventCtx<'_>, parts: Vec<Part>, caret: Pos) {
        self.remember(ctx);
        self.apply(ctx, parts, caret, true);
        self.current = Some(self.snapshot(ctx.ui, ctx.id));
        self.last_typing = f64::NEG_INFINITY;
        ctx.fire("on_change", EventArgs::None);
    }

    /// Guarda o documento de antes no desfazer.
    fn remember(&mut self, ctx: &mut EventCtx<'_>) {
        let before = self.current.take().unwrap_or_else(|| self.snapshot(ctx.ui, ctx.id));
        self.undo.push(before);
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Um trecho mudou pelo teclado: digitações seguidas viram um passo só.
    fn memo_changed(&mut self, ctx: &mut EventCtx<'_>, memo: ComponentId) {
        if let Some(block) = self.block_of(memo) {
            self.last_block = block;
        }
        let now = ctx.ui.time();
        if now - self.last_typing > UNDO_PAUSE || self.undo.is_empty() {
            self.remember(ctx);
        } else {
            self.redo.clear();
        }
        self.last_typing = now;
        self.current = Some(self.snapshot(ctx.ui, ctx.id));
        self.sync_placeholder(ctx.ui);
        ctx.fire("on_change", EventArgs::None);
    }

    /// Desfaz (`back`) ou refaz um passo do conjunto. `false` se não havia.
    pub fn step(&mut self, ctx: &mut EventCtx<'_>, back: bool) -> bool {
        let popped = if back { self.undo.pop() } else { self.redo.pop() };
        let Some(state) = popped else { return false };
        let now = self.snapshot(ctx.ui, ctx.id);
        if back { self.redo.push(now) } else { self.undo.push(now) }
        self.apply(ctx, state.parts.clone(), state.caret, true);
        self.current = Some(state);
        self.last_typing = f64::NEG_INFINITY;
        ctx.fire("on_change", EventArgs::None);
        true
    }

    // ------------------------------------------------------------------ os cartões

    /// Põe o componente `card` como cartão de chave `key`, com a altura `height`, no cursor
    /// (o trecho do cursor se divide ali). O cartão passa a ser filho do editor.
    pub fn insert_object(&mut self, ctx: &mut EventCtx<'_>, key: &str, card: ComponentId, height: f32) -> Result<(), String> {
        if key.is_empty() {
            return Err("a chave do cartão não pode ser vazia".into());
        }
        if self.objects.get(key).is_some_and(|&(c, _)| ctx.ui.contains(c)) {
            return Err(format!("já há um cartão com a chave '{key}'"));
        }
        if !ctx.ui.contains(card) || card == ctx.id {
            return Err("o cartão não existe".into());
        }
        self.ensure(ctx);
        ctx.ui.set_parent(card, Some(ctx.id)).map_err(|e| e.to_string())?;
        let height = if height > 0.0 { height } else { ctx.ui.control(card).map_or(80.0, |cb| cb.height()) };
        if let Some(cb) = ctx.ui.control_mut(card) {
            cb.set_align(Align::Top).set_height(height).set_margins([0.0, CARD_GAP, 0.0, CARD_GAP]).set_draggable(!self.read_only);
            if cb.accessible_name().is_empty() {
                cb.set_accessible_name(key);
            }
        }
        let _ = ctx.ui.set_prop(card, "drag_data", format!("{DRAG_PREFIX}{key}"));
        self.objects.insert(key.to_string(), (card, height));
        let caret = self.caret(ctx.ui, ctx.id);
        let mut parts = self.parts(ctx.ui);
        let Part::Text(text) = parts[caret.block].clone() else { return Ok(()) };
        let (before, after) = split_paragraph(&text, caret.index);
        parts.splice(caret.block..=caret.block, [Part::Text(before), Part::Object(key.to_string()), Part::Text(after)]);
        self.change(ctx, parts, Pos { block: caret.block + 2, index: 0 });
        Ok(())
    }

    /// Tira o cartão `key` (o componente é liberado; o desfazer não o traz de volta). `false`
    /// se não havia.
    pub fn remove_object(&mut self, ctx: &mut EventCtx<'_>, key: &str) -> bool {
        let Some((card, _)) = self.objects.remove(key) else { return false };
        let caret = self.caret(ctx.ui, ctx.id);
        // O cursor depois do cartão anda junto com o trecho que se junta ao de cima.
        let at = match self.blocks.iter().position(|b| matches!(b, Block::Object(k) if k == key)) {
            Some(object) if object + 1 == caret.block => Pos { block: object - 1, index: joined_at(self.text_len(ctx.ui, object - 1)) + caret.index },
            Some(object) if object < caret.block => Pos { block: caret.block - 2, index: caret.index },
            _ => caret,
        };
        let parts: Vec<Part> = self.parts(ctx.ui).into_iter().filter(|p| !matches!(p, Part::Object(k) if k == key)).collect();
        // Os passos guardados esquecem o cartão (o componente sai de vez).
        for state in self.undo.iter_mut().chain(self.redo.iter_mut()).chain(self.current.iter_mut()) {
            state.parts = normalize(state.parts.drain(..).filter(|p| !matches!(p, Part::Object(k) if k == key)).collect());
            state.caret.block = state.caret.block.min(state.parts.len().saturating_sub(1));
        }
        self.apply(ctx, parts, at, false);
        ctx.ui.free(card);
        self.current = Some(self.snapshot(ctx.ui, ctx.id));
        ctx.fire("on_change", EventArgs::None);
        true
    }

    /// As chaves dos cartões, na ordem do documento.
    pub fn object_keys(&self) -> Vec<String> {
        self.blocks.iter().filter_map(|b| if let Block::Object(k) = b { Some(k.clone()) } else { None }).collect()
    }

    /// Os trechos e os cartões, na ordem.
    pub fn document(&self, ui: &Ui) -> Vec<BlockPart> {
        self.parts(ui)
            .into_iter()
            .map(|p| match p {
                Part::Text(text) => BlockPart { kind: "text".into(), text, key: String::new() },
                Part::Object(key) => BlockPart { kind: "object".into(), text: String::new(), key },
            })
            .collect()
    }

    /// Insere texto no cursor (troca a seleção de dentro do trecho).
    pub fn insert_text(&mut self, ctx: &mut EventCtx<'_>, text: &str) {
        self.ensure(ctx);
        if self.span.is_some() {
            self.delete_span(ctx);
        }
        let caret = self.caret(ctx.ui, ctx.id);
        let Some(memo) = self.memo(caret.block) else { return };
        self.remember(ctx);
        if let Some(m) = ctx.ui.get_mut::<Memo>(memo) {
            m.insert_text(text);
        }
        self.current = Some(self.snapshot(ctx.ui, ctx.id));
        self.last_typing = f64::NEG_INFINITY;
        self.sync_placeholder(ctx.ui);
        ctx.invalidate();
        ctx.fire("on_change", EventArgs::None);
    }

    /// Tira o cartão do bloco `object` (o teclado), juntando os trechos em volta.
    fn drop_object(&mut self, ctx: &mut EventCtx<'_>, object: usize, caret: Pos) {
        let Some(Block::Object(key)) = self.blocks.get(object).cloned() else { return };
        let mut parts = self.parts(ctx.ui);
        parts.remove(object);
        self.change(ctx, parts, caret);
        ctx.fire("on_object_remove", EventArgs::Text(key));
    }

    // ------------------------------------------------------------------ o teclado

    /// Uma tecla num trecho. `true`: tratada aqui (o trecho não recebe).
    fn memo_key(&mut self, ctx: &mut EventCtx<'_>, memo: ComponentId, event: &KeyEvent) -> bool {
        let Some(block) = self.block_of(memo) else { return false };
        self.last_block = block;
        let m = event.modifiers;
        let ctrl = m.ctrl || m.meta;
        // O desfazer do conjunto.
        match event.key {
            Key::Char('z' | 'Z' | 'y' | 'Y') if ctrl && !m.alt => {
                // Ctrl+Z desfaz; Ctrl+Y e Ctrl+Shift+Z refazem.
                if !self.read_only {
                    let back = matches!(event.key, Key::Char('z' | 'Z')) && !m.shift;
                    self.step(ctx, back);
                }
                return true;
            }
            Key::Char('a') if ctrl => {
                let end = self.last_text();
                let len = self.memo(end).and_then(|m| ctx.ui.get::<Memo>(m)).map_or(0, |m| m.char_count());
                self.set_span(ctx, Pos { block: 0, index: 0 }, Pos { block: end, index: len });
                return true;
            }
            _ => {}
        }
        if let Some((anchor, caret)) = self.span {
            return self.span_key(ctx, anchor, caret, event);
        }
        let Some((a, c, len, first_line, last_line)) = ctx.ui.get::<Memo>(memo).map(|t| {
            let (a, c) = t.anchor_caret();
            (a, c, t.char_count(), t.caret_line() <= 1, t.caret_line() >= t.line_count())
        }) else {
            return false;
        };
        let prev = block.checked_sub(2);
        let next = (block + 2 < self.blocks.len()).then_some(block + 2);
        let collapsed = a == c;
        match event.key {
            // O Shift atravessando a borda do trecho: a seleção passa para o vizinho.
            Key::Left | Key::Up if m.shift && !ctrl && (c == 0 || (event.key == Key::Up && first_line)) => {
                let Some(p) = prev else { return false };
                let plen = self.text_len(ctx.ui, p);
                self.set_span(ctx, Pos { block, index: a }, Pos { block: p, index: plen });
                true
            }
            Key::Right | Key::Down if m.shift && !ctrl && (c == len || (event.key == Key::Down && last_line)) => {
                let Some(n) = next else { return false };
                self.set_span(ctx, Pos { block, index: a }, Pos { block: n, index: 0 });
                true
            }
            // Sem Shift: o cursor passa para o trecho vizinho.
            Key::Left if !m.shift && !ctrl && collapsed && c == 0 => self.move_to(ctx, prev.map(|p| Pos { block: p, index: self.text_len(ctx.ui, p) })),
            Key::Up if !m.shift && !ctrl && first_line => self.move_to(ctx, prev.map(|p| Pos { block: p, index: self.text_len(ctx.ui, p) })),
            Key::Right if !m.shift && !ctrl && collapsed && c == len => self.move_to(ctx, next.map(|n| Pos { block: n, index: 0 })),
            Key::Down if !m.shift && !ctrl && last_line => self.move_to(ctx, next.map(|n| Pos { block: n, index: 0 })),
            // O Backspace no começo apaga o cartão de cima; o Delete no fim, o de baixo.
            Key::Backspace if !self.read_only && collapsed && c == 0 && block > 0 => {
                let plen = self.text_len(ctx.ui, block - 2);
                self.drop_object(ctx, block - 1, Pos { block: block - 2, index: joined_at(plen) });
                true
            }
            Key::Delete if !self.read_only && collapsed && c == len && block + 1 < self.blocks.len() => {
                self.drop_object(ctx, block + 1, Pos { block, index: c });
                true
            }
            _ => false,
        }
    }

    fn text_len(&self, ui: &Ui, block: usize) -> usize {
        self.memo(block).and_then(|m| ui.get::<Memo>(m)).map_or(0, |m| m.char_count())
    }

    /// O cursor vai para `to` (se há para onde ir). Sempre tratada: na borda do documento a
    /// tecla não faz nada.
    fn move_to(&mut self, ctx: &mut EventCtx<'_>, to: Option<Pos>) -> bool {
        let Some(to) = to else { return false };
        if let Some(memo) = self.memo(to.block) {
            if let Some(m) = ctx.ui.get_mut::<Memo>(memo) {
                m.select(to.index, to.index);
            }
            ctx.ui.set_focus(memo);
            self.last_block = to.block;
        }
        true
    }

    /// Com a seleção atravessando os trechos.
    fn span_key(&mut self, ctx: &mut EventCtx<'_>, anchor: Pos, caret: Pos, event: &KeyEvent) -> bool {
        let m = event.modifiers;
        let ctrl = m.ctrl || m.meta;
        let (start, end) = (anchor.min(caret), anchor.max(caret));
        match event.key {
            Key::Left | Key::Right | Key::Up | Key::Down if m.shift => {
                let forward = matches!(event.key, Key::Right | Key::Down);
                let len = self.text_len(ctx.ui, caret.block);
                let to = match (forward, event.key) {
                    (true, Key::Right) if caret.index < len => Pos { index: caret.index + 1, ..caret },
                    (false, Key::Left) if caret.index > 0 => Pos { index: caret.index - 1, ..caret },
                    (true, _) if caret.block + 2 < self.blocks.len() => Pos { block: caret.block + 2, index: 0 },
                    (false, _) if caret.block >= 2 => Pos { block: caret.block - 2, index: self.text_len(ctx.ui, caret.block - 2) },
                    _ => caret,
                };
                self.set_span(ctx, anchor, to);
                true
            }
            Key::Left | Key::Up => {
                self.clear_span(ctx.ui);
                self.move_to(ctx, Some(start))
            }
            Key::Right | Key::Down => {
                self.clear_span(ctx.ui);
                self.move_to(ctx, Some(end))
            }
            Key::Char('c' | 'C') if ctrl => {
                let text = self.span_text(ctx.ui);
                aylis_core::clipboard::set_text(ctx.ui, &text);
                true
            }
            Key::Char('x' | 'X') if ctrl => {
                let text = self.span_text(ctx.ui);
                aylis_core::clipboard::set_text(ctx.ui, &text);
                if !self.read_only {
                    self.delete_span(ctx);
                }
                true
            }
            Key::Backspace | Key::Delete => {
                if !self.read_only {
                    self.delete_span(ctx);
                }
                true
            }
            Key::Escape => {
                self.clear_span(ctx.ui);
                true
            }
            Key::Shift | Key::Control | Key::Alt | Key::Meta => false,
            _ => {
                self.clear_span(ctx.ui);
                false
            }
        }
    }

    /// Um caractere digitado com a seleção atravessando os trechos: ela sai e o caractere
    /// entra no lugar.
    fn memo_press(&mut self, ctx: &mut EventCtx<'_>, _memo: ComponentId, text: &str) -> bool {
        if self.span.is_none() || self.read_only {
            return false;
        }
        self.delete_span(ctx);
        let caret = self.caret(ctx.ui, ctx.id);
        if let Some(m) = self.memo(caret.block).and_then(|memo| ctx.ui.get_mut::<Memo>(memo)) {
            m.insert_text(text);
        }
        self.current = Some(self.snapshot(ctx.ui, ctx.id));
        ctx.fire("on_change", EventArgs::None);
        true
    }

    // ------------------------------------------------------------------ a seleção entre trechos

    fn set_span(&mut self, ctx: &mut EventCtx<'_>, anchor: Pos, caret: Pos) {
        self.span = (anchor.block != caret.block).then_some((anchor, caret));
        if self.span.is_none() {
            if let Some(m) = self.memo(caret.block).and_then(|memo| ctx.ui.get_mut::<Memo>(memo)) {
                m.select(anchor.index, caret.index);
            }
        }
        self.show_span(ctx.ui);
        if let Some(memo) = self.memo(caret.block) {
            ctx.ui.set_focus(memo);
            self.last_block = caret.block;
        }
        ctx.repaint();
    }

    fn clear_span(&mut self, ui: &mut Ui) {
        if self.span.take().is_some() {
            self.show_span(ui);
        }
    }

    /// Cada trecho mostra a parte dele da seleção (também sem o foco), e os cartões dentro
    /// dela são marcados.
    fn show_span(&self, ui: &mut Ui) {
        let range = self.span.map(|(a, c)| (a.min(c), a.max(c)));
        let mut marks = Vec::new();
        for (i, block) in self.blocks.iter().enumerate() {
            let inside = range.is_some_and(|(s, e)| i >= s.block && i <= e.block);
            match block {
                Block::Text(memo) => {
                    let Some(m) = ui.get_mut::<Memo>(*memo) else { continue };
                    m.keep_selection = inside;
                    if let Some((s, e)) = range.filter(|_| inside) {
                        let len = m.char_count();
                        let from = if i == s.block { s.index } else { 0 };
                        let to = if i == e.block { e.index } else { len };
                        // A âncora no fim de onde a seleção começou.
                        if Some(i) == self.span.map(|(_, c)| c.block) && self.span.is_some_and(|(a, c)| c < a) {
                            m.select(to, from);
                        } else {
                            m.select(from, to);
                        }
                    }
                }
                Block::Object(key) => {
                    if inside && let Some(r) = self.objects.get(key).and_then(|&(c, _)| ui.control(c)).map(|cb| cb.bounds()) {
                        marks.push(r);
                    }
                }
            }
        }
        *self.marks.borrow_mut() = marks;
    }

    /// O texto da seleção entre trechos (os cartões ficam de fora), com os trechos em
    /// parágrafos.
    fn span_text(&self, ui: &Ui) -> String {
        let Some((a, c)) = self.span else { return String::new() };
        let (s, e) = (a.min(c), a.max(c));
        let mut pieces = Vec::new();
        for block in s.block..=e.block {
            let Some(memo) = self.memo(block) else { continue };
            let text = memo_text(ui, memo);
            let len = text.chars().count();
            let from = if block == s.block { s.index } else { 0 };
            let to = if block == e.block { e.index } else { len };
            pieces.push(chars(&text, from, to));
        }
        pieces.join("\n")
    }

    /// Apaga a seleção entre trechos (os cartões dentro dela saem; o desfazer os traz).
    fn delete_span(&mut self, ctx: &mut EventCtx<'_>) {
        let Some((a, c)) = self.span.take() else { return };
        let (s, e) = (a.min(c), a.max(c));
        let mut parts = self.parts(ctx.ui);
        let (Part::Text(first), Part::Text(last)) = (parts[s.block].clone(), parts[e.block].clone()) else { return };
        let joined = format!("{}{}", chars(&first, 0, s.index), chars(&last, e.index, usize::MAX));
        parts.splice(s.block..=e.block, [Part::Text(joined)]);
        self.change(ctx, parts, s);
    }

    // ------------------------------------------------------------------ o mouse

    fn memo_pressed(&mut self, ctx: &mut EventCtx<'_>, memo: ComponentId) {
        self.pressed = self.block_of(memo);
        if let Some(block) = self.pressed {
            self.last_block = block;
        }
        self.clear_span(ctx.ui);
    }

    /// O arrasto da seleção que começou num trecho passou para outro.
    fn memo_dragged(&mut self, ctx: &mut EventCtx<'_>, memo: ComponentId, at: PointF) {
        let Some(from) = self.pressed else { return };
        let Some(origin) = ctx.ui.control(memo).map(|cb| cb.bounds()) else { return };
        let p = PointF::new(at.x + origin.x, at.y + origin.y);
        let Some(target) = self.text_block_at(ctx.ui, p.y) else { return };
        if target == from {
            if self.span.is_some() {
                self.clear_span(ctx.ui);
            }
            return;
        }
        let Some(target_memo) = self.memo(target) else { return };
        let r = ctx.ui.control(target_memo).map(|cb| cb.bounds()).unwrap_or_default();
        let index = ctx.ui.get::<Memo>(target_memo).map_or(0, |m| m.index_at_point(ctx.ui, PointF::new(p.x - r.x, p.y - r.y)));
        let anchor = self.span.map(|(a, _)| a).unwrap_or_else(|| {
            let a = self.memo(from).and_then(|m| ctx.ui.get::<Memo>(m)).map_or(0, |m| m.anchor_caret().0);
            Pos { block: from, index: a }
        });
        self.span = Some((anchor, Pos { block: target, index }));
        self.show_span(ctx.ui);
        ctx.repaint();
    }

    /// O trecho na altura `y` (do editor): o de cima ou o de baixo de um cartão, pela metade.
    fn text_block_at(&self, ui: &Ui, y: f32) -> Option<usize> {
        for (i, block) in self.blocks.iter().enumerate() {
            let id = match block {
                Block::Text(m) => *m,
                Block::Object(k) => self.objects.get(k)?.0,
            };
            let r = ui.control(id)?.bounds();
            if y < r.bottom() + if matches!(block, Block::Object(_)) { CARD_GAP } else { 0.0 } {
                return Some(match block {
                    Block::Text(_) => i,
                    Block::Object(_) if y < r.y + r.height / 2.0 => i - 1,
                    Block::Object(_) => i + 1,
                });
            }
        }
        Some(self.last_text())
    }

    /// Onde o cartão arrastado cai, na altura `y`: o trecho e o parágrafo (o começo da linha
    /// sob o ponto, ou a ponta do trecho perto de um cartão) e a altura da linha que mostra.
    fn drop_place(&self, ui: &Ui, p: PointF) -> Option<(Pos, f32)> {
        let block = self.text_block_at(ui, p.y)?;
        let memo = self.memo(block)?;
        let r = ui.control(memo)?.bounds();
        let m = ui.get::<Memo>(memo)?;
        let text = m.text.to_string();
        if p.y < r.y {
            return Some((Pos { block, index: 0 }, r.y - CARD_GAP / 2.0));
        }
        if p.y >= r.bottom() {
            return Some((Pos { block, index: text.chars().count() }, r.bottom() + CARD_GAP / 2.0));
        }
        // O começo da linha (do parágrafo) sob o ponto, ou o da próxima na metade de baixo.
        let index = m.index_at_point(ui, PointF::new(p.x - r.x, p.y - r.y));
        let chars: Vec<char> = text.chars().collect();
        let start = chars[..index.min(chars.len())].iter().rposition(|&c| c == '\n').map_or(0, |i| i + 1);
        let lines_before = chars[..start].iter().filter(|&&c| c == '\n').count();
        let total = chars.iter().filter(|&&c| c == '\n').count() + 1;
        let line_h = r.height / total as f32;
        let mid = r.y + line_h * (lines_before as f32 + 0.5);
        let (index, y) = if p.y > mid {
            let next = chars[start..].iter().position(|&c| c == '\n').map_or(chars.len(), |i| start + i + 1);
            (next, r.y + line_h * (lines_before as f32 + 1.0))
        } else {
            (start, r.y + line_h * lines_before as f32)
        };
        Some((Pos { block, index }, y))
    }

    /// Move o cartão `key` para o parágrafo `to`.
    fn move_object(&mut self, ctx: &mut EventCtx<'_>, key: &str, to: Pos) {
        let Some(from) = self.blocks.iter().position(|b| matches!(b, Block::Object(k) if k == key)) else { return };
        let mut parts = self.parts(ctx.ui);
        let Part::Text(text) = parts[to.block].clone() else { return };
        // O lugar de onde saiu e o de onde vai: no mesmo ponto, nada muda.
        let len = text.chars().count();
        if (to.block == from + 1 && to.index == 0) || (to.block + 1 == from && to.index == len) {
            return;
        }
        let (before, after) = split_paragraph(&text, to.index);
        parts.splice(to.block..=to.block, [Part::Text(before), Part::Object(key.to_string()), Part::Text(after)]);
        // O cartão antigo (o índice andou dois se o novo entrou antes dele).
        let old = if to.block < from { from + 2 } else { from };
        parts.remove(old);
        let parts = normalize(parts);
        let block = parts.iter().position(|p| matches!(p, Part::Object(k) if k == key)).map_or(0, |i| i + 1);
        self.change(ctx, parts, Pos { block, index: 0 });
    }

    fn invoke_method(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        let text = |i: usize| args.get(i).and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
        match method {
            "insert_object" => {
                let card = match args.get(1) {
                    Some(PropValue::Component(Some(c))) => *c,
                    _ => return Err("insert_object: o segundo argumento é o componente do cartão".into()),
                };
                let height = args.get(2).and_then(|v| v.to_f64().ok()).unwrap_or(0.0) as f32;
                self.insert_object(ctx, &text(0), card, height)?;
            }
            "remove_object" => return Ok(self.remove_object(ctx, &text(0)).into()),
            "object_keys" => return Ok(PropValue::String(self.object_keys().join(";"))),
            "document" => return Ok(PropValue::String(crate::records::to_json(&self.document(ctx.ui)))),
            "insert_text" => self.insert_text(ctx, &text(0)),
            "undo" => return Ok(self.step(ctx, true).into()),
            "redo" => return Ok(self.step(ctx, false).into()),
            _ => return Err(format!("BlockEditor não tem o método '{method}'")),
        }
        Ok(PropValue::Null)
    }
}

/// Onde o texto de baixo começa depois de juntado a um de `prev_len` caracteres (veja o
/// `normalize`: com a quebra de linha, ou sem ela se o de cima está vazio).
fn joined_at(prev_len: usize) -> usize {
    if prev_len == 0 { 0 } else { prev_len + 1 }
}

/// Divide o texto no caractere `index` como dois parágrafos (a quebra de linha da divisa sai).
fn split_paragraph(text: &str, index: usize) -> (String, String) {
    let len = text.chars().count();
    let index = index.min(len);
    let mut before = chars(text, 0, index);
    let mut after = chars(text, index, len);
    if before.ends_with('\n') {
        before.pop();
    } else if after.starts_with('\n') {
        after.remove(0);
    }
    (before, after)
}

impl Component for BlockEditor {
    leaf_control!("BlockEditor");

    fn drag_drop(&self) -> Option<&dyn aylis_core::DragDrop> {
        Some(self)
    }

    fn drag_drop_mut(&mut self) -> Option<&mut dyn aylis_core::DragDrop> {
        Some(self)
    }

    properties! {
        placeholder: String => "Appearance",
        read_only: bool => "Behavior";
        events: on_change: (), on_object_remove: String
    }

    fn methods(&self) -> &'static [aylis_core::MethodInfo] {
        use aylis_core::{MethodInfo, PropKind};
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("insert_object", &[PropKind::String, PropKind::Component, PropKind::Float], None).params(&["key", "component", "height"]),
            MethodInfo::new("remove_object", &[PropKind::String], Some(PropKind::Bool)).params(&["key"]),
            MethodInfo::new("object_keys", &[], Some(PropKind::List)),
            MethodInfo::new("document", &[], Some(PropKind::RecordList(&BLOCK_PART))),
            MethodInfo::new("insert_text", &[PropKind::String], None).params(&["text"]),
            MethodInfo::new("undo", &[], Some(PropKind::Bool)),
            MethodInfo::new("redo", &[], Some(PropKind::Bool)),
        ];
        METHODS
    }

    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        self.invoke_method(ctx, method, args)
    }

    fn resized(&mut self, ctx: &mut EventCtx<'_>) {
        if !ctx.ui.design_mode() {
            self.ensure(ctx);
        }
        self.show_span(ctx.ui);
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        if matches!(name, "placeholder" | "read_only") {
            self.sync_placeholder(ctx.ui);
            for &(card, _) in self.objects.values() {
                if let Some(cb) = ctx.ui.control_mut(card) {
                    cb.set_draggable(!self.read_only);
                }
            }
        }
    }

    /// O clique embaixo do último trecho põe o cursor no fim.
    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, _event: &PointerEvent) {
        if ctx.ui.design_mode() {
            return;
        }
        self.ensure(ctx);
        let last = self.last_text();
        let len = self.text_len(ctx.ui, last);
        self.clear_span(ctx.ui);
        self.move_to(ctx, Some(Pos { block: last, index: len }));
    }

    fn notification(&mut self, freed: ComponentId) {
        self.objects.retain(|_, (c, _)| *c != freed);
        if self.blocks.iter().any(|b| matches!(b, Block::Text(m) if *m == freed)) {
            self.blocks.retain(|b| !matches!(b, Block::Text(m) if *m == freed));
        }
        self.blocks.retain(|b| !matches!(b, Block::Object(k) if !self.objects.contains_key(k)));
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        // O fundo do conjunto (o `fill` do controle, senão o do tema); os trechos são
        // transparentes por cima.
        let fill = ctx.colors.fill.unwrap_or(ctx.style.fill);
        canvas.fill_rect(ctx.rect, ctx.style.radius, &Brush::Solid(fill));
        // No designer (sem trechos): o texto apagado, para o componente não sumir.
        if self.blocks.is_empty() && !self.placeholder.is_empty() {
            let mut style = ctx.text_style();
            style.color = ctx.theme.color("text_muted");
            style.v_align = TextAlign::Leading;
            canvas.draw_text(&self.placeholder, RectF::new(4.0, 4.0, (ctx.rect.width - 8.0).max(0.0), (ctx.rect.height - 8.0).max(0.0)), &style);
        }
    }

    /// Por cima dos filhos: os cartões da seleção e a linha onde o cartão arrastado cai.
    fn paint_after(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let selection = ctx.theme.color("selection");
        for r in self.marks.borrow().iter() {
            canvas.fill_rect(*r, 6.0, &Brush::Solid(selection.with_opacity(0.45)));
        }
        if let Some(y) = self.drop_line {
            let accent = ctx.theme.color("primary");
            canvas.draw_line(PointF::new(4.0, y), PointF::new((ctx.rect.width - 4.0).max(4.0), y), &Stroke::new(accent, 2.0));
        }
    }
}

impl aylis_core::DragDrop for BlockEditor {
    fn drop_accepts(&self, _ui: &Ui, _id: ComponentId, data: &str) -> bool {
        !self.read_only && data.strip_prefix(DRAG_PREFIX).is_some_and(|k| self.objects.contains_key(k))
    }

    fn drop_hover(&mut self, ctx: &mut EventCtx<'_>, _data: &str, position: PointF) {
        self.drop_line = self.drop_place(ctx.ui, position).map(|(_, y)| y);
        ctx.repaint();
    }

    fn drop_leave(&mut self, ctx: &mut EventCtx<'_>) {
        self.drop_line = None;
        ctx.repaint();
    }

    fn drop_receive(&mut self, ctx: &mut EventCtx<'_>, data: &str, position: PointF) {
        self.drop_line = None;
        let Some(key) = data.strip_prefix(DRAG_PREFIX).map(str::to_string) else { return };
        if let Some((to, _)) = self.drop_place(ctx.ui, position) {
            self.move_object(ctx, &key, to);
        }
        ctx.repaint();
    }
}
