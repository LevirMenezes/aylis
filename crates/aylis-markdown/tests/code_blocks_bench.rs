//! A medição do realce dos blocos de código no modo página: 200 `Markdown` com um bloco de
//! código cada (numa coluna, como as mensagens de uma conversa), montados e pintados pela
//! primeira vez (o realce entra no layout, que fica guardado) e pintados de novo. Pelo realce
//! embutido (a tabela) e pela gramática TextMate da linguagem (a do editor, registrada).
//!
//! `cargo test --release -p aylis-markdown --test code_blocks_bench -- --ignored --nocapture`

use std::time::Instant;

use aylis_controls::{Form, Panel};
use aylis_core::{Align, Ui};
use aylis_markdown::Markdown;

const MESSAGES: usize = 200;

/// Uma mensagem com um bloco de Rust de 12 linhas.
fn message(i: usize) -> String {
    format!(
        "Mensagem {i}: o exemplo pedido.\n\n```rust\n/// Soma os itens.\n#[derive(Debug, Clone)]\npub struct Pedido {{ itens: Vec<u32>, nome: String }}\n\nimpl Pedido {{\n    pub fn total(&self) -> u64 {{\n        // o total {i}\n        self.itens.iter().map(|&x| x as u64).sum()\n    }}\n    pub fn rotulo(&self) -> String {{ format!(\"{{}}: {{}}\", self.nome, {i}) }}\n}}\n```\n"
    )
}

/// Monta, pinta (a primeira vez, com o realce) e pinta de novo: os tempos em ms.
fn measure(label: &str) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    aylis_markdown::register(&mut ui);
    let renderer = aylis_skia::SkiaRenderer::new();
    ui.services_mut().text = Some(Box::new(renderer.text_service()));
    let form = ui.add_root(Form::new("conversa", 800.0, 600.0));
    let column = ui.add(Panel::new(800.0, 600.0), form);
    ui.control_mut(column).unwrap().set_align(Align::Client);
    for i in 0..MESSAGES {
        let md = ui.add(Markdown::new(message(i)), column);
        ui.control_mut(md).unwrap().set_align(Align::Top).set_auto_size(true);
    }
    let started = Instant::now();
    ui.layout();
    let layout_ms = started.elapsed().as_secs_f64() * 1000.0;
    // A pintura de cada `Markdown` (a coluna inteira numa imagem alta: todos montam o texto).
    let height = 260 * MESSAGES as u32;
    ui.control_mut(form).unwrap().set_rect(0.0, 0.0, 800.0, height as f32);
    ui.layout();
    let started = Instant::now();
    renderer.render_png(800, height.min(16000), 1.0, ui.theme().color("background"), |c| ui.paint(form, c)).unwrap();
    let first_ms = started.elapsed().as_secs_f64() * 1000.0;
    let started = Instant::now();
    renderer.render_png(800, height.min(16000), 1.0, ui.theme().color("background"), |c| ui.paint(form, c)).unwrap();
    let again_ms = started.elapsed().as_secs_f64() * 1000.0;
    println!("AYLIS_BENCH realce={label} markdowns={MESSAGES} layout_auto_size_ms={layout_ms:.1} primeira_pintura_ms={first_ms:.1} pintura_de_novo_ms={again_ms:.1}");
}

#[test]
#[ignore]
fn code_blocks_with_the_built_in_highlight() {
    measure("tabela");
}

/// A gramática do Rust do VS Code (a que a IDE registra): o registro é por thread, e cada teste
/// roda na sua.
#[test]
#[ignore]
fn code_blocks_with_the_textmate_grammar() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../aylis-ide/resources/grammars/rust.tmLanguage.json");
    let source = std::fs::read_to_string(path).unwrap();
    aylis_controls::textmate::register_grammar("rust", &source).unwrap();
    measure("textmate");
}
