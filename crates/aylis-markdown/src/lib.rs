//! # aylis-markdown
//!
//! O componente [`Markdown`]: mostra texto em Markdown (CommonMark com tabelas, riscado e
//! listas de tarefas) com as cores e fontes do tema, desenhado pelo próprio `Canvas`
//! (igual no Skia, no Direct2D e no navegador). Rola com a roda do mouse e avisa o clique
//! num link pelo evento `on_link` (o endereço vem em `EventArgs::Text`).
//!
//! O que lê: títulos, parágrafos, **negrito**, *itálico*, ~~riscado~~, `código`, blocos
//! de código, citações, listas (numeradas, com marcadores e de tarefas, aninhadas),
//! tabelas (com alinhamento), linhas horizontais, links e imagens (do projeto).
//!
//! O bloco de código de conversa (todas desligadas por padrão): a faixa com a linguagem e o
//! Copiar (`code_header`), o código comprido recolhido (`code_max_height`), a prévia do md e
//! do csv/tsv (`code_previews`), a linha longa rolando de lado (`code_scroll`) e os blocos que
//! o app desenha (`code_renderers`: o bloco vira a área de um componente filho).

pub mod layout;
pub mod parse;

use std::cell::{Cell, RefCell};

use aylis_core::{
    ArrangeItem, Brush, Canvas, Component, ComponentId, ControlBase, CursorShape, EventArgs, EventCtx, GradientStop, Image, Key, KeyEvent, MethodInfo,
    PaintCtx, PointF, PointerButton, PointerEvent, PointerKind, PropKind, PropValue, RectF, Shadow, SizeF, Stroke, TextStyle, Theme, Ui,
    WheelEvent, properties,
};

pub use layout::{CodeBlock, CodeColors, CodeOptions, EditorCode, Heading, Item, Layout, Palette, Sep, SpanLook, TextPos, detect_separator, slug};
pub use parse::{Block, Inline, parse};

/// Como o `highlight` acha o texto: o mesmo enum do `Label` (um nome só no catálogo).
pub use aylis_controls_base::HighlightMode;

/// O separador das colunas na prévia de um bloco `csv` (o `csv_separator`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CsvSeparator {
    /// Achado pelo texto (vírgula, ponto e vírgula ou tabulação).
    #[default]
    Auto,
    Comma,
    Semicolon,
    Tab,
}

impl CsvSeparator {
    /// O caractere pedido (`None`: achar pelo texto).
    pub fn char(self) -> Option<char> {
        match self {
            Self::Auto => None,
            Self::Comma => Some(','),
            Self::Semicolon => Some(';'),
            Self::Tab => Some('\t'),
        }
    }
}

impl aylis_core::PropEnum for CsvSeparator {
    const NAMES: &'static [&'static str] = &["auto", "comma", "semicolon", "tab"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Auto, Self::Comma, Self::Semicolon, Self::Tab].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// O registro do [`Markdown::link_at_point`] no acesso tipado (o endereço e o retângulo do
/// trecho, nas coordenadas do controle).
pub const LINK_AT_POINT: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "LinkAtPoint",
    fields: &[("url", PropKind::String), ("x", PropKind::Float), ("y", PropKind::Float), ("width", PropKind::Float), ("height", PropKind::Float)],
};

/// Texto em Markdown (um rótulo com texto rico).
///
/// - `text`: o Markdown; ou `source`, um arquivo do projeto (`assets/docs/ajuda.md`);
/// - `on_link`: clique num link (o endereço em `EventArgs::Text`, como está no texto: um
///   `javascript:` ou um `file:` chega igual, e é o app que decide se abre);
/// - rola sozinho quando o texto passa da altura (roda do mouse).
pub struct Markdown {
    pub base: ControlBase,
    /// O texto em Markdown; vale quando `source` está vazio.
    pub text: String,
    /// Um arquivo do projeto com o Markdown (`assets/docs/ajuda.md`); vence o `text`. Vazio:
    /// mostra o `text`.
    pub source: String,
    /// Tamanho da fonte do corpo (0 = o do tema).
    pub font_size: f32,
    /// Os blocos de código como no editor de código ([`EditorCode`]: as cores e o realce dele,
    /// a linha longa quebrando, sem o botão Copiar); `None`, como numa página. Pelo código (a
    /// dica do servidor de linguagem na IDE), ou pelas propriedades abaixo.
    pub editor_code: Option<EditorCode>,
    /// Os blocos de código com a cara do editor (liga o [`EditorCode`] com as duas de baixo).
    pub editor_look: bool,
    /// O tema de cores dos blocos com a cara do editor (vazio: o do app).
    pub code_theme: String,
    /// A linguagem dos blocos sem linguagem na cerca (`rust`, `python`...).
    pub code_language: String,
    /// A faixa em cima de cada bloco de código, com a linguagem (ou "code") e o "Copiar", que
    /// vira "Copiado!" por 2 s (o estilo `Markdown.code_header` do tema).
    pub code_header: bool,
    /// Acima desta altura (> 0), o código fica recolhido, com um degradê e a faixa "Expandir
    /// código" (aberto: "Recolher código"). 0: inteiro, como sempre.
    pub code_max_height: f32,
    /// O bloco `md` formatado e o `csv`/`tsv` como tabela, com o botão para ver o código e o
    /// "Copiar" do original.
    pub code_previews: bool,
    /// A linha longa do código rola de lado (a roda com Shift, ou a de lado), em vez de
    /// terminar em "…".
    pub code_scroll: bool,
    /// Os números dos blocos de código abertos (na ordem do texto, a partir de 0), separados
    /// por `;`: o app guarda (pelo `on_code_toggle`) e devolve no `on_bind` de uma lista.
    pub code_open: String,
    /// Os números dos blocos com prévia que mostram o código (como o `code_open`).
    pub code_raw: String,
    /// As linguagens que o app desenha (`mermaid; plantuml`): o bloco vira a área de um
    /// componente filho do `Markdown` (o primeiro filho no primeiro desses blocos, e assim por
    /// diante), na altura do componente.
    pub code_renderers: String,
    /// Os blocos que o app desenha ganham a faixa com a linguagem, o "Copiar" e o
    /// "Código"/"Visualizar" para ver o original (o padrão). Desligado: só a área do
    /// componente.
    pub code_renderer_header: bool,
    /// O separador das colunas na prévia dos blocos `csv` (`auto`: achado pelo texto).
    pub csv_separator: CsvSeparator,
    /// Os links já abertos, separados por `;`: o controle acrescenta o que a pessoa clica, e o
    /// app pode pôr os de antes (ou limpar). Pintados com o estilo `Markdown.link_visited`.
    pub visited_links: String,
    /// Os esquemas de link que viram trecho com estilo (`mention` em `[Ana](mention:42)`): o
    /// estilo `Markdown.mention` do tema, e o clique dispara `on_span_click`.
    pub spans: String,
    /// O texto pode ser selecionado e copiado (o padrão). Desligado: sem seleção e sem foco.
    pub selectable: bool,
    /// Como o `highlight` acha o texto: a frase inteira ou cada termo.
    pub highlight_mode: HighlightMode,
    /// O título para onde rolar: o identificador (`gravar-no-banco`, com ou sem `#`) ou o texto
    /// dele (o "Nesta página" de uma documentação, um link `pagina.md#secao`).
    pub anchor: String,
    /// A página e o título até onde já rolou (o `anchor` vale uma vez).
    anchored: RefCell<(String, String)>,
    /// O texto a destacar na página (sem diferença de maiúsculas), como o achado de uma busca:
    /// cada ocorrência ganha um fundo, e a página rola até a primeira.
    pub highlight: String,
    /// O texto (o hash do layout) e o destaque até onde já rolou (rola uma vez, como o
    /// `anchor`).
    highlighted: RefCell<(u64, String)>,
    loaded: RefCell<Option<(String, String)>>,
    cache: RefCell<Option<(u64, f32, Layout)>>,
    /// O texto montado pelo `Ui`, sem pintura (o `auto_size`, os blocos do app, o
    /// `link_at_point` antes da primeira pintura): vale enquanto não há o da pintura.
    built: RefCell<Option<Layout>>,
    scroll: Cell<f32>,
    /// O tamanho e o hash do último `text` gravado: o texto novo que continua o antigo (a
    /// resposta que chega aos pedaços) mantém a rolagem.
    text_mark: Cell<(usize, u64)>,
    content_height: Cell<f32>,
    /// Arrastando a barra: onde o polegar foi pego (distância do topo dele).
    bar_drag: Option<f32>,
    /// A linguagem escolhida nas abas de código (vale para todos os grupos, também nas
    /// próximas páginas, como nos sites de documentação).
    lang: String,
    /// Quadros seguidos esperando uma imagem carregar (com limite: um arquivo que nunca
    /// decodifica não deixa a página pedindo quadro para sempre).
    image_waits: Cell<u32>,
    /// As imagens do texto, pelo caminho: a mesma para o layout e o desenho, quadro a quadro
    /// (no navegador, cada `Image` nova recomeçava a decodificação e nunca ficava pronta).
    images: RefCell<std::collections::HashMap<String, Image>>,
    /// O texto selecionado: de onde começou (a âncora) até onde está (o cursor). Some quando o
    /// layout muda (outro texto ou outra largura).
    selection: Cell<Option<(TextPos, TextPos)>>,
    /// Arrastando para selecionar (e se já andou: aí soltar sobre um link não o abre).
    selecting: bool,
    dragged: bool,
    pressed_at: PointF,
    /// O botão Copiar sob o mouse e o que acabou de copiar (mostra "Copiado" até o mouse sair).
    copy_hover: Option<usize>,
    copied: Option<usize>,
    /// O Copiar da faixa de um bloco que acabou de copiar, e quando ("Copiado!" por 2 s).
    copied_at: Option<(usize, f64)>,
    /// O menu do botão direito (só "Copiar"), onde abriu.
    menu: Option<PointF>,
    /// A altura do `auto_size`: a chave do texto, a largura de dentro e a altura do layout.
    measured: RefCell<Option<(u64, f32, f32)>>,
    /// O tamanho das imagens do texto, pelo caminho, medido na pintura (o `auto_size` não tem
    /// o canvas).
    image_sizes: RefCell<std::collections::HashMap<String, SizeF>>,
    /// O `cursor` do form (o que o `Markdown` não pôs): volta a ele fora do texto e dos links.
    declared_cursor: CursorShape,
    /// O último cursor que o `Markdown` pôs (outro no controle: o app trocou o declarado).
    applied_cursor: Option<CursorShape>,
    /// Quanto cada bloco de código está rolado de lado, pelo número dele.
    hscroll: std::collections::HashMap<usize, f32>,
    /// O link sob o mouse (o do último `on_link_hover`) e onde está, nas coordenadas do controle.
    hovered_link: Option<(String, RectF)>,
    /// As áreas dos blocos que o app desenha (no conteúdo) e a altura de cada componente com
    /// que foram montadas: o `arrange` põe os filhos nelas.
    slots: RefCell<(Vec<RectF>, Vec<f32>)>,
    /// Os blocos que o app desenha já avisados pelo `on_code_block` (a chave do texto).
    announced: u64,
}

