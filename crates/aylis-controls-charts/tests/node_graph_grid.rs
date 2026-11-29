//! A grade de pontos do `NodeGraph` (29/11, pedido do audioroute): com muitos nós, o `fit()`
//! afasta o zoom e os pontos da grade se multiplicavam (um desenho por ponto, ~50 mil num
//! controle de 2560 × 1400), e o quadro ia de 8 para 58 ms no Direct2D. O custo da grade tem
//! de ficar quase constante, independente do zoom e do número de nós.
//!
//! Grava `medicoes/grade_nodegraph.json`:
//!
//! ```text
//! cargo test -p aylis-controls-charts --release --test node_graph_grid -- --ignored --nocapture
//! ```
//!
//! `AYLIS_GRID_LABEL=antes` grava a rodada com outro rótulo. Sem `--ignored`, a versão curta
//! confere que o número de operações da grade não cresce ao afastar o zoom.

use std::time::Instant;

use aylis_controls_charts::{GraphCable, GraphNode, NodeGraph};
use aylis_core::pages::{Op, RecordingCanvas};
use aylis_core::*;
use serde_json::json;

const WIDTH: f32 = 2560.0;
const HEIGHT: f32 = 1400.0;

fn graph(nodes: usize, grid: bool, width: f32, height: f32) -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    let c = ui.add_root(NodeGraph::default());
    ui.control_mut(c).unwrap().set_rect(0.0, 0.0, width, height);
    ui.set_prop(c, "show_grid", grid).unwrap();
    {
        let g = ui.get_mut::<NodeGraph>(c).unwrap();
        // Colunas de 6 nós, como uma mesa de áudio: a largura total cresce com o número.
        for i in 0..nodes {
            let (col, row) = ((i / 6) as f32, (i % 6) as f32);
            g.add_node(GraphNode::new(format!("n{i}"), format!("Nó {i}"), col * 420.0, row * 140.0).level(0.5));
            if i > 0 {
                g.connect(GraphCable::new(format!("c{i}"), format!("n{}", i - 1), format!("n{i}")));
            }
        }
    }
    ui.layout();
    ui.get_mut::<NodeGraph>(c).unwrap().fit();
    (ui, c)
}

fn record(ui: &mut Ui, c: ComponentId) -> Vec<Op> {
    let mut canvas = RecordingCanvas::new(None);
    ui.paint(c, &mut canvas);
    canvas.ops
}

/// Com a grade, o desenho só pode ter um número limitado de operações a mais, qualquer que
/// seja o zoom (antes: uma por ponto, ~50 mil com 60 nós).
#[test]
fn the_grid_cost_does_not_grow_when_zooming_out() {
    for nodes in [4, 16, 60, 200] {
        let (mut ui, c) = graph(nodes, true, WIDTH, HEIGHT);
        let with = record(&mut ui, c).len();
        let zoom = ui.get::<NodeGraph>(c).unwrap().zoom();
        let (mut ui, c) = graph(nodes, false, WIDTH, HEIGHT);
        let without = record(&mut ui, c).len();
        assert!(with - without <= 15_000, "{nodes} nós (zoom {zoom}): a grade custou {} operações", with - without);
    }
}

fn ms(started: Instant) -> f64 {
    (started.elapsed().as_secs_f64() * 1e5).round() / 100.0
}

/// A mediana de 9 quadros depois do primeiro, e o primeiro.
fn frames(mut paint: impl FnMut()) -> (f64, f64) {
    let mut all = Vec::new();
    for _ in 0..10 {
        let started = Instant::now();
        paint();
        all.push(ms(started));
    }
    let first = all[0];
    let mut rest = all[1..].to_vec();
    rest.sort_by(f64::total_cmp);
    (first, rest[rest.len() / 2])
}

