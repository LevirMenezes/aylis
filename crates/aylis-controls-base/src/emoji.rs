//! EmojiPicker: o seletor de emoji (como o painel de emoji do teclado ou o do WhatsApp).
//! Busca em português ou inglês, categorias, grade rolável e os usados por último.

use std::cell::{Cell, RefCell};
use std::sync::OnceLock;

use aylis_core::{
    Brush, Canvas, Component, ControlBase, CursorShape, Error, EventArgs, EventCtx, Key, KeyEvent, PaintCtx, PointF, PointerButton,
    PointerEvent, PropKind, PropValue, RectF, Stroke, TextAlign, TextStyle, Ui, WheelEvent, properties,
};
use aylis_core::prop::PropType;

use crate::leaf_control;

/// Um emoji da lista (`data/emoji.tsv` deste crate, gerada por `aylis-tool emoji`; dentro do
/// crate para ir junto no pacote do crates.io).
pub struct EmojiInfo {
    pub group: usize,
    pub emoji: &'static str,
    /// Nome em português (o do CLDR).
    pub name: &'static str,
    /// Palavras de busca (português e inglês), já sem acento e em minúsculas.
    words: String,
}

const DATA: &str = include_str!("../data/emoji.tsv");

/// Os grupos (categorias), na ordem.
pub fn emoji_groups() -> &'static [&'static str] {
    static GROUPS: OnceLock<Vec<&'static str>> = OnceLock::new();
    GROUPS.get_or_init(|| DATA.lines().next().and_then(|l| l.strip_prefix("# grupos: ")).map(|g| g.split(';').collect()).unwrap_or_default())
}

/// Todos os emojis, na ordem do Unicode.
pub fn emoji_list() -> &'static [EmojiInfo] {
    static LIST: OnceLock<Vec<EmojiInfo>> = OnceLock::new();
    LIST.get_or_init(|| {
        DATA.lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| {
                let mut p = l.split('\t');
                let group = p.next()?.parse().ok()?;
                let emoji = p.next()?;
                let name = p.next()?;
                let words = crate::autocomplete::fold(&format!("{name} {}", p.next().unwrap_or("")));
                Some(EmojiInfo { group, emoji, name, words })
            })
            .collect()
    })
}

/// O ícone de cada categoria na barra (o "recentes" é o primeiro), quando o `group_icons` não
/// dá outro.
const GROUP_ICONS: [&str; 10] = ["🕘", "😀", "🧑", "🐻", "🍔", "✈️", "⚽", "💡", "❤️", "🏁"];

/// Quantos resultados a busca mostra, por padrão (o `max_results`).
pub const EMOJI_MAX_RESULTS: i64 = 200;

/// As seções do seletor como conjunto (o `hidden_groups`): os recentes e os grupos de
/// [`emoji_groups`], na ordem da barra.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct EmojiGroups(u16);

impl EmojiGroups {
    pub const NONE: EmojiGroups = EmojiGroups(0);
    pub const RECENT: EmojiGroups = EmojiGroups(1);
    pub const SMILEYS: EmojiGroups = EmojiGroups(1 << 1);
    pub const PEOPLE: EmojiGroups = EmojiGroups(1 << 2);
    pub const ANIMALS: EmojiGroups = EmojiGroups(1 << 3);
    pub const FOOD: EmojiGroups = EmojiGroups(1 << 4);
    pub const TRAVEL: EmojiGroups = EmojiGroups(1 << 5);
    pub const ACTIVITIES: EmojiGroups = EmojiGroups(1 << 6);
    pub const OBJECTS: EmojiGroups = EmojiGroups(1 << 7);
    pub const SYMBOLS: EmojiGroups = EmojiGroups(1 << 8);
    pub const FLAGS: EmojiGroups = EmojiGroups(1 << 9);

    /// Nomes na mesma ordem dos bits (a das seções).
    pub const NAMES: [&'static str; 10] = ["recent", "smileys", "people", "animals", "food", "travel", "activities", "objects", "symbols", "flags"];

    pub const fn contains(self, other: EmojiGroups) -> bool {
        self.0 & other.0 == other.0
    }

    pub const fn union(self, other: EmojiGroups) -> EmojiGroups {
        EmojiGroups(self.0 | other.0)
    }

    /// Tem a seção `index` (0: os recentes; daí em diante, o grupo `index - 1` de
    /// [`emoji_groups`])?
    pub const fn has_section(self, index: usize) -> bool {
        index < Self::NAMES.len() && self.0 & (1 << index) != 0
    }

    pub fn names(self) -> Vec<String> {
        Self::NAMES.iter().enumerate().filter(|(i, _)| self.has_section(*i)).map(|(_, n)| n.to_string()).collect()
    }

    /// Monta a partir dos nomes (`"flags"`, `"people"`...). `None` se algum nome for inválido.
    pub fn from_names<I, S>(names: I) -> Option<EmojiGroups>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut bits = 0u16;
        for name in names {
            let i = Self::NAMES.iter().position(|n| n.eq_ignore_ascii_case(name.as_ref().trim()))?;
            bits |= 1 << i;
        }
        Some(EmojiGroups(bits))
    }
}

