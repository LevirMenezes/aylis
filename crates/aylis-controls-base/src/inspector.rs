//! [`PropertyInspector`]: as propriedades de outro componente, com um editor para cada tipo.

use std::any::Any;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, Ordering};

use aylis_core::activity::{Activity, ObserverId};
use aylis_core::{Align, Bounds, Color, Component, ComponentId, EventArgs, EventCtx, Key, MethodInfo, PropInfo, PropKind, PropValue, Ui, properties};

use crate::{CheckBox, ColorEdit, ComboBox, Edit, Label, Layout, NumberBox, ScrollBox};

/// As propriedades de um componente (`target`) numa lista com um editor para cada tipo, como
/// o Object Inspector da IDE: lista de opções para o enum, o estilo e o tema; caixa de marcação
/// para o lógico; número com a faixa da propriedade; seletor de cor; texto para o resto (Enter
/// ou sair do campo grava, Esc desfaz). Agrupa pela categoria (`categories`) e mostra só as que
/// têm o texto de `filter` no nome.
///
/// A mudança vai direto para o componente e dispara `on_change` com o nome da propriedade; um
/// valor recusado dispara `on_error` com a mensagem e o editor volta ao valor de antes.
///
/// Acompanha o componente sozinho: depois de cada mexida do usuário no app (mouse, teclado,
/// um evento com handler), relê os valores e atualiza só os editores que mudaram, sem timer
/// (parado, não gasta). O que muda por código sem ninguém mexer (um relógio) aparece com o
/// método `refresh`.
pub struct PropertyInspector {
    scroll: ScrollBox,
    /// O componente inspecionado.
    pub target: Option<ComponentId>,
    /// Só as propriedades com este texto no nome (sem diferença de maiúsculas).
    pub filter: String,
    /// Agrupa pelas categorias (Aparência, Layout, Dados...), com um título para cada.
    pub categories: bool,
    /// Mostra os valores sem deixar mudar.
    pub read_only: bool,
    /// A largura da coluna dos nomes.
    pub name_width: f32,
    /// A altura de cada linha.
    pub row_height: f32,
    rows: Vec<Row>,
    headers: Vec<(String, ComponentId)>,
    /// O observador da atividade do app e o pedido de releitura já na fila.
    observer: Arc<Mutex<Option<ObserverId>>>,
    queued: Arc<AtomicBool>,
}

/// Uma linha: a propriedade, o editor e o último valor mostrado.
struct Row {
    name: String,
    kind: PropKind,
    category: String,
    row: ComponentId,
    editor: ComponentId,
    editor_kind: EditorKind,
    shown: PropValue,
}

#[derive(Clone, Copy, PartialEq)]
enum EditorKind {
    Check,
    Choice,
    Number,
    Color,
    Text,
    /// Só leitura: um rótulo.
    Value,
}

impl Default for PropertyInspector {
    fn default() -> Self {
        let mut scroll = ScrollBox::default();
        scroll.base.set_size(320.0, 400.0);
        Self {
            scroll,
            target: None,
            filter: String::new(),
            categories: true,
            read_only: false,
            name_width: 140.0,
            row_height: 30.0,
            rows: Vec::new(),
            headers: Vec::new(),
            observer: Arc::default(),
            queued: Arc::new(AtomicBool::new(false)),
        }
    }
}

/// A ordem das categorias (as outras vão no fim, com o próprio nome).
const CATEGORIES: &[&str] = &["Identidade", "Data", "Appearance", "Text", "Font", "Behavior", "Layout", "Keyboard", "Caret", "Lookup", "Animation", "Misc"];

fn category_order(category: &str) -> usize {
    CATEGORIES.iter().position(|key| *key == category).unwrap_or(CATEGORIES.len())
}

/// O título de uma categoria, no idioma do app.
fn category_title(category: &str) -> String {
    use aylis_core::messages::t;
    match category {
        "Identidade" => t("Identidade"),
        "Data" => t("Dados"),
        "Appearance" => t("Aparência"),
        "Text" => t("Texto"),
        "Font" => t("Fonte"),
        "Behavior" => t("Comportamento"),
        "Layout" => t("Layout"),
        "Keyboard" => t("Teclado"),
        "Caret" => t("Cursor de texto"),
        "Lookup" => t("Pesquisa"),
        "Animation" => t("Animação"),
        "Misc" => t("Outros"),
        other => other.to_string(),
    }
}

