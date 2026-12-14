//! Blocos → o que desenhar, com quebra de linha por palavra (o texto é medido com a fonte
//! de verdade do renderizador).

use aylis_controls_base::syntax::TokenKind;
use aylis_core::text::Trimming;
use aylis_core::{Color, FontSpec, FontWeight, PointF, RectF, SizeF, TextAlign, TextStyle, Theme};

use crate::parse::{Block, Inline};

/// Cores e fontes (do tema).
#[derive(Clone, Debug)]
pub struct Palette {
    pub body: FontSpec,
    pub mono: FontSpec,
    pub text: Color,
    pub muted: Color,
    pub link: Color,
    pub code_bg: Color,
    pub border: Color,
    /// Tema escuro (as cores do realce do código).
    pub dark: bool,
    /// Os blocos de código como no editor de código ([`EditorCode`]); `None`: como numa página
    /// de documentação (as cores do tema, o botão Copiar, as abas por linguagem).
    pub editor: Option<EditorCode>,
    /// As cores do código pelos papéis do tema (`code_background`, `code_keyword`...).
    pub code: CodeColors,
    /// O link comum pelo estilo `Markdown.link` do tema (sem ele, como sempre).
    pub link_look: SpanLook,
    /// O link já aberto (`Markdown.link_visited`, por cima do `link`) e os endereços abertos.
    pub link_visited_look: SpanLook,
    pub visited: Vec<String>,
    /// Os esquemas de link que viram trecho com estilo (`mention` em `[Ana](mention:42)`), com
    /// o estilo de cada um (`Markdown.mention`).
    pub spans: Vec<(String, SpanLook)>,
    /// O bloco de código de conversa e os blocos desenhados pelo app ([`CodeOptions`]).
    pub options: CodeOptions,
}

/// As cores do código pelos papéis do tema; o papel que falta fica `None` (e o código, como
/// antes: o fundo `surface_2` e as cores do realce embutido).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CodeColors {
    pub background: Option<Color>,
    pub text: Option<Color>,
    pub keyword: Option<Color>,
    pub type_: Option<Color>,
    pub string: Option<Color>,
    pub number: Option<Color>,
    pub comment: Option<Color>,
    pub function: Option<Color>,
}

impl CodeColors {
    /// Os papéis `code_*` do tema (um valor por tema: o claro e o escuro têm os seus).
    pub fn from_theme(theme: &Theme) -> CodeColors {
        let get = |name: &str| theme.colors.get(name).copied();
        CodeColors {
            background: get("code_background"),
            text: get("code_text"),
            keyword: get("code_keyword"),
            type_: get("code_type"),
            string: get("code_string"),
            number: get("code_number"),
            comment: get("code_comment"),
            function: get("code_function"),
        }
    }

    /// A cor do tema para um tipo de trecho (`None`: o tema não tem o papel).
    pub fn token(&self, kind: TokenKind) -> Option<Color> {
        match kind {
            TokenKind::Plain => self.text,
            TokenKind::Keyword => self.keyword,
            TokenKind::Type => self.type_,
            TokenKind::String => self.string,
            TokenKind::Number => self.number,
            TokenKind::Comment => self.comment,
            TokenKind::Function => self.function,
        }
    }
}

/// O estilo de um trecho pelo tema (`Markdown.link`, `Markdown.mention`, `Markdown.highlight`,
/// `Markdown.code_header`): o que não vem fica como o trecho já era.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpanLook {
    pub text: Option<Color>,
    pub fill: Option<Color>,
    pub weight: Option<FontWeight>,
    pub italic: Option<bool>,
    pub size: Option<f32>,
}

impl SpanLook {
    /// O estilo `class.part` do tema e, por cima, o da variante do controle
    /// (`class.variant.part`).
    pub fn from_theme(theme: &Theme, class: &str, variant: &str, part: &str) -> SpanLook {
        let mut props = aylis_core::theme::StyleProps::default();
        if let Some(s) = theme.style(&format!("{class}.{part}")) {
            props.merge(&s.base);
        }
        if !variant.is_empty() {
            if let Some(s) = theme.style(&format!("{class}.{variant}.{part}")) {
                props.merge(&s.base);
            }
        }
        SpanLook {
            text: props.text.as_ref().map(|c| theme.color_of(c)),
            fill: props.fill.as_ref().map(|c| theme.color_of(c)),
            weight: props.font_weight,
            italic: props.italic,
            size: props.font_size,
        }
    }

    /// Este, com o que `top` define por cima.
    pub fn overlay(&self, top: &SpanLook) -> SpanLook {
        SpanLook {
            text: top.text.or(self.text),
            fill: top.fill.or(self.fill),
            weight: top.weight.or(self.weight),
            italic: top.italic.or(self.italic),
            size: top.size.or(self.size),
        }
    }

    /// A fonte com o peso, o itálico e o tamanho do estilo.
    fn apply(&self, font: &mut FontSpec) {
        if let Some(w) = self.weight {
            font.weight = w;
        }
        if let Some(i) = self.italic {
            font.italic = i;
        }
        if let Some(s) = self.size {
            font.size = s;
        }
    }
}

/// Os blocos de código de conversa e os desenhados pelo app (todos desligados por padrão: o
/// bloco fica como numa página).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CodeOptions {
    /// A faixa em cima, com a linguagem (ou "code") e o "Copiar".
    pub header: bool,
    /// O estilo `Markdown.code_header` do tema.
    pub header_look: SpanLook,
    /// Acima desta altura (> 0), o código fica recolhido, com a faixa "Expandir código".
    pub max_height: f32,
    /// O md formatado e o csv/tsv como tabela.
    pub previews: bool,
    /// A linha longa rola de lado em vez de terminar em "…".
    pub scroll: bool,
    /// Os números dos blocos abertos (o recolhido mostra tudo).
    pub open: Vec<usize>,
    /// Os números dos blocos com prévia que mostram o código.
    pub raw: Vec<usize>,
    /// As linguagens que o app desenha (`mermaid`): o bloco vira a área do componente dele.
    pub renderers: Vec<String>,
    /// A altura de cada componente do app, na ordem dos blocos dessas linguagens.
    pub rendered: Vec<f32>,
    /// Os blocos que o app desenha ganham a faixa, com "Código"/"Visualizar" para ver o
    /// original (desligado: só a área do componente).
    pub renderer_header: bool,
    /// O separador das colunas do `csv` (`None`: achado pelo texto).
    pub csv_separator: Option<char>,
}

impl CodeOptions {
    /// O app desenha os blocos de `lang`.
    pub fn renders(&self, lang: &str) -> bool {
        !lang.is_empty() && self.renderers.iter().any(|r| r.trim().eq_ignore_ascii_case(lang))
    }
}

/// O que a prévia de um bloco mostra no lugar do código.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Preview {
    /// O Markdown formatado.
    Markdown,
    /// A tabela de um CSV/TSV, com o separador das colunas.
    Table(char),
    /// A área do componente que o app pôs, na altura dele.
    Slot(f32),
}

/// A linguagem com prévia formatada (`md`, `csv`, `tsv`). O separador do `csv` é o pedido
/// (`separator`) ou o achado no texto.
fn preview_kind(lang: &str, code: &str, separator: Option<char>) -> Option<Preview> {
    match lang.to_ascii_lowercase().as_str() {
        "md" | "markdown" => Some(Preview::Markdown),
        "csv" => Some(Preview::Table(separator.unwrap_or_else(|| detect_separator(code)))),
        "tsv" => Some(Preview::Table('\t')),
        _ => None,
    }
}

/// O separador de um CSV pelo texto: entre vírgula, ponto e vírgula e tabulação, o que aparece
/// (fora das aspas) o mesmo número de vezes nas primeiras linhas, e mais vezes; na dúvida, a
/// vírgula. O `;` é o do Excel em português (a vírgula é a casa decimal).
pub fn detect_separator(code: &str) -> char {
    let lines: Vec<&str> = code.lines().filter(|l| !l.trim().is_empty()).take(10).collect();
    let count = |line: &str, sep: char| {
        let mut quoted = false;
        line.chars().filter(|&c| {
            if c == '"' {
                quoted = !quoted;
            }
            c == sep && !quoted
        }).count()
    };
    let mut best = (',', 0usize, false);
    for sep in [',', ';', '\t'] {
        let counts: Vec<usize> = lines.iter().map(|l| count(l, sep)).collect();
        let first = counts.first().copied().unwrap_or(0);
        if first == 0 {
            continue;
        }
        let steady = counts.iter().all(|&c| c == first);
        // O constante ganha do que varia; entre iguais, o que separa mais colunas.
        if (steady, first) > (best.2, best.1) {
            best = (sep, first, steady);
        }
    }
    best.0
}

/// As linhas de um CSV/TSV (os campos entre aspas podem ter o separador e aspas dobradas).
fn parse_delimited(text: &str, sep: char) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let mut row = Vec::new();
        let mut field = String::new();
        let mut quoted = false;
        let mut chars = line.chars().peekable();
        while let Some(ch) = chars.next() {
            match ch {
                '"' if quoted && chars.peek() == Some(&'"') => {
                    field.push('"');
                    chars.next();
                }
                '"' => quoted = !quoted,
                c if c == sep && !quoted => row.push(std::mem::take(&mut field)),
                c => field.push(c),
            }
        }
        row.push(field);
        rows.push(row);
    }
    rows
}