impl std::ops::BitOr for EmojiGroups {
    type Output = EmojiGroups;
    fn bitor(self, other: EmojiGroups) -> EmojiGroups {
        self.union(other)
    }
}

impl From<EmojiGroups> for PropValue {
    fn from(v: EmojiGroups) -> Self {
        PropValue::Set(v.names())
    }
}

/// Uma lista de nomes ou um texto separado por vírgulas (`"flags,people"`), como as âncoras.
impl PropType for EmojiGroups {
    const KIND: PropKind = PropKind::Set(&EmojiGroups::NAMES);
    fn to_value(&self) -> PropValue {
        (*self).into()
    }
    fn from_value(value: PropValue) -> aylis_core::Result<Self> {
        let parsed = match &value {
            PropValue::Null => Some(EmojiGroups::NONE),
            PropValue::Set(names) => EmojiGroups::from_names(names),
            PropValue::String(s) | PropValue::Enum(s) => EmojiGroups::from_names(s.split(',').map(str::trim).filter(|p| !p.is_empty())),
            _ => return Err(Error::TypeMismatch { property: String::new(), expected: "set", got: value.kind_name() }),
        };
        parsed.ok_or_else(|| Error::InvalidValue { property: String::new(), message: format!("grupos inválidos; use: {}", EmojiGroups::NAMES.join(", ")) })
    }
}

/// As palavras de um texto já dobrado (sem acento, minúsculas), partidas no que não é letra
/// nem número.
fn words_of(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty())
}

const SEARCH: f32 = 40.0;
const BAR: f32 = 40.0;
const CELL: f32 = 44.0;
const TITLE: f32 = 26.0;

/// Seletor de emoji. Tocar num emoji dispara `on_select` (o emoji em `EventArgs::Text`) e o
/// põe nos recentes (`recent`, separados por espaço; o app pode guardar e devolver).
pub struct EmojiPicker {
    pub base: ControlBase,
    /// A busca (o campo de cima; também dá para mudar pelo código).
    pub filter: String,
    /// Os usados por último, separados por espaço (o mais novo primeiro); o app pode guardar e
    /// devolver.
    pub recent: String,
    /// Quantos recentes guardar.
    pub max_recent: i64,
    /// As seções que não aparecem: somem da grade, da barra e da busca.
    pub hidden_groups: EmojiGroups,
    /// Quantos resultados a busca mostra (0: todos).
    pub max_results: i64,
    /// Esconde o emoji que a fonte do sistema não desenha (o quadradinho, ou a sequência com
    /// ZWJ que sai em partes). Onde o renderizador não sabe dizer (o navegador), mostra.
    pub hide_unsupported: bool,
    /// O ícone de cada seção na barra, separados por `;`, na ordem de [`EmojiGroups::NAMES`]:
    /// o nome de um ícone do Aylis (`clock`, `material:pets`) ou um texto (um emoji). Vazio: o
    /// emoji de sempre.
    pub group_icons: String,
    /// O texto quando a busca não acha nada (vazio: "Nenhum resultado", traduzido).
    pub empty_text: String,
    scroll: f32,
    /// Da fonte de cada emoji de [`emoji_list`]: desenha (`true`) ou não, com a geração das
    /// fontes registradas em que foi consultado. Consultado na primeira pintura, não a cada uma.
    supported: RefCell<Option<(u64, Vec<bool>)>>,
    hover: Cell<Option<usize>>,
    /// Da última pintura: (retângulo, emoji) das células e (retângulo, seção) da barra.
    cells: RefCell<Vec<(RectF, &'static str)>>,
    tabs: RefCell<Vec<(RectF, usize)>>,
    /// Onde cada seção começa (no conteúdo rolável) e a altura total.
    sections: RefCell<(Vec<f32>, f32)>,
}

impl Default for EmojiPicker {
    fn default() -> Self {
        let mut base = ControlBase::new(360.0, 360.0);
        base.set_can_focus(true).set_cursor(CursorShape::Pointer).set_clip_children(true);
        Self {
            base,
            filter: String::new(),
            recent: String::new(),
            max_recent: 24,
            hidden_groups: EmojiGroups::NONE,
            max_results: EMOJI_MAX_RESULTS,
            hide_unsupported: true,
            group_icons: String::new(),
            empty_text: String::new(),
            scroll: 0.0,
            supported: RefCell::default(),
            hover: Cell::new(None),
            cells: RefCell::default(),
            tabs: RefCell::default(),
            sections: RefCell::default(),
        }
    }
}

impl EmojiPicker {
    /// As seções a mostrar: (título, emojis). Com busca, uma seção só com o que combina. Os
    /// títulos saem pelo dicionário do app ([`aylis_core::tr`]), como o resto do controle.
    ///
    /// A busca acha o emoji em que cada termo digitado começa uma palavra do nome ou das
    /// palavras de busca (`cor` acha "coração", não "decorado"), até `max_results`. As seções de
    /// `hidden_groups` e os emojis que a fonte não desenha (`hide_unsupported`, depois da
    /// primeira pintura) ficam de fora.
    pub fn sections(&self) -> Vec<(String, Vec<&'static str>)> {
        self.section_list().into_iter().map(|(_, title, items)| (title, items)).collect()
    }

