//! Os recursos dos campos de texto: as sugestões por gatilho no `Memo` comum, os destaques
//! pelo tema e as `highlight_words`, o `suggestions_open`, o colar que o app decide (o
//! `on_paste` antes de colar, os atalhos antigos e os métodos `cut`/`copy`/`paste`) e o
//! `BlockEditor` (texto com cartões entre os parágrafos).

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls::*;
use aylis_core::*;

/// Guarda o texto (com a cor e o peso), os retângulos preenchidos e as linhas desenhadas.
#[derive(Default)]
struct Record {
    texts: Vec<(String, RectF, Color, FontWeight)>,
    fills: Vec<(RectF, Color)>,
    lines: Vec<(PointF, PointF)>,
    at: PointF,
    saved: Vec<PointF>,
}

impl Canvas for Record {
    fn save(&mut self) {
        self.saved.push(self.at);
    }
    fn restore(&mut self) {
        self.at = self.saved.pop().unwrap_or_default();
    }
    fn translate(&mut self, x: f32, y: f32) {
        self.at = PointF::new(self.at.x + x, self.at.y + y);
    }
    fn scale(&mut self, _: f32, _: f32) {}
    fn rotate(&mut self, _: f32) {}
    fn clip_rect(&mut self, _: RectF) {}
    fn save_layer(&mut self, _: f32) {}
    fn fill_rect(&mut self, rect: RectF, _: f32, brush: &Brush) {
        if let Brush::Solid(c) = brush {
            self.fills.push((rect.offset(self.at.x, self.at.y), *c));
        }
    }
    fn stroke_rect(&mut self, _: RectF, _: f32, _: &Stroke) {}
    fn fill_ellipse(&mut self, _: RectF, _: &Brush) {}
    fn stroke_ellipse(&mut self, _: RectF, _: &Stroke) {}
    fn draw_line(&mut self, a: PointF, b: PointF, _: &Stroke) {
        self.lines.push((PointF::new(a.x + self.at.x, a.y + self.at.y), PointF::new(b.x + self.at.x, b.y + self.at.y)));
    }
    fn draw_text(&mut self, text: &str, rect: RectF, style: &TextStyle) {
        self.texts.push((text.to_string(), rect.offset(self.at.x, self.at.y), style.color, style.font.weight));
    }
    fn measure_text(&mut self, text: &str, style: &TextStyle) -> SizeF {
        SizeF::new(text.chars().count() as f32 * style.font.size * 0.55, style.font.size * 1.3)
    }
}

fn setup() -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("x", 600.0, 400.0));
    ui.show(form).unwrap();
    ui.layout();
    (ui, form)
}

fn paint(ui: &mut Ui, form: ComponentId) -> Record {
    ui.layout();
    let mut canvas = Record::default();
    ui.paint(form, &mut canvas);
    canvas
}

fn key(ui: &mut Ui, form: ComponentId, key: Key, modifiers: Modifiers) {
    let event = KeyEvent { key, modifiers, ..Default::default() };
    ui.key_down(form, event);
    ui.key_up(form, event);
    ui.process_events();
}

fn plain() -> Modifiers {
    Modifiers::default()
}

fn ctrl() -> Modifiers {
    Modifiers { ctrl: true, ..Default::default() }
}

fn shift() -> Modifiers {
    Modifiers { shift: true, ..Default::default() }
}

fn type_text(ui: &mut Ui, form: ComponentId, text: &str) {
    for c in text.chars() {
        ui.text_input(form, &c.to_string());
    }
    ui.process_events();
}

fn memo_in(ui: &mut Ui, form: ComponentId, text: &str) -> ComponentId {
    let memo = ui.add(Memo::new(text), form);
    if let Some(cb) = ui.control_mut(memo) {
        cb.set_rect(10.0, 10.0, 400.0, 200.0);
    }
    ui.layout();
    ui.set_focus(memo);
    memo
}

fn text_of(ui: &Ui, id: ComponentId) -> String {
    match ui.get_prop(id, "text").unwrap() {
        PropValue::String(s) => s,
        other => panic!("texto: {other:?}"),
    }
}

// ---------------------------------------------------------------- 1. o gatilho das sugestões

