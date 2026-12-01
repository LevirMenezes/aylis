//! Uma variante que troca a cor no estado normal não herda a cor do hover e do apertado do
//! estilo de baixo: o `Button.accent` (roxo) ficava azul ao passar o mouse e ao apertar (o
//! `primary_hover` e o `primary_pressed` do `Button`), e o `success` e o `positive` também. O
//! foco continua vindo do estilo de baixo (o anel do `Button` na variante `secondary`).

use aylis_core::ControlState;
use aylis_core::theme::{Style, StyleProps, Theme};

fn state(hover: bool, pressed: bool, focused: bool) -> ControlState {
    ControlState { hover, pressed, focused, ..Default::default() }
}

#[test]
fn the_variant_keeps_its_own_color_on_hover_and_pressed() {
    let mut themes = aylis_core::themes::all().to_vec();
    themes.extend([Theme::light(), Theme::dark()]);
    for theme in &themes {
        for variant in ["accent", "success", "positive"] {
            // Só a variante que troca a cor no normal (nos temas de plataforma, o `accent` sem cor
            // própria é o botão principal, com o hover do `Button`).
            let Some(style) = theme.styles.get(&format!("Button.{variant}")).filter(|s| s.base.fill.is_some()) else { continue };
            let normal = theme.resolve(&["Button"], variant, ControlState::default()).fill;
            for (name, st, own) in [("hover", state(true, false, false), &style.hover), ("pressed", state(true, true, false), &style.pressed)] {
                // A cor que a própria variante diz no estado; sem ela, a do normal.
                let expected = own.fill.as_ref().or(if name == "pressed" { style.hover.fill.as_ref() } else { None }).map_or(normal, |c| theme.color_of(c));
                let got = theme.resolve(&["Button"], variant, st).fill;
                assert_eq!(got, expected, "{}: Button.{variant} no {name}", theme.name);
            }
        }
    }
}

#[test]
fn the_base_state_still_applies_where_the_variant_says_nothing() {
    let theme = Theme::light();
    // O anel de foco do `Button` vale na variante que troca a borda no normal.
    let focused = theme.resolve(&["Button"], "secondary", state(false, false, true));
    assert_eq!(focused.border_color, theme.color("focus_ring"));
    // A variante que diz a própria cor no hover fica com ela.
    let danger = theme.resolve(&["Button"], "danger", state(true, false, false));
    assert_eq!(danger.fill, theme.color("danger_hover"));
    // Sem variante, o hover do `Button`.
    assert_eq!(theme.resolve(&["Button"], "", state(true, false, false)).fill, theme.color("primary_hover"));

    // Num tema do usuário, a variante que só troca a cor no normal também fica com ela.
    let mut custom = theme.clone();
    custom.styles.insert("Button.marca".into(), Style::new(StyleProps::new().fill("success")));
    let hovered = custom.resolve(&["Button"], "marca", state(true, false, false));
    assert_eq!(hovered.fill, custom.color("success"));
}