    /// As seções com o número de cada uma (0: recentes; 1 em diante: os grupos; a busca,
    /// `usize::MAX`).
    fn section_list(&self) -> Vec<(usize, String, Vec<&'static str>)> {
        let list = emoji_list();
        let supported = self.supported.borrow();
        let mask = supported.as_ref().filter(|_| self.hide_unsupported).map(|(_, m)| m.as_slice());
        let shown = |i: usize, e: &EmojiInfo| !self.hidden_groups.has_section(e.group + 1) && mask.is_none_or(|m| m.get(i).copied().unwrap_or(true));
        let query = crate::autocomplete::fold(self.filter.trim());
        if !query.is_empty() {
            let terms: Vec<&str> = words_of(&query).collect();
            let limit = if self.max_results > 0 { self.max_results as usize } else { usize::MAX };
            let found = list
                .iter()
                .enumerate()
                .filter(|(i, e)| shown(*i, e))
                .filter(|(_, e)| {
                    if terms.is_empty() {
                        // Só sinais (o próprio emoji colado): o emoji igual.
                        e.emoji == self.filter.trim()
                    } else {
                        terms.iter().all(|t| words_of(&e.words).any(|w| w.starts_with(t)))
                    }
                })
                .map(|(_, e)| e.emoji)
                .take(limit)
                .collect();
            return vec![(usize::MAX, aylis_core::tr("Resultados"), found)];
        }
        let mut out = Vec::new();
        if !self.hidden_groups.has_section(0) {
            let recent: Vec<&'static str> = self
                .recent
                .split_whitespace()
                .filter_map(|r| list.iter().enumerate().find(|(_, e)| e.emoji == r).filter(|(i, e)| shown(*i, e)).map(|(_, e)| e.emoji))
                .collect();
            out.push((0, aylis_core::tr("Recentes"), recent));
        }
        for (g, title) in emoji_groups().iter().enumerate() {
            if self.hidden_groups.has_section(g + 1) {
                continue;
            }
            let items = list.iter().enumerate().filter(|(i, e)| e.group == g && shown(*i, e)).map(|(_, e)| e.emoji).collect();
            out.push((g + 1, aylis_core::tr(title), items));
        }
        out
    }

    /// Consulta, uma vez (e de novo só quando o app registra fontes), quais emojis a fonte do
    /// sistema desenha ([`aylis_core::TextService::has_glyphs`]); sem o serviço ou sem resposta,
    /// mostra.
    fn check_fonts(&self, ui: &Ui, style: &TextStyle) {
        if !self.hide_unsupported {
            return;
        }
        let generation = aylis_core::fonts::generation();
        if self.supported.borrow().as_ref().is_some_and(|(g, _)| *g == generation) {
            return;
        }
        let Some(service) = ui.services().text.as_deref() else { return };
        let mask = emoji_list().iter().map(|e| service.has_glyphs(e.emoji, style).unwrap_or(true)).collect();
        *self.supported.borrow_mut() = Some((generation, mask));
    }

    /// O ícone da seção `index` na barra: o do `group_icons` ou o emoji de sempre.
    fn group_icon(&self, index: usize) -> &str {
        self.group_icons
            .split(';')
            .nth(index)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| GROUP_ICONS.get(index).copied().unwrap_or(""))
    }