#[test]
fn a_trigger_at_a_word_start_asks_for_suggestions_and_the_pick_is_reported() {
    let (mut ui, form) = setup();
    let memo = memo_in(&mut ui, form, "");
    ui.set_prop(memo, "suggest_triggers", "@#").unwrap();
    let asked = Rc::new(RefCell::new(Vec::<String>::new()));
    let a = asked.clone();
    ui.on(memo, "on_suggest", move |_, _, args| a.borrow_mut().push(args.text().unwrap_or_default().to_string()));
    let picked = Rc::new(RefCell::new(None::<SuggestionPick>));
    let p = picked.clone();
    ui.on(memo, "on_suggestion_pick", move |_, _, args| *p.borrow_mut() = SuggestionPick::from_args(args));
    // O `@` de um e-mail não pede.
    type_text(&mut ui, form, "ana@x ");
    assert!(asked.borrow().is_empty(), "no meio da palavra não pede: {:?}", asked.borrow());
    type_text(&mut ui, form, "oi @an");
    assert_eq!(*asked.borrow(), ["@", "@a", "@an"], "o trecho do gatilho até o cursor, a cada mudança");
    // O app responde; a lista já vem filtrada pelo que foi digitado depois do gatilho.
    let items = r#"[{"label":"ana"},{"label":"bruno"},{"label":"anabela"}]"#;
    ui.invoke(memo, "show_suggestions", &[PropValue::from(items), PropValue::Int(-1)]).unwrap();
    assert_eq!(ui.get_prop(memo, "suggestions_open").unwrap(), PropValue::Bool(true));
    assert!(ui.set_prop(memo, "suggestions_open", false).is_err(), "só de leitura");
    let shown = |ui: &Ui| ui.get::<Memo>(memo).unwrap().visible_suggestions().iter().map(|s| s.label.clone()).collect::<Vec<_>>();
    assert_eq!(shown(&ui), ["ana", "anabela"]);
    // A lista acompanha o digitado fora do modo código.
    type_text(&mut ui, form, "ab");
    assert_eq!(shown(&ui), ["anabela"]);
    key(&mut ui, form, Key::Enter, plain());
    assert_eq!(text_of(&ui, memo), "ana@x oi @anabela");
    let pick = picked.borrow().clone().expect("on_suggestion_pick");
    assert_eq!((pick.index, pick.text.as_str()), (2, "anabela"), "o índice na lista do app e o texto");
    assert_eq!(ui.get_prop(memo, "suggestions_open").unwrap(), PropValue::Bool(false));
    let before = asked.borrow().len();
    // A escolha não pede de novo; sair do trecho avisa com vazio.
    type_text(&mut ui, form, " ");
    assert_eq!(asked.borrow()[before..], [""], "saiu do trecho do gatilho");
}

// ---------------------------------------------------------------- 2. os destaques