#[test]
#[ignore = "medição: rode em release (veja o cabeçalho)"]
fn node_graph_grid_cost() {
    let mut rows = Vec::new();
    let cases = [(1280.0, 800.0, 16), (WIDTH, HEIGHT, 16), (WIDTH, HEIGHT, 60), (WIDTH, HEIGHT, 100)];
    let skia = aylis_skia::SkiaRenderer::new();
    for (w, h, nodes) in cases {
        for grid in [true, false] {
            let (mut ui, c) = graph(nodes, grid, w, h);
            let zoom = ui.get::<NodeGraph>(c).unwrap().zoom();
            let ops = record(&mut ui, c).len();
            ui.services_mut().text = Some(Box::new(skia.text_service()));
            let mut pixels = vec![0u32; (w * h) as usize];
            let (first, frame) = frames(|| {
                skia.render_area_to_pixels(&mut pixels, w as u32, h as u32, 1.0, Color::WHITE, None, |canvas| ui.paint_region(c, canvas, None));
            });
            println!("skia {w}x{h}, {nodes} nós, grade {grid} (zoom {zoom:.2}): 1º {first} ms, quadro {frame} ms, {ops} operações");
            rows.push(json!({ "renderizador": "skia", "tamanho": format!("{w}x{h}"), "nos": nodes, "grade": grid, "zoom": zoom, "primeiro_quadro_ms": first, "quadro_ms": frame, "operacoes": ops }));
            #[cfg(windows)]
            {
                let d2d = aylis_d2d::D2dRenderer::new().unwrap();
                ui.services_mut().text = Some(Box::new(d2d.text_service()));
                // Cada `render_rgba_on_gpu` começa com as camadas guardadas vazias (a janela as
                // mantém de um quadro para o outro). O quadro é a diferença entre pintar 11
                // vezes e 1 vez no mesmo desenho, dividida por 10: o custo de um quadro a mais
                // com a camada guardada (como na janela), sem a leitura dos pixels de volta.
                let mut render = |times: usize| {
                    let started = Instant::now();
                    d2d.render_rgba_on_gpu(w as u32, h as u32, 1.0, Color::WHITE, |canvas| {
                        for _ in 0..times {
                            ui.paint_region(c, canvas, None);
                        }
                    })
                    .unwrap();
                    started.elapsed().as_secs_f64() * 1000.0
                };
                render(1);
                let mut extra: Vec<f64> = (0..5).map(|_| (render(11) - render(1)) / 10.0).collect();
                extra.sort_by(f64::total_cmp);
                let frame = (extra[2] * 100.0).round() / 100.0;
                println!("d2d  {w}x{h}, {nodes} nós, grade {grid}: quadro a mais {frame} ms");
                rows.push(json!({ "renderizador": "d2d", "tamanho": format!("{w}x{h}"), "nos": nodes, "grade": grid, "zoom": zoom, "quadro_ms": frame }));
            }
        }
    }
    let descricao = "A grade de pontos do NodeGraph (29/11): o controle com N nós em colunas e fit(), sem janela, em release, na máquina do autor. Skia na CPU: 'quadro_ms' é a mediana de 9 quadros depois do primeiro. Direct2D na placa: 'quadro_ms' é o custo de uma pintura a mais no mesmo desenho (pintar 11 vezes menos 1 vez, dividido por 10; mediana de 5), sem a leitura dos pixels de volta e com as camadas guardadas valendo, como na janela;'operacoes', o que o controle manda ao Canvas. crates/aylis-controls-charts/tests/node_graph_grid.rs.";
    let out = concat!(env!("CARGO_MANIFEST_DIR"), "/../../medicoes/grade_nodegraph.json");
    let mut merged = std::fs::read_to_string(out).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).unwrap_or(json!({}));
    let label = std::env::var("AYLIS_GRID_LABEL").unwrap_or_else(|_| "depois".into());
    merged["descricao"] = json!(descricao);
    merged[label] = json!(rows);
    std::fs::write(out, serde_json::to_string_pretty(&merged).unwrap() + "\n").unwrap();
}