/// A largura da faixa da barra que aceita o clique (a barra pintada é mais fina).
const BAR_HIT: f32 = 12.0;

/// O menu do botão direito: largura e altura.
const MENU: SizeF = SizeF { width: 132.0, height: 32.0 };

/// Quanto tempo o "Copiado!" da faixa do bloco fica, em segundos.
const COPIED_FOR: f64 = 2.0;

impl Default for Markdown {
    fn default() -> Self {
        let mut base = ControlBase::new(320.0, 200.0);
        // Com foco: o Ctrl+C e o Ctrl+A da seleção.
        base.set_padding(8.0).set_clip_children(true).set_can_focus(true);
        Self {
            base,
            text: "# Título\n\nTexto com **negrito**, *itálico* e `código`.\n\n- um\n- dois\n".into(),
            source: String::new(),
            font_size: 0.0,
            editor_code: None,
            editor_look: false,
            code_theme: String::new(),
            code_language: String::new(),
            code_header: false,
            code_max_height: 0.0,
            code_previews: false,
            code_scroll: false,
            code_open: String::new(),
            code_raw: String::new(),
            code_renderers: String::new(),
            code_renderer_header: true,
            csv_separator: CsvSeparator::Auto,
            visited_links: String::new(),
            spans: String::new(),
            selectable: true,
            highlight_mode: HighlightMode::Phrase,
            anchor: String::new(),
            anchored: RefCell::default(),
            highlight: String::new(),
            highlighted: RefCell::default(),
            loaded: RefCell::new(None),
            cache: RefCell::new(None),
            built: RefCell::new(None),
            scroll: Cell::new(0.0),
            content_height: Cell::new(0.0),
            bar_drag: None,
            lang: String::new(),
            image_waits: Cell::new(0),
            images: RefCell::default(),
            selection: Cell::new(None),
            selecting: false,
            dragged: false,
            pressed_at: PointF::default(),
            copy_hover: None,
            copied: None,
            copied_at: None,
            menu: None,
            measured: RefCell::new(None),
            image_sizes: RefCell::default(),
            declared_cursor: CursorShape::Default,
            applied_cursor: None,
            hscroll: Default::default(),
            text_mark: Cell::new((0, 0)),
            hovered_link: None,
            slots: RefCell::default(),
            announced: 0,
        }
    }
}

/// Os números de uma lista `1;3` (o `code_open`).
fn numbers(list: &str) -> Vec<usize> {
    list.split([';', ',']).filter_map(|s| s.trim().parse().ok()).collect()
}

/// Os nomes de uma lista `mermaid; plantuml` (também com vírgula).
/// Os links visitados: separados só por `;` (um endereço pode ter vírgula).
fn visited_list(list: &str) -> Vec<String> {
    list.split(';').map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect()
}

fn names(list: &str) -> Vec<String> {
    list.split([';', ',']).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect()
}

/// Um texto em JSON (entre aspas, com os escapes).
fn json_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