/// Um bloco de código montado ([`Layout::code_blocks`]): o número dele (na ordem do texto), a
/// linguagem, o código, onde está, a parte que rola ou recolhe (`view`, com os trechos
/// `items`) e a largura do conteúdo (passa da `view` quando a linha longa rola de lado).
#[derive(Clone, Debug, PartialEq)]
pub struct CodeBlock {
    pub index: usize,
    pub lang: String,
    pub text: String,
    pub rect: RectF,
    pub view: RectF,
    pub content_width: f32,
    pub items: std::ops::Range<usize>,
    /// A área de um bloco que o app desenha ([`CodeOptions::renderers`]): o lugar do
    /// componente dele.
    pub slot: bool,
}

/// Os blocos de código com a cara do editor de código (a dica do servidor de linguagem na
/// IDE, como no VS Code): as cores do tema de cores dele, a gramática dele, a linha longa
/// quebrando na largura em vez de terminar em "…", sem o botão Copiar e sem as abas.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct EditorCode {
    /// O tema de cores do editor (o `color_theme` do `CodeEditor`; vazio: o do app).
    pub color_theme: String,
    /// A linguagem dos blocos sem linguagem (os exemplos da documentação do Rust vêm sem, ou
    /// só com `ignore`, `no_run`...).
    pub language: String,
}

impl EditorCode {
    /// A linguagem de um bloco: a da cerca ou, sem ela (ou só com os atributos dos exemplos do
    /// Rust), a do editor.
    pub fn language_of<'a>(&'a self, fence: &'a str) -> &'a str {
        let first = fence.split([',', ' ']).next().unwrap_or_default().trim();
        let attribute = matches!(first, "ignore" | "no_run" | "should_panic" | "compile_fail") || first.starts_with("edition");
        if first.is_empty() || attribute { &self.language } else { first }
    }
}

impl Palette {
    /// `size` > 0 troca o tamanho do corpo.
    pub fn from_theme(theme: &Theme, size: f32) -> Palette {
        let mut body = theme.fonts.get("default").cloned().unwrap_or_default();
        if size > 0.0 {
            body.size = size;
        }
        let mut mono = theme.fonts.get("mono").cloned().unwrap_or_else(|| FontSpec::new("monospace", 13.0));
        mono.size = body.size * 0.92;
        Palette {
            body,
            mono,
            text: theme.color("text"),
            muted: theme.color("text_muted"),
            link: theme.color("primary"),
            code_bg: theme.color("surface_2"),
            border: theme.color("border"),
            dark: theme.dark,
            editor: None,
            code: CodeColors::from_theme(theme),
            link_look: SpanLook::default(),
            link_visited_look: SpanLook::default(),
            visited: Vec::new(),
            spans: Vec::new(),
            options: CodeOptions::default(),
        }
    }

    /// O fundo dos blocos e do `código` no meio do texto (`code_background`, ou o de sempre).
    pub fn code_background(&self) -> Color {
        self.code.background.unwrap_or(self.code_bg)
    }

    /// A cor de um trecho do código: a do papel do tema, se houver; senão a da gramática
    /// (pelo escopo, com as cores do editor) ou a do realce embutido.
    fn code_color(&self, span: &aylis_controls_base::syntax::Span, plain: Color) -> Color {
        if let Some(c) = self.code.token(span.kind) {
            return c;
        }
        if span.scope != 0 {
            return aylis_controls_base::syntax::span_color(None, span, self.dark, plain);
        }
        aylis_controls_base::syntax::color(span.kind, self.dark, plain)
    }

    /// O esquema de trecho com estilo do link (`mention:42` → o estilo de `mention`).
    pub fn span_of(&self, link: &str) -> Option<(&str, &SpanLook)> {
        let (scheme, _) = link.split_once(':')?;
        self.spans.iter().find(|(s, _)| s.eq_ignore_ascii_case(scheme)).map(|(s, l)| (s.as_str(), l))
    }
}

/// Uma coisa a desenhar (coordenadas do conteúdo: 0 é o topo do texto).
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    /// Um trecho de texto numa linha. `sep`: o que vem antes dele ao copiar um trecho que
    /// começa antes (nada no meio da linha, espaço na quebra, tabulação entre células...).
    Text { rect: RectF, text: String, style: TextStyle, strike: bool, underline: bool, background: Option<Color>, link: Option<String>, sep: Sep },
    Fill { rect: RectF, color: Color, radius: f32 },
    Line { from: PointF, to: PointF, color: Color, width: f32 },
    Check { rect: RectF, checked: bool, color: Color },
    Image { rect: RectF, url: String },
    /// Uma aba de um grupo de blocos de código (`lang`: a linguagem, a do clique).
    Tab { rect: RectF, label: String, lang: String, active: bool },
    /// O botão Copiar de um bloco de código (`text`: o código inteiro). `header`: o da faixa do
    /// bloco de conversa (sem borda; "Copiado!" por 2 s).
    Copy { rect: RectF, text: String, header: bool },
    /// Um botão de texto de um bloco de código (a faixa "Expandir código", "Visualizar"): o
    /// clique dispara `on_code_toggle` com `action` (`open:3`, `view:3`...).
    Action { rect: RectF, label: String, action: String },
    /// Um texto que não entra na seleção (a linguagem na faixa do bloco).
    Caption { rect: RectF, text: String, style: TextStyle },
    /// O degradê do código recolhido: transparente em cima, `color` embaixo.
    Fade { rect: RectF, color: Color },
}

/// O que vem antes de um trecho de texto quando a cópia começa antes dele (em ordem: o mais
/// forte de vários vale, como uma quebra de parágrafo que também é quebra de linha).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sep {
    /// Continua a mesma linha.
    #[default]
    None,
    /// A linha quebrou no meio do parágrafo.
    Space,
    /// A próxima célula da tabela.
    Tab,
    /// `n` quebras de linha (2: um parágrafo novo).
    Lines(u8),
}

impl Sep {
    pub fn as_str(self) -> &'static str {
        match self {
            Sep::None => "",
            Sep::Space => " ",
            Sep::Tab => "\t",
            Sep::Lines(1) => "\n",
            Sep::Lines(2) => "\n\n",
            Sep::Lines(_) => "\n\n\n",
        }
    }
}

/// Um ponto do texto: o trecho (índice em [`Layout::items`]) e o caractere dentro dele.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct TextPos {
    pub item: usize,
    pub ch: usize,
}

impl Item {
    pub fn rect(&self) -> RectF {
        match self {
            Item::Text { rect, .. }
            | Item::Fill { rect, .. }
            | Item::Check { rect, .. }
            | Item::Image { rect, .. }
            | Item::Tab { rect, .. }
            | Item::Copy { rect, .. }
            | Item::Action { rect, .. }
            | Item::Caption { rect, .. }
            | Item::Fade { rect, .. } => *rect,
            Item::Line { from, to, .. } => RectF::new(from.x.min(to.x), from.y.min(to.y), (to.x - from.x).abs().max(1.0), (to.y - from.y).abs().max(1.0)),
        }
    }
}

/// O texto montado para uma largura.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    pub items: Vec<Item>,
    pub height: f32,
    /// Os títulos, na ordem: o nível, o texto, o identificador (`slug`, o dos links `#...`) e
    /// onde começam (o "Nesta página" de uma documentação e a rolagem até um deles).
    pub headings: Vec<Heading>,
    /// Os blocos de código, na ordem do texto.
    pub code_blocks: Vec<CodeBlock>,
}

/// Um título da página ([`Layout::headings`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Heading {
    pub level: u8,
    pub text: String,
    pub slug: String,
    pub y: f32,
}

/// O nome de uma linguagem na aba de código (`rust` vira "Rust", `csharp` vira "C#").
pub fn language_label(lang: &str) -> String {
    match lang.to_ascii_lowercase().as_str() {
        "rust" | "rs" => "Rust",
        "python" | "py" => "Python",
        "typescript" | "ts" => "TypeScript",
        "javascript" | "js" => "JavaScript",
        "csharp" | "cs" | "c#" => "C#",
        "java" => "Java",
        "go" => "Go",
        "cpp" | "c++" | "cxx" => "C++",
        "pascal" | "fpc" | "delphi" | "objectpascal" => "Free Pascal",
        "json" => "JSON",
        "toml" => "TOML",
        "bash" | "sh" | "shell" | "powershell" | "text" => "Terminal",
        _ => return lang.to_string(),
    }
    .to_string()
}

/// O identificador de um título, como nos sites de documentação: minúsculas, os espaços viram
/// `-` e a pontuação sai (`## Gravar no banco` vira `gravar-no-banco`).
pub fn slug(text: &str) -> String {
    let mut out = String::new();
    for c in text.trim().chars().flat_map(char::to_lowercase) {
        if c.is_alphanumeric() || c == '_' || c == '-' {
            out.push(c);
        } else if c.is_whitespace() {
            out.push('-');
        }
    }
    out
}

impl Layout {
    /// Monta os blocos na largura `width`. `measure` dá a largura de um texto numa fonte;
    /// `images` o tamanho de uma imagem do projeto.
    pub fn build(
        blocks: &[Block],
        width: f32,
        palette: &Palette,
        measure: &mut dyn FnMut(&str, &TextStyle) -> f32,
        images: &mut dyn FnMut(&str) -> Option<SizeF>,
    ) -> Layout {
        Self::build_in(blocks, width, palette, "", measure, images)
    }

