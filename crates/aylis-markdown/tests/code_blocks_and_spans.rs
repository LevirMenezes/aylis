//! Os recursos do `Markdown` para conversa: a faixa do bloco de código, o código recolhido, a
//! prévia do md e do csv, a rolagem de lado, os blocos desenhados pelo app, as cores do código
//! pelo tema, o realce de HTML/CSS/Bash, os trechos com estilo (menção), o `selectable`, o link
//! sob o mouse e o `highlight_mode`.

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls::{Form, Panel, VirtualList};
use aylis_core::{Align, Color, ComponentId, EventArgs, Modifiers, PointF, PointerEvent, PropValue, RectF, Style, StyleProps, Ui, WheelEvent};
use aylis_markdown::{Item, Layout, Markdown};

fn ui_with_text() -> (Ui, aylis_skia::SkiaRenderer) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    aylis_markdown::register(&mut ui);
    let renderer = aylis_skia::SkiaRenderer::new();
    ui.services_mut().text = Some(Box::new(renderer.text_service()));
    (ui, renderer)
}

fn paint(ui: &mut Ui, renderer: &aylis_skia::SkiaRenderer, form: ComponentId) -> Vec<u8> {
    renderer.render_png(500, 700, 1.0, ui.theme().color("background"), |c| ui.paint(form, c)).unwrap()
}

/// Um form com um `Markdown` de 480 × 600 (padding 8) já pintado.
fn markdown(text: &str, props: &[(&str, PropValue)]) -> (Ui, aylis_skia::SkiaRenderer, ComponentId, ComponentId) {
    let (mut ui, renderer) = ui_with_text();
    let form = ui.add_root(Form::new("md", 500.0, 700.0));
    let md = ui.add(Markdown::new(text), form);
    ui.control_mut(md).unwrap().set_rect(0.0, 0.0, 480.0, 600.0);
    for (name, value) in props {
        ui.set_prop(md, name, value.clone()).unwrap();
    }
    ui.layout();
    paint(&mut ui, &renderer, form);
    (ui, renderer, form, md)
}

fn layout_of(ui: &Ui, md: ComponentId) -> Layout {
    ui.get::<Markdown>(md).unwrap().layout().expect("pintado")
}

/// Ponto do conteúdo → ponto do form (o padding de 8, sem rolagem).
fn at(p: PointF) -> PointerEvent {
    PointerEvent { position: PointF::new(p.x + 8.0, p.y + 8.0), ..Default::default() }
}

fn click(ui: &mut Ui, form: ComponentId, p: PointF) {
    ui.pointer_down(form, at(p));
    ui.pointer_up(form, at(p));
}

/// Os eventos de um nome, guardados na ordem.
fn record(ui: &mut Ui, md: ComponentId, event: &str) -> Rc<RefCell<Vec<EventArgs>>> {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let s = seen.clone();
    ui.on(md, event, move |_, _, args| s.borrow_mut().push(args.clone()));
    seen
}

fn texts(layout: &Layout) -> Vec<String> {
    layout.items.iter().filter_map(|i| if let Item::Text { text, .. } = i { Some(text.clone()) } else { None }).collect()
}

const RUST: &str = "Antes.\n\n```rust\nlet nome = \"aylis\";\n```\n";

/// `code_header`: a faixa com a linguagem e o "Copiar" (que copia o código e vira "Copiado!"
/// por 2 s); desligado (o padrão), o bloco fica como sempre, com o botão no canto.
#[test]
fn the_code_header_shows_the_language_and_copies() {
    let (ui, ..) = markdown(RUST, &[]);
    let plain = layout_of(&ui, ui.children(ui.roots()[0])[0]);
    assert!(!plain.items.iter().any(|i| matches!(i, Item::Caption { .. })), "sem a faixa por padrão");
    assert!(plain.items.iter().any(|i| matches!(i, Item::Copy { header: false, .. })));

    let (mut ui, renderer, form, md) = markdown(RUST, &[("code_header", true.into())]);
    let layout = layout_of(&ui, md);
    let caption = layout.items.iter().find_map(|i| if let Item::Caption { text, .. } = i { Some(text.clone()) } else { None });
    assert_eq!(caption.as_deref(), Some("rust"));
    let copy = layout.items.iter().find_map(|i| if let Item::Copy { rect, header: true, .. } = i { Some(*rect) } else { None }).expect("o Copiar da faixa");
    // O código fica abaixo da faixa.
    let code_y = layout.items.iter().find_map(|i| if let Item::Text { rect, text, .. } = i { (text.trim() == "let").then_some(rect.y) } else { None }).unwrap();
    assert!(code_y >= copy.bottom(), "o código abaixo da faixa");
    let idle = paint(&mut ui, &renderer, form);
    click(&mut ui, form, copy.center());
    assert_eq!(aylis_core::clipboard::text(&mut ui).as_deref(), Some("let nome = \"aylis\";"));
    let copied = paint(&mut ui, &renderer, form);
    assert_ne!(idle, copied, "\"Copiado!\" na faixa");
    // Dois segundos depois (e com o mouse fora), volta a "Copiar".
    ui.pointer_leave(form);
    ui.set_time(ui.time() + 2.5);
    assert_eq!(paint(&mut ui, &renderer, form), idle, "volta a \"Copiar\"");
    // Sem linguagem na cerca: "code".
    let (ui, ..) = markdown("```\nx\n```", &[("code_header", true.into())]);
    let md = ui.children(ui.roots()[0])[0];
    assert!(layout_of(&ui, md).items.iter().any(|i| matches!(i, Item::Caption { text, .. } if text == "code")));
}