impl Markdown {
    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into(), ..Default::default() }
    }

    /// Altura do conteúdo no último desenho (para quem quiser ajustar o tamanho).
    pub fn content_height(&self) -> f32 {
        self.content_height.get()
    }

    /// O texto montado na última pintura (os trechos, nas coordenadas do conteúdo, e os blocos
    /// de código), para quem desenha por cima ou confere o que apareceu.
    pub fn layout(&self) -> Option<Layout> {
        self.cache.borrow().as_ref().map(|(_, _, l)| l.clone())
    }

    /// Quanto o texto está rolado (0 = o começo).
    pub fn scroll_offset(&self) -> f32 {
        self.scroll.get()
    }

    /// Volta ao começo.
    pub fn scroll_to_top(&mut self) {
        self.scroll.set(0.0);
    }

    /// O app desenha (`on`) ou deixa de desenhar os blocos da linguagem `language` (o
    /// `code_renderers`).
    pub fn set_code_renderer(&mut self, language: &str, on: bool) {
        let language = language.trim();
        let mut list: Vec<String> = names(&self.code_renderers).into_iter().filter(|l| !l.eq_ignore_ascii_case(language)).collect();
        if on && !language.is_empty() {
            list.push(language.to_string());
        }
        self.code_renderers = list.join("; ");
        self.cache.replace(None);
        self.built.replace(None);
    }

    /// O link no ponto `p` (coordenadas do controle): o endereço e o retângulo do trecho (nas
    /// mesmas coordenadas). Vale também para os trechos com estilo (`mention:42`).
    /// Antes da primeira pintura (uma linha de lista que ainda não apareceu), vale o texto
    /// montado pelo `Ui` (pelo `invoke`, ou o do `auto_size`).
    pub fn link_at_point(&self, p: PointF) -> Option<(String, RectF)> {
        let cache = self.cache.borrow();
        let built = self.built.borrow();
        let layout = cache.as_ref().map(|(_, _, l)| l).or(built.as_ref())?;
        let at = self.content_point(p);
        let (url, rect) = layout.items.iter().find_map(|i| match i {
            Item::Text { rect, link: Some(l), .. } if rect.contains(at) => Some((l.clone(), *rect)),
            _ => None,
        })?;
        let inner = self.inner();
        Some((url, RectF::new(rect.x + inner.x, rect.y + inner.y - self.scroll.get(), rect.width, rect.height)))
    }

    fn sync(&mut self, name: &str) {
        if name == "source" {
            self.text_mark.set((0, 0));
        }
        // O título pedido de novo (o mesmo do "Nesta página", depois de rolar) rola de novo; o
        // texto continua o mesmo, sem refazer o layout.
        if name == "anchor" {
            self.anchored.replace(Default::default());
            return;
        }
        if name == "highlight" || name == "highlight_mode" {
            self.highlighted.replace(Default::default());
            return;
        }
        if name == "selectable" {
            self.base.set_can_focus(self.selectable);
            self.selection.set(None);
            self.selecting = false;
            self.menu = None;
            return;
        }
        if matches!(name, "editor_look" | "code_theme" | "code_language") {
            self.editor_code = self.editor_look.then(|| EditorCode { color_theme: self.code_theme.clone(), language: self.code_language.clone() });
        }
        self.cache.replace(None);
        self.built.replace(None);
        // Abrir, recolher e trocar a prévia de um bloco não volta ao começo (o `on_bind` de uma
        // lista devolve os dois junto com o texto, que já volta).
        if matches!(name, "code_open" | "code_raw") {
            return;
        }
        // O texto que continua o anterior (mais um pedaço da resposta): quem estava lendo fica
        // onde estava.
        if name == "text" {
            let (len, hash) = self.text_mark.get();
            let appended = len > 0 && self.text.len() >= len && self.text.is_char_boundary(len) && text_hash(&self.text[..len]) == hash;
            self.text_mark.set((self.text.len(), text_hash(&self.text)));
            if appended {
                self.hovered_link = None;
                return;
            }
        }
        self.scroll.set(0.0);
        self.selection.set(None);
        self.menu = None;
        if matches!(name, "text" | "source") {
            self.hscroll.clear();
            self.hovered_link = None;
        }
    }

    /// O texto selecionado (vazio sem seleção).
    pub fn selected_text(&self) -> String {
        let cache = self.cache.borrow();
        match (cache.as_ref(), self.selection.get()) {
            (Some((_, _, layout)), Some((a, b))) if a != b => layout.text_between(a, b),
            _ => String::new(),
        }
    }

    /// Seleciona o texto todo (o Ctrl+A).
    pub fn select_all(&mut self) {
        if !self.selectable {
            return;
        }
        let bounds = self.cache.borrow().as_ref().and_then(|(_, _, l)| l.text_bounds());
        self.selection.set(bounds);
    }

    /// Ponto do controle → ponto do conteúdo (o topo do texto é 0).
    fn content_point(&self, p: PointF) -> PointF {
        let inner = self.inner();
        PointF::new(p.x - inner.x, p.y - inner.y + self.scroll.get())
    }

    /// Como [`Markdown::content_point`], dentro da parte rolada de lado de um bloco de código.
    fn text_point(&self, layout: &Layout, p: PointF) -> PointF {
        let mut at = self.content_point(p);
        if let Some(b) = layout.code_blocks.iter().find(|b| b.view.contains(at)) {
            at.x += self.hscroll.get(&b.index).copied().unwrap_or(0.0);
        }
        at
    }

    /// O ponto do texto sob `p` (coordenadas do controle), com o caractere medido pela fonte.
    fn text_pos(&self, ui: &Ui, p: PointF) -> Option<TextPos> {
        let cache = self.cache.borrow();
        let (_, _, layout) = cache.as_ref()?;
        let at = self.text_point(layout, p);
        layout.text_pos_at(at, &mut |n, x| match &layout.items[n] {
            Item::Text { rect, text, style, .. } => char_at(ui, text, style, x - rect.x),
            _ => 0,
        })
    }

    /// Copia `text` para a área de transferência.
    fn copy_text(ctx: &mut EventCtx<'_>, text: &str) {
        if text.is_empty() {
            return;
        }
        aylis_core::clipboard::set_text(ctx.ui, text);
    }

    /// O retângulo do menu do botão direito (dentro do controle).
    fn menu_rect(&self) -> Option<RectF> {
        let at = self.menu?;
        let b = self.base.bounds();
        Some(RectF::new(at.x.min(b.width - MENU.width).max(0.0), at.y.min(b.height - MENU.height).max(0.0), MENU.width, MENU.height))
    }

    fn markdown(&self, ctx: &PaintCtx<'_>) -> String {
        self.markdown_with(|path| ctx.resource(path))
    }

    /// O Markdown do `text` ou do arquivo `source` (lido por `read` uma vez por arquivo).
    fn markdown_with(&self, read: impl FnOnce(&str) -> Option<Vec<u8>>) -> String {
        if self.source.is_empty() {
            return self.text.clone();
        }
        let mut loaded = self.loaded.borrow_mut();
        if loaded.as_ref().is_none_or(|(s, _)| *s != self.source) {
            let text = read(&self.source).map(|d| String::from_utf8_lossy(&d).to_string()).unwrap_or_default();
            *loaded = Some((self.source.clone(), text));
        }
        loaded.as_ref().map(|(_, t)| t.clone()).unwrap_or_default()
    }

    fn inner(&self) -> RectF {
        let b = self.base.bounds();
        let p = self.base.padding();
        RectF::new(p.left, p.top, (b.width - p.left - p.right).max(0.0), (b.height - p.top - p.bottom).max(0.0))
    }

    /// Os estilos do tema e as opções dos blocos de código na paleta: o link, os trechos com
    /// estilo (`Markdown.mention`, com a variante do controle por cima), a faixa do bloco e a
    /// altura de cada componente que o app pôs (`rendered`).
    fn dress(&self, palette: &mut Palette, theme: &Theme, rendered: Vec<f32>) {
        let variant = self.base.style();
        palette.link_look = SpanLook::from_theme(theme, "Markdown", variant, "link");
        palette.link_visited_look = SpanLook::from_theme(theme, "Markdown", variant, "link_visited");
        palette.visited = visited_list(&self.visited_links);
        palette.spans = names(&self.spans).into_iter().map(|s| {
            let look = SpanLook::from_theme(theme, "Markdown", variant, &s);
            (s, look)
        }).collect();
        palette.options = CodeOptions {
            header: self.code_header,
            header_look: SpanLook::from_theme(theme, "Markdown", variant, "code_header"),
            max_height: self.code_max_height.max(0.0),
            previews: self.code_previews,
            scroll: self.code_scroll,
            open: numbers(&self.code_open),
            raw: numbers(&self.code_raw),
            renderers: names(&self.code_renderers),
            rendered,
            renderer_header: self.code_renderer_header,
            csv_separator: self.csv_separator.char(),
        };
    }

    /// A altura de cada componente filho que vai num bloco desenhado pelo app (os soltos, à
    /// mostra, na ordem); vazio sem `code_renderers`.
    fn rendered_heights(&self, ui: &Ui, id: ComponentId) -> Vec<f32> {
        if self.code_renderers.trim().is_empty() {
            return Vec::new();
        }
        ui.children(id)
            .iter()
            .filter_map(|&c| ui.control(c).filter(|cb| cb.visible() && cb.align() == aylis_core::Align::None).map(|cb| cb.height()))
            .collect()
    }

    /// O texto montado como na pintura, medido pelo `Ui` (o `auto_size` e o lugar dos
    /// componentes dos blocos que o app desenha, antes da primeira pintura): a chave e o layout.
    fn build_with_ui(&self, ui: &Ui, id: ComponentId, inner: f32) -> (u64, Layout) {
        let theme = ui.theme_of(id);
        let mut palette = Palette::from_theme(theme, self.font_size);
        // Como o `PaintCtx::font` e o `monospace_font` da pintura.
        let base_font = ui.font_of(id);
        let own = self.base.font().size;
        let scale = self.base.text_scale();
        palette.body = aylis_core::FontSpec { size: own.unwrap_or(palette.body.size) * scale, ..base_font.clone() };
        let chosen = std::iter::successors(Some(id), |&c| ui.parent(c)).any(|c| ui.control(c).is_some_and(|cb| !cb.font().family.is_empty()));
        if chosen && self.editor_code.is_none() {
            palette.mono = aylis_core::FontSpec { size: own.unwrap_or(palette.mono.size) * scale, ..base_font };
        }
        palette.editor = self.editor_code.clone();
        self.dress(&mut palette, theme, self.rendered_heights(ui, id));
        let text = self.markdown_with(|path| ui.services().resources.as_ref()?.read(path));
        let sizes = self.image_sizes.borrow().clone();
        let font_key = format!("{:?}{:?}{}{}{:?}{:?}{:?}{:?}", palette.body, palette.mono, theme.name, self.lang, palette.options, palette.spans, palette.link_look, palette.code);
        let font_key = format!("{font_key}{:?}{:?}", palette.link_visited_look, palette.visited);
        let key = hash(&text, palette.body.size, &font_key) ^ (sizes.len() as u64) << 7;
        let blocks = parse(&text);
        let mut measure = |s: &str, style: &TextStyle| ui.measure_text(s, style).width;
        let mut images = |url: &str| sizes.get(&resolve(&self.source, url)).copied();
        let layout = Layout::build_in(&blocks, inner, &palette, &self.lang, &mut measure, &mut images);
        (key, layout)
    }

    /// Guarda as áreas dos blocos desenhados pelo app; devolve se mudaram.
    fn store_slots(&self, layout: &Layout, heights: &[f32]) -> bool {
        let slots = layout.slots();
        let mut stored = self.slots.borrow_mut();
        if stored.0 == slots {
            return false;
        }
        *stored = (slots, heights.to_vec());
        true
    }

    /// Antes da pintura (o texto mudou, o tamanho mudou): monta o texto pelo `Ui` para pôr os
    /// componentes dos blocos que o app desenha no lugar e, com o texto novo, avisa cada bloco
    /// dessas linguagens pelo `on_code_block` (`[linguagem, código, número]`).
    fn prepare(&mut self, ctx: &mut EventCtx<'_>, announce: bool) {
        if self.code_renderers.trim().is_empty() {
            return;
        }
        let inner = self.inner().width;
        if inner <= 0.0 {
            return;
        }
        let (key, layout) = self.build_with_ui(ctx.ui, ctx.id, inner);
        let heights = self.rendered_heights(ctx.ui, ctx.id);
        if self.store_slots(&layout, &heights) {
            ctx.ui.invalidate_form(ctx.id);
        }
        if announce && key != self.announced {
            self.announced = key;
            let renderers = names(&self.code_renderers);
            // (com a faixa, a área do componente e o bloco têm o mesmo número: um aviso só)
            let mut seen = std::collections::HashSet::new();
            for b in layout.code_blocks.iter().filter(|b| renderers.iter().any(|r| r.eq_ignore_ascii_case(&b.lang)) && seen.insert(b.index)) {
                ctx.fire("on_code_block", EventArgs::List(vec![b.lang.clone(), b.text.clone(), b.index.to_string()]));
            }
        }
    }

    /// A barra de rolagem: o topo e a altura do polegar (coordenadas do controle) e o máximo da
    /// rolagem; `None` se o texto cabe.
    fn bar(&self) -> Option<(f32, f32, f32)> {
        let inner = self.inner();
        let height = self.content_height.get();
        let max = (height - inner.height).max(0.0);
        if max <= 0.0 || height <= 0.0 {
            return None;
        }
        let h = (inner.height * inner.height / height).max(24.0);
        Some((inner.y + (inner.height - h) * (self.scroll.get() / max).clamp(0.0, 1.0), h, max))
    }

    /// Arrastando a barra até `y` (coordenadas do controle): rola junto.
    fn drag_bar(&mut self, y: f32) {
        let (Some(grab), Some((_, h, max))) = (self.bar_drag, self.bar()) else { return };
        let inner = self.inner();
        let room = (inner.height - h).max(1.0);
        self.scroll.set(((y - grab - inner.y) / room).clamp(0.0, 1.0) * max);
    }

    /// Rolou: os componentes dos blocos que o app desenha vão junto (um layout novo).
    fn scrolled(&self, ctx: &mut EventCtx<'_>) {
        if !self.slots.borrow().0.is_empty() {
            ctx.ui.invalidate_form(ctx.id);
        }
    }

    /// A imagem do caminho `url` do texto (relativo à página), a mesma de quadro a quadro.
    fn image(&self, ctx: &PaintCtx<'_>, url: &str) -> Option<Image> {
        let path = resolve(&self.source, url);
        if let Some(image) = self.images.borrow().get(&path) {
            return Some(image.clone());
        }
        let image = ctx.resource_image(&path)?;
        self.images.borrow_mut().insert(path, image.clone());
        Some(image)
    }

    /// A aba de código no ponto (coordenadas do controle): a linguagem dela.
    fn tab_at(&self, p: PointF) -> Option<String> {
        let cache = self.cache.borrow();
        let (_, _, layout) = cache.as_ref()?;
        layout.tab_at(self.content_point(p)).map(str::to_string)
    }

    /// O botão de texto de um bloco de código no ponto (coordenadas do controle).
    fn action_at(&self, p: PointF) -> Option<String> {
        let cache = self.cache.borrow();
        let (_, _, layout) = cache.as_ref()?;
        layout.action_at(self.content_point(p)).map(str::to_string)
    }

    /// O link no ponto (coordenadas do controle).
    fn link_at(&self, p: PointF) -> Option<String> {
        let cache = self.cache.borrow();
        let (_, _, layout) = cache.as_ref()?;
        layout.link_at(self.content_point(p)).map(str::to_string)
    }

    /// Um botão de texto de um bloco: abre ou recolhe (`open:3`, `close:3`), mostra a prévia
    /// ou o código (`view:3`, `raw:3`); grava no `code_open`/`code_raw` e avisa o app.
    fn toggle(&mut self, ctx: &mut EventCtx<'_>, action: &str) {
        let Some((what, n)) = action.split_once(':') else { return };
        let Ok(n) = n.parse::<usize>() else { return };
        let (list, on) = match what {
            "open" => (&mut self.code_open, true),
            "close" => (&mut self.code_open, false),
            "raw" => (&mut self.code_raw, true),
            "view" => (&mut self.code_raw, false),
            _ => return,
        };
        let mut set: Vec<usize> = numbers(list).into_iter().filter(|&k| k != n).collect();
        if on {
            set.push(n);
        }
        set.sort_unstable();
        *list = set.iter().map(usize::to_string).collect::<Vec<_>>().join(";");
        self.cache.replace(None);
        self.built.replace(None);
        self.selection.set(None);
        ctx.fire("on_code_toggle", EventArgs::Text(action.to_string()));
        // A altura mudou: quem mede pelo conteúdo (`auto_size`) e os componentes dos blocos.
        ctx.ui.invalidate_form(ctx.id);
        ctx.repaint();
    }

    /// O mouse passou para outro link (ou saiu de um): `on_link_hover` com o endereço e o
    /// retângulo (`[endereço, x, y, largura, altura]`, nas coordenadas do controle), ou vazio.
    fn hover_link(&mut self, ctx: &mut EventCtx<'_>, link: Option<(String, RectF)>) {
        if link.as_ref().map(|(u, _)| u) == self.hovered_link.as_ref().map(|(u, _)| u) && link.as_ref().map(|(_, r)| r) == self.hovered_link.as_ref().map(|(_, r)| r) {
            return;
        }
        self.hovered_link = link.clone();
        let args = match link {
            Some((url, r)) => vec![url, r.x.to_string(), r.y.to_string(), r.width.to_string(), r.height.to_string()],
            None => Vec::new(),
        };
        ctx.fire("on_link_hover", EventArgs::List(args));
    }
}

