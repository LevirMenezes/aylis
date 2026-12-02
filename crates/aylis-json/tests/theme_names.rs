//! Nomes no tema em JSON: a cor da sombra pelo nome (como as outras cores do tema), gravada de
//! volta como foi escrita, e o peso da fonte com o nome do form (`semibold`) ou do tema
//! (`semi_bold`), sem diferença de maiúsculas.

use aylis_core::palette::PaletteColor;
use aylis_core::{Color, FontWeight};

#[test]
fn the_shadow_color_accepts_a_name_and_keeps_it_when_saved() {
    let json = r##"{
        "name": "Marca",
        "colors": { "sombra": "#102030" },
        "shadows": {
            "card": { "color": "sombra/40", "blur": 10, "offset": [0, 3] },
            "hex": { "color": "#00000033", "blur": 4, "offset": [0, 1] }
        }
    }"##;
    let theme = aylis_json::load_theme(json).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(theme.shadows["card"].color, Color::from_hex("#102030").unwrap().with_opacity(0.4));
    assert_eq!(theme.shadows["hex"].color, Color::from_hex("#00000033").unwrap());
    let saved = aylis_json::save_theme(&theme);
    assert!(saved.contains("\"sombra/40\""), "o nome se perdeu ao gravar:\n{saved}");
    assert!(saved.contains("\"#00000033\""), "{saved}");
    let again = aylis_json::load_theme(&saved).unwrap();
    assert_eq!(again, theme, "ida e volta sem perder nada");
}

#[test]
fn the_shadow_color_name_resolves_by_the_palette_and_the_mode() {
    // A sombra cita uma cor que só a paleta do projeto tem.
    let json = r##"{
        "name": "Marca Escura",
        "base": "Aylis Dark",
        "shadows": { "card": { "color": "sombra", "blur": 10, "offset": [0, 3] } }
    }"##;
    let mut theme = aylis_json::load_theme(json).unwrap_or_else(|e| panic!("{e}"));
    assert!(theme.dark);
    theme.apply_palette(&vec![("sombra".to_string(), PaletteColor::by_mode("#FF0000", "#00FF00"))]);
    assert_eq!(theme.shadows["card"].color, Color::from_hex("#FF0000").unwrap());
    assert!(aylis_json::save_theme(&theme).contains("\"color\": \"sombra\""));
    // Um nome do próprio tema escuro.
    let json = r##"{ "base": "Aylis Dark", "shadows": { "card": { "color": "text/20", "blur": 4 } } }"##;
    let theme = aylis_json::load_theme(json).unwrap();
    assert_eq!(theme.shadows["card"].color, theme.color("text").with_opacity(0.2));
}

#[test]
fn the_font_weight_accepts_the_form_name_and_any_case() {
    for name in ["semi_bold", "semibold", "SemiBold", "Semi_Bold", "SEMIBOLD"] {
        let json = format!(
            r#"{{ "fonts": {{ "title": {{ "size": 20, "weight": "{name}" }} }}, "styles": {{ "Label.x": {{ "font_weight": "{name}" }} }} }}"#
        );
        let theme = aylis_json::load_theme(&json).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(theme.fonts["title"].weight, FontWeight::SemiBold, "{name}");
        assert_eq!(theme.styles["Label.x"].base.font_weight, Some(FontWeight::SemiBold), "{name}");
        // O que se grava continua o mesmo.
        let saved = aylis_json::save_theme(&theme);
        assert!(saved.contains("\"semi_bold\"") && !saved.contains("\"semibold\""), "{saved}");
    }
    let bold = aylis_json::load_theme(r#"{ "fonts": { "t": { "weight": "Bold" } } }"#).unwrap();
    assert_eq!(bold.fonts["t"].weight, FontWeight::Bold);
    assert!(aylis_json::load_theme(r#"{ "fonts": { "t": { "weight": "gordo" } } }"#).is_err());
}
