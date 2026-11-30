//! A roda nas caixas de rolagem: o passo por dente vem do app (ou do controle) e o
//! deslize anda até o destino a cada quadro (`Ui::tick`).

use aylis_controls::{Form, ScrollBox};
use aylis_core::*;

fn setup(options: ScrollOptions) -> (Ui, ComponentId, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    ui.set_scroll_options(options);
    let form = ui.add_root(Form::new("t", 300.0, 300.0));
    let sb = ui.create("ScrollBox", Some(form)).unwrap();
    ui.control_mut(sb).unwrap().set_rect(0.0, 0.0, 300.0, 300.0);
    let inner = ui.create("Panel", Some(sb)).unwrap();
    ui.control_mut(inner).unwrap().set_align(Align::Top).set_height(2000.0);
    ui.layout();
    (ui, form, sb)
}

/// Um dente para baixo, como a plataforma manda (já com o passo do app).
fn notch(ui: &mut Ui, form: ComponentId) {
    let step = ui.scroll_options().wheel_step;
    ui.wheel(form, WheelEvent { position: PointF::new(100.0, 100.0), delta: PointF::new(0.0, -step), lines: true, ..Default::default() });
}

fn scroll(ui: &Ui, sb: ComponentId) -> f32 {
    ui.get::<ScrollBox>(sb).unwrap().scroll()
}

#[test]
fn notch_moves_the_configured_step() {
    let (mut ui, form, sb) = setup(ScrollOptions { wheel_step: 100.0, smooth: false, ..Default::default() });
    notch(&mut ui, form);
    assert_eq!(scroll(&ui, sb), 100.0);
    // O controle pode ter o próprio passo.
    ui.set_prop(sb, "wheel_step", 30.0).unwrap();
    notch(&mut ui, form);
    assert_eq!(scroll(&ui, sb), 130.0);
}

#[test]
fn smooth_glides_to_the_target() {
    let (mut ui, form, sb) = setup(ScrollOptions { wheel_step: 100.0, smooth: true, smooth_ms: 160.0, ..Default::default() });
    ui.set_time(1.0);
    notch(&mut ui, form);
    notch(&mut ui, form);
    assert_eq!(scroll(&ui, sb), 0.0, "o deslize começa no quadro, não salta");
    ui.set_time(1.05);
    ui.tick();
    let mid = scroll(&ui, sb);
    assert!(mid > 0.0 && mid < 200.0, "no meio do caminho: {mid}");
    ui.set_time(1.3);
    ui.tick();
    assert_eq!(scroll(&ui, sb), 200.0, "dois dentes somam");
    // Desligado no controle, salta.
    ui.set_prop(sb, "smooth", "off").unwrap();
    notch(&mut ui, form);
    assert_eq!(scroll(&ui, sb), 300.0);
}

#[test]
fn the_default_is_a_browser_step_with_a_glide() {
    let options = ScrollOptions::default();
    assert_eq!(options.wheel_step, 100.0);
    assert!(options.smooth);
}

#[test]
fn the_glide_moves_on_screen_pixels_and_lands_on_a_whole_point() {
    // Com a tela em 150%, no meio do deslize a posição fica no pixel da tela (um múltiplo de
    // 1/1,5 ponto): o deslocamento em pixels inteiros vira a cópia do que já estava pintado.
    let (mut ui, form, sb) = setup(ScrollOptions { wheel_step: 100.0, smooth: true, smooth_ms: 160.0, ..Default::default() });
    ui.set_form_scale(form, 1.5);
    ui.set_time(1.0);
    notch(&mut ui, form);
    assert!(ui.is_animating(), "o deslize pede os quadros");
    let mut fractional = false;
    for i in 1..12 {
        ui.set_time(1.0 + i as f64 * 0.0125);
        ui.tick();
        let mid = scroll(&ui, sb);
        assert!(mid > 0.0 && mid < 100.0, "no meio: {mid}");
        assert!(((mid * 1.5) - (mid * 1.5).round()).abs() < 1e-3, "no pixel da tela: {mid}");
        fractional |= mid.fract() != 0.0;
    }
    assert!(fractional, "em pixels, não em pontos inteiros");
    ui.set_time(1.5);
    ui.tick();
    assert_eq!(scroll(&ui, sb), 100.0);
    assert!(!ui.is_animating(), "parado, não pede mais quadros");
}