fn hash(text: &str, size: f32, theme: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    size.to_bits().hash(&mut h);
    theme.hash(&mut h);
    h.finish()
}

impl Component for Markdown {
    fn class_name(&self) -> &'static str {
        "Markdown"
    }

    fn control(&self) -> Option<&ControlBase> {
        Some(&self.base)
    }

    fn control_mut(&mut self) -> Option<&mut ControlBase> {
        Some(&mut self.base)
    }

    properties! {
        text: String => "Data",
        source: String => "Data",
        anchor: String => "Data",
        highlight: String => "Data",
        highlight_mode: HighlightMode => "Behavior",
        selectable: bool => "Behavior",
        spans: String as List => "Behavior",
        font_size: f32 => "Appearance",
        editor_look: bool => "Appearance",
        code_theme: String => "Appearance",
        code_language: String => "Appearance",
        code_header: bool => "Appearance",
        code_max_height: f32 => "Appearance",
        code_previews: bool => "Appearance",
        code_scroll: bool => "Appearance",
        code_open: String as NumberList => "Data",
        code_raw: String as NumberList => "Data",
        code_renderers: String as List => "Behavior",
        code_renderer_header: bool => "Appearance",
        csv_separator: CsvSeparator => "Behavior",
        visited_links: String as List => "Data";
        events: on_link: String, on_link_hover: Vec<String>, on_span_click: Vec<String>, on_code_toggle: String, on_code_block: Vec<String>;
        on_set: sync
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("link_at_point", &[PropKind::Float, PropKind::Float], Some(PropKind::Record(&LINK_AT_POINT))).params(&["x", "y"]),
            MethodInfo::new("set_code_renderer", &[PropKind::String, PropKind::Bool], None).params(&["language", "on"]),
        ];
        METHODS
    }

    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        let float = |i: usize| args.get(i).and_then(|v| v.to_f64().ok()).unwrap_or(0.0) as f32;
        match method {
            "link_at_point" => Ok({
                // Sem pintura ainda: monta pelo `Ui`, como a pintura montaria.
                let inner = self.inner().width;
                if self.cache.borrow().is_none() && inner > 0.0 {
                    let (_, layout) = self.build_with_ui(ctx.ui, ctx.id, inner);
                    self.built.replace(Some(layout));
                }
                PropValue::String(match self.link_at_point(PointF::new(float(0), float(1))) {
                Some((url, r)) => format!("{{\"url\":{},\"x\":{},\"y\":{},\"width\":{},\"height\":{}}}", json_string(&url), r.x, r.y, r.width, r.height),
                None => "null".into(),
            })
            }),
            "set_code_renderer" => {
                let language = args.first().and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
                let on = args.get(1).and_then(|v| v.to_bool().ok()).unwrap_or(true);
                self.set_code_renderer(&language, on);
                self.prepare(ctx, true);
                ctx.repaint();
                Ok(PropValue::Null)
            }
            _ => Err(format!("Markdown não tem o método '{method}'")),
        }
    }

    fn layout_hooks(&self) -> Option<&dyn aylis_core::LayoutHooks> {
        Some(self)
    }

    /// O texto (ou as linguagens desenhadas pelo app) mudou por nome: os componentes dos blocos
    /// vão para o lugar novo, e o app é avisado de cada bloco a desenhar.
    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        if matches!(name, "text" | "source" | "code_renderers" | "font_size" | "code_open" | "code_raw" | "code_header" | "code_max_height" | "code_previews" | "code_renderer_header" | "csv_separator") {
            self.prepare(ctx, true);
        }
    }

    fn resized(&mut self, ctx: &mut EventCtx<'_>) {
        self.prepare(ctx, false);
    }

    /// O foco saiu: a seleção (e o menu Copiar) sai junto, como num campo de texto.
    fn focus_exit(&mut self, ctx: &mut EventCtx<'_>) {
        self.selecting = false;
        if self.selection.take().is_some() || self.menu.take().is_some() {
            ctx.repaint();
        }
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let inner = self.inner();
        if inner.width <= 0.0 {
            return;
        }
        let mut palette = Palette::from_theme(ctx.theme, self.font_size);
        // A fonte do controle (`font_family`, `font_italic`...) no corpo; no código também,
        // se a família for escolhida (senão, a monoespaçada do tema). Com a cara do editor, a
        // do editor (a monoespaçada do tema), mesmo com a família escolhida num pai.
        palette.body = ctx.font(palette.body.size);
        let mono = ctx.monospace_font(palette.mono.size);
        if mono.family != "monospace" && self.editor_code.is_none() {
            palette.mono = mono;
        }
        palette.editor = self.editor_code.clone();
        let rendered = self.rendered_heights(ctx.ui, ctx.id);
        self.dress(&mut palette, ctx.theme, rendered.clone());
        let text = self.markdown(ctx);
        let font_key = format!(
            "{}{}{:?}{:?}{:?}{:?}{:?}{:?}",
            palette.body.family, palette.body.italic, palette.body.weight, palette.editor, palette.options, palette.spans, palette.link_look, palette.code
        );
        let font_key = format!("{font_key}{:?}{:?}", palette.link_visited_look, palette.visited);
        let key = hash(&text, palette.body.size, &format!("{}{font_key}{}", ctx.theme.name, self.lang)) ^ (palette.text.r as u64) << 1;
        let stale = self.cache.borrow().as_ref().is_none_or(|(k, w, _)| *k != key || (*w - inner.width).abs() > 0.5);
        // Uma imagem que ainda carrega (no navegador, a decodificação é assíncrona): o layout
        // desta vez sai com o texto alternativo e não fica guardado; o próximo quadro tenta de novo.
        let loading = Cell::new(false);
        if stale {
            let blocks = parse(&text);
            // As duas medidas usam o canvas (uma de cada vez).
            let shared = RefCell::new(&mut *canvas);
            let mut images = |url: &str| -> Option<SizeF> {
                let image = self.image(ctx, url)?;
                let size = shared.borrow_mut().image_size(&image);
                match size {
                    // Para o `auto_size`, que mede sem o canvas.
                    Some(s) => {
                        self.image_sizes.borrow_mut().insert(resolve(&self.source, url), s);
                    }
                    None => loading.set(true),
                }
                size
            };
            let mut measure = |s: &str, style: &TextStyle| ctx_measure(&mut **shared.borrow_mut(), s, style);
            let layout = Layout::build_in(&blocks, inner.width, &palette, &self.lang, &mut measure, &mut images);
            // Outro layout: os índices da seleção apontariam para outros trechos.
            if self.cache.borrow().as_ref().is_none_or(|(_, _, old)| old.items.len() != layout.items.len() || old.items.iter().zip(&layout.items).any(|(a, b)| a.rect() != b.rect())) {
                self.selection.set(None);
            }
            self.store_slots(&layout, &rendered);
            self.cache.replace(Some((key, inner.width, layout)));
        }
        let cache = self.cache.borrow();
        let Some((_, _, layout)) = cache.as_ref() else { return };
        self.content_height.set(layout.height);
        let max = (layout.height - inner.height).max(0.0);
        // O título pedido em `anchor` (pelo identificador ou pelo texto): rola até ele uma vez,
        // quando a página e o título mudam (depois, a roda manda).
        let wanted = (self.source.clone(), self.anchor.clone());
        if !self.anchor.is_empty() && *self.anchored.borrow() != wanted {
            let target = self.anchor.trim_start_matches('#');
            if let Some(h) = layout.headings.iter().find(|h| h.slug == target || h.text == target || h.slug == crate::layout::slug(target)) {
                self.scroll.set((h.y - 4.0).clamp(0.0, max));
            }
            *self.anchored.borrow_mut() = wanted;
        }
        let needles = needles(&self.highlight, self.highlight_mode);
        // O `highlight`: rola até a primeira ocorrência uma vez (quando o texto ou o destaque
        // mudam), se nenhum título foi pedido.
        let wanted = (key, format!("{}{:?}", self.highlight, self.highlight_mode));
        if *self.highlighted.borrow() != wanted {
            if self.anchor.is_empty() && !needles.is_empty() {
                let first = layout.items.iter().find_map(|i| match i {
                    Item::Text { rect, text, .. } if !find_all(text, &needles, self.highlight_mode).is_empty() => Some(rect.y),
                    _ => None,
                });
                if let Some(y) = first {
                    self.scroll.set((y - inner.height / 3.0).clamp(0.0, max));
                }
            }
            *self.highlighted.borrow_mut() = wanted;
        }
        if self.scroll.get() > max {
            self.scroll.set(max);
        }
        canvas.save();
        canvas.clip_rect(inner);
        canvas.translate(inner.x, inner.y - self.scroll.get());
        let visible = RectF::new(0.0, self.scroll.get(), inner.width, inner.height);
        let selection = self.selection.get().filter(|(a, b)| a != b).map(|(a, b)| if a <= b { (a, b) } else { (b, a) });
        let found_look = SpanLook::from_theme(ctx.theme, "Markdown", self.base.style(), "highlight");
        let look = ItemLook {
            // A seleção pelo estilo (`Markdown.<variante>.selection`, o `fill`): numa bolha da
            // cor do `primary`, o realce padrão some.
            selected: Brush::Solid(SpanLook::from_theme(ctx.theme, "Markdown", self.base.style(), "selection").fill.unwrap_or_else(|| ctx.theme.color("primary").with_opacity(0.28))),
            found: Brush::Solid(found_look.fill.unwrap_or_else(|| ctx.theme.color("warning").with_opacity(0.4))),
            found_look,
            needles,
            mode: self.highlight_mode,
            selection,
            visible,
        };
        let copied_now = self.copied_at.filter(|(_, t)| ctx.time < t + COPIED_FOR).map(|(n, _)| n);
        let mut block = 0usize;
        for (n, item) in layout.items.iter().enumerate() {
            // A parte de um bloco de código que rola de lado ou recolhe: recortada na `view`
            // dele, deslocada pela rolagem.
            while block < layout.code_blocks.len() && layout.code_blocks[block].items.end <= n {
                block += 1;
            }
            let part = layout.code_blocks.get(block).filter(|b| b.items.contains(&n));
            if let Some(b) = part {
                canvas.save();
                canvas.clip_rect(b.view);
                canvas.translate(-self.hscroll.get(&b.index).copied().unwrap_or(0.0), 0.0);
            }
            self.paint_item(canvas, ctx, n, item, &look, copied_now);
            if part.is_some() {
                canvas.restore();
            }
        }
        // A barra de lado dos blocos que rolam.
        for b in &layout.code_blocks {
            let overflow = b.content_width - b.view.width;
            if overflow > 0.5 && b.view.bottom() >= visible.y && b.view.y <= visible.bottom() {
                let at = self.hscroll.get(&b.index).copied().unwrap_or(0.0).clamp(0.0, overflow);
                let w = (b.view.width * b.view.width / b.content_width).max(24.0);
                let x = b.view.x + (b.view.width - w) * (at / overflow);
                canvas.fill_rect(RectF::new(x, b.view.bottom() - 4.0, w, 3.0), 1.5, &Brush::Solid(ctx.theme.color("text_muted").with_opacity(0.4)));
            }
        }
        canvas.restore();
        // O menu do botão direito.
        if let Some(r) = self.menu_rect() {
            canvas.draw_shadow(r, 6.0, &Shadow::new(aylis_core::Color::BLACK.with_opacity(0.3), 12.0, 0.0, 4.0));
            canvas.fill_rect(r, 6.0, &Brush::Solid(ctx.theme.color("surface")));
            canvas.stroke_rect(r, 6.0, &Stroke::new(ctx.theme.color("border"), 1.0));
            let style = TextStyle { font: ctx.font(ctx.style.font.size), color: ctx.theme.color("text"), v_align: aylis_core::TextAlign::Center, ..Default::default() };
            canvas.draw_text(&aylis_core::messages::t("Copiar"), RectF::new(r.x + 12.0, r.y, r.width - 24.0, r.height), &style);
            let hint = TextStyle { color: ctx.theme.color("text_muted"), h_align: aylis_core::TextAlign::Trailing, ..style };
            canvas.draw_text(if cfg!(target_os = "macos") { "⌘C" } else { "Ctrl+C" }, RectF::new(r.x + 12.0, r.y, r.width - 24.0, r.height), &hint);
        }
        // A barra de rolagem, fina, quando o texto passa da altura (clicável e arrastável numa
        // faixa mais larga que ela, `BAR_HIT`).
        drop(cache);
        if let Some((y, h, _)) = self.bar() {
            let r = RectF::new(ctx.rect.width - 5.0, y, 3.0, h);
            let alpha = if self.bar_drag.is_some() { 0.7 } else { 0.4 };
            canvas.fill_rect(r, 1.5, &Brush::Solid(ctx.theme.color("text_muted").with_opacity(alpha)));
        }
        // O "Copiado!" da faixa volta a "Copiar" sozinho.
        if let Some((_, t)) = self.copied_at.filter(|(_, t)| ctx.time < t + COPIED_FOR) {
            ctx.request_frame_at(t + COPIED_FOR);
        }
        // Imagem carregando: confere de novo 20 vezes por segundo (antes, a cada atualização do
        // monitor), por até 10 s.
        if loading.get() && self.image_waits.get() < 200 {
            self.image_waits.set(self.image_waits.get() + 1);
            self.cache.replace(None);
            self.built.replace(None);
            ctx.request_frame_at(ctx.time + 0.05);
        } else if stale {
            self.image_waits.set(0);
        }
    }

    fn wheel(&mut self, ctx: &mut EventCtx<'_>, event: &WheelEvent) {
        // A roda de lado (ou com Shift) sobre um bloco que rola de lado: rola o bloco.
        if self.code_scroll {
            let sideways = if event.delta.x != 0.0 { event.delta.x } else if event.modifiers.shift { event.delta.y } else { 0.0 };
            if sideways != 0.0 {
                let at = self.content_point(event.position);
                let target = self.cache.borrow().as_ref().and_then(|(_, _, l)| l.code_blocks.iter().find(|b| b.view.contains(at)).map(|b| (b.index, (b.content_width - b.view.width).max(0.0))));
                if let Some((index, overflow)) = target.filter(|(_, o)| *o > 0.0) {
                    let now = self.hscroll.get(&index).copied().unwrap_or(0.0);
                    let next = (now - sideways).clamp(0.0, overflow);
                    if next != now {
                        self.hscroll.insert(index, next);
                        ctx.repaint();
                    }
                    ctx.set_handled();
                    return;
                }
            }
        }
        let max = (self.content_height.get() - self.inner().height).max(0.0);
        let next = (self.scroll.get() - event.delta.y).clamp(0.0, max);
        if next != self.scroll.get() {
            self.scroll.set(next);
            self.scrolled(ctx);
            ctx.repaint();
            ctx.set_handled();
        }
    }

    /// Na faixa da barra (a da direita): pega a barra; fora do polegar, ele pula para o clique.
    /// No texto: começa a seleção (duplo clique, a palavra; triplo, o parágrafo; com Shift,
    /// estende a que já existe). O botão direito com algo selecionado abre o menu Copiar.
    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        // O menu aberto: o clique nele copia; fora, só fecha.
        if let Some(r) = self.menu_rect() {
            self.menu = None;
            ctx.repaint();
            ctx.set_handled();
            if r.contains(event.position) && event.button == PointerButton::Primary {
                let text = self.selected_text();
                Self::copy_text(ctx, &text);
            }
            return;
        }
        if let Some((top, h, _)) = self.bar() {
            if event.position.x >= self.base.bounds().width - BAR_HIT {
                let grab = if event.position.y >= top && event.position.y <= top + h { event.position.y - top } else { h / 2.0 };
                self.bar_drag = Some(grab);
                self.drag_bar(event.position.y);
                self.scrolled(ctx);
                ctx.repaint();
                ctx.set_handled();
                return;
            }
        }
        if !self.selectable {
            return;
        }
        if event.button == PointerButton::Secondary {
            if !self.selected_text().is_empty() {
                self.menu = Some(event.position);
                ctx.repaint();
                ctx.set_handled();
            }
            return;
        }
        // No toque, arrastar rola; a seleção é do mouse.
        if event.button != PointerButton::Primary || event.kind == PointerKind::Touch {
            return;
        }
        let at = self.content_point(event.position);
        if self.cache.borrow().as_ref().is_some_and(|(_, _, l)| l.copy_at(at).is_some() || l.action_at(at).is_some()) {
            return;
        }
        let Some(pos) = self.text_pos(ctx.ui, event.position) else { return };
        self.pressed_at = event.position;
        self.dragged = false;
        let cache = self.cache.borrow();
        let Some((_, _, layout)) = cache.as_ref() else { return };
        let selection = match event.click_count {
            2 => Some(layout.word_at(pos, false)),
            n if n >= 3 => Some(layout.word_at(pos, true)),
            _ if event.modifiers.shift => Some((self.selection.get().map_or(pos, |(a, _)| a), pos)),
            _ => Some((pos, pos)),
        };
        drop(cache);
        self.selection.set(selection);
        self.selecting = true;
        ctx.repaint();
    }

    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if self.bar_drag.is_some() {
            self.drag_bar(event.position.y);
            self.scrolled(ctx);
            ctx.repaint();
            return;
        }
        if self.selecting {
            let moved = (event.position.x - self.pressed_at.x).abs() > 3.0 || (event.position.y - self.pressed_at.y).abs() > 3.0;
            self.dragged |= moved;
            // Passou da borda: rola junto (e continua selecionando o que aparece).
            let inner = self.inner();
            let max = (self.content_height.get() - inner.height).max(0.0);
            let over = if event.position.y < inner.y { event.position.y - inner.y } else if event.position.y > inner.bottom() { event.position.y - inner.bottom() } else { 0.0 };
            if over != 0.0 {
                self.scroll.set((self.scroll.get() + over * 0.5).clamp(0.0, max));
                self.scrolled(ctx);
            }
            if self.dragged {
                if let (Some(pos), Some((anchor, _))) = (self.text_pos(ctx.ui, event.position), self.selection.get()) {
                    self.selection.set(Some((anchor, pos)));
                }
            }
            ctx.repaint();
            return;
        }
        let at = self.content_point(event.position);
        let copy = self.cache.borrow().as_ref().and_then(|(_, _, l)| l.copy_at(at).map(|(n, _)| n));
        if copy != self.copy_hover {
            if copy.is_none() {
                self.copied = None;
            }
            self.copy_hover = copy;
            ctx.repaint();
        }
        let link = self.link_at_point(event.position);
        self.hover_link(ctx, link.clone());
        let over_text = self.selectable
            && self.cache.borrow().as_ref().is_some_and(|(_, _, l)| {
                let at = self.text_point(l, event.position);
                l.items.iter().any(|i| matches!(i, Item::Text { rect, .. } if rect.contains(at)))
            });
        // Um cursor no controle que não foi o `Markdown` que pôs é o do form (ou o app trocou):
        // fora do texto e dos links, volta a ele.
        if self.applied_cursor != Some(self.base.cursor()) {
            self.declared_cursor = self.base.cursor();
        }
        let cursor = if copy.is_some() || link.is_some() || self.tab_at(event.position).is_some() || self.action_at(event.position).is_some() {
            CursorShape::Pointer
        } else if over_text {
            CursorShape::Text
        } else {
            self.declared_cursor
        };
        if self.base.cursor() != cursor {
            self.base.set_cursor(cursor);
        }
        self.applied_cursor = Some(cursor);
    }

    fn pointer_leave(&mut self, ctx: &mut EventCtx<'_>) {
        // O mouse saiu: o `cursor` do controle volta a ser o declarado.
        if self.applied_cursor.take().is_some_and(|c| c == self.base.cursor()) {
            self.base.set_cursor(self.declared_cursor);
        }
        if self.copy_hover.take().is_some() {
            self.copied = None;
            ctx.repaint();
        }
        self.hover_link(ctx, None);
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        if !self.selectable {
            return;
        }
        let ctrl = event.modifiers.ctrl || event.modifiers.meta;
        match event.key {
            Key::Char('c') | Key::Char('C') if ctrl => {
                let text = self.selected_text();
                if !text.is_empty() {
                    Self::copy_text(ctx, &text);
                    ctx.set_handled();
                }
            }
            Key::Char('a') | Key::Char('A') if ctrl => {
                self.select_all();
                ctx.repaint();
                ctx.set_handled();
            }
            Key::Escape if self.menu.is_some() || self.selection.get().is_some_and(|(a, b)| a != b) => {
                self.menu = None;
                self.selection.set(None);
                ctx.repaint();
                ctx.set_handled();
            }
            _ => {}
        }
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if self.bar_drag.take().is_some() {
            ctx.repaint();
            return;
        }
        let selecting = std::mem::take(&mut self.selecting);
        // Arrastou: era uma seleção, não um clique no link.
        if selecting && self.dragged {
            return;
        }
        // O botão Copiar de um bloco de código (o da faixa mostra "Copiado!" por 2 s).
        let at = self.content_point(event.position);
        let copy = self.cache.borrow().as_ref().and_then(|(_, _, l)| {
            l.copy_at(at).map(|(n, t)| (n, t.to_string(), matches!(l.items[n], Item::Copy { header: true, .. })))
        });
        if let Some((n, code, header)) = copy {
            if event.button == PointerButton::Primary {
                Self::copy_text(ctx, &code);
                if header {
                    self.copied_at = Some((n, ctx.ui.time()));
                } else {
                    self.copied = Some(n);
                }
                ctx.repaint();
            }
            return;
        }
        if event.button != PointerButton::Primary {
            return;
        }
        // Expandir, recolher, ver a prévia ou o código.
        if let Some(action) = self.action_at(event.position) {
            self.toggle(ctx, &action);
            return;
        }
        // Uma aba de código: a linguagem dela passa a valer para todos os grupos.
        if let Some(lang) = self.tab_at(event.position) {
            self.lang = lang;
            self.cache.replace(None);
            self.built.replace(None);
            ctx.repaint();
            return;
        }
        if let Some(url) = self.link_at(event.position) {
            // O trecho com estilo (`mention:42`): o esquema e o valor, no `on_span_click`. Na
            // prévia de um bloco `md`, link comum (`on_link`).
            let at = self.content_point(event.position);
            let preview = self.cache.borrow().as_ref().is_some_and(|(_, _, l)| l.in_markdown_preview(at));
            let span = names(&self.spans).into_iter().filter(|_| !preview).find_map(|s| {
                let (scheme, value) = url.split_once(':')?;
                scheme.eq_ignore_ascii_case(&s).then(|| (s, value.to_string()))
            });
            match span {
                Some((scheme, value)) => ctx.fire("on_span_click", EventArgs::List(vec![scheme, value])),
                None => {
                    // O link aberto entra nos visitados (`Markdown.link_visited`).
                    if !visited_list(&self.visited_links).contains(&url) {
                        let mut list = visited_list(&self.visited_links);
                        list.push(url.clone());
                        self.visited_links = list.join(";");
                        ctx.repaint();
                    }
                    ctx.fire("on_link", EventArgs::Text(url))
                }
            }
        }
    }
}

