//! A saída de 10 bits (`color_output = deep`) e a HDR (`--hdr`): quatro degradês (cinza,
//! vermelho, verde e azul) de ponta a ponta da janela. Num monitor de 10 bits, com a saída de 10
//! bits, os degraus somem; em 8 bits (`--standard`, ou um monitor de 8), cada faixa tem até 256
//! tons e os degraus aparecem de perto. Na HDR, com o HDR ligado no Windows, os degradês ficam
//! no mesmo brilho dos outros programas. O título diz o que a janela pediu; o
//! `AYLIS_D2D_DEBUG=1` mostra o que o alvo conseguiu.
//!
//! ```text
//! cargo run -p aylis-platform-winit --example deep_color
//! cargo run -p aylis-platform-winit --example deep_color -- --standard
//! cargo run -p aylis-platform-winit --example deep_color -- --hdr
//! ```

use aylis_controls::*;
use aylis_core::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let has = |flag: &str| std::env::args().any(|a| a == flag);
    let (output, title) = match (has("--standard"), has("--hdr")) {
        (true, _) => ("standard", "aylis — saída de 8 bits"),
        (_, true) => ("hdr", "aylis — saída HDR"),
        _ => ("deep", "aylis — saída de 10 bits"),
    };
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new(title, 1280.0, 520.0));
    ui.set_prop(form, "color_output", output)?;
    let ramps = [Color::WHITE, Color::rgb(255, 0, 0), Color::rgb(0, 255, 0), Color::rgb(0, 0, 255)];
    for (i, end) in ramps.into_iter().enumerate() {
        let id = ui.create("Rectangle", Some(form))?;
        ui.control_mut(id).unwrap().set_rect(0.0, i as f32 * 130.0, 1280.0, 130.0);
        ui.set_prop(id, "fill", Color::BLACK)?;
        ui.set_prop(id, "fill2", end)?;
        ui.set_prop(id, "gradient_angle", 90.0)?;
        ui.set_prop(id, "stroke_width", 0.0)?;
    }
    aylis_platform_winit::run(ui, form)
}
