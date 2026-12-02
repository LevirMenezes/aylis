//! Defeitos de tema e paleta: o `Button.link` com a caixa do `Button` (a borda e a sombra do
//! tema de plataforma), o `Switch` travado sem cara de travado nos temas do Windows (o estilo
//! dele substituía o `disabled` da base), a paleta trocada com um papel que cita outro nome
//! (ficava a cor velha) e a cor da sombra pelo nome da paleta.

use aylis_core::ControlState;
use aylis_core::palette::{Palette, PaletteColor};
use aylis_core::theme::Theme;
use aylis_core::{Color, Shadow};

fn all_themes() -> Vec<Theme> {
    let mut themes = aylis_core::themes::all().to_vec();
    themes.extend([Theme::light(), Theme::dark()]);
    themes
}

#[test]
fn the_link_button_has_no_border_nor_shadow() {
    let hover = ControlState { hover: true, ..Default::default() };
    let pressed = ControlState { hover: true, pressed: true, ..Default::default() };
    for theme in all_themes() {
        for (name, state) in [("normal", ControlState::default()), ("hover", hover), ("pressed", pressed)] {
            let s = theme.resolve(&["Button"], "link", state);
            assert!(
                s.border_width == 0.0 || s.border_color.a == 0,
                "{}: Button.link no {name} com borda {:?} de {}",
                theme.name,
                s.border_color,
                s.border_width
            );
            assert!(s.shadow.is_none(), "{}: Button.link no {name} com sombra", theme.name);
        }
    }
}

#[test]
fn the_disabled_switch_looks_disabled_in_every_theme() {
    let disabled = ControlState { disabled: true, ..Default::default() };
    for theme in all_themes() {
        let normal = theme.resolve(&["Switch"], "", ControlState::default());
        let off = theme.resolve(&["Switch"], "", disabled);
        assert!(off != normal, "{}: o Switch travado igual ao solto", theme.name);
    }
}

fn palette(entries: &[(&str, &str)]) -> Palette {
    entries.iter().map(|(n, c)| (n.to_string(), PaletteColor::same(*c))).collect()
}

#[test]
fn a_new_palette_resolves_a_role_that_cites_another_name() {
    let mut theme = Theme::light();
    theme.apply_palette(&palette(&[("primary", "brand"), ("brand", "#112233")]));
    assert_eq!(theme.color("primary"), Color::from_hex("#112233").unwrap());
    // A paleta trocada (o `Ui::set_palette` põe a nova por cima do tema que já tinha a velha).
    theme.apply_palette(&palette(&[("primary", "brand"), ("brand", "#445566")]));
    assert_eq!(theme.color("brand"), Color::from_hex("#445566").unwrap());
    assert_eq!(theme.color("primary"), Color::from_hex("#445566").unwrap(), "o papel ficou com a cor velha");
    // Em qualquer ordem: quem cita vem depois.
    theme.apply_palette(&palette(&[("brand", "#778899"), ("primary", "brand/50")]));
    assert_eq!(theme.color("primary"), Color::from_hex("#778899").unwrap().with_opacity(0.5));
}

#[test]
fn a_role_that_cites_itself_uses_the_theme_color() {
    let mut theme = Theme::light();
    let before = theme.color("primary");
    // Citar a si mesmo é a cor que o tema tinha; outro papel que cita este fica com a nova.
    theme.apply_palette(&palette(&[("accent_2", "primary"), ("primary", "primary/90")]));
    assert_eq!(theme.color("primary"), before.with_opacity(0.9));
    assert_eq!(theme.color("accent_2"), before.with_opacity(0.9));
}

#[test]
fn a_cycle_in_the_palette_does_not_hang() {
    let mut theme = Theme::light();
    theme.apply_palette(&palette(&[("a", "b"), ("b", "a")]));
    assert!(theme.colors.get("a").is_none() && theme.colors.get("b").is_none());
}

#[test]
fn the_shadow_color_follows_the_palette_by_name() {
    let mut theme = Theme::dark();
    theme.shadows.insert("card".into(), Shadow::new(Color::rgba(0, 0, 0, 40), 8.0, 0.0, 2.0));
    theme.shadow_colors.insert("card".into(), "sombra/50".into());
    theme.apply_palette(&vec![("sombra".to_string(), PaletteColor::by_mode("#FFFFFF", "#000000"))]);
    // O tema é escuro: vale o `dark` da paleta.
    assert_eq!(theme.shadows["card"].color, Color::WHITE.with_opacity(0.5));
    assert_eq!(theme.shadows["card"].blur, 8.0);
    let mut light = Theme::light();
    light.shadows.insert("card".into(), Shadow::new(Color::rgba(0, 0, 0, 40), 8.0, 0.0, 2.0));
    light.shadow_colors.insert("card".into(), "sombra/50".into());
    light.apply_palette(&vec![("sombra".to_string(), PaletteColor::by_mode("#FFFFFF", "#000000"))]);
    assert_eq!(light.shadows["card"].color, Color::rgb(0, 0, 0).with_opacity(0.5));
}