impl aylis_core::LayoutHooks for Markdown {
    /// `auto_size`: a altura do texto montado como na pintura (a mesma paleta e fonte, medido
    /// pelo `Ui`) na largura de dentro, mais o padding. Guardada pelo texto e pela largura.
    fn auto_height(&self, ui: &Ui, id: aylis_core::ComponentId, width: f32) -> Option<f32> {
        if !self.base.auto_size() {
            return None;
        }
        let padding = self.base.padding();
        let inner = (width - padding.horizontal()).max(0.0);
        if inner <= 0.0 {
            return Some(padding.vertical());
        }
        let text = self.markdown_with(|path| ui.services().resources.as_ref()?.read(path));
        // A chave sem montar: o texto, a fonte e as opções (a mesma do `build_with_ui`).
        let theme = ui.theme_of(id);
        let probe = format!(
            "{:?}{:?}{}{}{}{:?}{}{}{}{}{}{}{:?}{:?}{}{:?}",
            ui.font_of(id),
            self.base.font().size,
            self.base.text_scale(),
            theme.name,
            self.lang,
            self.editor_code,
            self.code_header,
            self.code_max_height,
            self.code_previews,
            self.code_open,
            self.code_raw,
            self.code_renderers,
            self.rendered_heights(ui, id),
            (self.spans.as_str(), self.font_size, self.image_sizes.borrow().len()),
            self.code_renderer_header,
            self.csv_separator,
        );
        let key = hash(&text, inner, &probe);
        if let Some((k, w, h)) = *self.measured.borrow() {
            if k == key && (w - inner).abs() <= 0.5 {
                return Some(h + padding.vertical());
            }
        }
        let (_, layout) = self.build_with_ui(ui, id, inner);
        self.measured.replace(Some((key, inner, layout.height)));
        let height = layout.height;
        self.built.replace(Some(layout));
        Some(height + padding.vertical())
    }