/// `code_max_height`: o código comprido fica recolhido (com o degradê e a faixa "Expandir
/// código"); o clique abre, dispara `on_code_toggle` (`open:0`) e grava o `code_open`; de novo,
/// recolhe (`close:0`).
#[test]
fn long_code_collapses_and_expands() {
    let code: String = (1..=20).map(|i| format!("let linha_{i} = {i};\n")).collect();
    let text = format!("```rust\n{code}```");
    let (mut ui, renderer, form, md) = markdown(&text, &[("code_max_height", 120.0.into())]);
    let toggles = record(&mut ui, md, "on_code_toggle");
    let closed = layout_of(&ui, md);
    assert!(closed.items.iter().any(|i| matches!(i, Item::Fade { .. })), "o degradê");
    let (expand, label) = closed.items.iter().find_map(|i| if let Item::Action { rect, label, action } = i { (action == "open:0").then(|| (*rect, label.clone())) } else { None }).expect("a faixa Expandir");
    assert_eq!(label, "Expandir código");
    assert!(!texts(&closed).iter().any(|t| t.contains("linha_20")), "o fim está recolhido");
    let block = &closed.code_blocks[0];
    assert!((block.view.height - 120.0).abs() < 0.5, "a parte à mostra: {:?}", block.view);

    click(&mut ui, form, expand.center());
    assert_eq!(*toggles.borrow(), vec![EventArgs::Text("open:0".into())]);
    assert_eq!(ui.get_prop(md, "code_open").ok(), Some(PropValue::String("0".into())));
    paint(&mut ui, &renderer, form);
    let open = layout_of(&ui, md);
    assert!(texts(&open).iter().any(|t| t.contains("linha_20")), "aberto, tudo aparece");
    assert!(open.height > closed.height + 200.0);
    let collapse = open.items.iter().find_map(|i| if let Item::Action { rect, action, label } = i { (action == "close:0").then(|| { assert_eq!(label, "Recolher código"); *rect }) } else { None }).unwrap();
    click(&mut ui, form, collapse.center());
    assert_eq!(toggles.borrow().last(), Some(&EventArgs::Text("close:0".into())));
    assert_eq!(ui.get_prop(md, "code_open").ok(), Some(PropValue::String(String::new())));
    // O app devolve o estado (o `on_bind` de uma lista): aberto de novo.
    ui.set_prop(md, "code_open", "0").unwrap();
    paint(&mut ui, &renderer, form);
    assert!(texts(&layout_of(&ui, md)).iter().any(|t| t.contains("linha_20")));
    // Código curto: nada muda.
    let (ui, ..) = markdown(RUST, &[("code_max_height", 120.0.into())]);
    let md = ui.children(ui.roots()[0])[0];
    assert!(!layout_of(&ui, md).items.iter().any(|i| matches!(i, Item::Fade { .. } | Item::Action { .. })));
}

/// `code_previews`: o bloco `md` sai formatado e o `csv` como tabela, com o "Copiar" do
/// original; "Código" (`raw:N`) mostra o código, e "Visualizar" (`view:N`) volta.
#[test]
fn previews_format_markdown_and_csv() {
    let text = "```md\n# Título\n\nUm **forte**.\n```\n\nE a tabela:\n\n```csv\nnome,idade\n\"Silva, Ana\",30\n```";
    let (mut ui, renderer, form, md) = markdown(text, &[("code_previews", true.into())]);
    let toggles = record(&mut ui, md, "on_code_toggle");
    let layout = layout_of(&ui, md);
    let t = texts(&layout);
    assert!(t.iter().any(|s| s.contains("Título")) && !t.iter().any(|s| s.contains('#')), "o md formatado: {t:?}");
    assert!(t.iter().any(|s| s == "Silva, Ana"), "a célula com a vírgula entre aspas: {t:?}");
    let copies: Vec<String> = layout.items.iter().filter_map(|i| if let Item::Copy { text, .. } = i { Some(text.clone()) } else { None }).collect();
    assert_eq!(copies, ["# Título\n\nUm **forte**.", "nome,idade\n\"Silva, Ana\",30"], "o Copiar leva o original");
    // A tabela copiada pela seleção: as células por tabulação.
    let (from, to) = layout.text_bounds().unwrap();
    assert!(layout.text_between(from, to).contains("nome\tidade"));
    // Ver o código do segundo bloco.
    let raw = layout.items.iter().find_map(|i| if let Item::Action { rect, action, .. } = i { (action == "raw:1").then_some(*rect) } else { None }).expect("o botão Código");
    click(&mut ui, form, raw.center());
    assert_eq!(*toggles.borrow(), vec![EventArgs::Text("raw:1".into())]);
    assert_eq!(ui.get_prop(md, "code_raw").ok(), Some(PropValue::String("1".into())));
    paint(&mut ui, &renderer, form);
    let layout = layout_of(&ui, md);
    assert!(texts(&layout).iter().any(|s| s.contains("\"Silva")), "o código do csv");
    assert!(layout.items.iter().any(|i| matches!(i, Item::Action { action, .. } if action == "view:1")));
    // Sem `code_previews`, como sempre: o código.
    let (ui, ..) = markdown(text, &[]);
    let md = ui.children(ui.roots()[0])[0];
    assert!(texts(&layout_of(&ui, md)).iter().any(|s| s.contains('#')));
}

