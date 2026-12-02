//! Defeitos dos controles da base: o alinhamento do `Label` com marcas, o Colar do menu de texto
//! pelo caminho do teclado, o desfazer do `insert_text`, o cursor declarado, os títulos do
//! `EmojiPicker`, o foco que volta do menu, a borda por lado do `Button` e o título longo do
//! `EmptyState`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use aylis_controls::*;
use aylis_core::platform::ClipboardService;
use aylis_core::*;

/// Guarda o texto, os retângulos e os traços desenhados (no form, com o deslocamento).
#[derive(Default)]
struct Record {
    texts: Vec<(String, RectF)>,
    fills: Vec<(RectF, Color)>,
    strokes: Vec<RectF>,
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
    fn stroke_rect(&mut self, rect: RectF, _: f32, _: &Stroke) {
        self.strokes.push(rect.offset(self.at.x, self.at.y));
    }
    fn fill_ellipse(&mut self, _: RectF, _: &Brush) {}
    fn stroke_ellipse(&mut self, _: RectF, _: &Stroke) {}
    fn draw_line(&mut self, _: PointF, _: PointF, _: &Stroke) {}
    fn draw_text(&mut self, text: &str, rect: RectF, _: &TextStyle) {
        self.texts.push((text.to_string(), rect.offset(self.at.x, self.at.y)));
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

fn mouse(x: f32, y: f32) -> PointerEvent {
    PointerEvent { position: PointF::new(x, y), ..Default::default() }
}

// ---------------------------------------------------------------- 1. Label com marcas

/// O x de onde começa a primeira palavra e onde termina a última, de um `Label` de 300 em
/// (10, 10) com o `h_align` dado.
fn label_words(props: &[(&str, PropValue)], align: &str) -> (f32, f32) {
    let (mut ui, form) = setup();
    let label = ui.add(Label::new(""), form);
    ui.control_mut(label).unwrap().set_rect(10.0, 10.0, 300.0, 60.0);
    for (name, value) in props {
        ui.set_prop(label, name, value.clone()).unwrap();
    }
    ui.set_prop(label, "h_align", align).unwrap();
    let canvas = paint(&mut ui, form);
    let words: Vec<RectF> = canvas.texts.iter().filter(|(t, _)| !t.trim().is_empty()).map(|(_, r)| *r).collect();
    assert!(!words.is_empty(), "o texto foi desenhado");
    let first = words.iter().map(|r| r.x).fold(f32::MAX, f32::min);
    let last = words.iter().map(|r| r.right() - 2.0).fold(f32::MIN, f32::max);
    (first, last)
}

#[test]
fn markup_label_follows_h_align() {
    let props = [("markup", PropValue::Bool(true)), ("text", PropValue::from("<b>oi</b> mundo"))];
    let (lead, lead_end) = label_words(&props, "leading");
    let (center, center_end) = label_words(&props, "center");
    let (trail, trail_end) = label_words(&props, "trailing");
    assert!(lead < 15.0, "no começo: {lead}");
    let width = lead_end - lead;
    assert!((center - (10.0 + (300.0 - width) / 2.0)).abs() < 2.0, "no centro: {center} (largura {width})");
    assert!((center_end - center - width).abs() < 0.5);
    assert!((trail_end - 310.0).abs() < 2.0, "no fim: {trail}..{trail_end}");
}

#[test]
fn spaced_wrapped_label_follows_h_align() {
    let props = [("wrap", PropValue::Bool(true)), ("letter_spacing", PropValue::Float(2.0)), ("text", PropValue::from("oi"))];
    let (lead, _) = label_words(&props, "leading");
    let (center, _) = label_words(&props, "center");
    let (_, trail_end) = label_words(&props, "trailing");
    assert!(lead < 15.0, "no começo: {lead}");
    assert!(center > 120.0 && center < 170.0, "no centro: {center}");
    assert!(trail_end > 290.0, "no fim: {trail_end}");
}

// ---------------------------------------------------------------- 3. menu de texto e desfazer

#[derive(Clone, Default)]
struct FakeClipboard(Rc<RefCell<String>>);

impl ClipboardService for FakeClipboard {
    fn get_text(&mut self) -> Option<String> {
        Some(self.0.borrow().clone())
    }
    fn set_text(&mut self, text: &str) {
        *self.0.borrow_mut() = text.to_string();
    }
}

fn overlay(ui: &Ui, form: ComponentId) -> Option<ComponentId> {
    ui.children(form).iter().copied().find(|&c| ui.class_name(c) == Some("MenuOverlay"))
}

/// Abre o menu de texto do campo com o botão direito e escolhe `label` pelo teclado.
fn choose_from_text_menu(ui: &mut Ui, form: ComponentId, field: ComponentId, label: &str) {
    let r = ui.absolute_rect(field).unwrap();
    let at = mouse(r.x + 20.0, r.y + 16.0);
    ui.pointer_down(form, PointerEvent { button: PointerButton::Secondary, ..at });
    ui.pointer_up(form, PointerEvent { button: PointerButton::Secondary, ..at });
    assert!(overlay(ui, form).is_some(), "o menu abriu");
    let menu = ui.children(field).iter().copied().find(|&c| ui.class_name(c) == Some("PopupMenu")).unwrap();
    let on: Vec<String> = ui
        .children(menu)
        .iter()
        .filter(|&&c| ui.get_prop(c, "enabled").unwrap() == PropValue::Bool(true))
        .map(|&c| ui.get::<MenuItem>(c).unwrap().text.clone())
        .collect();
    let downs = on.iter().position(|t| t == label).unwrap() + 1;
    for _ in 0..downs {
        ui.key_down(form, KeyEvent { key: Key::Down, ..Default::default() });
    }
    ui.key_down(form, KeyEvent { key: Key::Enter, ..Default::default() });
    ui.process_events();
}

#[test]
fn paste_from_the_text_menu_goes_through_on_key_down() {
    for class in ["Edit", "Memo"] {
        let (mut ui, form) = setup();
        let clipboard = FakeClipboard::default();
        *clipboard.0.borrow_mut() = "colado".into();
        ui.services_mut().clipboard = Some(Box::new(clipboard.clone()));
        let field = ui.create(class, Some(form)).unwrap();
        ui.control_mut(field).unwrap().set_rect(10.0, 10.0, 300.0, 60.0);
        ui.layout();
        let keys = Rc::new(RefCell::new(Vec::new()));
        let k = keys.clone();
        // O app trata o Ctrl+V do campo (e recusa a tecla): o menu passa pelo mesmo handler.
        ui.on(field, "on_key_down", move |ui, _, args| {
            if let EventArgs::Key(e) = args {
                k.borrow_mut().push((e.key, e.modifiers.ctrl));
                if e.key == Key::Char('v') && e.modifiers.ctrl {
                    ui.suppress_key();
                }
            }
        });
        ui.set_focus(field);
        choose_from_text_menu(&mut ui, form, field, "Colar");
        assert_eq!(*keys.borrow(), [(Key::Char('v'), true)], "{class}: o Ctrl+V do menu chega ao on_key_down");
        assert_eq!(ui.get_prop(field, "text").unwrap(), PropValue::from(""), "{class}: o app recusou a colagem");
    }
}

#[test]
fn memo_insert_text_can_be_undone() {
    let mut memo = Memo::default();
    memo.insert_text("abc");
    memo.insert_text("def");
    assert_eq!(memo.text.to_string(), "abcdef");
    assert!(memo.undo(), "o insert_text entra no desfazer");
    assert_eq!(memo.text.to_string(), "abc");
    assert!(memo.undo());
    assert_eq!(memo.text.to_string(), "");
    assert!(memo.redo());
    assert_eq!(memo.text.to_string(), "abc");
}

// ---------------------------------------------------------------- 4. cursor declarado

#[test]
fn memo_keeps_the_declared_cursor_after_the_scroll_bar() {
    let (mut ui, form) = setup();
    let text: Vec<String> = (0..200).map(|i| format!("linha {i}")).collect();
    let memo = ui.add(Memo::new(&text.join("\n")), form);
    ui.control_mut(memo).unwrap().set_rect(10.0, 10.0, 300.0, 120.0);
    ui.set_prop(memo, "cursor", "crosshair").unwrap();
    paint(&mut ui, form);
    // Da direita para a esquerda até achar a barra (o cursor vira a seta).
    let mut over_bar = false;
    for dx in 0..20 {
        ui.pointer_move(form, mouse(309.0 - dx as f32, 70.0));
        if ui.control(memo).unwrap().cursor() == CursorShape::Default {
            over_bar = true;
            break;
        }
    }
    assert!(over_bar, "a seta sobre a barra");
    ui.pointer_move(form, mouse(100.0, 70.0));
    assert_eq!(ui.control(memo).unwrap().cursor(), CursorShape::Crosshair, "fora da barra, o do form");
}

#[test]
fn rich_editor_keeps_the_declared_cursor_in_the_text() {
    let (mut ui, form) = setup();
    let editor = ui.create("RichEditor", Some(form)).unwrap();
    ui.control_mut(editor).unwrap().set_rect(10.0, 10.0, 500.0, 300.0);
    ui.set_prop(editor, "cursor", "crosshair").unwrap();
    paint(&mut ui, form);
    ui.pointer_move(form, mouse(200.0, 250.0));
    assert_eq!(ui.control(editor).unwrap().cursor(), CursorShape::Crosshair, "no texto, o do form");
}

#[test]
fn list_header_keeps_the_declared_cursor_off_the_divider() {
    let (mut ui, form) = setup();
    let header = ui.create("ListHeader", Some(form)).unwrap();
    ui.control_mut(header).unwrap().set_rect(10.0, 10.0, 400.0, 32.0);
    ui.set_prop(header, "cursor", "pointer").unwrap();
    paint(&mut ui, form);
    ui.pointer_move(form, mouse(200.0, 20.0));
    assert_eq!(ui.control(header).unwrap().cursor(), CursorShape::Pointer, "fora da divisa, o do form");
}

// ---------------------------------------------------------------- 5. EmojiPicker

#[test]
fn emoji_picker_titles_use_the_app_dictionary() {
    let words: HashMap<String, String> = [("Recentes", "Recent"), ("Resultados", "Results")].into_iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    aylis_core::i18n::set_dictionary(words);
    let mut picker = EmojiPicker::default();
    let titles: Vec<String> = picker.sections().into_iter().map(|(t, _)| t).collect();
    picker.filter = "sorriso".into();
    let found: Vec<String> = picker.sections().into_iter().map(|(t, _)| t).collect();
    aylis_core::i18n::set_dictionary(HashMap::new());
    assert_eq!(titles[0], "Recent");
    assert_eq!(found, ["Results"]);
}

// ---------------------------------------------------------------- 6. foco do menu

fn popup_menu(ui: &mut Ui, form: ComponentId, owner: ComponentId) -> ComponentId {
    let menu = ui.add(PopupMenu::default(), owner);
    ui.add(MenuItem::new("Um"), menu);
    ui.add(MenuItem::new("Dois"), menu);
    let _ = form;
    menu
}

#[test]
fn a_closed_menu_gives_the_focus_back() {
    let (mut ui, form) = setup();
    let edit = ui.add(Edit::new("abc"), form);
    ui.control_mut(edit).unwrap().set_rect(10.0, 10.0, 200.0, 30.0);
    ui.layout();
    ui.set_focus(edit);
    let menu = popup_menu(&mut ui, form, form);
    // Fechado pelo Esc.
    PopupMenu::popup(&mut ui, menu, PointF::new(100.0, 100.0));
    assert_ne!(ui.focused(form), Some(edit), "o menu aberto tem o foco");
    ui.key_down(form, KeyEvent { key: Key::Escape, ..Default::default() });
    ui.process_events();
    assert!(overlay(&ui, form).is_none());
    assert_eq!(ui.focused(form), Some(edit), "o Esc devolve o foco");
    // Fechado pela escolha.
    PopupMenu::popup(&mut ui, menu, PointF::new(100.0, 100.0));
    ui.key_down(form, KeyEvent { key: Key::Down, ..Default::default() });
    ui.key_down(form, KeyEvent { key: Key::Enter, ..Default::default() });
    ui.process_events();
    assert!(overlay(&ui, form).is_none());
    assert_eq!(ui.focused(form), Some(edit), "a escolha devolve o foco");
    // Fechado pelo `close()`.
    PopupMenu::popup(&mut ui, menu, PointF::new(100.0, 100.0));
    ui.invoke(menu, "close", &[]).unwrap();
    ui.process_posted();
    ui.process_events();
    assert!(overlay(&ui, form).is_none());
    assert_eq!(ui.focused(form), Some(edit), "o close() devolve o foco");
    // Quem tinha o foco sumiu: ninguém o recebe.
    PopupMenu::popup(&mut ui, menu, PointF::new(100.0, 100.0));
    ui.free(edit);
    ui.key_down(form, KeyEvent { key: Key::Escape, ..Default::default() });
    ui.process_events();
    assert!(overlay(&ui, form).is_none());
    assert_eq!(ui.focused(form), None);
}

#[test]
fn an_open_menu_closes_when_the_window_is_resized() {
    let (mut ui, form) = setup();
    let menu = popup_menu(&mut ui, form, form);
    PopupMenu::popup(&mut ui, menu, PointF::new(100.0, 100.0));
    ui.layout();
    assert!(overlay(&ui, form).is_some(), "o layout de sempre não fecha");
    ui.control_mut(form).unwrap().set_rect(0.0, 0.0, 800.0, 500.0);
    ui.layout();
    ui.process_events();
    assert!(overlay(&ui, form).is_none(), "a janela mudou de tamanho: o menu fechou");
}

// ---------------------------------------------------------------- 7. Button com borda por lado

#[test]
fn button_draws_the_style_border_sides() {
    let (mut ui, form) = setup();
    {
        let style = ui.theme_mut().styles.entry("Button".into()).or_default();
        style.base.border_sides = Some(Bounds { left: 0.0, top: 0.0, right: 0.0, bottom: 3.0 });
        style.base.border_width = Some(1.0);
        style.base.border_color = Some(ColorRef::Value(Color::rgb(0x12, 0x34, 0x56)));
    }
    let button = ui.add(Button::new("OK"), form);
    ui.control_mut(button).unwrap().set_rect(20.0, 20.0, 120.0, 40.0);
    let canvas = paint(&mut ui, form);
    let full = RectF::new(20.0, 20.0, 120.0, 40.0);
    assert!(!canvas.strokes.iter().any(|r| (r.x - full.x).abs() < 0.6 && (r.width - full.width).abs() < 1.1), "sem a borda inteira: {:?}", canvas.strokes);
    let bottom = canvas.fills.iter().find(|(r, c)| *c == Color::rgb(0x12, 0x34, 0x56) && (r.height - 3.0).abs() < 0.01);
    let (line, _) = bottom.expect("a linha de baixo, na cor da borda");
    assert!((line.bottom() - full.bottom()).abs() < 0.01 && (line.width - full.width).abs() < 0.01, "{line:?}");
}

// ---------------------------------------------------------------- 8. EmptyState

#[test]
fn empty_state_wraps_a_long_title_and_moves_the_rest_down() {
    let (mut ui, form) = setup();
    let empty = ui.create("EmptyState", Some(form)).unwrap();
    ui.control_mut(empty).unwrap().set_rect(0.0, 0.0, 200.0, 400.0);
    let title = "Nenhum cliente encontrado com os filtros escolhidos";
    ui.set_prop(empty, "title", title).unwrap();
    ui.set_prop(empty, "text", "Tente outra busca").unwrap();
    ui.set_prop(empty, "action", "Limpar").unwrap();
    let canvas = paint(&mut ui, form);
    let rect_of = |t: &str| canvas.texts.iter().find(|(x, _)| x == t).map(|(_, r)| *r).unwrap_or_else(|| panic!("{t} desenhado"));
    let (t, body, action) = (rect_of(title), rect_of("Tente outra busca"), rect_of("Limpar"));
    assert!(t.height > 40.0, "o título quebra em linhas: {t:?}");
    assert!(body.y >= t.bottom(), "o texto embaixo do título: {t:?} {body:?}");
    assert!(action.y >= body.bottom(), "o botão embaixo do texto: {body:?} {action:?}");
}

/// O botão da caixa com o texto `caption`.
fn dialog_button(ui: &Ui, dialog: ComponentId, caption: &str) -> ComponentId {
    let mut stack = vec![dialog];
    while let Some(id) = stack.pop() {
        if ui.class_name(id) == Some("Button") && ui.get_prop(id, "text").ok() == Some(PropValue::String(caption.into())) {
            return id;
        }
        stack.extend(ui.children(id).iter().copied());
    }
    panic!("sem o botão {caption}")
}

#[test]
fn a_dangerous_confirm_starts_on_cancel_and_a_plain_one_on_ok() {
    let (mut ui, _) = setup();
    let answer = Rc::new(RefCell::new(None));
    let a = answer.clone();
    let dialog = confirm(&mut ui, "Excluir", "Excluir o perfil?", "Excluir", true, move |_, ok| *a.borrow_mut() = Some(ok));
    let cancel = dialog_button(&ui, dialog, "Cancelar");
    assert_eq!(ui.focused(dialog), Some(cancel), "com danger, o foco começa no Cancelar");
    // O Enter sem pensar não exclui.
    let enter = KeyEvent { key: Key::Enter, ..Default::default() };
    ui.key_down(dialog, enter);
    ui.key_up(dialog, enter);
    ui.process_events();
    assert_eq!(*answer.borrow(), Some(false), "o Enter fica no Cancelar");

    let plain = confirm(&mut ui, "Salvar", "Salvar o perfil?", "Salvar", false, |_, _| {});
    let ok = dialog_button(&ui, plain, "Salvar");
    assert_eq!(ui.focused(plain), Some(ok), "sem danger, o foco continua no OK");
    ui.set_modal_result(plain, ModalResult::Cancel);
}