    /// Os componentes filhos (soltos) vão nas áreas dos blocos que o app desenha, na ordem,
    /// com a altura deles; o que sobra fica sem tamanho. Sem `code_renderers`, os filhos ficam
    /// onde estão (`None`).
    fn arrange(&self, area: RectF, children: &[ArrangeItem]) -> Option<Vec<RectF>> {
        if self.code_renderers.trim().is_empty() {
            return None;
        }
        let (slots, heights) = &*self.slots.borrow();
        let scroll = self.scroll.get();
        // Um componente que mudou de altura desde a montagem empurra os blocos de baixo (a
        // pintura monta de novo com a altura nova; o lugar já sai certo agora).
        let mut shift = 0.0;
        Some(
            children
                .iter()
                .enumerate()
                .map(|(k, child)| match slots.get(k) {
                    // O bloco mostra o original: o componente fica sem largura, com a altura dele.
                    Some(slot) if slot.width <= 0.0 => RectF::new(area.x + slot.x, area.y + slot.y + shift - scroll, 0.0, child.size.height),
                    Some(slot) => {
                        let r = RectF::new(area.x + slot.x, area.y + slot.y + shift - scroll, slot.width, child.size.height);
                        shift += child.size.height - heights.get(k).copied().unwrap_or(child.size.height);
                        r
                    }
                    None => RectF::new(area.x, area.y, 0.0, 0.0),
                })
                .collect(),
        )
    }
}