    fn columns(&self) -> usize {
        ((self.base.bounds().width - 8.0) / CELL).floor().max(1.0) as usize
    }

    fn pick(&mut self, ctx: &mut EventCtx<'_>, emoji: &'static str) {
        let mut recent: Vec<&str> = self.recent.split_whitespace().filter(|r| *r != emoji).collect();
        recent.insert(0, emoji);
        recent.truncate(self.max_recent.max(0) as usize);
        self.recent = recent.join(" ");
        ctx.fire("on_select", EventArgs::Text(emoji.to_string()));
        ctx.repaint();
    }

    fn max_scroll(&self) -> f32 {
        let view = self.base.bounds().height - SEARCH - BAR;
        (self.sections.borrow().1 - view).max(0.0)
    }
}

impl Component for EmojiPicker {
    leaf_control!("EmojiPicker");

    properties! {
        filter: String => "Data",
        recent: String => "Data",
        max_recent: i64 => "Behavior",
        hidden_groups: EmojiGroups => "Behavior",
        max_results: i64 => "Behavior",
        hide_unsupported: bool => "Behavior",
        group_icons: String as List => "Appearance",
        empty_text: String => "Appearance";
        events: on_select: String
    }

    fn accepts_text(&self) -> bool {
        true
    }

    fn text_input(&mut self, ctx: &mut EventCtx<'_>, text: &str) {
        self.filter.extend(text.chars().filter(|c| !c.is_control()));
        self.scroll = 0.0;
        ctx.repaint();
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        match event.key {
            Key::Backspace => {
                self.filter.pop();
            }
            Key::Escape => self.filter.clear(),
            _ => return,
        }
        self.scroll = 0.0;
        ctx.set_handled();
        ctx.repaint();
    }

