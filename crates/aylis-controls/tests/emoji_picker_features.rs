//! EmojiPicker: os grupos escondidos (`hidden_groups`), a busca pelo começo das palavras com
//! limite (`max_results`), o emoji que a fonte não desenha (`hide_unsupported`, pelo
//! `TextService::has_glyphs`), os ícones da barra (`group_icons`) e o texto de nada achado
//! (`empty_text`).

use std::cell::Cell;
use std::rc::Rc;

use aylis_controls::*;
use aylis_core::*;

/// Guarda os textos desenhados.
#[derive(Default)]
struct Record {
    texts: Vec<String>,
}

impl Canvas for Record {
    fn save(&mut self) {}
    fn restore(&mut self) {}
    fn translate(&mut self, _: f32, _: f32) {}
    fn scale(&mut self, _: f32, _: f32) {}
    fn rotate(&mut self, _: f32) {}
    fn clip_rect(&mut self, _: RectF) {}
    fn save_layer(&mut self, _: f32) {}
    fn fill_rect(&mut self, _: RectF, _: f32, _: &Brush) {}
    fn stroke_rect(&mut self, _: RectF, _: f32, _: &Stroke) {}
    fn fill_ellipse(&mut self, _: RectF, _: &Brush) {}
    fn stroke_ellipse(&mut self, _: RectF, _: &Stroke) {}
    fn draw_line(&mut self, _: PointF, _: PointF, _: &Stroke) {}
    fn draw_text(&mut self, text: &str, _: RectF, _: &TextStyle) {
        self.texts.push(text.to_string());
    }
    fn measure_text(&mut self, text: &str, style: &TextStyle) -> SizeF {
        SizeF::new(text.chars().count() as f32 * style.font.size * 0.55, style.font.size * 1.3)
    }
}

/// Fontes de mentira: não desenham os emojis de `missing`; `unknown` responde "não sei".
struct Fonts {
    missing: Vec<&'static str>,
    unknown: bool,
    calls: Rc<Cell<usize>>,
}

impl TextService for Fonts {
    fn measure(&self, text: &str, style: &TextStyle, _: Option<f32>) -> SizeF {
        SizeF::new(text.chars().count() as f32 * style.font.size * 0.55, style.font.size * 1.3)
    }
    fn has_glyphs(&self, text: &str, _: &TextStyle) -> Option<bool> {
        self.calls.set(self.calls.get() + 1);
        if self.unknown { None } else { Some(!self.missing.contains(&text)) }
    }
}

fn picker() -> (Ui, ComponentId, ComponentId) {
    let mut ui = Ui::new();
    let form = ui.add_root(Form::new("e", 400.0, 400.0));
    let picker = ui.add(EmojiPicker::default(), form);
    ui.control_mut(picker).unwrap().set_align(Align::Client);
    ui.update_layout();
    (ui, form, picker)
}

fn paint(ui: &mut Ui, form: ComponentId) -> Vec<String> {
    let mut canvas = Record::default();
    ui.paint(form, &mut canvas);
    canvas.texts
}

fn titles(ui: &Ui, picker: ComponentId) -> Vec<String> {
    ui.get::<EmojiPicker>(picker).unwrap().sections().into_iter().map(|(t, _)| t).collect()
}

fn found(ui: &mut Ui, picker: ComponentId, query: &str) -> Vec<&'static str> {
    ui.set_prop(picker, "filter", query).unwrap();
    ui.get::<EmojiPicker>(picker).unwrap().sections().remove(0).1
}