/// `code_scroll`: a linha longa fica inteira e rola de lado (a roda com Shift); sem ele (o
/// padrão), termina em "…" na largura.
#[test]
fn long_lines_scroll_sideways() {
    let long = format!("```text\n{}\n```", "x".repeat(200));
    let (ui, ..) = markdown(&long, &[]);
    let md = ui.children(ui.roots()[0])[0];
    let trimmed = layout_of(&ui, md);
    assert!(trimmed.items.iter().all(|i| i.rect().right() <= 464.5), "dentro da largura");

    let (mut ui, renderer, form, md) = markdown(&long, &[("code_scroll", true.into())]);
    let layout = layout_of(&ui, md);
    let block = layout.code_blocks[0].clone();
    assert!(block.content_width > block.view.width + 100.0, "a linha inteira: {} × {}", block.content_width, block.view.width);
    let before = paint(&mut ui, &renderer, form);
    let wheel = WheelEvent { position: PointF::new(block.view.center().x + 8.0, block.view.center().y + 8.0), delta: PointF::new(0.0, -120.0), modifiers: Modifiers { shift: true, ..Default::default() }, ..Default::default() };
    ui.wheel(form, wheel);
    let after = paint(&mut ui, &renderer, form);
    assert_ne!(before, after, "rolou de lado");
    assert_eq!(ui.get::<Markdown>(md).unwrap().scroll_offset(), 0.0, "sem rolar para baixo");
}

const DIAGRAM: &str = "Antes.\n\n```mermaid\ngraph TD; A-->B\n```\n\nDepois.";

/// `code_renderers`: o bloco da linguagem vira a área do componente filho que o app pôs (na
/// altura dele), e o `on_code_block` avisa o app de cada bloco a desenhar (`[linguagem, código,
/// número]`). Sem componente, o bloco aparece como código.
#[test]
fn the_app_draws_the_registered_languages() {
    let (mut ui, renderer) = ui_with_text();
    let form = ui.add_root(Form::new("md", 500.0, 700.0));
    let md = ui.add(Markdown::new(""), form);
    ui.control_mut(md).unwrap().set_rect(0.0, 0.0, 480.0, 600.0);
    let blocks = record(&mut ui, md, "on_code_block");
    let diagram = ui.add(Panel::new(100.0, 150.0), md);
    ui.set_prop(md, "code_renderers", "mermaid; plantuml").unwrap();
    ui.layout();
    ui.set_prop(md, "text", DIAGRAM).unwrap();
    ui.layout();
    assert_eq!(*blocks.borrow(), vec![EventArgs::List(vec!["mermaid".into(), "graph TD; A-->B".into(), "0".into()])]);
    paint(&mut ui, &renderer, form);
    let layout = layout_of(&ui, md);
    let slot = layout.code_blocks[0].clone();
    assert!(slot.slot && (slot.rect.height - 150.0).abs() < 0.5, "{slot:?}");
    assert!(!texts(&layout).iter().any(|t| t.contains("graph")), "o código não aparece");
    let r = ui.control(diagram).unwrap().bounds();
    assert_eq!((r.x, r.y, r.width, r.height), (slot.rect.x + 8.0, slot.rect.y + 8.0, slot.rect.width, 150.0), "o componente na área do bloco");
    // O "Depois." fica abaixo do componente.
    let after = layout.items.iter().find_map(|i| if let Item::Text { rect, text, .. } = i { (text.contains("Depois")).then_some(rect.y) } else { None }).unwrap();
    assert!(after >= slot.rect.bottom());
    // O app muda a altura do componente: o bloco acompanha.
    ui.control_mut(diagram).unwrap().set_size(100.0, 80.0);
    ui.layout();
    paint(&mut ui, &renderer, form);
    assert!((layout_of(&ui, md).code_blocks[0].rect.height - 80.0).abs() < 0.5);
    // Pelo método: deixa de desenhar o mermaid; o bloco volta a ser código.
    ui.invoke(md, "set_code_renderer", &["mermaid".into(), false.into()]).unwrap();
    paint(&mut ui, &renderer, form);
    assert!(texts(&layout_of(&ui, md)).iter().any(|t| t.contains("graph")));
}