    /// Como [`Layout::build`], com a linguagem escolhida nas abas de código (`lang`: a aba
    /// dela fica à mostra em cada grupo; sem ela no grupo, a primeira).
    pub fn build_in(
        blocks: &[Block],
        width: f32,
        palette: &Palette,
        lang: &str,
        measure: &mut dyn FnMut(&str, &TextStyle) -> f32,
        images: &mut dyn FnMut(&str) -> Option<SizeF>,
    ) -> Layout {
        let mut b = Builder { items: Vec::new(), next_sep: Sep::None, lang, headings: Vec::new(), pal: palette, measure, images, code_blocks: Vec::new(), code_count: 0, slot_count: 0, in_preview: false };
        let ctx = Ctx { color: palette.text, scale: 1.0, align: TextAlign::Leading, bold: false };
        let y = b.blocks(blocks, 0.0, width, 0.0, ctx);
        Layout { items: b.items, height: y.max(0.0), headings: b.headings, code_blocks: b.code_blocks }
    }

    /// O botão de texto de um bloco de código no ponto: a ação dele (`open:3`).
    pub fn action_at(&self, p: PointF) -> Option<&str> {
        self.items.iter().find_map(|i| match i {
            Item::Action { rect, action, .. } if rect.contains(p) => Some(action.as_str()),
            _ => None,
        })
    }

    /// O bloco de código no ponto (o retângulo inteiro dele).
    pub fn code_block_at(&self, p: PointF) -> Option<&CodeBlock> {
        self.code_blocks.iter().find(|b| b.rect.contains(p))
    }

    /// O bloco cuja parte que rola contém o trecho `item`.
    pub fn block_of_item(&self, item: usize) -> Option<&CodeBlock> {
        self.code_blocks.iter().find(|b| b.items.contains(&item))
    }

    /// O ponto (coordenadas do conteúdo) cai na prévia formatada de um bloco `md`.
    pub fn in_markdown_preview(&self, p: PointF) -> bool {
        self.code_blocks.iter().any(|b| !b.slot && b.view.contains(p) && matches!(b.lang.to_ascii_lowercase().as_str(), "md" | "markdown"))
    }

    /// As áreas dos blocos que o app desenha, na ordem ([`CodeOptions::renderers`]).
    pub fn slots(&self) -> Vec<RectF> {
        self.code_blocks.iter().filter(|b| b.slot).map(|b| b.rect).collect()
    }

    /// A aba de código no ponto (coordenadas do conteúdo): a linguagem dela.
    pub fn tab_at(&self, p: PointF) -> Option<&str> {
        self.items.iter().find_map(|i| match i {
            Item::Tab { rect, lang, .. } if rect.contains(p) => Some(lang.as_str()),
            _ => None,
        })
    }

    /// O link no ponto (coordenadas do conteúdo).
    pub fn link_at(&self, p: PointF) -> Option<&str> {
        self.items.iter().find_map(|i| match i {
            Item::Text { rect, link: Some(l), .. } if rect.contains(p) => Some(l.as_str()),
            _ => None,
        })
    }

    /// O botão Copiar no ponto: o índice dele e o código.
    pub fn copy_at(&self, p: PointF) -> Option<(usize, &str)> {
        self.items.iter().enumerate().find_map(|(n, i)| match i {
            Item::Copy { rect, text, .. } if rect.contains(p) => Some((n, text.as_str())),
            _ => None,
        })
    }

    /// O trecho de texto mais perto do ponto, para a seleção: o da linha do ponto (o que
    /// contém o x, ou o mais perto dele); entre linhas, o primeiro abaixo. Com `chars`, o
    /// caractere: `chars(item, x)` diz quantos caracteres do trecho ficam antes de `x`.
    pub fn text_pos_at(&self, p: PointF, chars: &mut dyn FnMut(usize, f32) -> usize) -> Option<TextPos> {
        let mut best: Option<(f32, usize)> = None;
        let mut below: Option<(f32, usize)> = None;
        let mut last = None;
        for (n, item) in self.items.iter().enumerate() {
            let Item::Text { rect, .. } = item else { continue };
            last = Some(n);
            if p.y >= rect.y && p.y < rect.bottom() {
                let d = if p.x < rect.x { rect.x - p.x } else if p.x > rect.right() { p.x - rect.right() } else { 0.0 };
                if best.is_none_or(|(bd, _)| d < bd) {
                    best = Some((d, n));
                }
            } else if rect.y >= p.y && below.is_none_or(|(by, bn)| rect.y < by || (rect.y == by && n < bn)) {
                below = Some((rect.y, n));
            }
        }
        if let Some((_, n)) = best {
            return Some(TextPos { item: n, ch: chars(n, p.x) });
        }
        if let Some((_, n)) = below {
            return Some(TextPos { item: n, ch: 0 });
        }
        // Abaixo de tudo: o fim do último trecho.
        let n = last?;
        let Item::Text { text, .. } = &self.items[n] else { return None };
        Some(TextPos { item: n, ch: text.chars().count() })
    }

    /// O texto entre dois pontos (em qualquer ordem), com as quebras de linha, as tabulações
    /// entre células e os espaços das linhas quebradas.
    pub fn text_between(&self, a: TextPos, b: TextPos) -> String {
        let (from, to) = if a <= b { (a, b) } else { (b, a) };
        let mut out = String::new();
        for n in from.item..=to.item.min(self.items.len().saturating_sub(1)) {
            let Some(Item::Text { text, sep, .. }) = self.items.get(n) else { continue };
            let start = if n == from.item { from.ch } else { 0 };
            let end = if n == to.item { to.ch } else { usize::MAX };
            if n != from.item {
                match sep {
                    // Uma quebra por linha da tela (várias linhas vazias seguidas).
                    Sep::Lines(lines) => out.extend(std::iter::repeat_n('\n', *lines as usize)),
                    other => out.push_str(other.as_str()),
                }
            }
            out.extend(text.chars().skip(start).take(end.saturating_sub(start)));
        }
        out
    }

    /// O começo e o fim da palavra (`paragraph`: do parágrafo, ou da linha de código) no ponto.
    pub fn word_at(&self, pos: TextPos, paragraph: bool) -> (TextPos, TextPos) {
        let Some(Item::Text { text, .. }) = self.items.get(pos.item) else { return (pos, pos) };
        if paragraph {
            // Para trás até um separador de linha ou mais forte (o começo do parágrafo); para
            // frente até o próximo.
            let texts: Vec<usize> = self.items.iter().enumerate().filter(|(_, i)| matches!(i, Item::Text { .. })).map(|(n, _)| n).collect();
            let at = texts.iter().position(|&n| n == pos.item).unwrap_or(0);
            let breaks = |n: usize| matches!(&self.items[n], Item::Text { sep, .. } if *sep >= Sep::Tab);
            let mut first = at;
            while first > 0 && !breaks(texts[first]) {
                first -= 1;
            }
            let mut last = at;
            while last + 1 < texts.len() && !breaks(texts[last + 1]) {
                last += 1;
            }
            let end = match &self.items[texts[last]] {
                Item::Text { text, .. } => text.chars().count(),
                _ => 0,
            };
            return (TextPos { item: texts[first], ch: 0 }, TextPos { item: texts[last], ch: end });
        }
        let chars: Vec<char> = text.chars().collect();
        let word = |c: char| c.is_alphanumeric() || c == '_';
        let at = pos.ch.min(chars.len());
        let kind = chars.get(at).or(at.checked_sub(1).and_then(|i| chars.get(i))).map(|&c| word(c));
        let same = |c: char| Some(word(c)) == kind && !c.is_whitespace();
        let mut start = at;
        while start > 0 && same(chars[start - 1]) {
            start -= 1;
        }
        let mut end = at;
        while end < chars.len() && same(chars[end]) {
            end += 1;
        }
        (TextPos { item: pos.item, ch: start }, TextPos { item: pos.item, ch: end })
    }

    /// O primeiro e o último ponto do texto (o Ctrl+A).
    pub fn text_bounds(&self) -> Option<(TextPos, TextPos)> {
        let mut texts = self.items.iter().enumerate().filter_map(|(n, i)| match i {
            Item::Text { text, .. } => Some((n, text.chars().count())),
            _ => None,
        });
        let (first, _) = texts.next()?;
        let (last, len) = texts.last().unwrap_or((first, match &self.items[first] {
            Item::Text { text, .. } => text.chars().count(),
            _ => 0,
        }));
        Some((TextPos { item: first, ch: 0 }, TextPos { item: last, ch: len }))
    }
}

#[derive(Clone, Copy)]
struct Ctx {
    color: Color,
    scale: f32,
    align: TextAlign,
    bold: bool,
}

struct Builder<'a> {
    items: Vec<Item>,
    /// O separador do próximo trecho de texto (o mais forte pedido até ele).
    next_sep: Sep,
    /// A linguagem escolhida nas abas de código (a aba dela fica à mostra).
    lang: &'a str,
    headings: Vec<Heading>,
    pal: &'a Palette,
    measure: &'a mut dyn FnMut(&str, &TextStyle) -> f32,
    images: &'a mut dyn FnMut(&str) -> Option<SizeF>,
    code_blocks: Vec<CodeBlock>,
    /// Os blocos de código montados até agora (o número do próximo).
    code_count: usize,
    /// Os blocos que o app desenha montados até agora (o componente do próximo).
    slot_count: usize,
    /// Dentro da prévia de um bloco `md` (o exemplo de quem escreve Markdown): os links com
    /// esquema de trecho (`mention:42`) ficam como link comum.
    in_preview: bool,
}