#[test]
fn hidden_groups_leave_the_sections_the_bar_and_the_search() {
    let (mut ui, form, picker) = picker();
    let info = ui.prop_info(picker, "hidden_groups").unwrap();
    assert_eq!(info.kind, PropKind::Set(&EmojiGroups::NAMES));
    assert_eq!(ui.get_prop(picker, "hidden_groups").unwrap(), PropValue::Set(vec![]), "nasce sem nenhum escondido");
    assert_eq!(titles(&ui, picker).len(), 10);
    let bar_before = paint(&mut ui, form).iter().filter(|t| *t == "🏁" || *t == "🕘").count();
    assert_eq!(bar_before, 2);

    // Pelo nome, como no JSON e no protocolo.
    ui.set_prop(picker, "hidden_groups", PropValue::Set(vec!["flags".into(), "recent".into()])).unwrap();
    assert_eq!(ui.get::<EmojiPicker>(picker).unwrap().hidden_groups, EmojiGroups::FLAGS | EmojiGroups::RECENT);
    assert_eq!(ui.get_prop(picker, "hidden_groups").unwrap(), PropValue::Set(vec!["recent".into(), "flags".into()]));
    let t = titles(&ui, picker);
    assert_eq!(t.len(), 8);
    assert!(!t.iter().any(|t| t == "Bandeiras" || t == "Recentes"), "{t:?}");
    let drawn = paint(&mut ui, form);
    assert!(!drawn.iter().any(|t| t == "🏁" || t == "🕘"), "sem o ícone na barra");
    assert!(drawn.iter().any(|t| t == "😀"));
    assert!(found(&mut ui, picker, "brasil").is_empty(), "sem a bandeira na busca");

    // Texto separado por vírgulas; nome errado é recusado.
    ui.set_prop(picker, "hidden_groups", "people, food").unwrap();
    assert_eq!(ui.get::<EmojiPicker>(picker).unwrap().hidden_groups, EmojiGroups::PEOPLE | EmojiGroups::FOOD);
    assert_eq!(found(&mut ui, picker, "brasil"), vec!["🇧🇷"]);
    assert!(found(&mut ui, picker, "pizza").is_empty());
    assert!(ui.set_prop(picker, "hidden_groups", "pessoas").is_err());
    // O emoji de um grupo escondido sai dos recentes também.
    ui.set_prop(picker, "filter", "").unwrap();
    ui.set_prop(picker, "recent", "🍕 😀").unwrap();
    assert_eq!(ui.get::<EmojiPicker>(picker).unwrap().sections()[0].1, vec!["😀"]);
}

#[test]
fn the_search_matches_the_start_of_the_words_up_to_the_limit() {
    let (mut ui, _, picker) = picker();
    assert!(found(&mut ui, picker, "cora").contains(&"❤️"), "o começo de \"coração\"");
    assert!(!found(&mut ui, picker, "oracao").contains(&"❤️"), "o meio de \"coração\" não acha");
    assert_eq!(found(&mut ui, picker, "pizza"), vec!["🍕"]);
    assert_eq!(found(&mut ui, picker, "rosto tremendo"), vec!["🫨"], "cada termo começa uma palavra");
    assert_eq!(found(&mut ui, picker, "😀"), vec!["😀"], "o próprio emoji colado");

    // O limite: o padrão, um menor e 0 (todos).
    assert_eq!(ui.get_prop(picker, "max_results").unwrap(), PropValue::Int(EMOJI_MAX_RESULTS));
    assert_eq!(found(&mut ui, picker, "b").len(), EMOJI_MAX_RESULTS as usize);
    ui.set_prop(picker, "max_results", 5).unwrap();
    assert_eq!(found(&mut ui, picker, "b").len(), 5);
    ui.set_prop(picker, "max_results", 0).unwrap();
    assert!(found(&mut ui, picker, "b").len() > EMOJI_MAX_RESULTS as usize);
}