/// Numa linha de `VirtualList`: o modelo tem o `Markdown` com o componente dentro; cada linha
/// põe o componente dela na área do bloco.
#[test]
fn the_app_draws_inside_a_virtual_list_row() {
    let (mut ui, renderer) = ui_with_text();
    let form = ui.add_root(Form::new("lista", 500.0, 700.0));
    let list = ui.add(VirtualList::default(), form);
    ui.control_mut(list).unwrap().set_rect(0.0, 0.0, 480.0, 700.0);
    let template = ui.add(Panel::new(480.0, 300.0), list);
    let md = ui.add(Markdown::new(DIAGRAM), template);
    ui.set_name(md, "mdMensagem").unwrap();
    ui.control_mut(md).unwrap().set_align(Align::Top).set_auto_size(true);
    ui.set_prop(md, "code_renderers", "mermaid").unwrap();
    let diagram = ui.add(Panel::new(100.0, 120.0), md);
    ui.set_name(diagram, "pnlDiagrama").unwrap();
    ui.set_prop(list, "item_height", 300.0).unwrap();
    ui.set_prop(list, "item_count", 2i64).unwrap();
    ui.layout();
    paint(&mut ui, &renderer, form);
    ui.layout();
    let row = VirtualList::item(&ui, list, 0).unwrap();
    let (md, diagram) = (ui.find_in(row, "mdMensagem").unwrap(), ui.find_in(row, "pnlDiagrama").unwrap());
    let slot = layout_of(&ui, md).code_blocks[0].clone();
    assert!(slot.slot, "{slot:?}");
    let r = ui.control(diagram).unwrap().bounds();
    assert_eq!((r.y, r.height), (slot.rect.y + 8.0, 120.0), "o componente da linha na área do bloco");
    let height = ui.control(md).unwrap().height();
    assert!(height >= slot.rect.bottom() + 16.0, "o auto_size conta o componente: {height}");
}

/// As cores do código pelos papéis do tema (`code_background`, `code_keyword`...); o papel que
/// falta fica como sempre. No SQL, os operadores saem coloridos.
#[test]
fn code_colors_come_from_the_theme() {
    let text = "```rust\nlet nome = \"aylis\"; // fim\n```\n\nE `x` no meio.";
    let color_of = |l: &Layout, word: &str| l.items.iter().find_map(|i| if let Item::Text { text, style, .. } = i { (text.trim() == word).then_some(style.color) } else { None });
    let (ui, ..) = markdown(text, &[]);
    let before = layout_of(&ui, ui.children(ui.roots()[0])[0]);
    let string_before = color_of(&before, "\"aylis\"").unwrap();

    let (mut ui, renderer) = ui_with_text();
    let keyword = Color::rgb(200, 10, 10);
    let background = Color::rgb(10, 20, 30);
    ui.theme_mut().colors.insert("code_keyword".into(), keyword);
    ui.theme_mut().colors.insert("code_background".into(), background);
    let form = ui.add_root(Form::new("md", 500.0, 700.0));
    let md = ui.add(Markdown::new(text), form);
    ui.control_mut(md).unwrap().set_rect(0.0, 0.0, 480.0, 600.0);
    ui.layout();
    paint(&mut ui, &renderer, form);
    let layout = layout_of(&ui, md);
    assert_eq!(color_of(&layout, "let"), Some(keyword));
    assert_eq!(color_of(&layout, "\"aylis\""), Some(string_before), "sem `code_string`, como sempre");
    assert!(layout.items.iter().any(|i| matches!(i, Item::Fill { color, radius, .. } if *color == background && *radius == 6.0)), "o fundo do bloco");
    assert!(layout.items.iter().any(|i| matches!(i, Item::Text { text, background: Some(bg), .. } if text == "x" && *bg == background)), "o `código` no meio do texto");

    let sql = aylis_controls::syntax::highlight("sql", "SELECT * FROM t WHERE a <> 1 AND b = 2");
    let kinds: Vec<(String, aylis_controls::syntax::TokenKind)> = {
        let chars: Vec<char> = "SELECT * FROM t WHERE a <> 1 AND b = 2".chars().collect();
        sql[0].iter().map(|s| (chars[s.start..s.end].iter().collect(), s.kind)).collect()
    };
    for op in ["*", "<>", "="] {
        assert!(kinds.iter().any(|(t, k)| t.trim() == op && *k == aylis_controls::syntax::TokenKind::Keyword), "o operador {op} colorido: {kinds:?}");
    }
}