#[test]
fn highlights_use_the_theme_style_and_highlight_words_mark_whole_words() {
    let (mut ui, form) = setup();
    let memo = memo_in(&mut ui, form, "um gato e outro gatoX gato");
    ui.set_focus(form);
    let yellow = ui.theme().color("warning").with_opacity(0.35);
    // Sem o estilo no tema: o amarelo de sempre, nas palavras inteiras.
    ui.set_prop(memo, "highlight_words", "gato").unwrap();
    let marks = paint(&mut ui, form).fills.iter().filter(|(_, c)| *c == yellow).count();
    assert_eq!(marks, 2, "\"gatoX\" não é a palavra inteira");
    // O `set_highlights` e a leitura pelo nome.
    ui.set_prop(memo, "highlight_words", "").unwrap();
    ui.invoke(memo, "set_highlights", &[PropValue::from(r#"[{"start":3,"end":7}]"#)]).unwrap();
    let read = ui.invoke(memo, "highlights", &[]).unwrap();
    assert_eq!(read, PropValue::String(r#"[{"start":3,"end":7}]"#.into()));
    // O estilo `Memo.highlight` do tema: o fundo, a cor e o peso do texto destacado.
    let (fill, text) = (Color::rgb(0x11, 0x22, 0x33), Color::rgb(0xAA, 0x00, 0x55));
    ui.theme_mut().styles.insert(
        "Memo.highlight".into(),
        Style::new(StyleProps { fill: Some(ColorRef::Value(fill)), text: Some(ColorRef::Value(text)), font_weight: Some(FontWeight::Bold), ..Default::default() }),
    );
    let canvas = paint(&mut ui, form);
    assert!(canvas.fills.iter().any(|(_, c)| *c == fill), "o fundo do estilo");
    assert!(!canvas.fills.iter().any(|(_, c)| *c == yellow), "sem o amarelo");
    assert!(canvas.texts.iter().any(|(t, _, c, w)| t == "gato" && *c == text && *w == FontWeight::Bold), "o trecho na cor e no peso do estilo: {:?}", canvas.texts);
}

// ---------------------------------------------------------------- 3. suggestions_open

#[test]
fn suggestions_open_tells_the_app_the_list_is_up_in_on_key_down() {
    let (mut ui, form) = setup();
    let memo = memo_in(&mut ui, form, "");
    let seen = Rc::new(RefCell::new(Vec::<bool>::new()));
    let s = seen.clone();
    // O app que envia com o Enter olha a lista antes.
    ui.on(memo, "on_key_down", move |ui, sender, args| {
        if matches!(args, EventArgs::Key(k) if k.key == Key::Enter) {
            s.borrow_mut().push(ui.get_prop(sender, "suggestions_open").unwrap() == PropValue::Bool(true));
        }
    });
    key(&mut ui, form, Key::Enter, plain());
    // A lista aberta no cursor (a palavra que ela completa começa ali).
    let m = ui.get_mut::<Memo>(memo).unwrap();
    let at = m.caret_index();
    m.show_suggestions(vec![Suggestion { label: "olá".into(), ..Default::default() }], at);
    key(&mut ui, form, Key::Enter, plain());
    assert_eq!(*seen.borrow(), [false, true]);
}

// ---------------------------------------------------------------- 4. o colar

#[test]
fn on_paste_asks_before_pasting_with_the_clipboard_kind() {
    let (mut ui, form) = setup();
    for field in ["Memo", "Edit"] {
        let id = ui.create(field, Some(form)).unwrap();
        if let Some(cb) = ui.control_mut(id) {
            cb.set_rect(10.0, 10.0, 300.0, 120.0);
        }
        ui.layout();
        ui.set_focus(id);
        let kinds = Rc::new(RefCell::new(Vec::<String>::new()));
        let k = kinds.clone();
        // Recusa a imagem (o app trata) e aceita o texto.
        ui.on(id, "on_paste", move |ui, _, args| {
            let kind = args.text().unwrap_or_default().to_string();
            if kind == "image" {
                ui.refuse("");
            }
            k.borrow_mut().push(kind);
        });
        clipboard::set(&mut ui, clipboard::ClipboardContent::image(Image::rgba(1, 1, vec![0, 0, 0, 255])).with_text("legenda"));
        key(&mut ui, form, Key::Char('v'), ctrl());
        assert_eq!(text_of(&ui, id), "", "{field}: recusado, nada entra");
        clipboard::set_text(&mut ui, "olá");
        key(&mut ui, form, Key::Char('v'), ctrl());
        assert_eq!(text_of(&ui, id), "olá", "{field}: aceito, cola");
        assert_eq!(*kinds.borrow(), ["image", "text"], "{field}: perguntou antes, com o tipo");
        ui.free(id);
    }
}

#[test]
fn shift_insert_ctrl_insert_and_shift_delete_paste_copy_and_cut() {
    let (mut ui, form) = setup();
    for field in ["Memo", "Edit"] {
        let id = ui.create(field, Some(form)).unwrap();
        if let Some(cb) = ui.control_mut(id) {
            cb.set_rect(10.0, 10.0, 300.0, 120.0);
        }
        ui.set_prop(id, "text", "abc").unwrap();
        ui.layout();
        ui.set_focus(id);
        ui.set_prop(id, "sel_start", 0).unwrap();
        ui.set_prop(id, "sel_length", 2).unwrap();
        key(&mut ui, form, Key::Insert, ctrl());
        assert_eq!(clipboard::text(&mut ui).as_deref(), Some("ab"), "{field}: Ctrl+Insert copia");
        key(&mut ui, form, Key::Delete, shift());
        assert_eq!(text_of(&ui, id), "c", "{field}: Shift+Delete recorta");
        key(&mut ui, form, Key::Insert, shift());
        key(&mut ui, form, Key::Insert, shift());
        assert_eq!(text_of(&ui, id), "ababc", "{field}: Shift+Insert cola no cursor");
        ui.free(id);
    }
}

#[test]
fn cut_copy_and_paste_are_methods_by_name() {
    let (mut ui, form) = setup();
    for field in ["Memo", "Edit"] {
        let id = ui.create(field, Some(form)).unwrap();
        ui.set_prop(id, "text", "um dois").unwrap();
        let asked = Rc::new(RefCell::new(0));
        let a = asked.clone();
        ui.on(id, "on_paste", move |ui, _, _| {
            *a.borrow_mut() += 1;
            ui.refuse("");
        });
        ui.set_prop(id, "sel_start", 3).unwrap();
        ui.set_prop(id, "sel_length", 4).unwrap();
        ui.invoke(id, "copy", &[]).unwrap();
        assert_eq!(clipboard::text(&mut ui).as_deref(), Some("dois"));
        ui.invoke(id, "cut", &[]).unwrap();
        assert_eq!(text_of(&ui, id), "um ");
        // O app que chama o `paste` já decidiu: o `on_paste` não pergunta.
        ui.invoke(id, "paste", &[]).unwrap();
        assert_eq!(text_of(&ui, id), "um dois", "{field}");
        assert_eq!(*asked.borrow(), 0);
        let names: Vec<&str> = ui.component(id).unwrap().methods().iter().map(|m| m.name).collect();
        for m in ["cut", "copy", "paste"] {
            assert!(names.contains(&m), "{field} lista {m}");
        }
        ui.free(id);
    }
}

// ---------------------------------------------------------------- 5. o BlockEditor

/// Um editor com "abc", o cartão "a" e "def" (o cursor no fim de "def").
fn block_editor(ui: &mut Ui, form: ComponentId) -> (ComponentId, ComponentId) {
    let editor = ui.add(BlockEditor::new(), form);
    if let Some(cb) = ui.control_mut(editor) {
        cb.set_rect(10.0, 10.0, 400.0, 300.0);
    }
    ui.layout();
    ui.invoke(editor, "insert_text", &[PropValue::from("abc")]).unwrap();
    let card = ui.add(Panel::default(), form);
    ui.invoke(editor, "insert_object", &[PropValue::from("a"), PropValue::Component(Some(card)), PropValue::Float(40.0)]).unwrap();
    ui.invoke(editor, "insert_text", &[PropValue::from("def")]).unwrap();
    ui.layout();
    (editor, card)
}

fn document(ui: &mut Ui, editor: ComponentId) -> Vec<(String, String)> {
    let PropValue::String(json) = ui.invoke(editor, "document", &[]).unwrap() else { panic!() };
    let parts: Vec<serde_json::Value> = serde_json::from_str(&json).unwrap();
    parts.iter().map(|p| (p["kind"].as_str().unwrap().to_string(), format!("{}{}", p["text"].as_str().unwrap(), p["key"].as_str().unwrap()))).collect()
}

fn doc(parts: &[(&str, &str)]) -> Vec<(String, String)> {
    parts.iter().map(|(k, t)| (k.to_string(), t.to_string())).collect()
}

fn memos(ui: &Ui, editor: ComponentId) -> Vec<ComponentId> {
    ui.children(editor).iter().copied().filter(|&c| ui.class_name(c) == Some("Memo")).collect()
}

#[test]
fn block_editor_keeps_objects_between_paragraphs_with_methods_by_name() {
    let (mut ui, form) = setup();
    let (editor, card) = block_editor(&mut ui, form);
    assert_eq!(document(&mut ui, editor), doc(&[("text", "abc"), ("object", "a"), ("text", "def")]));
    assert_eq!(ui.parent(card), Some(editor), "o cartão passa a ser filho do editor");
    assert_eq!(ui.control(card).unwrap().accessible_name(), "a", "o leitor de tela lê o cartão pela chave");
    // Um cartão no meio de um parágrafo divide o texto (sempre um bloco, sozinho na linha).
    let m = memos(&ui, editor)[1];
    ui.get_mut::<Memo>(m).unwrap().select(1, 1);
    ui.set_focus(m);
    let second = ui.add(Panel::default(), form);
    ui.invoke(editor, "insert_object", &[PropValue::from("b"), PropValue::Component(Some(second)), PropValue::Float(30.0)]).unwrap();
    assert_eq!(document(&mut ui, editor), doc(&[("text", "abc"), ("object", "a"), ("text", "d"), ("object", "b"), ("text", "ef")]));
    assert_eq!(ui.invoke(editor, "object_keys", &[]).unwrap(), PropValue::String("a;b".into()));
    assert!(ui.invoke(editor, "insert_object", &[PropValue::from("a"), PropValue::Component(Some(form)), PropValue::Float(10.0)]).is_err(), "chave repetida");
    assert_eq!(ui.invoke(editor, "remove_object", &[PropValue::from("a")]).unwrap(), PropValue::Bool(true));
    assert!(!ui.contains(card), "o componente sai");
    assert_eq!(document(&mut ui, editor), doc(&[("text", "abc\nd"), ("object", "b"), ("text", "ef")]));
    let names: Vec<&str> = ui.component(editor).unwrap().methods().iter().map(|m| m.name).collect();
    for m in ["insert_object", "remove_object", "object_keys", "document"] {
        assert!(names.contains(&m), "{m}");
    }
}

#[test]
fn block_editor_arrows_cross_segments_and_backspace_delete_remove_cards() {
    let (mut ui, form) = setup();
    let (editor, card) = block_editor(&mut ui, form);
    let removed = Rc::new(RefCell::new(Vec::<String>::new()));
    let r = removed.clone();
    ui.on(editor, "on_object_remove", move |_, _, args| r.borrow_mut().push(args.text().unwrap_or_default().to_string()));
    let [first, second] = memos(&ui, editor)[..] else { panic!() };
    // O cursor no começo de "def": a seta para a esquerda vai para o fim de "abc".
    ui.get_mut::<Memo>(second).unwrap().select(0, 0);
    ui.set_focus(second);
    key(&mut ui, form, Key::Left, plain());
    assert_eq!(ui.focused(form), Some(first));
    assert_eq!(ui.get::<Memo>(first).unwrap().selection(), (3, 3));
    key(&mut ui, form, Key::Right, plain());
    assert_eq!(ui.focused(form), Some(second), "e a da direita volta");
    // O Backspace no começo apaga o cartão de cima; os trechos se juntam.
    key(&mut ui, form, Key::Backspace, plain());
    assert_eq!(document(&mut ui, editor), doc(&[("text", "abc\ndef")]));
    assert_eq!(*removed.borrow(), ["a"]);
    assert!(!ui.control(card).unwrap().visible(), "escondido (o desfazer traz de volta)");
    // O desfazer vale para o conjunto: o cartão volta.
    key(&mut ui, form, Key::Char('z'), ctrl());
    assert_eq!(document(&mut ui, editor), doc(&[("text", "abc"), ("object", "a"), ("text", "def")]));
    assert!(ui.control(card).unwrap().visible());
    // O Delete no fim de "abc" apaga o de baixo.
    let first = memos(&ui, editor)[0];
    ui.get_mut::<Memo>(first).unwrap().select(3, 3);
    ui.set_focus(first);
    key(&mut ui, form, Key::Delete, plain());
    assert_eq!(document(&mut ui, editor), doc(&[("text", "abc\ndef")]));
    key(&mut ui, form, Key::Char('y'), ctrl());
    assert_eq!(document(&mut ui, editor), doc(&[("text", "abc\ndef")]), "nada a refazer");
}

#[test]
fn block_editor_undo_covers_typing_and_cards_together() {
    let (mut ui, form) = setup();
    let (editor, _) = block_editor(&mut ui, form);
    let second = memos(&ui, editor)[1];
    ui.set_focus(second);
    type_text(&mut ui, form, "!");
    assert_eq!(document(&mut ui, editor), doc(&[("text", "abc"), ("object", "a"), ("text", "def!")]));
    // Ctrl+Z no trecho desfaz o digitado, depois o "def", depois o cartão.
    key(&mut ui, form, Key::Char('z'), ctrl());
    assert_eq!(document(&mut ui, editor), doc(&[("text", "abc"), ("object", "a"), ("text", "def")]));
    key(&mut ui, form, Key::Char('z'), ctrl());
    assert_eq!(document(&mut ui, editor), doc(&[("text", "abc"), ("object", "a"), ("text", "")]));
    key(&mut ui, form, Key::Char('z'), ctrl());
    assert_eq!(document(&mut ui, editor), doc(&[("text", "abc")]));
    key(&mut ui, form, Key::Char('z'), ctrl().with_shift());
    assert_eq!(document(&mut ui, editor), doc(&[("text", "abc"), ("object", "a"), ("text", "")]), "Ctrl+Shift+Z refaz");
}

trait WithShift {
    fn with_shift(self) -> Self;
}

impl WithShift for Modifiers {
    fn with_shift(mut self) -> Self {
        self.shift = true;
        self
    }
}

#[test]
fn block_editor_selection_crosses_segments() {
    let (mut ui, form) = setup();
    let (editor, card) = block_editor(&mut ui, form);
    let [first, second] = memos(&ui, editor)[..] else { panic!() };
    ui.get_mut::<Memo>(first).unwrap().select(1, 3);
    ui.set_focus(first);
    // Shift+→ no fim de "abc" atravessa o cartão e entra em "def".
    key(&mut ui, form, Key::Right, shift());
    key(&mut ui, form, Key::Right, shift());
    key(&mut ui, form, Key::Right, shift());
    assert_eq!(ui.focused(form), Some(second));
    assert_eq!(ui.get::<Memo>(first).unwrap().selection(), (1, 3), "o de cima mostra a parte dele");
    assert_eq!(ui.get::<Memo>(second).unwrap().selection(), (0, 2));
    // O cartão no meio aparece marcado.
    let card_rect = ui.absolute_rect(card).unwrap();
    let selection = ui.theme().color("selection").with_opacity(0.45);
    assert!(paint(&mut ui, form).fills.iter().any(|(r, c)| *c == selection && (r.y - card_rect.y).abs() < 1.0), "o cartão selecionado");
    // Copiar leva só o texto.
    key(&mut ui, form, Key::Char('c'), ctrl());
    assert_eq!(clipboard::text(&mut ui).as_deref(), Some("bc\nde"));
    // Apagar tira o pedaço dos dois trechos e o cartão do meio.
    key(&mut ui, form, Key::Backspace, plain());
    assert_eq!(document(&mut ui, editor), doc(&[("text", "af")]));
    // Ctrl+A seleciona tudo, e o digitado troca a seleção.
    key(&mut ui, form, Key::Char('z'), ctrl());
    key(&mut ui, form, Key::Char('a'), ctrl());
    type_text(&mut ui, form, "x");
    assert_eq!(document(&mut ui, editor), doc(&[("text", "x")]));
}

#[test]
fn block_editor_moves_a_dragged_card_between_paragraphs() {
    let (mut ui, form) = setup();
    let editor = ui.add(BlockEditor::new(), form);
    if let Some(cb) = ui.control_mut(editor) {
        cb.set_rect(10.0, 10.0, 400.0, 360.0);
    }
    ui.layout();
    ui.invoke(editor, "insert_text", &[PropValue::from("um\ndois\ntrês")]).unwrap();
    let card = ui.add(Panel::default(), form);
    let first = memos(&ui, editor)[0];
    ui.get_mut::<Memo>(first).unwrap().select(0, 0);
    ui.set_focus(first);
    ui.invoke(editor, "insert_object", &[PropValue::from("c"), PropValue::Component(Some(card)), PropValue::Float(40.0)]).unwrap();
    ui.layout();
    assert_eq!(document(&mut ui, editor), doc(&[("text", ""), ("object", "c"), ("text", "um\ndois\ntrês")]));
    // Arrasta o cartão para a linha de "três".
    let from = ui.absolute_rect(card).unwrap();
    let text = ui.absolute_rect(memos(&ui, editor)[1]).unwrap();
    let line = text.height / 3.0;
    let start = PointF::new(from.x + 20.0, from.y + 10.0);
    let end = PointF::new(text.x + 5.0, text.y + line * 2.0 + 2.0);
    let at = |p: PointF| PointerEvent { position: p, ..Default::default() };
    ui.pointer_down(form, at(start));
    ui.pointer_move(form, at(PointF::new(start.x, start.y + 20.0)));
    ui.pointer_move(form, at(end));
    assert!(!paint(&mut ui, form).lines.is_empty(), "a linha de onde o cartão cai");
    ui.pointer_up(form, at(end));
    ui.process_events();
    assert_eq!(document(&mut ui, editor), doc(&[("text", "um\ndois"), ("object", "c"), ("text", "três")]));
    // E o desfazer devolve.
    let m = memos(&ui, editor)[0];
    ui.set_focus(m);
    key(&mut ui, form, Key::Char('z'), ctrl());
    assert_eq!(document(&mut ui, editor), doc(&[("text", ""), ("object", "c"), ("text", "um\ndois\ntrês")]));
}