/// O que a pintura de cada trecho usa (igual para todos).
struct ItemLook {
    selected: Brush,
    found: Brush,
    found_look: SpanLook,
    needles: Vec<Vec<char>>,
    mode: HighlightMode,
    selection: Option<(TextPos, TextPos)>,
    visible: RectF,
}

impl Markdown {
    /// Pinta um trecho do layout (já nas coordenadas do conteúdo): o fundo próprio, a seleção
    /// e o `highlight` por baixo, e o trecho.
    fn paint_item(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>, n: usize, item: &Item, look: &ItemLook, copied_now: Option<usize>) {
        let visible = look.visible;
        // O trecho com fundo próprio (o `código` no meio do texto): o fundo vem antes, senão
        // cobriria a seleção.
        let own_background = matches!(item, Item::Text { background: Some(_), .. }) && item.rect().bottom() >= visible.y && item.rect().y <= visible.bottom();
        if let (true, Item::Text { rect, background: Some(bg), .. }) = (own_background, item) {
            canvas.fill_rect(rect.inflate(1.0), 3.0, &Brush::Solid(*bg));
        }
        // A seleção, por baixo do texto: do caractere inicial ao final de cada trecho.
        if let (Some((from, to)), Item::Text { rect, text, style, .. }) = (look.selection, item) {
            if n >= from.item && n <= to.item && rect.bottom() >= visible.y && rect.y <= visible.bottom() {
                let len = text.chars().count();
                let (start, end) = (if n == from.item { from.ch } else { 0 }, if n == to.item { to.ch.min(len) } else { len });
                let (x0, x1) = (x_of(canvas, text, style, start), x_of(canvas, text, style, end));
                // Um trecho inteiro no meio da seleção sem largura (fim de linha): uma marca.
                let x1 = if x1 <= x0 && n != to.item { x0 + 4.0 } else { x1 };
                if x1 > x0 {
                    canvas.fill_rect(RectF::new(rect.x + x0, rect.y, x1 - x0, rect.height), 2.0, &look.selected);
                }
            }
        }
        // O `highlight`: cada ocorrência no trecho, também por baixo do texto (com o texto, o
        // peso ou o itálico do estilo `Markdown.highlight`, o pedaço é desenhado com eles).
        let mut found = Vec::new();
        if let (false, Item::Text { rect, text, style, .. }) = (look.needles.is_empty(), item) {
            if rect.bottom() >= visible.y && rect.y <= visible.bottom() {
                found = find_all(text, &look.needles, look.mode);
                for &(start, end) in &found {
                    let (x0, x1) = (x_of(canvas, text, style, start), x_of(canvas, text, style, end));
                    canvas.fill_rect(RectF::new(rect.x + x0 - 1.0, rect.y, x1 - x0 + 2.0, rect.height), 2.0, &look.found);
                }
            }
        }
        let styled_found = !found.is_empty() && (look.found_look.text.is_some() || look.found_look.weight.is_some() || look.found_look.italic.is_some());
        if styled_found {
            if let Item::Text { rect, text, style, .. } = item {
                draw_pieces(canvas, text, *rect, style, &found, &look.found_look);
                return;
            }
        }
        match item {
            Item::Copy { rect, header: true, .. } => {
                draw_header_copy(canvas, ctx, *rect, self.copy_hover == Some(n), copied_now == Some(n));
                return;
            }
            Item::Copy { rect, .. } => {
                draw_copy(canvas, ctx, *rect, self.copy_hover == Some(n), self.copied == Some(n));
                return;
            }
            _ => {}
        }
        if own_background {
            // Só o texto, por cima da seleção.
            if let Item::Text { rect, text, style, .. } = item {
                canvas.draw_text(text, *rect, style);
            }
            return;
        }
        draw_item(canvas, ctx, item, visible, &|url| self.image(ctx, url));
    }
}

/// A largura dos `c` primeiros caracteres de `text`.
fn x_of(canvas: &mut dyn Canvas, text: &str, style: &TextStyle, c: usize) -> f32 {
    if c == 0 { 0.0 } else { canvas.measure_text(&text.chars().take(c).collect::<String>(), style).width }
}

/// O trecho desenhado em pedaços: os achados (`found`) com o estilo `Markdown.highlight` e o
/// resto como é.
fn draw_pieces(canvas: &mut dyn Canvas, text: &str, rect: RectF, style: &TextStyle, found: &[(usize, usize)], look: &SpanLook) {
    let chars: Vec<char> = text.chars().collect();
    let mut marked = style.clone();
    look.apply_to(&mut marked);
    let mut cuts: Vec<(usize, usize, bool)> = Vec::new();
    let mut at = 0;
    for &(s, e) in found {
        if s > at {
            cuts.push((at, s, false));
        }
        cuts.push((s, e, true));
        at = e;
    }
    if at < chars.len() {
        cuts.push((at, chars.len(), false));
    }
    for (s, e, mark) in cuts {
        let piece: String = chars[s..e].iter().collect();
        let x = x_of(canvas, text, style, s);
        let st = if mark { &marked } else { style };
        let w = canvas.measure_text(&piece, st).width;
        canvas.draw_text(&piece, RectF::new(rect.x + x, rect.y, w + 1.0, rect.height), st);
    }
}

impl SpanLook {
    /// O texto com a cor, o peso e o itálico do estilo.
    fn apply_to(&self, style: &mut TextStyle) {
        if let Some(c) = self.text {
            style.color = c;
        }
        if let Some(w) = self.weight {
            style.font.weight = w;
        }
        if let Some(i) = self.italic {
            style.font.italic = i;
        }
    }
}

/// Os termos do `highlight` já em [`fold`]: a frase inteira ou, em `Words`, cada termo (sem
/// acento).
fn needles(highlight: &str, mode: HighlightMode) -> Vec<Vec<char>> {
    match mode {
        HighlightMode::Phrase => Some(fold(highlight.trim())).filter(|n| !n.is_empty()).into_iter().collect(),
        HighlightMode::Words => highlight.split_whitespace().map(fold_accents).filter(|n| !n.is_empty()).collect(),
    }
}

/// As ocorrências dos termos em `text`: a frase ([`occurrences`]) ou cada termo sem diferença
/// de acentos, juntas e em ordem, sem sobrepor.
fn find_all(text: &str, needles: &[Vec<char>], mode: HighlightMode) -> Vec<(usize, usize)> {
    match mode {
        HighlightMode::Phrase => needles.first().map(|n| occurrences(text, n)).unwrap_or_default(),
        HighlightMode::Words => {
            let hay = fold_accents(text);
            let mut found: Vec<(usize, usize)> = needles.iter().flat_map(|n| occurrences_in(&hay, n)).collect();
            found.sort_unstable();
            // Os que se sobrepõem viram um só.
            let mut merged: Vec<(usize, usize)> = Vec::new();
            for (s, e) in found {
                match merged.last_mut() {
                    Some(last) if s <= last.1 => last.1 = last.1.max(e),
                    _ => merged.push((s, e)),
                }
            }
            merged
        }
    }
}

/// O texto em minúsculas, um caractere por caractere (as posições continuam as mesmas do
/// original, para medir onde cada ocorrência começa).
fn fold(text: &str) -> Vec<char> {
    text.chars().map(|c| c.to_lowercase().next().unwrap_or(c)).collect()
}

/// Como [`fold`], sem os acentos (`ação` → `acao`), ainda um caractere por caractere.
fn fold_accents(text: &str) -> Vec<char> {
    fold(text).into_iter().map(strip_accent).collect()
}

/// A letra sem o acento (as do português, do espanhol, do francês e do alemão).
fn strip_accent(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        'ý' | 'ÿ' => 'y',
        c => c,
    }
}

/// As ocorrências de `needle` (já em [`fold`]) em `text`, sem diferença de maiúsculas: o
/// caractere de início e o de fim de cada uma, sem sobrepor.
fn occurrences(text: &str, needle: &[char]) -> Vec<(usize, usize)> {
    occurrences_in(&fold(text), needle)
}