/// HTML/XML/SVG, CSS e Bash entram no realce embutido (o da página e o do `Memo`).
#[test]
fn markup_css_and_shell_are_highlighted() {
    use aylis_controls::syntax::{TokenKind, highlight};
    let kind_of = |lang: &str, text: &str, line: usize, piece: &str| {
        let spans = highlight(lang, text);
        let chars: Vec<char> = text.split('\n').nth(line).unwrap().chars().collect();
        spans[line].iter().find(|s| chars[s.start..s.end].iter().collect::<String>().contains(piece)).map(|s| s.kind)
    };
    let html = "<div class=\"caixa\" id=x>Olá &amp; até</div>\n<!-- um\ncomentário -->\n<svg\n  width=\"10\">";
    assert_eq!(kind_of("html", html, 0, "div"), Some(TokenKind::Keyword));
    assert_eq!(kind_of("html", html, 0, "class"), Some(TokenKind::Type));
    assert_eq!(kind_of("html", html, 0, "\"caixa\""), Some(TokenKind::String));
    assert_eq!(kind_of("html", html, 0, "&amp;"), Some(TokenKind::Number));
    assert_eq!(kind_of("html", html, 0, "Olá"), Some(TokenKind::Plain));
    assert_eq!(kind_of("html", html, 2, "comentário"), Some(TokenKind::Comment), "o comentário de várias linhas");
    assert_eq!(kind_of("xml", html, 4, "width"), Some(TokenKind::Type), "o atributo na linha de baixo da tag");

    let css = "@media (max-width: 600px) {\n  .caixa > a:hover { color: #FFF; }\n  margin: 0 12px !important; /* fim */\n}";
    assert_eq!(kind_of("css", css, 0, "@media"), Some(TokenKind::Keyword));
    assert_eq!(kind_of("css", css, 1, ".caixa"), Some(TokenKind::Function), "o seletor");
    assert_eq!(kind_of("css", css, 1, "color"), Some(TokenKind::Type), "a propriedade");
    assert_eq!(kind_of("css", css, 1, "#FFF"), Some(TokenKind::Number));
    assert_eq!(kind_of("css", css, 2, "12px"), Some(TokenKind::Number));
    assert_eq!(kind_of("css", css, 2, "!important"), Some(TokenKind::Keyword));
    assert_eq!(kind_of("css", css, 2, "fim"), Some(TokenKind::Comment));

    let sh = "#!/bin/bash\nif [ -f \"$ARQ\" ]; then\n  echo \"ok\" | grep -c $# # conta\nfi";
    assert_eq!(kind_of("bash", sh, 0, "bin"), Some(TokenKind::Comment));
    assert_eq!(kind_of("sh", sh, 1, "if"), Some(TokenKind::Keyword));
    assert_eq!(kind_of("sh", sh, 1, "\"$ARQ\""), Some(TokenKind::String));
    assert_eq!(kind_of("sh", sh, 2, "echo"), Some(TokenKind::Function), "o comando");
    assert_eq!(kind_of("sh", sh, 2, "grep"), Some(TokenKind::Function), "o comando depois do |");
    assert_eq!(kind_of("sh", sh, 2, "$#"), Some(TokenKind::Type), "a variável, não comentário");
    assert_eq!(kind_of("sh", sh, 2, "conta"), Some(TokenKind::Comment));
    assert_eq!(kind_of("shell", sh, 3, "fi"), Some(TokenKind::Keyword));
}

/// O modo página usa a gramática registrada (a do editor), sem o `editor_look`: as cores saem
/// pelo escopo dela.
#[test]
fn page_code_uses_the_registered_grammar() {
    const GRAMMAR: &str = r#"{ "scopeName": "source.pagina", "patterns": [ { "match": "\\bblip\\b", "name": "keyword.control.pagina" } ] }"#;
    aylis_controls::textmate::register_grammar("pagina", GRAMMAR).unwrap();
    let (ui, ..) = markdown("```pagina\nblip blop\n```", &[]);
    let layout = layout_of(&ui, ui.children(ui.roots()[0])[0]);
    let color_of = |word: &str| layout.items.iter().find_map(|i| if let Item::Text { text, style, .. } = i { (text.trim() == word).then_some(style.color) } else { None });
    assert_ne!(color_of("blip"), color_of("blop"), "a palavra-chave da gramática colorida");
    assert_eq!(color_of("blop"), Some(ui.theme().color("text")));
}