#[test]
fn emojis_the_font_cannot_draw_are_hidden_once_checked() {
    let (mut ui, form, picker) = picker();
    let calls = Rc::new(Cell::new(0));
    ui.services_mut().text = Some(Box::new(Fonts { missing: vec!["🫨", "🍕"], unknown: false, calls: calls.clone() }));
    // Antes da pintura, ninguém consultou: mostra.
    assert_eq!(found(&mut ui, picker, "pizza"), vec!["🍕"]);
    ui.set_prop(picker, "filter", "").unwrap();
    paint(&mut ui, form);
    assert_eq!(calls.get(), emoji_list().len(), "uma consulta por emoji");
    paint(&mut ui, form);
    assert_eq!(calls.get(), emoji_list().len(), "guardado: a segunda pintura não consulta");
    assert!(found(&mut ui, picker, "pizza").is_empty());
    assert!(found(&mut ui, picker, "rosto tremendo").is_empty());
    ui.set_prop(picker, "filter", "").unwrap();
    assert!(!ui.get::<EmojiPicker>(picker).unwrap().sections().iter().any(|(_, items)| items.contains(&"🫨")));

    // Desligado, mostra tudo.
    ui.set_prop(picker, "hide_unsupported", false).unwrap();
    assert_eq!(found(&mut ui, picker, "pizza"), vec!["🍕"]);

    // O serviço que não sabe dizer (o navegador): mostra.
    let (mut ui, form, picker) = self::picker();
    ui.services_mut().text = Some(Box::new(Fonts { missing: vec!["🍕"], unknown: true, calls: Rc::default() }));
    paint(&mut ui, form);
    assert_eq!(found(&mut ui, picker, "pizza"), vec!["🍕"]);
}

/// O renderizador de verdade: o Skia (e o Direct2D no Windows) acha o emoji comum e não acha um
/// caractere sem fonte nenhuma.
#[test]
fn the_renderers_answer_whether_the_font_has_the_glyphs() {
    let style = TextStyle { font: FontSpec { size: 28.0, ..Default::default() }, ..Default::default() };
    let missing = "\u{2FFFD}";
    let skia = aylis_skia::SkiaRenderer::new().text_service();
    assert_eq!(skia.has_glyphs(missing, &style), Some(false));
    #[cfg(windows)]
    {
        assert_eq!(skia.has_glyphs("😀", &style), Some(true));
        let d2d = aylis_d2d::D2dRenderer::new().expect("Direct2D").text_service();
        assert_eq!(d2d.has_glyphs("😀", &style), Some(true));
        assert_eq!(d2d.has_glyphs("❤️", &style), Some(true));
        assert_eq!(d2d.has_glyphs(missing, &style), Some(false));
        // Guardado: a mesma resposta de novo.
        assert_eq!(d2d.has_glyphs(missing, &style), Some(false));
    }
}

#[test]
fn group_icons_and_empty_text_come_from_properties() {
    let (mut ui, form, picker) = picker();
    // O padrão: os emojis de sempre e o texto traduzido de hoje.
    let drawn = paint(&mut ui, form);
    assert!(drawn.iter().any(|t| t == "🕘") && drawn.iter().any(|t| t == "🐻"));
    ui.set_prop(picker, "filter", "zzzqqq").unwrap();
    assert!(paint(&mut ui, form).iter().any(|t| t == "Nenhum resultado"));
    ui.set_prop(picker, "empty_text", "Nada por aqui").unwrap();
    let drawn = paint(&mut ui, form);
    assert!(drawn.iter().any(|t| t == "Nada por aqui") && !drawn.iter().any(|t| t == "Nenhum resultado"));

    // Ícone do Aylis pelo nome (desenhado como ícone, não como texto), um texto qualquer e,
    // vazio, o de sempre.
    ui.set_prop(picker, "filter", "").unwrap();
    ui.set_prop(picker, "group_icons", "clock;★;;").unwrap();
    assert_eq!(ui.prop_info(picker, "group_icons").unwrap().kind, PropKind::List);
    let drawn = paint(&mut ui, form);
    assert!(!drawn.iter().any(|t| t == "clock" || t == "🕘"), "o ícone \"clock\" no lugar do 🕘");
    assert!(drawn.iter().any(|t| t == "★"));
    assert!(drawn.iter().any(|t| t == "🧑") && drawn.iter().any(|t| t == "🐻"), "os não dados seguem os de sempre");
}
