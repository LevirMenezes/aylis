//! Parado não gasta: um form com uma animação sem fim é escondido (`AYLIS_HIDE=hide`) ou
//! minimizado (`AYLIS_HIDE=minimize`) enquanto o principal, parado, continua na tela. Com
//! `AYLIS_WAKE_TRACE=1`, o laço diz por segundo quantos quadros pintou; o processo fecha em
//! `AYLIS_SECONDS` (8 por padrão). Aos 5 s o form volta (`AYLIS_RESHOW=1`) e imprime o ângulo,
//! para conferir que a animação continua.
//!
//! ```text
//! AYLIS_WAKE_TRACE=1 AYLIS_HIDE=minimize cargo run --release -p aylis-platform-winit --example hidden_animation --features cpu
//! ```

use aylis_controls::*;
use aylis_core::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let main = ui.add_root(Form::new("aylis — principal parado", 400.0, 300.0));
    let label = ui.add(Label::new("parado"), main);
    ui.control_mut(label).unwrap().set_position(12.0, 12.0).set_size(200.0, 24.0);

    let other = ui.add_root(Form::new("aylis — animação", 300.0, 300.0));
    let square = ui.add(Rectangle::default(), other);
    ui.control_mut(square).unwrap().set_position(100.0, 100.0).set_size(100.0, 100.0);
    let spin = AnimationOptions { duration_ms: 2000.0, easing: Easing::Linear, looping: true, ..Default::default() };
    ui.animate(square, "rotation", 359.0, spin)?;

    let mode = std::env::var("AYLIS_HIDE").unwrap_or_default();
    let seconds: u64 = std::env::var("AYLIS_SECONDS").ok().and_then(|v| v.parse().ok()).unwrap_or(8);
    let reshow = std::env::var("AYLIS_RESHOW").is_ok_and(|v| v == "1");
    ui.set_timeout(1000, move |ui| match mode.as_str() {
        "hide" => ui.window_command(other, WindowCommand::Hide),
        "minimize" => ui.window_command(other, WindowCommand::Minimize),
        _ => {}
    });
    if reshow {
        ui.set_timeout(5000, move |ui| ui.window_command(other, WindowCommand::Show));
        ui.set_timeout(6000, move |ui| println!("ângulo depois de voltar: {:?}", ui.get_prop(square, "rotation")));
    }
    ui.set_timeout(seconds * 1000, |ui| ui.request_close());
    ui.show(main)?;
    ui.show(other)?;
    aylis_platform_winit::run(ui, main)
}