/// `spans`: `[Ana](mention:42)` sai com o estilo `Markdown.mention` (sem sublinhado), e o
/// clique dispara `on_span_click` (`[mention, 42]`) em vez do `on_link`; a variante do controle
/// vence (`Markdown.own.mention`); o `Markdown.link` muda o link comum.
#[test]
fn mentions_take_the_theme_style_and_fire_their_own_event() {
    let text = "Oi [Ana](mention:42) e [site](https://aylis.dev).";
    let (mut ui, renderer) = ui_with_text();
    let (red, blue, fill) = (Color::rgb(220, 0, 0), Color::rgb(0, 0, 220), Color::rgb(230, 230, 250));
    let mention = StyleProps { text: Some(red.into()), fill: Some(fill.into()), font_weight: Some(aylis_core::FontWeight::Bold), ..Default::default() };
    ui.theme_mut().set_style("Markdown.mention", Style::new(mention));
    ui.theme_mut().set_style("Markdown.own.mention", Style::new(StyleProps { text: Some(blue.into()), ..Default::default() }));
    ui.theme_mut().set_style("Markdown.link", Style::new(StyleProps { italic: Some(true), ..Default::default() }));
    let form = ui.add_root(Form::new("md", 500.0, 700.0));
    let md = ui.add(Markdown::new(text), form);
    ui.control_mut(md).unwrap().set_rect(0.0, 0.0, 480.0, 600.0);
    ui.set_prop(md, "spans", "mention").unwrap();
    ui.layout();
    paint(&mut ui, &renderer, form);
    let spans = record(&mut ui, md, "on_span_click");
    let links = record(&mut ui, md, "on_link");
    let layout = layout_of(&ui, md);
    let item = |word: &str| layout.items.iter().find(|i| matches!(i, Item::Text { text, .. } if text.trim() == word)).cloned().unwrap();
    let Item::Text { style, background, underline, rect, .. } = item("Ana") else { unreachable!() };
    assert_eq!((style.color, background, underline, style.font.weight), (red, Some(fill), false, aylis_core::FontWeight::Bold));
    let Item::Text { style: link_style, underline: link_underline, rect: link_rect, .. } = item("site") else { unreachable!() };
    assert!(link_style.font.italic && link_underline, "o link comum com o estilo Markdown.link");
    click(&mut ui, form, rect.center());
    assert_eq!(*spans.borrow(), vec![EventArgs::List(vec!["mention".into(), "42".into()])]);
    assert!(links.borrow().is_empty(), "a menção não é link");
    click(&mut ui, form, link_rect.center());
    assert_eq!(*links.borrow(), vec![EventArgs::Text("https://aylis.dev".into())]);
    // A variante do controle por cima.
    ui.control_mut(md).unwrap().set_style("own");
    ui.set_prop(md, "text", format!("{text} ")).unwrap();
    paint(&mut ui, &renderer, form);
    let layout = layout_of(&ui, md);
    let own = layout.items.iter().find_map(|i| if let Item::Text { text, style, background, .. } = i { (text.trim() == "Ana").then_some((style.color, *background)) } else { None });
    assert_eq!(own, Some((blue, Some(fill))));
}

/// `selectable` desligado: sem foco, sem seleção (nem pelo duplo clique, nem pelo Ctrl+A) e sem o
/// cursor de texto.
#[test]
fn unselectable_text_has_no_selection_or_focus() {
    let (mut ui, _renderer, form, md) = markdown("Um texto qualquer para selecionar.", &[("selectable", false.into())]);
    assert!(!ui.control(md).unwrap().can_focus());
    for _ in 0..2 {
        click(&mut ui, form, PointF::new(20.0, 10.0));
    }
    assert_eq!(ui.get::<Markdown>(md).unwrap().selected_text(), "");
    ui.get_mut::<Markdown>(md).unwrap().select_all();
    assert_eq!(ui.get::<Markdown>(md).unwrap().selected_text(), "");
    ui.pointer_move(form, at(PointF::new(20.0, 10.0)));
    assert_ne!(ui.control(md).unwrap().cursor(), aylis_core::CursorShape::Text);
    // Ligado de novo: seleciona.
    ui.set_prop(md, "selectable", true).unwrap();
    assert!(ui.control(md).unwrap().can_focus());
    ui.get_mut::<Markdown>(md).unwrap().select_all();
    assert!(!ui.get::<Markdown>(md).unwrap().selected_text().is_empty());
}

/// `on_link_hover`: o endereço e o retângulo ao entrar num link, vazio ao sair (também quando o
/// mouse sai do controle); `link_at_point` responde o mesmo, também pelo `invoke`.
#[test]
fn the_link_under_the_pointer() {
    let (mut ui, _renderer, form, md) = markdown("Veja [o site](https://aylis.dev) agora.", &[]);
    let hovers = record(&mut ui, md, "on_link_hover");
    let layout = layout_of(&ui, md);
    let rect = layout.items.iter().find_map(|i| if let Item::Text { rect, link: Some(_), .. } = i { Some(*rect) } else { None }).unwrap();
    let on_control = RectF::new(rect.x + 8.0, rect.y + 8.0, rect.width, rect.height);
    ui.pointer_move(form, at(rect.center()));
    ui.pointer_move(form, at(PointF::new(rect.center().x + 1.0, rect.center().y)));
    let entered = EventArgs::List(vec!["https://aylis.dev".into(), on_control.x.to_string(), on_control.y.to_string(), on_control.width.to_string(), on_control.height.to_string()]);
    assert_eq!(*hovers.borrow(), vec![entered.clone()], "uma vez ao entrar");
    ui.pointer_move(form, at(PointF::new(rect.x + 2.0, 400.0)));
    assert_eq!(*hovers.borrow(), vec![entered.clone(), EventArgs::List(vec![])], "vazio ao sair");
    ui.pointer_move(form, at(rect.center()));
    ui.pointer_leave(form);
    assert_eq!(hovers.borrow().last(), Some(&EventArgs::List(vec![])), "vazio quando o mouse sai do controle");

    let m = ui.get::<Markdown>(md).unwrap();
    assert_eq!(m.link_at_point(on_control.center()), Some(("https://aylis.dev".to_string(), on_control)));
    assert_eq!(m.link_at_point(PointF::new(400.0, 400.0)), None);
    let json = ui.invoke(md, "link_at_point", &[(on_control.center().x as f64).into(), (on_control.center().y as f64).into()]).unwrap();
    assert_eq!(json, PropValue::String(format!("{{\"url\":\"https://aylis.dev\",\"x\":{},\"y\":{},\"width\":{},\"height\":{}}}", on_control.x, on_control.y, on_control.width, on_control.height)));
    assert_eq!(ui.invoke(md, "link_at_point", &[1.0f64.into(), 590.0f64.into()]).unwrap(), PropValue::String("null".into()));
}