fn occurrences_in(hay: &[char], needle: &[char]) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    if needle.is_empty() || needle.len() > hay.len() {
        return found;
    }
    let mut i = 0;
    while i + needle.len() <= hay.len() {
        if hay[i..i + needle.len()] == *needle {
            found.push((i, i + needle.len()));
            i += needle.len();
        } else {
            i += 1;
        }
    }
    found
}

fn ctx_measure(canvas: &mut dyn Canvas, s: &str, style: &TextStyle) -> f32 {
    canvas.measure_text(s, style).width
}

/// Quantos caracteres de `text` ficam antes de `x` (a partir do começo do trecho), arredondando
/// para a borda mais perto (busca binária: as larguras dos prefixos crescem).
fn char_at(ui: &Ui, text: &str, style: &TextStyle, x: f32) -> usize {
    let chars: Vec<char> = text.chars().collect();
    let width = |n: usize| ui.measure_text(&chars[..n].iter().collect::<String>(), style).width;
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi) / 2;
        if width(mid + 1) <= x { lo = mid + 1 } else { hi = mid }
    }
    if lo < chars.len() && x - width(lo) > width(lo + 1) - x {
        return lo + 1;
    }
    lo
}

/// O botão Copiar de um bloco de código (no canto de cima, discreto; "Copiado" depois do clique).
fn draw_copy(canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>, rect: RectF, hover: bool, copied: bool) {
    let theme = ctx.theme;
    canvas.fill_rect(rect, 4.0, &Brush::Solid(theme.color("surface").with_opacity(if hover { 1.0 } else { 0.85 })));
    canvas.stroke_rect(rect, 4.0, &Stroke::new(theme.color(if hover { "primary" } else { "border" }), 1.0));
    let mut font = ctx.font(ctx.style.font.size * 0.8);
    font.weight = aylis_core::FontWeight::SemiBold;
    let color = if copied { theme.color("success") } else if hover { theme.color("text") } else { theme.color("text_muted") };
    let style = TextStyle { font, color, h_align: aylis_core::TextAlign::Center, v_align: aylis_core::TextAlign::Center, ..Default::default() };
    canvas.draw_text(&aylis_core::messages::t(if copied { "Copiado" } else { "Copiar" }), rect, &style);
}

/// O Copiar da faixa do bloco de conversa: só o texto ("Copiado!" por 2 s depois do clique), na
/// cor do estilo `Markdown.code_header`.
fn draw_header_copy(canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>, rect: RectF, hover: bool, copied: bool) {
    let theme = ctx.theme;
    let look = SpanLook::from_theme(theme, "Markdown", ctx.variant(), "code_header");
    let base = look.text.unwrap_or_else(|| theme.color("text_muted"));
    let color = if copied { theme.color("success") } else if hover { theme.color("text") } else { base };
    let mut font = ctx.font(ctx.style.font.size * 0.85);
    if let Some(w) = look.weight {
        font.weight = w;
    }
    let style = TextStyle { font, color, h_align: aylis_core::TextAlign::Center, v_align: aylis_core::TextAlign::Center, ..Default::default() };
    canvas.draw_text(&aylis_core::messages::t(if copied { "Copiado!" } else { "Copiar" }), rect, &style);
}

fn draw_item(canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>, item: &Item, visible: RectF, image_of: &dyn Fn(&str) -> Option<Image>) {
    let r = item.rect();
    if r.bottom() < visible.y || r.y > visible.bottom() {
        return;
    }
    match item {
        Item::Text { rect, text, style, strike, underline, background, .. } => {
            if let Some(bg) = background {
                canvas.fill_rect(rect.inflate(1.0), 3.0, &Brush::Solid(*bg));
            }
            canvas.draw_text(text, *rect, style);
            let y_mid = rect.y + rect.height / 2.0;
            if *strike {
                canvas.draw_line(PointF::new(rect.x, y_mid), PointF::new(rect.right(), y_mid), &Stroke::new(style.color, 1.0));
            }
            if *underline {
                let y = (y_mid + style.font.size * 0.55).min(rect.bottom() - 1.0);
                canvas.draw_line(PointF::new(rect.x, y), PointF::new(rect.right(), y), &Stroke::new(style.color.with_opacity(0.6), 1.0));
            }
        }
        Item::Fill { rect, color, radius } => canvas.fill_rect(*rect, *radius, &Brush::Solid(*color)),
        Item::Line { from, to, color, width } => canvas.draw_line(*from, *to, &Stroke::new(*color, *width)),
        Item::Check { rect, checked, color } => {
            canvas.stroke_rect(*rect, 3.0, &Stroke::new(*color, 1.5));
            if *checked {
                canvas.fill_rect(rect.inflate(-3.0), 1.5, &Brush::Solid(*color));
            }
        }
        Item::Tab { rect, label, active, .. } => {
            let color = if *active { ctx.theme.color("primary") } else { ctx.theme.color("text_muted") };
            let mut font = ctx.font(ctx.style.font.size * 0.92);
            if *active {
                font.weight = aylis_core::FontWeight::SemiBold;
            }
            let style = TextStyle { font, color, h_align: aylis_core::TextAlign::Center, ..Default::default() };
            canvas.draw_text(label, *rect, &style);
            if *active {
                canvas.fill_rect(RectF::new(rect.x + 4.0, rect.bottom() - 2.0, rect.width - 8.0, 2.0), 1.0, &Brush::Solid(color));
            }
        }
        // Desenhado à parte (`draw_copy`), com o estado do mouse.
        Item::Copy { .. } => {}
        Item::Action { rect, label, .. } => {
            let mut font = ctx.font(ctx.style.font.size * 0.85);
            font.weight = aylis_core::FontWeight::SemiBold;
            let style = TextStyle { font, color: ctx.theme.color("primary"), h_align: aylis_core::TextAlign::Center, v_align: aylis_core::TextAlign::Center, ..Default::default() };
            canvas.draw_text(label, *rect, &style);
        }
        Item::Caption { rect, text, style } => canvas.draw_text(text, *rect, style),
        Item::Fade { rect, color } => {
            let stops = vec![GradientStop { offset: 0.0, color: color.with_opacity(0.0) }, GradientStop { offset: 1.0, color: *color }];
            canvas.fill_rect(*rect, 0.0, &Brush::Linear { start: PointF::new(rect.x, rect.y), end: PointF::new(rect.x, rect.bottom()), stops });
        }
        Item::Image { rect, url } => {
            if let Some(image) = image_of(url) {
                if let Some(size) = canvas.image_size(&image) {
                    canvas.draw_image(&image, RectF::new(0.0, 0.0, size.width, size.height), *rect, 1.0);
                }
            }
        }
    }
}

/// O caminho de uma imagem do texto: relativo à página (`source`), como num site; um endereço
/// completo, ou sem página, fica como está.
fn resolve(base: &str, url: &str) -> String {
    if base.is_empty() || url.contains("://") || url.starts_with('/') {
        return url.to_string();
    }
    let mut parts: Vec<&str> = base.rsplit_once('/').map_or(Vec::new(), |(dir, _)| dir.split('/').collect());
    for part in url.split('/') {
        match part {
            ".." => {
                parts.pop();
            }
            "." | "" => {}
            p => parts.push(p),
        }
    }
    parts.join("/")
}

/// Registra `Markdown` (paleta "Additional").
pub fn register(ui: &mut Ui) {
    ui.register_class::<Markdown>("Additional");
}

#[cfg(test)]
mod tests {
    use super::{HighlightMode, find_all, fold, needles, occurrences};

    #[test]
    fn occurrences_ignore_case_and_count_characters() {
        assert_eq!(occurrences("O Aylis e o aylis", &fold("AYLIS")), vec![(2, 7), (12, 17)]);
        assert_eq!(occurrences("Ação AÇÃO", &fold("ação")), vec![(0, 4), (5, 9)]);
        assert!(occurrences("curto", &fold("mais longo")).is_empty());
        assert!(occurrences("texto", &[]).is_empty());
    }

    /// No modo `words`, cada termo é achado sozinho, sem diferença de maiúsculas e acentos; no
    /// `phrase` (o de sempre), só a frase inteira.
    #[test]
    fn words_mode_finds_each_term_without_accents() {
        let text = "A Configuração do relatório e a configuracao NOVA";
        let words = needles("configuração nova", HighlightMode::Words);
        let found = find_all(text, &words, HighlightMode::Words);
        let pieces: Vec<String> = found.iter().map(|&(s, e)| text.chars().skip(s).take(e - s).collect()).collect();
        assert_eq!(pieces, ["Configuração", "configuracao", "NOVA"]);
        let phrase = needles("configuração nova", HighlightMode::Phrase);
        assert!(find_all(text, &phrase, HighlightMode::Phrase).is_empty(), "a frase inteira não aparece");
        assert_eq!(find_all(text, &needles("configuracao nova", HighlightMode::Phrase), HighlightMode::Phrase).len(), 1);
    }
}

#[cfg(test)]
mod editor_look_tests {
    use super::*;

    /// As propriedades `editor_look`, `code_theme` e `code_language` montam o `editor_code`.
    #[test]
    fn the_editor_look_comes_from_the_properties() {
        let mut m = Markdown::default();
        m.code_language = "rust".into();
        m.sync("code_language");
        assert!(m.editor_code.is_none(), "sem o editor_look, como numa página");
        m.editor_look = true;
        m.sync("editor_look");
        assert_eq!(m.editor_code.as_ref().map(|e| e.language.as_str()), Some("rust"));
        m.editor_look = false;
        m.sync("editor_look");
        assert!(m.editor_code.is_none());
    }
}

/// O hash de um texto (para saber se o `text` novo continua o anterior).
fn text_hash(text: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    h.finish()
}