    fn wheel(&mut self, ctx: &mut EventCtx<'_>, event: &WheelEvent) {
        let target = (self.scroll - event.delta.y).clamp(0.0, self.max_scroll());
        if target != self.scroll {
            self.scroll = target;
            ctx.repaint();
            ctx.set_handled();
        }
    }

    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        let hit = self.cells.borrow().iter().position(|(r, _)| r.contains(event.position));
        if hit != self.hover.get() {
            self.hover.set(hit);
            ctx.repaint();
        }
    }

    fn pointer_leave(&mut self, ctx: &mut EventCtx<'_>) {
        self.hover.set(None);
        ctx.repaint();
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if event.button != PointerButton::Primary {
            return;
        }
        ctx.request_focus(ctx.id);
        let tab = self.tabs.borrow().iter().find(|(r, _)| r.contains(event.position)).map(|(_, s)| *s);
        if let Some(section) = tab {
            self.filter.clear();
            let start = self.sections.borrow().0.get(section).copied().unwrap_or(0.0);
            self.scroll = start.min(self.max_scroll());
            ctx.repaint();
            return;
        }
        let cell = self.cells.borrow().iter().find(|(r, _)| r.contains(event.position)).map(|(_, e)| *e);
        if let Some(emoji) = cell {
            self.pick(ctx, emoji);
        }
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let theme = ctx.theme;
        canvas.fill_rect(r, ctx.style.radius.max(8.0), &Brush::Solid(theme.color("surface")));
        canvas.stroke_rect(r.inflate(-0.5), ctx.style.radius.max(8.0), &Stroke::new(theme.color("border"), 1.0));

        // Busca.
        let search = RectF::new(r.x + 8.0, r.y + 6.0, r.width - 16.0, SEARCH - 10.0);
        canvas.fill_rect(search, search.height / 2.0, &Brush::Solid(theme.color("background")));
        ctx.draw_icon(canvas, "search", RectF::new(search.x + 8.0, search.y + (search.height - 16.0) / 2.0, 16.0, 16.0), theme.color("text_muted"));
        let mut t = ctx.text_style();
        let text_r = RectF::new(search.x + 32.0, search.y, search.width - 40.0, search.height);
        if self.filter.is_empty() {
            t.color = theme.color("text_muted");
            canvas.draw_text(&ctx.ui.tr("Buscar emoji"), text_r, &t);
        } else {
            canvas.draw_text(&self.filter, text_r, &t);
        }
        if ctx.state.focused {
            let w = canvas.measure_text(&self.filter, &ctx.text_style()).width;
            let x = text_r.x + w + 1.0;
            canvas.draw_line(PointF::new(x, search.y + 7.0), PointF::new(x, search.bottom() - 7.0), &Stroke::new(theme.color("text"), 1.5));
        }

        // Seções: onde cada uma começa (para a barra e a rolagem).
        let mut et = ctx.text_style();
        et.h_align = TextAlign::Center;
        et.font.size = 28.0;
        self.check_fonts(ctx.ui, &et);
        let listed = self.section_list();
        let ids: Vec<usize> = listed.iter().map(|(id, _, _)| *id).collect();
        let sections: Vec<(String, Vec<&'static str>)> = listed.into_iter().map(|(_, title, items)| (title, items)).collect();
        let cols = self.columns();
        let mut starts = Vec::with_capacity(sections.len());
        let mut y = 0.0;
        for (_, items) in &sections {
            starts.push(y);
            if !items.is_empty() {
                y += TITLE + (items.len().div_ceil(cols)) as f32 * CELL;
            }
        }
        *self.sections.borrow_mut() = (starts.clone(), y);

        // Barra das categorias (sem busca).
        let mut tabs = Vec::new();
        let bar = RectF::new(r.x, r.y + SEARCH, r.width, BAR);
        if self.filter.trim().is_empty() && !ids.is_empty() {
            let n = ids.len();
            let w = (bar.width - 8.0) / n as f32;
            let current = starts.iter().rposition(|&s| s <= self.scroll + 1.0).unwrap_or(0);
            let mut it = ctx.text_style();
            it.h_align = TextAlign::Center;
            it.font.size = 18.0;
            for (i, id) in ids.iter().enumerate() {
                let cell = RectF::new(bar.x + 4.0 + w * i as f32, bar.y + 4.0, w, BAR - 8.0);
                if i == current {
                    canvas.fill_rect(cell.inflate(-2.0), 8.0, &Brush::Solid(theme.color("primary").with_opacity(0.15)));
                }
                let icon = self.group_icon(*id);
                // O nome de um ícone do Aylis vira o ícone; o resto (um emoji), texto.
                if ctx.ui.icon(icon).is_some() {
                    let color = if i == current { theme.color("primary") } else { theme.color("text_muted") };
                    let side = 20.0f32.min(cell.height).min(cell.width);
                    ctx.draw_icon(canvas, icon, RectF::new(cell.x + (cell.width - side) / 2.0, cell.y + (cell.height - side) / 2.0, side, side), color);
                } else {
                    canvas.draw_text(icon, cell, &it);
                }
                tabs.push((cell, i));
            }
        }
        *self.tabs.borrow_mut() = tabs;
        canvas.draw_line(PointF::new(r.x, bar.bottom()), PointF::new(r.right(), bar.bottom()), &Stroke::new(theme.color("border"), 1.0));

        // Grade.
        let area = RectF::new(r.x + 4.0, bar.bottom(), r.width - 8.0, r.bottom() - bar.bottom());
        canvas.save();
        canvas.clip_rect(area);
        let mut cells = Vec::new();
        let mut title = ctx.text_style();
        title.color = theme.color("text_muted");
        title.font.size = (title.font.size - 1.0).max(10.0);
        let hover = self.hover.get();
        for ((name, items), start) in sections.iter().zip(&starts) {
            if items.is_empty() {
                continue;
            }
            let top = area.y + start - self.scroll;
            let height = TITLE + items.len().div_ceil(cols) as f32 * CELL;
            if top + height < area.y || top > area.bottom() {
                continue; // fora da vista
            }
            canvas.draw_text(name, RectF::new(area.x + 6.0, top, area.width - 12.0, TITLE), &title);
            for (i, emoji) in items.iter().enumerate() {
                let cell = RectF::new(area.x + (i % cols) as f32 * CELL, top + TITLE + (i / cols) as f32 * CELL, CELL, CELL);
                if cell.bottom() < area.y || cell.y > area.bottom() {
                    continue;
                }
                if hover == Some(cells.len()) {
                    canvas.fill_rect(cell.inflate(-2.0), 8.0, &Brush::Solid(theme.color("text").with_opacity(0.08)));
                }
                canvas.draw_text(emoji, cell, &et);
                cells.push((cell, *emoji));
            }
        }
        if sections.iter().all(|(_, items)| items.is_empty()) {
            let mut nt = ctx.text_style();
            nt.h_align = TextAlign::Center;
            nt.color = theme.color("text_muted");
            let empty = if self.empty_text.is_empty() { ctx.ui.tr("Nenhum resultado") } else { self.empty_text.clone() };
            canvas.draw_text(&empty, RectF::new(area.x, area.y + 20.0, area.width, 30.0), &nt);
        }
        canvas.restore();
        *self.cells.borrow_mut() = cells;
    }
}