/// `highlight_mode: words`: cada termo marcado onde aparecer, sem diferença de maiúsculas e
/// acentos; `phrase` (o padrão) só a frase inteira.
#[test]
fn highlight_words_marks_each_term() {
    let text = "A configuração do relatório.\n\nOutro RELATORIO aqui.";
    let (mut ui, renderer, form, md) = markdown(text, &[]);
    let plain = paint(&mut ui, &renderer, form);
    ui.set_prop(md, "highlight", "configuracao relatorio").unwrap();
    let phrase = paint(&mut ui, &renderer, form);
    assert_eq!(plain, phrase, "a frase inteira não aparece no texto");
    ui.set_prop(md, "highlight_mode", PropValue::Enum("words".into())).unwrap();
    let words = paint(&mut ui, &renderer, form);
    assert_ne!(plain, words, "cada termo marcado");
    assert_eq!(ui.get_prop(md, "highlight_mode").ok(), Some(PropValue::Enum("words".into())));
}

/// Os blocos que o app desenha ganham a faixa (o padrão): "Código" mostra o original, e o
/// componente fica sem largura até o "Visualizar"; com `code_renderer_header` desligado, só a
/// área do componente.
#[test]
fn the_blocks_drawn_by_the_app_get_the_band_and_the_code_toggle() {
    let (mut ui, renderer) = ui_with_text();
    let form = ui.add_root(Form::new("md", 500.0, 700.0));
    let md = ui.add(Markdown::new(DIAGRAM), form);
    ui.control_mut(md).unwrap().set_rect(0.0, 0.0, 480.0, 600.0);
    let blocks = record(&mut ui, md, "on_code_block");
    let diagram = ui.add(Panel::new(100.0, 150.0), md);
    ui.set_prop(md, "code_renderers", "mermaid").unwrap();
    ui.layout();
    paint(&mut ui, &renderer, form);
    ui.layout();
    let layout = layout_of(&ui, md);
    let caption = layout.items.iter().find_map(|i| if let Item::Caption { text, rect, .. } = i { Some((text.clone(), *rect)) } else { None }).expect("a faixa");
    assert_eq!(caption.0, "mermaid");
    let slot = layout.code_blocks.iter().find(|b| b.slot).unwrap().clone();
    assert!(slot.rect.y >= caption.1.bottom() - 0.5, "o componente abaixo da faixa: {slot:?}");
    let raw = layout.items.iter().find_map(|i| if let Item::Action { rect, action, .. } = i { (action == "raw:0").then_some(*rect) } else { None }).expect("o botão Código");
    // O "Código": o original à mostra, o componente sem largura (com a altura dele).
    click(&mut ui, form, raw.center());
    paint(&mut ui, &renderer, form);
    ui.layout();
    let layout = layout_of(&ui, md);
    assert!(texts(&layout).iter().any(|t| t.contains("graph")), "o código à mostra");
    assert!(layout.items.iter().any(|i| matches!(i, Item::Action { action, .. } if action == "view:0")));
    let r = ui.control(diagram).unwrap().bounds();
    assert_eq!((r.width, r.height), (0.0, 150.0));
    // O "Visualizar" volta o componente.
    let view = layout.items.iter().find_map(|i| if let Item::Action { rect, action, .. } = i { (action == "view:0").then_some(*rect) } else { None }).unwrap();
    click(&mut ui, form, view.center());
    paint(&mut ui, &renderer, form);
    ui.layout();
    let r = ui.control(diagram).unwrap().bounds();
    assert!(r.width > 400.0 && r.height == 150.0, "{r:?}");
    assert_eq!(blocks.borrow().len(), 1, "um aviso só por bloco");
    // Sem a faixa: só a área, como antes.
    ui.set_prop(md, "code_renderer_header", false).unwrap();
    paint(&mut ui, &renderer, form);
    let layout = layout_of(&ui, md);
    assert!(!layout.items.iter().any(|i| matches!(i, Item::Caption { .. } | Item::Action { .. })));
    assert!(layout.code_blocks[0].slot);
}