fn mouse(x: f32, y: f32, button: PointerButton) -> PointerEvent {
    PointerEvent { position: PointF::new(x, y), button, ..Default::default() }
}

/// Uns quadros de 1/160 s (o monitor de 160 Hz), cada um com o `tick` do núcleo.
fn frames(ui: &mut Ui, n: usize) {
    for _ in 0..n {
        ui.advance(1.0 / 160.0);
        ui.tick();
    }
}

#[test]
fn the_middle_button_scrolls_toward_the_mouse_and_a_click_ends_it() {
    let (mut ui, form, sb) = setup(ScrollOptions { middle_button: true, ..Default::default() });
    ui.set_time(1.0);
    // Apertar e arrastar: rola para onde o mouse foi, mais rápido quanto mais longe.
    ui.pointer_down(form, mouse(150.0, 100.0, PointerButton::Middle));
    assert_eq!(ui.cursor(form), CursorShape::Move);
    ui.pointer_move(form, mouse(150.0, 105.0, PointerButton::Middle));
    frames(&mut ui, 20);
    assert_eq!(scroll(&ui, sb), 0.0, "na zona parada, nada rola");
    assert!(!ui.is_animating(), "parado na origem, nenhum quadro");
    ui.pointer_move(form, mouse(150.0, 160.0, PointerButton::Middle));
    assert!(ui.is_animating());
    frames(&mut ui, 32);
    let slow = scroll(&ui, sb);
    assert!(slow > 50.0, "rolou para baixo: {slow}");
    ui.pointer_move(form, mouse(150.0, 260.0, PointerButton::Middle));
    frames(&mut ui, 32);
    assert!(scroll(&ui, sb) - slow > slow * 2.0, "mais longe, mais rápido: {slow} → {}", scroll(&ui, sb));
    ui.pointer_move(form, mouse(150.0, 20.0, PointerButton::Middle));
    let low = scroll(&ui, sb);
    frames(&mut ui, 16);
    assert!(scroll(&ui, sb) < low, "acima da origem, sobe");
    // Soltar depois de arrastar termina.
    ui.pointer_up(form, mouse(150.0, 20.0, PointerButton::Middle));
    assert_ne!(ui.cursor(form), CursorShape::Move);
    let stopped = scroll(&ui, sb);
    frames(&mut ui, 16);
    assert_eq!(scroll(&ui, sb), stopped);

    // Um clique (apertar e soltar sem afastar) segue rolando até o próximo clique, que não
    // chega embaixo.
    ui.pointer_down(form, mouse(150.0, 100.0, PointerButton::Middle));
    ui.pointer_up(form, mouse(150.0, 100.0, PointerButton::Middle));
    ui.pointer_move(form, mouse(150.0, 200.0, PointerButton::Primary));
    frames(&mut ui, 16);
    assert!(scroll(&ui, sb) > stopped, "segue rolando depois do clique");
    ui.pointer_down(form, mouse(150.0, 200.0, PointerButton::Primary));
    ui.pointer_up(form, mouse(150.0, 200.0, PointerButton::Primary));
    let end = scroll(&ui, sb);
    frames(&mut ui, 16);
    assert_eq!(scroll(&ui, sb), end, "o clique terminou");
    assert_ne!(ui.cursor(form), CursorShape::Move);
}

#[test]
fn the_middle_button_does_nothing_where_nothing_scrolls_or_when_turned_off() {
    let (mut ui, form, sb) = setup(ScrollOptions { middle_button: false, ..Default::default() });
    ui.set_time(1.0);
    ui.pointer_down(form, mouse(150.0, 100.0, PointerButton::Middle));
    ui.pointer_move(form, mouse(150.0, 250.0, PointerButton::Middle));
    frames(&mut ui, 32);
    assert_eq!(scroll(&ui, sb), 0.0, "desligada");
    ui.pointer_up(form, mouse(150.0, 250.0, PointerButton::Middle));

    // Ligada, mas fora do que rola (um painel ao lado): nada.
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    ui.set_scroll_options(ScrollOptions { middle_button: true, ..Default::default() });
    let form = ui.add_root(Form::new("t", 300.0, 300.0));
    let panel = ui.create("Panel", Some(form)).unwrap();
    ui.control_mut(panel).unwrap().set_rect(0.0, 0.0, 300.0, 300.0);
    ui.layout();
    ui.pointer_down(form, mouse(150.0, 100.0, PointerButton::Middle));
    assert_ne!(ui.cursor(form), CursorShape::Move);
}