const HEADINGS: [f32; 6] = [1.8, 1.5, 1.25, 1.1, 1.0, 0.9];

impl Builder<'_> {
    fn gap(&self) -> f32 {
        self.pal.body.size * 0.75
    }

    /// Pede o separador `sep` antes do próximo trecho de texto (vale o mais forte).
    fn sep(&mut self, sep: Sep) {
        self.next_sep = self.next_sep.max(sep);
    }

    /// O separador pedido, para o trecho que entra agora.
    fn take_sep(&mut self) -> Sep {
        std::mem::take(&mut self.next_sep)
    }

    fn blocks(&mut self, blocks: &[Block], x: f32, width: f32, mut y: f32, ctx: Ctx) -> f32 {
        let mut i = 0;
        while i < blocks.len() {
            if i > 0 {
                y += self.gap();
                self.sep(Sep::Lines(2));
            }
            // Blocos de código seguidos, cada um numa linguagem: um grupo de abas (o mesmo
            // exemplo em Rust, Python, C#...), como nos sites de documentação.
            let mut run = Vec::new();
            for block in &blocks[i..] {
                match block {
                    Block::Code { lang, text } if !lang.is_empty() && !run.iter().any(|(l, _): &(&str, &str)| l.eq_ignore_ascii_case(lang)) => run.push((lang.as_str(), text.as_str())),
                    _ => break,
                }
            }
            // (como no editor, cada bloco aparece: a dica junta o caminho e a assinatura)
            if run.len() >= 2 && self.pal.editor.is_none() {
                y = self.code_tabs(&run, x, width, y, ctx);
                i += run.len();
                continue;
            }
            y = self.block(&blocks[i], x, width, y, ctx);
            i += 1;
        }
        y
    }

    /// Um grupo de abas de código: a faixa com o nome de cada linguagem e, embaixo, o código
    /// da escolhida (a de `self.lang`, ou a primeira).
    fn code_tabs(&mut self, run: &[(&str, &str)], x: f32, width: f32, y: f32, ctx: Ctx) -> f32 {
        let active = run.iter().position(|(l, _)| l.eq_ignore_ascii_case(self.lang)).unwrap_or(0);
        let mut font = self.pal.body.clone();
        font.size *= 0.92;
        let style = TextStyle { font, ..Default::default() };
        let (pad, strip) = (12.0, self.pal.body.size * 2.1);
        let mut cx = x;
        for (n, (lang, _)) in run.iter().enumerate() {
            let label = language_label(lang);
            let w = (self.measure)(&label, &style) + 2.0 * pad;
            self.items.push(Item::Tab { rect: RectF::new(cx, y, w, strip), label, lang: lang.to_string(), active: n == active });
            cx += w;
        }
        self.items.push(Item::Line { from: PointF::new(x, y + strip), to: PointF::new(x + width, y + strip), color: self.pal.border, width: 1.0 });
        let code = Block::Code { lang: run[active].0.to_string(), text: run[active].1.to_string() };
        self.block(&code, x, width, y + strip + 4.0, ctx)
    }

    /// Um bloco de código como numa página: o fundo, o código realçado (pela gramática do
    /// editor, se a linguagem tem uma registrada; senão pelo realce embutido) e o botão
    /// Copiar. Com as [`CodeOptions`]: a faixa com a linguagem, o recolhido, a prévia, a
    /// rolagem de lado e a área do bloco que o app desenha.
    fn page_code(&mut self, code: &str, lang: &str, x: f32, width: f32, y: f32, ctx: Ctx) -> f32 {
        let index = self.code_count;
        self.code_count += 1;
        let o = &self.pal.options;
        // O bloco que o app desenha: a área do componente dele, na altura que ele tem (com a
        // faixa, o "Código" mostra o original, como a prévia de um `md`).
        let mut slot_h = None;
        if o.renders(lang) {
            let slot = self.slot_count;
            self.slot_count += 1;
            if let Some(&h) = o.rendered.get(slot) {
                if !o.renderer_header {
                    let rect = RectF::new(x, y, width, h.max(0.0));
                    let at = self.items.len();
                    self.code_blocks.push(CodeBlock { index, lang: lang.to_string(), text: code.to_string(), rect, view: rect, content_width: width, items: at..at, slot: true });
                    return y + h.max(0.0);
                }
                slot_h = Some(h.max(0.0));
            }
        }
        let preview = match slot_h {
            Some(h) => Some(Preview::Slot(h)),
            None if o.previews => preview_kind(lang, code, o.csv_separator),
            None => None,
        };
        let showing_preview = preview.is_some() && !o.raw.contains(&index);
        if let (Some(h), false) = (slot_h, showing_preview) {
            // O original à mostra: a área do componente fica sem largura (o filho continua na
            // ordem dos blocos e guarda a altura para quando voltar).
            let at = self.items.len();
            let rect = RectF::new(x, y, 0.0, h);
            self.code_blocks.push(CodeBlock { index, lang: lang.to_string(), text: code.to_string(), rect, view: rect, content_width: 0.0, items: at..at, slot: true });
        }
        let header = o.header || preview.is_some();
        let (max_height, scroll, open) = (o.max_height, o.scroll, o.open.contains(&index));
        let header_look = o.header_look.clone();
        let body = self.pal.body.size;
        let pad = 10.0;
        let line_h = self.pal.mono.size * 1.5;
        let background = self.pal.code_background();
        let plain = self.pal.code.text.unwrap_or(ctx.color);
        // O fundo entra antes de tudo; a altura sai no fim.
        let fill = self.items.len();
        self.items.push(Item::Fill { rect: RectF::new(x, y, width, 0.0), color: background, radius: 6.0 });
        let mut top = y;
        if header {
            let hh = (body * 2.1).round();
            let strip = header_look.fill.unwrap_or_else(|| self.pal.border.with_opacity(0.45));
            // A faixa com os cantos de cima redondos (a metade de baixo, reta).
            self.items.push(Item::Fill { rect: RectF::new(x, y, width, hh), color: strip, radius: 6.0 });
            self.items.push(Item::Fill { rect: RectF::new(x, y + hh / 2.0, width, hh / 2.0), color: strip, radius: 0.0 });
            let mut font = self.pal.body.clone();
            font.size *= 0.85;
            header_look.apply(&mut font);
            let color = header_look.text.unwrap_or(self.pal.muted);
            let style = TextStyle { font, color, v_align: TextAlign::Center, trimming: Trimming::Character, ..Default::default() };
            let name = if lang.is_empty() { "code".to_string() } else { lang.to_ascii_lowercase() };
            // O botão Copiar à direita (do tamanho do "Copiado!", para não pular).
            let copy_w = [aylis_core::messages::t("Copiar"), aylis_core::messages::t("Copiado!")].iter().map(|l| (self.measure)(l, &style)).fold(0.0f32, f32::max) + 16.0;
            let copy = RectF::new(x + width - copy_w - 4.0, y, copy_w, hh);
            let mut right = copy.x;
            if preview.is_some() {
                let label = aylis_core::messages::t(if showing_preview { "Código" } else { "Visualizar" });
                let w = (self.measure)(&label, &style) + 16.0;
                right -= w;
                let action = format!("{}:{index}", if showing_preview { "raw" } else { "view" });
                self.items.push(Item::Action { rect: RectF::new(right, y, w, hh), label, action });
            }
            self.items.push(Item::Caption { rect: RectF::new(x + pad, y, (right - x - pad).max(0.0), hh), text: name, style });
            self.items.push(Item::Copy { rect: copy, text: code.to_string(), header: true });
            top = y + hh;
        }
        let first = self.items.len();
        let (full, content_width) = match preview.filter(|_| showing_preview) {
            // A prévia: o Markdown formatado, o CSV/TSV como tabela ou o componente do app.
            Some(Preview::Slot(h)) => {
                let rect = RectF::new(x, top, width, h);
                let at = self.items.len();
                self.code_blocks.push(CodeBlock { index, lang: lang.to_string(), text: code.to_string(), rect, view: rect, content_width: width, items: at..at, slot: true });
                (h, width)
            }
            Some(Preview::Markdown) => {
                let blocks = crate::parse::parse(code);
                let outer = std::mem::replace(&mut self.in_preview, true);
                let bottom = self.blocks(&blocks, x + pad, width - 2.0 * pad, top + pad, ctx);
                self.in_preview = outer;
                (bottom - top + pad, width)
            }
            Some(Preview::Table(sep)) => {
                let rows: Vec<Vec<Vec<Inline>>> = parse_delimited(code, sep)
                    .into_iter()
                    .map(|r| r.into_iter().map(|cell| vec![Inline::Text { text: cell, emphasis: Default::default(), link: None }]).collect())
                    .collect();
                let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
                let bottom = self.table(&vec![TextAlign::Leading; cols], &rows, x + pad, width - 2.0 * pad, top + pad, ctx);
                (bottom - top + pad, width)
            }
            None => self.code_lines(code, lang, x, width, top, pad, line_h, plain, scroll, (max_height > 0.0 && !open).then_some(max_height)),
        };
        // O componente do app não recolhe (a altura é dele).
        let collapsible = max_height > 0.0 && full > max_height && !(showing_preview && slot_h.is_some());
        let view_h = if collapsible && !open { max_height } else { full };
        let last = self.items.len();
        let mut bottom = top + view_h;
        if collapsible {
            if !open {
                // O degradê por cima do fim do que aparece.
                let fade = (line_h * 2.0).min(view_h);
                self.items.push(Item::Fade { rect: RectF::new(x, bottom - fade, width, fade), color: background });
            }
            let sh = (body * 2.1).round();
            self.items.push(Item::Line { from: PointF::new(x, bottom), to: PointF::new(x + width, bottom), color: self.pal.border, width: 1.0 });
            let label = aylis_core::messages::t(if open { "Recolher código" } else { "Expandir código" });
            self.items.push(Item::Action { rect: RectF::new(x, bottom, width, sh), label, action: format!("{}:{index}", if open { "close" } else { "open" }) });
            bottom += sh;
        }
        if !header {
            // O botão Copiar, no canto de cima.
            let label = aylis_core::messages::t("Copiar");
            let mut font = self.pal.body.clone();
            font.size *= 0.8;
            let bw = (self.measure)(&label, &TextStyle { font, ..Default::default() }) + 16.0;
            let bh = body * 1.5;
            self.items.push(Item::Copy { rect: RectF::new(x + width - bw - 6.0, y + 6.0, bw, bh), text: code.to_string(), header: false });
        }
        if let Some(Item::Fill { rect, .. }) = self.items.get_mut(fill) {
            rect.height = bottom - y;
        }
        let rect = RectF::new(x, y, width, bottom - y);
        self.code_blocks.push(CodeBlock {
            index,
            lang: lang.to_string(),
            text: code.to_string(),
            rect,
            view: RectF::new(x, top, width, view_h),
            content_width,
            items: first..last,
            slot: false,
        });
        bottom
    }

    /// As linhas de um bloco de código da página, a partir de `top`: a altura de todas e a
    /// largura do conteúdo. Com `scroll`, a linha longa fica inteira (rola de lado); sem ele,
    /// termina em "…" na largura. Com `limit`, só entram as linhas que começam antes dele (o
    /// resto está recolhido).
    #[allow(clippy::too_many_arguments)]
    fn code_lines(&mut self, code: &str, lang: &str, x: f32, width: f32, top: f32, pad: f32, line_h: f32, plain: Color, scroll: bool, limit: Option<f32>) -> (f32, f32) {
        // O realce do editor (a gramática registrada) ou o embutido; desconhecida: sem cor.
        let expanded = code.replace('\t', "    ");
        let spans = aylis_controls_base::syntax::highlight_like_editor(lang, &expanded);
        let lines: Vec<&str> = expanded.split('\n').collect();
        let h = lines.len() as f32 * line_h + 2.0 * pad;
        let right = x + width - pad;
        let mut widest = width;
        // As linhas vazias não viram trecho: a quebra conta todas até a próxima.
        let mut previous: Option<usize> = None;
        for (i, line) in lines.iter().enumerate() {
            let line_y = top + pad + i as f32 * line_h;
            if limit.is_some_and(|l| line_y - top >= l) {
                break;
            }
            if line.is_empty() {
                continue;
            }
            if let Some(p) = previous {
                self.sep(Sep::Lines((i - p).min(3) as u8));
            }
            previous = Some(i);
            let mut sep = self.take_sep();
            // Um trecho por cor, lado a lado (o que a gramática não cobre fica na cor do texto).
            let chars: Vec<char> = line.chars().collect();
            let mut runs: Vec<(usize, usize, Color)> = Vec::new();
            let mut at = 0;
            for s in spans.get(i).map(Vec::as_slice).unwrap_or(&[]) {
                let (start, end) = (s.start.min(chars.len()).max(at), s.end.min(chars.len()));
                if start > at {
                    runs.push((at, start, plain));
                }
                if end > start {
                    let color = self.pal.code_color(s, plain);
                    match runs.last_mut() {
                        Some(last) if last.2 == color && last.1 == start => last.1 = end,
                        _ => runs.push((start, end, color)),
                    }
                    at = end;
                }
            }
            if at < chars.len() {
                match runs.last_mut() {
                    Some(last) if last.2 == plain && last.1 == at => last.1 = chars.len(),
                    _ => runs.push((at, chars.len(), plain)),
                }
            }
            let mut cx = x + pad;
            for (start, end, color) in runs {
                if !scroll && cx >= right {
                    break;
                }
                let text: String = chars[start..end].iter().collect();
                let trimming = if scroll { Trimming::None } else { Trimming::Character };
                let style = TextStyle { font: self.pal.mono.clone(), color, trimming, ..Default::default() };
                let natural = (self.measure)(&text, &style);
                let w = if scroll { natural } else { natural.min(right - cx) };
                let rect = RectF::new(cx, line_y, w, line_h);
                self.items.push(Item::Text { rect, text, style, strike: false, underline: false, background: None, link: None, sep: std::mem::take(&mut sep) });
                cx += w;
            }
            widest = widest.max(cx + pad - x);
        }
        (h, widest)
    }

    /// Um bloco de código como no editor ([`EditorCode`]): o realce e as cores dele, e a linha
    /// longa continua embaixo (quebra depois de um espaço, vírgula ou parêntese, se houver um
    /// na linha; senão, onde acabar a largura).
    fn editor_code(&mut self, code: &str, lang: &str, x: f32, width: f32, y: f32, ctx: Ctx) -> f32 {
        let Some(editor) = self.pal.editor.clone() else { return y };
        self.code_count += 1;
        let lang = editor.language_of(lang).to_string();
        let theme = aylis_controls_base::syntax::code_theme(&editor.color_theme);
        let dark = theme.map_or(self.pal.dark, |t| t.dark);
        let plain = theme.map_or(ctx.color, |t| t.foreground());
        let (pad, line_h) = (8.0, self.pal.mono.size * 1.45);
        let expanded = code.trim_end_matches('\n').replace('\t', "    ");
        let spans = aylis_controls_base::syntax::highlight_like_editor(&lang, &expanded);
        // O fundo entra antes do texto; a altura sai depois (com as linhas quebradas).
        let fill = self.items.len();
        self.items.push(Item::Fill { rect: RectF::new(x, y, width, 0.0), color: theme.map_or(self.pal.code_bg, |t| t.background()), radius: 4.0 });
        let right = x + width - pad;
        let mut row = 0usize;
        let mut previous: Option<usize> = None;
        for (i, line) in expanded.split('\n').enumerate() {
            let chars: Vec<char> = line.chars().collect();
            if chars.is_empty() {
                row += 1;
                continue;
            }
            if let Some(p) = previous {
                self.sep(Sep::Lines((i - p).min(3) as u8));
            }
            previous = Some(i);
            let mut sep = self.take_sep();
            // Um trecho por cor; o que não tem trecho fica na cor do texto.
            let mut runs: Vec<(usize, usize, Color)> = Vec::new();
            let mut at = 0;
            for s in spans.get(i).map(Vec::as_slice).unwrap_or(&[]) {
                let (start, end) = (s.start.min(chars.len()), s.end.min(chars.len()));
                if start > at {
                    runs.push((at, start, plain));
                }
                if end > start.max(at) {
                    let color = aylis_controls_base::syntax::span_color(theme, s, dark, plain);
                    match runs.last_mut() {
                        Some(last) if last.2 == color && last.1 == start.max(at) => last.1 = end,
                        _ => runs.push((start.max(at), end, color)),
                    }
                    at = end;
                }
            }
            if at < chars.len() {
                runs.push((at, chars.len(), plain));
            }
            let mut cx = x + pad;
            for (start, end, color) in runs {
                let style = TextStyle { font: self.pal.mono.clone(), color, trimming: Trimming::None, ..Default::default() };
                let mut from = start;
                while from < end {
                    let piece: String = chars[from..end].iter().collect();
                    let w = (self.measure)(&piece, &style);
                    let fits = if cx + w <= right + 0.5 {
                        end - from
                    } else {
                        // Quantos cabem no resto da linha (busca binária: as larguras crescem).
                        let (mut lo, mut hi) = (0usize, end - from);
                        while lo < hi {
                            let mid = (lo + hi).div_ceil(2);
                            let part: String = chars[from..from + mid].iter().collect();
                            if cx + (self.measure)(&part, &style) <= right { lo = mid } else { hi = mid - 1 }
                        }
                        // Quebra depois do último espaço, vírgula ou parêntese que coube.
                        let soft = (1..=lo).rev().find(|&n| matches!(chars[from + n - 1], ' ' | ',' | '(' | '<'));
                        match soft {
                            Some(n) => n,
                            // Nada coube no começo da linha: um caractere por vez, ao menos.
                            None if cx <= x + pad + 0.5 => lo.max(1),
                            // A palavra (o trecho) não cabe no resto: vai inteira para baixo.
                            None => 0,
                        }
                    };
                    if fits > 0 {
                        let text: String = chars[from..from + fits].iter().collect();
                        let w = (self.measure)(&text, &style);
                        let rect = RectF::new(cx, y + pad + row as f32 * line_h, w, line_h);
                        self.items.push(Item::Text { rect, text, style: style.clone(), strike: false, underline: false, background: None, link: None, sep: std::mem::take(&mut sep) });
                        cx += w;
                        from += fits;
                    }
                    if from < end {
                        // A continuação da mesma linha, embaixo (a cópia não ganha quebra).
                        row += 1;
                        cx = x + pad;
                    }
                }
            }
            row += 1;
        }
        let h = row as f32 * line_h + 2.0 * pad;
        if let Some(Item::Fill { rect, .. }) = self.items.get_mut(fill) {
            rect.height = h;
        }
        y + h
    }

    fn block(&mut self, block: &Block, x: f32, width: f32, y: f32, ctx: Ctx) -> f32 {
        let body = self.pal.body.size;
        match block {
            Block::Paragraph(inl) => self.inlines(inl, x, width, y, ctx),
            Block::Heading(level, inl) => {
                let text: String = inl.iter().map(|i| if let Inline::Text { text, .. } = i { text.as_str() } else { "" }).collect();
                self.headings.push(Heading { level: *level, slug: slug(&text), text, y });
                let scale = HEADINGS[(*level as usize).clamp(1, 6) - 1];
                let color = if *level >= 6 { self.pal.muted } else { ctx.color };
                let bottom = self.inlines(inl, x, width, y + if *level <= 2 { body * 0.3 } else { 0.0 }, Ctx { scale, bold: true, color, ..ctx });
                if *level <= 2 {
                    let line_y = bottom + body * 0.3;
                    self.items.push(Item::Line { from: PointF::new(x, line_y), to: PointF::new(x + width, line_y), color: self.pal.border, width: 1.0 });
                    return line_y + 1.0;
                }
                bottom
            }
            Block::Code { text: code, lang } if self.pal.editor.is_some() => self.editor_code(code, lang, x, width, y, ctx),
            Block::Code { text: code, lang } => self.page_code(code, lang, x, width, y, ctx),
            Block::Quote(inner) => {
                let bottom = self.blocks(inner, x + 16.0, width - 16.0, y, Ctx { color: self.pal.muted, ..ctx });
                self.items.push(Item::Fill { rect: RectF::new(x + 2.0, y, 3.0, (bottom - y).max(body)), color: self.pal.border, radius: 1.5 });
                bottom
            }
            Block::Rule => {
                let line_y = y + body * 0.5;
                self.items.push(Item::Line { from: PointF::new(x, line_y), to: PointF::new(x + width, line_y), color: self.pal.border, width: 1.0 });
                line_y + body * 0.5
            }
            Block::List { start, items } => {
                let indent = 24.0;
                let mut y = y;
                for (i, (task, content)) in items.iter().enumerate() {
                    if i > 0 {
                        y += self.gap() * 0.4;
                        self.sep(Sep::Lines(1));
                    }
                    let line_h = body * 1.5;
                    match (task, start) {
                        (Some(done), _) => {
                            let side = body * 0.95;
                            let rect = RectF::new(x + 2.0, y + (line_h - side) / 2.0, side, side);
                            self.items.push(Item::Check { rect, checked: *done, color: if *done { self.pal.link } else { self.pal.muted } });
                        }
                        (None, Some(n)) => {
                            let style = TextStyle { font: self.pal.body.clone(), color: self.pal.muted, h_align: TextAlign::Trailing, ..Default::default() };
                            let rect = RectF::new(x - 6.0, y, indent, line_h);
                            let sep = self.take_sep();
                            self.items.push(Item::Text { rect, text: format!("{}.", n + i as u64), style, strike: false, underline: false, background: None, link: None, sep });
                            self.sep(Sep::Space);
                        }
                        (None, None) => {
                            let d = body * 0.36;
                            let rect = RectF::new(x + 6.0, y + (line_h - d) / 2.0, d, d);
                            self.items.push(Item::Fill { rect, color: ctx.color, radius: d / 2.0 });
                        }
                    }
                    // Itens de lista ficam juntinhos: sem o espaço entre parágrafos.
                    let mut cy = y;
                    for (k, b) in content.iter().enumerate() {
                        if k > 0 {
                            cy += self.gap() * 0.4;
                            self.sep(Sep::Lines(1));
                        }
                        cy = self.block(b, x + indent + 6.0, width - indent - 6.0, cy, ctx);
                    }
                    y = cy.max(y + line_h);
                }
                y
            }
            Block::Table { aligns, rows } => self.table(aligns, rows, x, width, y, ctx),
        }
    }

    fn table(&mut self, aligns: &[TextAlign], rows: &[Vec<Vec<Inline>>], x: f32, width: f32, y: f32, ctx: Ctx) -> f32 {
        let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
        if cols == 0 {
            return y;
        }
        let pad = 8.0;
        // Cada coluna: a largura natural (o texto numa linha) e a mínima (a palavra mais larga,
        // que não quebra), medidas com a fonte de cada trecho (o código em fonte mono).
        let mut natural = vec![40.0f32; cols];
        let mut minimum = vec![40.0f32; cols];
        for (r, row) in rows.iter().enumerate() {
            for (c, cell) in row.iter().enumerate() {
                let (mut line, mut word) = (0.0f32, 0.0f32);
                for inline in cell {
                    let Inline::Text { text, emphasis, .. } = inline else { continue };
                    let mut font = if emphasis.code { self.pal.mono.clone() } else { self.pal.body.clone() };
                    font.size *= ctx.scale;
                    if r == 0 || emphasis.bold || ctx.bold {
                        font.weight = FontWeight::Bold;
                    }
                    let style = TextStyle { font, ..Default::default() };
                    line += (self.measure)(text, &style);
                    for token in aylis_core::text::break_pieces(text).into_iter().map(str::trim).filter(|t| !t.is_empty()) {
                        word = word.max((self.measure)(token, &style));
                    }
                }
                natural[c] = natural[c].max(line + 2.0 * pad + 2.0);
                minimum[c] = minimum[c].max(word + 2.0 * pad + 2.0).min(natural[c]);
            }
        }
        // Cabe: cada coluna com a natural. Não cabe: cada uma com a mínima, e o que sobra
        // dividido pelo quanto cada uma ainda queria (encolher todas na mesma proporção deixava
        // a coluna curta mais estreita que a palavra dela, e o texto passava para a vizinha).
        // Nem as mínimas cabem: elas encolhem, e a palavra comprida quebra por caractere.
        let total: f32 = natural.iter().sum();
        let floor: f32 = minimum.iter().sum();
        let widths: Vec<f32> = if total <= width {
            natural.clone()
        } else if floor >= width {
            minimum.iter().map(|m| m * width / floor).collect()
        } else {
            let want = total - floor;
            minimum.iter().zip(&natural).map(|(m, n)| m + (n - m) / want * (width - floor)).collect()
        };
        let table_w: f32 = widths.iter().sum();
        let mut ry = y;
        for (r, row) in rows.iter().enumerate() {
            let header = r == 0;
            let start = self.items.len();
            let mut bottom = ry;
            let mut cx = x;
            for (c, w) in widths.iter().enumerate() {
                // Ao copiar: as células separadas por tabulação, as linhas por quebra.
                self.sep(if c > 0 { Sep::Tab } else if r > 0 { Sep::Lines(1) } else { Sep::None });
                if let Some(cell) = row.get(c) {
                    let align = aligns.get(c).copied().unwrap_or(TextAlign::Leading);
                    let b = self.inlines(cell, cx + pad, w - 2.0 * pad, ry + pad * 0.75, Ctx { align, bold: header || ctx.bold, ..ctx });
                    bottom = bottom.max(b);
                }
                cx += w;
            }
            let row_h = bottom - ry + pad * 0.75;
            if header {
                self.items.insert(start, Item::Fill { rect: RectF::new(x, ry, table_w, row_h), color: self.pal.code_bg, radius: 0.0 });
            }
            ry += row_h;
            self.items.push(Item::Line { from: PointF::new(x, ry), to: PointF::new(x + table_w, ry), color: self.pal.border, width: 1.0 });
        }
        // Bordas: em cima, dos lados e entre as colunas.
        let border = self.pal.border;
        self.items.push(Item::Line { from: PointF::new(x, y), to: PointF::new(x + table_w, y), color: border, width: 1.0 });
        let mut cx = x;
        for w in widths.iter().copied().chain([0.0]) {
            self.items.push(Item::Line { from: PointF::new(cx, y), to: PointF::new(cx, ry), color: border, width: 1.0 });
            cx += w;
        }
        ry
    }

    /// Texto corrido com quebra por palavra. Devolve o fim (y).
    fn inlines(&mut self, inlines: &[Inline], x: f32, width: f32, y: f32, ctx: Ctx) -> f32 {
        let size = self.pal.body.size * ctx.scale;
        let line_h = size * 1.5;
        let mut cx = x;
        let mut cy = y;
        let mut line_start = self.items.len();
        let mut used_line = false;
        let finish_line = |items: &mut Vec<Item>, from: usize, cx: f32| {
            let shift = match ctx.align {
                TextAlign::Leading | TextAlign::Justify => 0.0,
                TextAlign::Center => (x + width - cx) / 2.0,
                TextAlign::Trailing => x + width - cx,
            };
            if shift > 0.0 {
                for item in &mut items[from..] {
                    if let Item::Text { rect, .. } = item {
                        rect.x += shift;
                    }
                }
            }
        };
        for inline in inlines {
            match inline {
                Inline::Break => {
                    finish_line(&mut self.items, line_start, cx);
                    // Quebras seguidas somam: cada uma é uma linha na tela (a linha vazia, ou só
                    // com espaços, também conta ao copiar).
                    self.next_sep = match self.next_sep {
                        Sep::Lines(n) if used_line && cx == x => Sep::Lines(n.saturating_add(1)),
                        other => other.max(Sep::Lines(1)),
                    };
                    cx = x;
                    cy += line_h;
                    line_start = self.items.len();
                    used_line = true;
                }
                Inline::Image { url, alt } => {
                    let size = (self.images)(url);
                    if cx > x {
                        finish_line(&mut self.items, line_start, cx);
                        cx = x;
                        cy += line_h;
                    }
                    match size {
                        Some(s) if s.width > 0.0 && s.height > 0.0 => {
                            let k = (width / s.width).min(1.0);
                            let rect = RectF::new(x, cy, s.width * k, s.height * k);
                            self.items.push(Item::Image { rect, url: url.clone() });
                            cy += rect.height;
                        }
                        _ => {
                            let style = TextStyle { font: self.pal.body.clone(), color: self.pal.muted, ..Default::default() };
                            let rect = RectF::new(x, cy, width, line_h);
                            let sep = self.take_sep();
                            self.items.push(Item::Text { rect, text: format!("[{alt}]"), style, strike: false, underline: false, background: None, link: None, sep });
                            cy += line_h;
                        }
                    }
                    line_start = self.items.len();
                    used_line = false;
                }
                Inline::Text { text, emphasis, link } => {
                    let mut font = if emphasis.code { self.pal.mono.clone() } else { self.pal.body.clone() };
                    font.size *= ctx.scale;
                    if emphasis.bold || ctx.bold {
                        font.weight = FontWeight::Bold;
                    }
                    // Itálico pelo texto (`*assim*`) ou pela fonte do controle.
                    font.italic |= emphasis.italic;
                    // O link pelo estilo `Markdown.link` e o trecho com estilo (`mention:42`) pelo
                    // do esquema dele; sem estilo no tema, o link como sempre.
                    let span = link.as_deref().filter(|_| !self.in_preview).and_then(|l| self.pal.span_of(l)).map(|(_, look)| look.clone());
                    let look = match (&span, link) {
                        (Some(look), _) => Some(look.clone()),
                        (None, Some(l)) if self.pal.visited.iter().any(|v| v == l) => Some(self.pal.link_look.overlay(&self.pal.link_visited_look)),
                        (None, Some(_)) => Some(self.pal.link_look.clone()),
                        _ => None,
                    };
                    if let Some(look) = &look {
                        look.apply(&mut font);
                    }
                    let mut color = if link.is_some() { self.pal.link } else if emphasis.code { self.pal.code.text.unwrap_or(ctx.color) } else { ctx.color };
                    if let Some(c) = look.as_ref().and_then(|l| l.text) {
                        color = c;
                    }
                    let style = TextStyle { font, color, trimming: Trimming::None, ..Default::default() };
                    let background = look.as_ref().and_then(|l| l.fill).or_else(|| emphasis.code.then(|| self.pal.code_background()));
                    let underline = link.is_some() && span.is_none();
                    // Uma palavra mais larga que a linha inteira (um caminho comprido numa coluna
                    // estreita) quebra por caractere, em vez de passar por cima do vizinho.
                    let mut tokens: Vec<std::borrow::Cow<'_, str>> = Vec::new();
                    // Onde a linha pode quebrar: nos espaços e, no chinês e no japonês, entre os
                    // caracteres (sem começar linha com "、" nem terminar com "「").
                    for token in aylis_core::text::break_pieces(text) {
                        if (self.measure)(token.trim_end(), &style) <= width {
                            tokens.push(token.into());
                            continue;
                        }
                        let mut piece = String::new();
                        for ch in token.chars() {
                            piece.push(ch);
                            if piece.chars().count() > 1 && (self.measure)(&piece, &style) > width {
                                piece.pop();
                                tokens.push(std::mem::take(&mut piece).into());
                                piece.push(ch);
                            }
                        }
                        if !piece.is_empty() {
                            tokens.push(piece.into());
                        }
                    }
                    for token in tokens.iter().map(|t| t.as_ref()) {
                        if cx == x && token.trim().is_empty() {
                            // O espaço que ficou no começo da linha ainda separa as palavras ao copiar.
                            self.sep(Sep::Space);
                            continue;
                        }
                        let w = (self.measure)(token, &style);
                        // A pontuação que fecha (o ")、" depois de um código) não começa linha:
                        // fica pendurada no fim desta, como na tipografia japonesa.
                        let hangs = token.trim_end().chars().all(aylis_core::text::no_line_start) && !token.trim().is_empty();
                        let fits = cx + w.min(width) <= x + width + 0.5 || cx == x || hangs;
                        if !fits {
                            // Quebra: o espaço do fim da linha não conta.
                            finish_line(&mut self.items, line_start, cx);
                            cx = x;
                            cy += line_h;
                            line_start = self.items.len();
                            if token.trim().is_empty() {
                                self.sep(Sep::Space);
                                continue;
                            }
                        }
                        used_line = true;
                        // Junta com o pedaço anterior se for o mesmo estilo, na mesma linha.
                        if let Some(Item::Text { rect, text: prev, style: s, link: l, background: bg, strike, .. }) = self.items.last_mut() {
                            if *s == style && l == link && *bg == background && *strike == emphasis.strike && (rect.right() - cx).abs() < 0.5 && rect.y == cy && self.next_sep == Sep::None {
                                prev.push_str(token);
                                rect.width += w;
                                cx += w;
                                continue;
                            }
                        }
                        let rect = RectF::new(cx, cy, w, line_h);
                        let sep = self.take_sep();
                        self.items.push(Item::Text {
                            rect,
                            text: token.to_string(),
                            style: style.clone(),
                            strike: emphasis.strike,
                            underline,
                            background,
                            link: link.clone(),
                            sep,
                        });
                        cx += w;
                    }
                }
            }
        }
        finish_line(&mut self.items, line_start, cx);
        if used_line || cx > x { cy + line_h } else { cy }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse;

    fn build(md: &str, width: f32) -> Layout {
        let pal = Palette::from_theme(&Theme::light(), 0.0);
        // Cada caractere mede 7 (fonte de teste).
        let mut measure = |s: &str, _: &TextStyle| s.chars().count() as f32 * 7.0;
        let mut images = |_: &str| None;
        Layout::build(&parse(md), width, &pal, &mut measure, &mut images)
    }

    /// O texto copiado volta com a forma do original: a linha quebrada pela largura vira espaço
    /// de novo, os parágrafos ficam separados por linha em branco, as células da tabela por
    /// tabulação, e o código mantém as linhas (as vazias também); o botão Copiar leva o código.
    #[test]
    fn the_copied_text_keeps_the_shape_of_the_original() {
        let md = "Um texto **bem** comprido que quebra.\n\n| A | B |\n|---|---|\n| 1 | 2 |\n\n1. primeiro\n2. segundo\n\n```rust\nlet a = 1;\n\nlet b = 2;\n```";
        let l = build(md, 120.0);
        let (from, to) = l.text_bounds().unwrap();
        assert_eq!(l.text_between(from, to), "Um texto bem comprido que quebra.\n\nA\tB\n1\t2\n\n1. primeiro\n2. segundo\n\nlet a = 1;\n\nlet b = 2;");
        // Em qualquer ordem, e com o pedaço de dentro de um trecho.
        assert_eq!(l.text_between(TextPos { item: from.item, ch: 3 }, TextPos { item: from.item, ch: 8 }), "texto");
        assert_eq!(l.text_between(TextPos { item: from.item, ch: 8 }, TextPos { item: from.item, ch: 3 }), "texto");
        let (_, code) = l.items.iter().enumerate().find_map(|(n, i)| if let Item::Copy { text, .. } = i { Some((n, text.clone())) } else { None }).unwrap();
        assert_eq!(code, "let a = 1;\n\nlet b = 2;");
        // A palavra e o parágrafo do duplo e do triplo clique.
        let (a, b) = l.word_at(TextPos { item: from.item, ch: 5 }, false);
        assert_eq!(l.text_between(a, b), "texto");
        let (a, b) = l.word_at(TextPos { item: from.item, ch: 5 }, true);
        assert_eq!(l.text_between(a, b), "Um texto bem comprido que quebra.");
    }

    /// Blocos de código seguidos em linguagens diferentes viram um grupo de abas: só o código
    /// da escolhida aparece (a primeira, sem escolha), e a escolha vale para todos os grupos.
    #[test]
    fn consecutive_code_blocks_become_language_tabs() {
        let md = "Antes.\n\n```rust\nlet a = 1;\n```\n\n```python\na = 1\n```\n\n```csharp\nvar a = 1;\n```\n\nDepois.\n\n```rust\nfn b() {}\n```\n\n```python\ndef b(): pass\n```";
        let pal = Palette::from_theme(&Theme::light(), 0.0);
        let mut measure = |s: &str, _: &TextStyle| s.chars().count() as f32 * 7.0;
        let mut images = |_: &str| None;
        // As linhas inteiras (o código realçado vem em trechos, um por cor).
        let texts = |l: &Layout| l.text_bounds().map_or(String::new(), |(a, b)| l.text_between(a, b)).split('\n').map(str::to_string).collect::<Vec<_>>();
        let tabs =|l: &Layout| l.items.iter().filter_map(|i| if let Item::Tab { label, active, .. } = i { Some((label.clone(), *active)) } else { None }).collect::<Vec<_>>();
        let first = Layout::build(&parse(md), 500.0, &pal, &mut measure, &mut images);
        assert_eq!(tabs(&first)[..3], [("Rust".to_string(), true), ("Python".to_string(), false), ("C#".to_string(), false)]);
        let t = texts(&first);
        assert!(t.contains(&"let a = 1;".to_string()) && !t.contains(&"a = 1".to_string()), "só o código da aba escolhida: {t:?}");
        let python = Layout::build_in(&parse(md), 500.0, &pal, "python", &mut measure, &mut images);
        let t = texts(&python);
        assert!(t.contains(&"a = 1".to_string()) && t.contains(&"def b(): pass".to_string()), "a escolha vale nos dois grupos: {t:?}");
        let tab = python.items.iter().find_map(|i| if let Item::Tab { rect, lang, .. } = i { (lang == "csharp").then_some(rect.center()) } else { None }).unwrap();
        assert_eq!(python.tab_at(tab), Some("csharp"));
    }

    /// O código dos blocos sai colorido pela linguagem (o realce do `Memo`): a palavra-chave numa
    /// cor, o texto entre aspas em outra; a linguagem desconhecida fica toda na cor do texto.
    #[test]
    fn code_blocks_are_highlighted_by_language() {
        let color_of = |l: &Layout, word: &str| l.items.iter().find_map(|i| if let Item::Text { text, style, .. } = i { (text.trim() == word).then_some(style.color) } else { None });
        let l = build("```rust\nlet nome = \"aylis\";\n```", 500.0);
        let (keyword, string) = (color_of(&l, "let").unwrap(), color_of(&l, "\"aylis\"").unwrap());
        assert_ne!(keyword, string);
        assert_ne!(keyword, Theme::light().color("text"));
        let plain = build("```\nlet nome = \"aylis\";\n```", 500.0);
        let t: Vec<_> = plain.items.iter().filter_map(|i| if let Item::Text { text, .. } = i { Some(text.as_str()) } else { None }).collect();
        assert_eq!(t, ["let nome = \"aylis\";"]);
    }

    /// Com a cara do editor (a dica do código da IDE): a assinatura comprida quebra depois de
    /// uma vírgula e continua embaixo (antes terminava em "…"), dentro da largura; o bloco sem
    /// linguagem fica com a do editor (colorido); não há botão Copiar nem abas; e copiar a
    /// linha quebrada a devolve inteira.
    #[test]
    fn editor_code_wraps_long_lines_and_uses_the_editor_language() {
        let mut pal = Palette::from_theme(&Theme::light(), 0.0);
        pal.editor = Some(EditorCode { color_theme: "Dark+".into(), language: "rust".into() });
        let mut measure = |s: &str, _: &TextStyle| s.chars().count() as f32 * 7.0;
        let mut images = |_: &str| None;
        let sig = "pub fn set_prop(&mut self, id: ComponentId, name: &str, value: PropValue) -> Result<(), Error>";
        let md = format!("```rust\naylis_core::Ui\n```\n\n```rust\n{sig}\n```\n\n---\n\nTexto.\n\n```\nlet a = 1;\n```");
        let l = Layout::build(&parse(&md), 300.0, &pal, &mut measure, &mut images);
        assert!(!l.items.iter().any(|i| matches!(i, Item::Copy { .. } | Item::Tab { .. })));
        let texts: Vec<(RectF, &str, Color)> = l.items.iter().filter_map(|i| if let Item::Text { rect, text, style, .. } = i { Some((*rect, text.as_str(), style.color)) } else { None }).collect();
        assert!(texts.iter().all(|(r, ..)| r.right() <= 300.5), "dentro da largura");
        assert!(!texts.iter().any(|(_, t, _)| t.contains('…')));
        // A assinatura ocupa várias linhas, quebradas num espaço, vírgula ou parêntese.
        let start = texts.iter().position(|(_, t, _)| t.starts_with("pub")).unwrap();
        let end = texts.iter().position(|(_, t, _)| t.contains("Error")).unwrap();
        let mut rows: Vec<f32> = texts[start..=end].iter().map(|(r, ..)| r.y).collect();
        rows.dedup();
        assert!(rows.len() >= 3, "{rows:?}");
        let first_row: String = texts.iter().filter(|(r, ..)| r.y == rows[0]).map(|(_, t, _)| *t).collect();
        assert!(first_row.ends_with([' ', ',', '(', '<']), "quebra depois de um espaço, vírgula ou parêntese: {first_row:?}");
        let (from, to) = l.text_bounds().unwrap();
        assert!(l.text_between(from, to).contains(sig), "copiar devolve a linha inteira");
        // O exemplo sem linguagem sai colorido como Rust, nas cores do tema do editor.
        let keyword = texts.iter().find(|(_, t, _)| t.trim() == "let").map(|(_, _, c)| *c).unwrap();
        assert_eq!(keyword, aylis_controls_base::syntax::code_theme("Dark+").unwrap().token(aylis_controls_base::syntax::TokenKind::Keyword));
    }

    /// A tabela da página "Fontes e ícones offline": um caminho em código na primeira coluna
    /// e um texto comprido na segunda, numa largura apertada. Antes, as colunas encolhiam na
    /// mesma proporção e o caminho passava por cima do texto da coluna ao lado.
    #[test]
    fn table_cells_never_overlap_the_next_column() {
        let md = "| Recurso | O que é | Licença |\n|---|---|---|\n| `resources/fonts/` | 32 famílias do Google Fonts: Inter, Roboto, Roboto Mono, Open Sans, Lato, Montserrat, Poppins, Noto Sans e outras, com a licença de cada uma | SIL OFL 1.1 |\n| `resources/icons/material-symbols-outlined/` | ícones | Apache-2.0 |";
        for width in [300.0, 500.0, 800.0] {
            let l = build(md, width);
            let texts: Vec<RectF> = l.items.iter().filter_map(|i| if let Item::Text { rect, .. } = i { Some(*rect) } else { None }).collect();
            for (i, a) in texts.iter().enumerate() {
                assert!(a.right() <= width + 0.5, "largura {width}: um texto sai da tabela: {a:?}");
                for b in &texts[i + 1..] {
                    let same_line = (a.y - b.y).abs() < 0.5;
                    let overlap = a.x < b.right() - 0.5 && b.x < a.right() - 0.5;
                    assert!(!(same_line && overlap), "largura {width}: textos um sobre o outro: {a:?} e {b:?}");
                }
            }
        }
    }

    #[test]
    fn words_wrap_at_the_width() {
        let l = build("um dois tres quatro cinco seis", 100.0);
        let lines: std::collections::BTreeSet<i32> = l.items.iter().map(|i| i.rect().y as i32).collect();
        assert!(lines.len() >= 2, "{l:?}");
        assert!(l.items.iter().all(|i| i.rect().right() <= 100.5), "{l:?}");
    }

    /// O japonês enche a linha (quebra entre os caracteres, sem esperar um espaço), e o ")、"
    /// depois de um código fica no fim da linha, não no começo da de baixo.
    #[test]
    fn japanese_fills_the_line_and_keeps_the_closing_punctuation() {
        let l = build("あいうえおかきくけこさしすせそ配置（`Align`）、テーマとデータ層", 70.0);
        let mut lines: std::collections::BTreeMap<i32, Vec<(f32, String)>> = Default::default();
        for item in &l.items {
            if let Item::Text { rect, text, .. } = item {
                lines.entry(rect.y as i32).or_default().push((rect.x, text.clone()));
            }
        }
        let first: String = lines.values().next().unwrap().iter().map(|(_, t)| t.as_str()).collect();
        assert_eq!(first, "あいうえおかきくけこ", "a primeira linha cheia: {l:?}");
        for words in lines.values() {
            let start = words.iter().min_by(|a, b| a.0.total_cmp(&b.0)).unwrap().1.chars().next().unwrap();
            assert!(!aylis_core::text::no_line_start(start), "linha começando com {start:?}: {l:?}");
        }
    }

    #[test]
    fn links_are_found_by_position() {
        let l = build("veja [aqui](https://x.dev) agora", 400.0);
        let link = l.items.iter().find_map(|i| if let Item::Text { rect, link: Some(_), .. } = i { Some(*rect) } else { None }).unwrap();
        assert_eq!(l.link_at(link.center()), Some("https://x.dev"));
        assert_eq!(l.link_at(PointF::new(1.0, 1.0)), None);
    }

    #[test]
    fn blocks_stack_down() {
        let l = build("# T\n\npar\n\n- a\n- b\n\n| x | y |\n|---|---|\n| 1 | 2 |\n\n```\ncode\n```", 300.0);
        assert!(l.height > 150.0, "{}", l.height);
        assert!(l.items.iter().any(|i| matches!(i, Item::Fill { radius, .. } if *radius == 6.0)), "bloco de código");
    }
}