/// O `csv` acha o separador pelo texto (o `;` do Excel em português, a tabulação); o
/// `csv_separator` fixa um.
#[test]
fn the_csv_preview_finds_the_separator() {
    assert_eq!(aylis_markdown::detect_separator("nome;valor\nAna;1,5\nBia;2,0"), ';');
    assert_eq!(aylis_markdown::detect_separator("nome,valor\nAna,1\n\"Silva; Bia\",2"), ',');
    assert_eq!(aylis_markdown::detect_separator("nome\tvalor\nAna\t1,5"), '\t');
    assert_eq!(aylis_markdown::detect_separator("uma coluna só"), ',');
    let text = "```csv\nnome;valor\nAna;1,5\n```";
    let (ui, ..) = markdown(text, &[("code_previews", true.into())]);
    let t = texts(&layout_of(&ui, ui.children(ui.roots()[0])[0]));
    assert!(t.iter().any(|s| s == "1,5"), "a célula com a vírgula decimal: {t:?}");
    let (ui, ..) = markdown(text, &[("code_previews", true.into()), ("csv_separator", "comma".into())]);
    let t = texts(&layout_of(&ui, ui.children(ui.roots()[0])[0]));
    assert!(t.iter().any(|s| s == "nome;valor"), "a vírgula pedida: {t:?}");
}

/// Na prévia de um bloco `md`, a menção é link comum (sublinhado, `on_link`): o exemplo de
/// quem escreve Markdown não vira trecho com estilo.
#[test]
fn a_mention_inside_a_markdown_preview_is_a_plain_link() {
    let text = "Fora [Ana](mention:42).\n\n```md\nDentro [Bia](mention:7).\n```";
    let (mut ui, _renderer, form, md) = markdown(text, &[("code_previews", true.into()), ("spans", "mention".into())]);
    let spans = record(&mut ui, md, "on_span_click");
    let links = record(&mut ui, md, "on_link");
    let layout = layout_of(&ui, md);
    let item = |word: &str| layout.items.iter().find_map(|i| if let Item::Text { text, rect, underline, .. } = i { (text.trim() == word).then_some((*rect, *underline)) } else { None }).unwrap();
    let ((ana, ana_line), (bia, bia_line)) = (item("Ana"), item("Bia"));
    assert!(!ana_line && bia_line, "fora com estilo, dentro sublinhado");
    click(&mut ui, form, bia.center());
    assert_eq!(*links.borrow(), vec![EventArgs::Text("mention:7".into())]);
    assert!(spans.borrow().is_empty());
    click(&mut ui, form, PointF::new(ana.center().x, ana.center().y));
    assert_eq!(*spans.borrow(), vec![EventArgs::List(vec!["mention".into(), "42".into()])]);
}

/// `link_at_point` antes da primeira pintura (uma linha de lista que ainda não apareceu): o
/// texto montado pelo `Ui`.
#[test]
fn the_link_at_a_point_works_before_the_first_paint() {
    let (mut ui, _renderer) = ui_with_text();
    let form = ui.add_root(Form::new("md", 500.0, 700.0));
    let md = ui.add(Markdown::new("[o site](https://aylis.dev)"), form);
    ui.control_mut(md).unwrap().set_rect(0.0, 0.0, 480.0, 600.0);
    ui.layout();
    assert!(ui.get::<Markdown>(md).unwrap().layout().is_none(), "sem pintura");
    let json = ui.invoke(md, "link_at_point", &[12.0f64.into(), 14.0f64.into()]).unwrap();
    assert!(matches!(&json, PropValue::String(s) if s.contains("https://aylis.dev")), "{json:?}");
    assert!(ui.get::<Markdown>(md).unwrap().link_at_point(PointF::new(12.0, 14.0)).is_some(), "o Rust também, depois de montado");
}

/// O link já aberto sai com o estilo `Markdown.link_visited` (o controle guarda o clicado no
/// `visited_links`, e o app pode pôr os de antes).
#[test]
fn an_opened_link_takes_the_visited_style() {
    let text = "Veja [site](https://aylis.dev) e [outro](https://exemplo.com/a,b).";
    let (mut ui, renderer) = ui_with_text();
    let purple = Color::rgb(120, 0, 160);
    ui.theme_mut().set_style("Markdown.link_visited", Style::new(StyleProps { text: Some(purple.into()), ..Default::default() }));
    let form = ui.add_root(Form::new("md", 500.0, 700.0));
    let md = ui.add(Markdown::new(text), form);
    ui.control_mut(md).unwrap().set_rect(0.0, 0.0, 480.0, 600.0);
    ui.layout();
    paint(&mut ui, &renderer, form);
    let color_of = |ui: &Ui, word: &str| {
        let layout = layout_of(ui, md);
        layout.items.iter().find_map(|i| if let Item::Text { text, style, rect, .. } = i { (text.trim() == word).then_some((style.color, *rect)) } else { None }).unwrap()
    };
    let (before, rect) = color_of(&ui, "site");
    assert_ne!(before, purple, "ainda não aberto");
    click(&mut ui, form, rect.center());
    paint(&mut ui, &renderer, form);
    assert_eq!(color_of(&ui, "site").0, purple, "aberto: o estilo de visitado");
    assert_eq!(ui.get::<Markdown>(md).unwrap().visited_links, "https://aylis.dev");
    // O app põe os de antes (um endereço com vírgula inteiro).
    ui.set_prop(md, "visited_links", "https://aylis.dev;https://exemplo.com/a,b").unwrap();
    paint(&mut ui, &renderer, form);
    assert_eq!(color_of(&ui, "outro").0, purple);
}