/// Os passos de `f` no inspetor `id` com o `ctx` dele (os editores avisam por aqui).
fn with_inspector<R>(ui: &mut Ui, id: ComponentId, f: impl FnOnce(&mut PropertyInspector, &mut EventCtx<'_>) -> R) -> Option<R> {
    ui.with_component(id, |c, ctx| {
        let any: &mut dyn Any = c;
        any.downcast_mut::<PropertyInspector>().map(|i| f(i, ctx))
    })
    .flatten()
}

impl PropertyInspector {
    /// As propriedades que entram: as publicadas, menos os eventos e o nome, na ordem das
    /// categorias (a da classe dentro de cada uma).
    fn infos(ui: &Ui, target: ComponentId) -> Vec<PropInfo> {
        let mut infos: Vec<PropInfo> = ui.prop_infos(target).into_iter().filter(|i| i.kind != PropKind::Event && i.name != "name").collect();
        infos.sort_by_key(|i| category_order(i.category));
        infos
    }

    /// Tira as linhas e monta de novo para o `target` (só em execução: no designer o
    /// componente fica vazio, e as linhas não entram no form).
    fn rebuild(&mut self, ctx: &mut EventCtx<'_>) {
        for (_, id) in std::mem::take(&mut self.headers) {
            ctx.ui.free(id);
        }
        for row in std::mem::take(&mut self.rows) {
            ctx.ui.free(row.row);
        }
        let Some(target) = self.target.filter(|t| ctx.ui.contains(*t)) else { return };
        if ctx.ui.design_mode() {
            return;
        }
        self.watch(ctx);
        let me = ctx.id;
        let mut category = String::new();
        for info in Self::infos(ctx.ui, target) {
            if self.categories && info.category != category {
                category = info.category.to_string();
                let header = ctx.ui.add(Label::new(category_title(&category)), me);
                let _ = ctx.ui.set_prop(header, "bold", true);
                let _ = ctx.ui.set_prop(header, "color", "text_muted");
                if let Some(cb) = ctx.ui.control_mut(header) {
                    cb.set_align(Align::Top).set_height(self.row_height).set_margins([4.0, 6.0, 4.0, 0.0]);
                }
                self.headers.push((category.clone(), header));
            }
            let row = ctx.ui.add(Layout::default(), me);
            if let Some(cb) = ctx.ui.control_mut(row) {
                cb.set_align(Align::Top).set_height(self.row_height).set_margins([4.0, 1.0, 4.0, 1.0]);
            }
            let label = ctx.ui.add(Label::new(info.name), row);
            let _ = ctx.ui.set_prop(label, "trimming", "ellipsis");
            let _ = ctx.ui.set_prop(label, "hint", info.name);
            if let Some(cb) = ctx.ui.control_mut(label) {
                cb.set_align(Align::Left).set_width(self.name_width).set_margins([0.0, 0.0, 6.0, 0.0]);
            }
            let value = ctx.ui.get_prop(target, info.name).unwrap_or(PropValue::Null);
            let (editor, editor_kind) = self.editor(ctx.ui, target, row, &info, &value);
            if let Some(cb) = ctx.ui.control_mut(editor) {
                cb.set_align(Align::Client);
            }
            self.rows.push(Row { name: info.name.to_string(), kind: info.kind, category: info.category.to_string(), row, editor, editor_kind, shown: value });
        }
        self.apply_filter(ctx.ui);
    }

    /// O editor de uma propriedade, conforme o tipo, já com o valor e os avisos ligados.
    fn editor(&self, ui: &mut Ui, target: ComponentId, row: ComponentId, info: &PropInfo, value: &PropValue) -> (ComponentId, EditorKind) {
        let me = ui.parent(row).unwrap_or(row);
        let kind = if self.read_only || info.read_only {
            EditorKind::Value
        } else {
            match info.kind {
                PropKind::Bool => EditorKind::Check,
                PropKind::Enum(_) | PropKind::StyleName | PropKind::ThemeName => EditorKind::Choice,
                // O número sem valor (o tamanho da fonte do tema) vai para o campo de texto
                // vazio: o campo de número mostraria o mínimo da faixa, e mexer nele gravaria.
                PropKind::Int | PropKind::Float | PropKind::Angle | PropKind::Duration if !matches!(value, PropValue::Null) => EditorKind::Number,
                // Sem cor (o padrão do tema) ou um token: o campo de texto, vazio ou com o
                // nome; o seletor mostraria uma cor que não é a do componente.
                PropKind::Color if matches!(value, PropValue::Color(_)) => EditorKind::Color,
                _ => EditorKind::Text,
            }
        };
        let id = match kind {
            EditorKind::Check => ui.add(CheckBox::new(""), row),
            EditorKind::Choice => {
                let id = ui.add(ComboBox::default(), row);
                let _ = ui.set_prop(id, "items", choices(ui, target, info.kind).join(";"));
                id
            }
            EditorKind::Number => {
                let id = ui.add(NumberBox::default(), row);
                let (min, max) = (info.limits.min.unwrap_or(-1e9), info.limits.max.unwrap_or(1e9));
                let _ = ui.set_prop(id, "min", min);
                let _ = ui.set_prop(id, "max", max);
                let decimals = if info.kind == PropKind::Int { 0 } else { 2 };
                let _ = ui.set_prop(id, "decimals", decimals as i64);
                id
            }
            EditorKind::Color => ui.add(ColorEdit::default(), row),
            EditorKind::Text => ui.add(Edit::new(""), row),
            EditorKind::Value => {
                let id = ui.add(Label::new(""), row);
                let _ = ui.set_prop(id, "trimming", "ellipsis");
                let _ = ui.set_prop(id, "color", "text_muted");
                id
            }
        };
        show(ui, id, kind, value);
        let name = info.name.to_string();
        match kind {
            EditorKind::Value => {}
            EditorKind::Text => {
                let n = name.clone();
                ui.on(id, "on_key_down", move |ui, sender, args| {
                    let EventArgs::Key(event) = args else { return };
                    match event.key {
                        Key::Enter => {
                            with_inspector(ui, me, |i, ctx| i.edited(ctx, &n, sender));
                        }
                        Key::Escape => {
                            with_inspector(ui, me, |i, ctx| i.revert(ctx, &n));
                        }
                        _ => {}
                    }
                });
                ui.on(id, "on_exit", move |ui, sender, _| {
                    with_inspector(ui, me, |i, ctx| i.edited(ctx, &name, sender));
                });
            }
            _ => {
                ui.on(id, "on_change", move |ui, sender, _| {
                    with_inspector(ui, me, |i, ctx| i.edited(ctx, &name, sender));
                });
            }
        }
        (id, kind)
    }

    /// O editor de `name` mudou: grava no componente e avisa (`on_change`); recusado, avisa
    /// (`on_error`) e o editor volta ao valor do componente.
    fn edited(&mut self, ctx: &mut EventCtx<'_>, name: &str, editor: ComponentId) {
        let Some(target) = self.target else { return };
        let Some(row) = self.rows.iter().find(|r| r.name == name && r.editor == editor) else { return };
        let (kind, editor_kind) = (row.kind, row.editor_kind);
        let value = match read_editor(ctx.ui, target, editor, editor_kind, kind) {
            Ok(value) => value,
            Err(error) => {
                ctx.fire("on_error", EventArgs::Text(format!("{name}: {error}")));
                self.revert(ctx, name);
                return;
            }
        };
        let current = ctx.ui.get_prop(target, name).unwrap_or(PropValue::Null);
        if same(&current, &value) {
            return;
        }
        match ctx.ui.set_prop(target, name, value) {
            Ok(()) => ctx.fire("on_change", EventArgs::Text(name.to_string())),
            Err(error) => ctx.fire("on_error", EventArgs::Text(format!("{name}: {error}"))),
        }
        // O componente pode ter cortado o valor (a faixa) ou mudado outras propriedades.
        self.sync(ctx.ui);
    }

    /// O editor de `name` volta ao valor do componente.
    fn revert(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        let Some(target) = self.target else { return };
        if let Some(row) = self.rows.iter_mut().find(|r| r.name == name) {
            let value = ctx.ui.get_prop(target, name).unwrap_or(PropValue::Null);
            show(ctx.ui, row.editor, row.editor_kind, &value);
            row.shown = value;
        }
    }

    /// Relê os valores e atualiza os editores que mudaram (o que está com o foco fica: o
    /// usuário está digitando nele).
    fn sync(&mut self, ui: &mut Ui) {
        let Some(target) = self.target.filter(|t| ui.contains(*t)) else { return };
        let focused = self.rows.first().and_then(|r| ui.focused(ui.root_of(r.row)));
        for row in &mut self.rows {
            let value = ui.get_prop(target, &row.name).unwrap_or(PropValue::Null);
            if same(&value, &row.shown) || (row.editor_kind == EditorKind::Text && focused == Some(row.editor)) {
                continue;
            }
            show(ui, row.editor, row.editor_kind, &value);
            row.shown = value;
        }
    }

    /// Esconde as linhas sem o texto do filtro (e os títulos que ficam sem linha).
    fn apply_filter(&self, ui: &mut Ui) {
        let filter = self.filter.trim().to_lowercase();
        for row in &self.rows {
            let visible = filter.is_empty() || row.name.to_lowercase().contains(&filter);
            if let Some(cb) = ui.control_mut(row.row) {
                cb.set_visible(visible);
            }
        }
        for (category, header) in &self.headers {
            let any = self.rows.iter().any(|r| r.category == *category && (filter.is_empty() || r.name.to_lowercase().contains(&filter)));
            if let Some(cb) = ui.control_mut(*header) {
                cb.set_visible(any);
            }
        }
    }

    /// Ouve a atividade do app: depois de cada mexida, uma releitura na fila (uma só, por
    /// mais que o mouse ande).
    fn watch(&mut self, ctx: &mut EventCtx<'_>) {
        if self.observer.lock().is_ok_and(|o| o.is_some()) {
            return;
        }
        let me = ctx.id;
        let queued = self.queued.clone();
        let slot = self.observer.clone();
        let poster = ctx.ui.poster();
        let observer = ctx.ui.add_observer(move |_, activity| {
            let relevant = matches!(
                activity,
                Activity::PointerDown { .. }
                    | Activity::PointerUp { .. }
                    | Activity::PointerMove { .. }
                    | Activity::Wheel { .. }
                    | Activity::KeyDown { .. }
                    | Activity::KeyUp { .. }
                    | Activity::Text { .. }
                    | Activity::Event { .. }
            );
            if relevant && !queued.swap(true, Ordering::AcqRel) {
                let (queued, slot) = (queued.clone(), slot.clone());
                poster.post(move |ui| {
                    queued.store(false, Ordering::Release);
                    // O inspetor foi liberado: o observador sai junto.
                    if !ui.contains(me) {
                        if let Some(observer) = slot.lock().ok().and_then(|mut o| o.take()) {
                            ui.remove_observer(observer);
                        }
                        return;
                    }
                    with_inspector(ui, me, |i, ctx| i.sync(ctx.ui));
                });
            }
        });
        if let Ok(mut slot) = self.observer.lock() {
            *slot = Some(observer);
        }
    }

    fn unwatch(&mut self, ui: &mut Ui) {
        if let Some(observer) = self.observer.lock().ok().and_then(|mut o| o.take()) {
            ui.remove_observer(observer);
        }
    }

    /// Põe o foco no editor de `name` (e mostra a linha).
    fn select(&mut self, ctx: &mut EventCtx<'_>, name: &str) -> bool {
        let Some(row) = self.rows.iter().find(|r| r.name == name) else { return false };
        let (row_id, editor) = (row.row, row.editor);
        if let Some(cb) = ctx.ui.control_mut(row_id) {
            cb.set_visible(true);
        }
        let _ = self.scroll.invoke(ctx, "scroll_to", &[PropValue::Component(Some(row_id))]);
        ctx.request_focus(editor);
        true
    }
}

/// As opções de uma propriedade com escolhas fixas.
fn choices(ui: &Ui, target: ComponentId, kind: PropKind) -> Vec<String> {
    match kind {
        PropKind::Enum(names) => names.iter().map(|n| n.to_string()).collect(),
        PropKind::StyleName => {
            let class = ui.class_name(target).unwrap_or_default();
            let mut names = vec![String::new()];
            names.extend(ui.theme().variants_of(class));
            names
        }
        PropKind::ThemeName => {
            let mut names = vec![String::new()];
            names.extend(ui.theme_names());
            names
        }
        _ => Vec::new(),
    }
}

/// Mostra `value` no editor.
fn show(ui: &mut Ui, editor: ComponentId, editor_kind: EditorKind, value: &PropValue) {
    match editor_kind {
        EditorKind::Check => {
            let _ = ui.set_prop(editor, "checked", value.to_bool().unwrap_or(false));
        }
        EditorKind::Choice => {
            let text = value.to_str().map(str::to_string).unwrap_or_else(|_| text_of(ui, value));
            let index = ui.get_prop(editor, "items").ok().and_then(|v| v.to_str().ok().map(|s| s.split(';').position(|i| i == text)));
            let _ = ui.set_prop(editor, "item_index", index.flatten().map_or(-1, |i| i as i64));
        }
        EditorKind::Number => {
            let _ = ui.set_prop(editor, "value", value.to_f64().unwrap_or(0.0));
        }
        EditorKind::Color => {
            if let Ok(color) = value.to_color() {
                let _ = ui.set_prop(editor, "color", PropValue::Color(color));
            }
        }
        EditorKind::Text | EditorKind::Value => {
            let _ = ui.set_prop(editor, "text", text_of(ui, value));
        }
    }
}

/// O valor no editor, no tipo da propriedade.
fn read_editor(ui: &Ui, target: ComponentId, editor: ComponentId, editor_kind: EditorKind, kind: PropKind) -> Result<PropValue, String> {
    let get = |name: &str| ui.get_prop(editor, name).map_err(|e| e.to_string());
    match editor_kind {
        EditorKind::Check => Ok(PropValue::Bool(get("checked")?.to_bool().unwrap_or(false))),
        EditorKind::Choice => {
            let items = get("items")?.to_str().map(str::to_string).unwrap_or_default();
            let index = get("item_index")?.to_i64().unwrap_or(-1);
            let text = usize::try_from(index).ok().and_then(|i| items.split(';').nth(i)).unwrap_or_default().to_string();
            Ok(if matches!(kind, PropKind::Enum(_)) { PropValue::Enum(text) } else { PropValue::String(text) })
        }
        EditorKind::Number => {
            let value = get("value")?.to_f64().unwrap_or(0.0);
            Ok(if kind == PropKind::Int { PropValue::Int(value.round() as i64) } else { PropValue::Float(value) })
        }
        EditorKind::Color => Ok(PropValue::Color(get("color")?.to_color().unwrap_or(Color::BLACK))),
        EditorKind::Text => parse(ui, target, kind, get("text")?.to_str().unwrap_or_default()),
        EditorKind::Value => Err("só leitura".into()),
    }
}

/// O texto de um valor no campo.
fn text_of(ui: &Ui, value: &PropValue) -> String {
    match value {
        PropValue::Null => String::new(),
        PropValue::Bool(b) => b.to_string(),
        PropValue::Int(i) => i.to_string(),
        PropValue::Float(f) => format_number(*f),
        PropValue::String(s) | PropValue::Enum(s) => s.clone(),
        PropValue::Color(c) => c.to_hex(),
        PropValue::Set(items) => items.join(", "),
        PropValue::Bounds(b) => {
            let sides = [b.left, b.top, b.right, b.bottom];
            if sides.iter().all(|s| *s == b.left) {
                format_number(b.left as f64)
            } else {
                sides.iter().map(|s| format_number(*s as f64)).collect::<Vec<_>>().join(", ")
            }
        }
        PropValue::Component(Some(id)) => ui.name(*id).unwrap_or_default().to_string(),
        PropValue::Component(None) => String::new(),
        PropValue::Event(handler) => handler.clone().unwrap_or_default(),
    }
    .replace('\n', "\\n")
}

fn format_number(value: f64) -> String {
    let text = format!("{value:.4}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// O texto do campo no tipo da propriedade (o `\n` digitado vira a quebra de linha).
fn parse(ui: &Ui, target: ComponentId, kind: PropKind, text: &str) -> Result<PropValue, String> {
    let t = text.trim();
    let number = |s: &str| s.trim().replace(',', ".").parse::<f64>().map_err(|_| format!("'{s}' não é um número"));
    // O campo vazio numa propriedade sem texto (número, cor, margens) volta ao padrão (o do
    // tema).
    if t.is_empty() && !matches!(kind, PropKind::String | PropKind::List | PropKind::NumberList | PropKind::ColorList | PropKind::Set(_)) {
        return Ok(if kind == PropKind::Component { PropValue::Component(None) } else { PropValue::Null });
    }
    Ok(match kind {
        PropKind::Bool => PropValue::Bool(matches!(t.to_lowercase().as_str(), "true" | "1" | "sim")),
        PropKind::Int => PropValue::Int(number(t)?.round() as i64),
        PropKind::Float | PropKind::Angle | PropKind::Duration => PropValue::Float(number(t)?),
        PropKind::Enum(_) => PropValue::Enum(t.to_string()),
        PropKind::Set(_) => PropValue::Set(t.split([',', ';']).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect()),
        PropKind::Bounds => {
            let sides: Vec<f32> = t.split([',', ' ']).filter(|s| !s.is_empty()).map(|s| number(s).map(|v| v as f32)).collect::<Result<_, _>>()?;
            match sides.as_slice() {
                [a] => PropValue::Bounds(Bounds::all(*a)),
                [h, v] => PropValue::Bounds(Bounds::new(*h, *v, *h, *v)),
                [l, t, r, b] => PropValue::Bounds(Bounds::new(*l, *t, *r, *b)),
                _ => return Err("margens: um número, dois (lados, cima e baixo) ou quatro".into()),
            }
        }
        PropKind::Component => {
            if t.is_empty() {
                PropValue::Component(None)
            } else {
                let found = ui.find_in(ui.root_of(target), t).ok_or_else(|| format!("não há componente '{t}'"))?;
                PropValue::Component(Some(found))
            }
        }
        // A cor digitada (um token do tema, "#RRGGBB") vai como texto: o componente resolve.
        _ => PropValue::String(text.replace("\\n", "\n")),
    })
}

/// O mesmo valor (o número inteiro e o com vírgula se comparam pelo valor).
fn same(a: &PropValue, b: &PropValue) -> bool {
    match (a, b) {
        (PropValue::Int(x), PropValue::Float(y)) | (PropValue::Float(y), PropValue::Int(x)) => (*x as f64 - y).abs() < 1e-9,
        (PropValue::Float(x), PropValue::Float(y)) => (x - y).abs() < 1e-9,
        (PropValue::Enum(x), PropValue::String(y)) | (PropValue::String(y), PropValue::Enum(x)) => x == y,
        _ => a == b,
    }
}

impl Component for PropertyInspector {
    fn class_name(&self) -> &'static str {
        "PropertyInspector"
    }

    fn inner(&self) -> Option<&dyn Component> {
        Some(&self.scroll)
    }

    fn inner_mut(&mut self) -> Option<&mut dyn Component> {
        Some(&mut self.scroll)
    }

    properties! {
        target: Option<ComponentId> => "Data",
        filter: String => "Data",
        categories: bool => "Appearance",
        read_only: bool => "Behavior",
        name_width: f32 => "Appearance",
        row_height: f32 => "Appearance";
        events: on_change: String, on_error: String
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const METHODS: &[MethodInfo] = &[MethodInfo::new("refresh", &[], None), MethodInfo::new("select", &[PropKind::String], Some(PropKind::Bool)).params(&["name"])];
        METHODS
    }

    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        match method {
            "refresh" => {
                self.sync(ctx.ui);
                Ok(PropValue::Null)
            }
            "select" => {
                let name = args.first().and_then(|a| a.to_str().ok()).unwrap_or_default().to_string();
                Ok(PropValue::Bool(self.select(ctx, &name)))
            }
            _ => self.scroll.invoke(ctx, method, args),
        }
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        match name {
            "target" | "categories" | "read_only" | "name_width" | "row_height" => {
                if self.target.is_none() {
                    self.unwatch(ctx.ui);
                }
                self.rebuild(ctx);
            }
            "filter" => self.apply_filter(ctx.ui),
            _ => self.scroll.property_changed(ctx, name),
        }
    }

    fn notification(&mut self, freed: ComponentId) {
        // O componente inspecionado foi liberado: as linhas saem na próxima montagem.
        if self.target == Some(freed) {
            self.target = None;
        }
        self.scroll.notification(freed);
    }
}
