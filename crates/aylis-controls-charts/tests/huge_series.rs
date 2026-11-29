//! O gráfico com milhões de pontos (26/11): uma série de linha como a de um sensor ou de um
//! osciloscópio, num `Chart` de 1200 × 400, pintada no Skia da CPU sem janela. O custo de um
//! quadro tem de seguir a largura do gráfico (os pixels), não o tamanho da série, como no
//! DBGrid.
//!
//! Grava `medicoes/grafico_milhoes.json`:
//!
//! ```text
//! cargo test -p aylis-controls-charts --release --test huge_series -- --ignored --nocapture
//! ```
//!
//! `AYLIS_CHART_POINTS=10000,1000000` escolhe os tamanhos. Sem `--ignored`, a versão curta
//! confere que a linha reduzida desenha os mesmos extremos e que o número de operações não
//! cresce com a série.

use std::time::Instant;

use aylis_controls_charts::{Chart, ChartKind, Series};
use aylis_core::pages::{Op, RecordingCanvas};
use aylis_core::*;
use serde_json::json;

const WIDTH: f32 = 1200.0;
const HEIGHT: f32 = 400.0;

/// Um sinal com ruído e picos raros (o pior caso da redução: o pico tem de aparecer).
fn signal(n: usize) -> Vec<f64> {
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    (0..n)
        .map(|i| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let noise = (seed % 1000) as f64 / 1000.0 - 0.5;
            // O pico tem sempre o mesmo valor: o eixo e o topo desenhado são os mesmos em
            // qualquer tamanho.
            if i % 97_003 == 50_000 {
                return 50.0;
            }
            (i as f64 / n as f64 * 12.0).sin() * 10.0 + noise
        })
        .collect()
}

fn chart(values: Vec<f64>, point: &str) -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    let c = ui.add_root(Chart::new(ChartKind::Line));
    ui.control_mut(c).unwrap().set_rect(0.0, 0.0, WIDTH, HEIGHT);
    ui.set_prop(c, "animate", false).unwrap();
    ui.set_prop(c, "legend", false).unwrap();
    let mut series = Series::new("sensor", values);
    series.point = match point {
        "none" => aylis_controls_charts::PointStyle::None,
        _ => aylis_controls_charts::PointStyle::Circle,
    };
    ui.get_mut::<Chart>(c).unwrap().set_data(Vec::new(), vec![series]);
    ui.layout();
    (ui, c)
}

fn record(ui: &mut Ui, c: ComponentId) -> Vec<Op> {
    let mut canvas = RecordingCanvas::new(None);
    ui.paint(c, &mut canvas);
    canvas.ops
}

/// A maior e a menor coordenada Y desenhadas pelas linhas (o caminho da série).
fn path_extremes(ops: &[Op]) -> (usize, f32, f32) {
    let mut count = 0;
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for op in ops {
        if let Op::StrokePath { contours, .. } = op {
            for p in contours.iter().flat_map(|(c, _)| c) {
                count += 1;
                lo = lo.min(p.y);
                hi = hi.max(p.y);
            }
        }
    }
    (count, lo, hi)
}

/// A redução por pixel mantém os extremos (o pico aparece) e o desenho não cresce com a série.
#[test]
fn a_huge_line_keeps_the_extremes_with_few_operations() {
    let (mut small, c1) = chart(signal(200_000), "circle");
    let (mut big, c2) = chart(signal(2_000_000), "circle");
    let a = record(&mut small, c1);
    let b = record(&mut big, c2);
    let (pa, lo_a, hi_a) = path_extremes(&a);
    let (pb, lo_b, hi_b) = path_extremes(&b);
    // No máximo 4 pontos por coluna de pixel (o primeiro, o menor, o maior e o último).
    assert!(pa <= 4 * WIDTH as usize + 8 && pb <= 4 * WIDTH as usize + 8, "pontos no caminho: {pa} e {pb}");
    assert!(b.len() <= a.len() * 2, "operações: {} com 200 mil, {} com 2 milhões", a.len(), b.len());
    // O pico (50) chega ao mesmo topo nos dois.
    assert!(hi_a > lo_a && hi_b > lo_b);
    assert!((lo_a - lo_b).abs() < 2.0, "o topo desenhado: {lo_a} e {lo_b}");
}

fn ms(started: Instant) -> f64 {
    (started.elapsed().as_secs_f64() * 1e5).round() / 100.0
}

#[test]
#[ignore = "medição: rode em release (veja o cabeçalho)"]
fn huge_series_cost() {
    let sizes: Vec<usize> = std::env::var("AYLIS_CHART_POINTS")
        .ok()
        .map(|v| v.split(',').filter_map(|s| s.trim().parse().ok()).collect())
        .unwrap_or_else(|| vec![10_000, 100_000, 1_000_000, 10_000_000]);
    let renderer = aylis_skia::SkiaRenderer::new();
    let (w, h) = (WIDTH as u32, HEIGHT as u32);
    let mut pixels = vec![0u32; (w * h) as usize];
    let mut rows = Vec::new();
    for &n in &sizes {
        for point in ["circle", "none"] {
            let values = signal(n);
            let started = Instant::now();
            let (mut ui, c) = chart(values, point);
            let set_ms = ms(started);
            ui.services_mut().text = Some(Box::new(renderer.text_service()));
            // O primeiro quadro e a mediana de mais 5.
            let mut frames = Vec::new();
            for _ in 0..6 {
                let started = Instant::now();
                renderer.render_area_to_pixels(&mut pixels, w, h, 1.0, Color::WHITE, None, |canvas| ui.paint_region(c, canvas, None));
                frames.push(ms(started));
            }
            let first = frames[0];
            let mut rest = frames[1..].to_vec();
            rest.sort_by(f64::total_cmp);
            let ops = record(&mut ui, c).len();
            println!("{n} pontos ({point}): set_data {set_ms} ms, 1º quadro {first} ms, quadro {} ms, {ops} operações", rest[rest.len() / 2]);
            rows.push(json!({ "pontos": n, "marcador": point, "set_data_ms": set_ms, "primeiro_quadro_ms": first, "quadro_ms": rest[rest.len() / 2], "operacoes": ops }));
        }
    }
    let report = json!({
        "descricao": "O Chart de linha com uma série enorme (26/11): 1200 x 400, Skia na CPU sem janela, release, na máquina do autor. Um sinal com ruído e picos raros; 'circle' é o marcador padrão e 'none' só a linha. 'quadro_ms' é a mediana de 5 quadros depois do primeiro; 'operacoes', o que o gráfico manda ao Canvas. crates/aylis-controls-charts/tests/huge_series.rs.",
        "depois": rows,
    });
    println!("{}", serde_json::to_string_pretty(&report).unwrap());
    let out = concat!(env!("CARGO_MANIFEST_DIR"), "/../../medicoes/grafico_milhoes.json");
    // Preserva o "antes" de uma rodada anterior (gravado à mão antes da mudança).
    let mut merged = std::fs::read_to_string(out).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).unwrap_or(json!({}));
    let label = std::env::var("AYLIS_CHART_LABEL").unwrap_or_else(|_| "depois".into());
    merged["descricao"] = report["descricao"].clone();
    merged[label] = report["depois"].clone();
    std::fs::write(out, serde_json::to_string_pretty(&merged).unwrap() + "\n").unwrap();
}

/// Uma data por minuto a partir de 01/01/2026, como os rótulos de um log de sensor.
fn minute_labels(n: usize) -> Vec<String> {
    (0..n)
        .map(|i| {
            let day = i / 1440;
            let (h, m) = ((i % 1440) / 60, i % 60);
            // Meses de 28 dias (só para variar a data), sempre em ordem.
            format!("{}-{:02}-{:02} {h:02}:{m:02}", 2026 + day / 336, 1 + (day / 28) % 12, 1 + day % 28)
        })
        .collect()
}

/// O gráfico de linha no eixo de datas (`time_axis`) ou a dispersão, com `n` pontos.
fn other_chart(case: &str, n: usize) -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    let kind = if case == "dispersao" { ChartKind::Scatter } else { ChartKind::Line };
    let c = ui.add_root(Chart::new(kind));
    ui.control_mut(c).unwrap().set_rect(0.0, 0.0, WIDTH, HEIGHT);
    ui.set_prop(c, "animate", false).unwrap();
    ui.set_prop(c, "legend", false).unwrap();
    let values = signal(n);
    if case == "dispersao" {
        let points: Vec<(f64, f64)> = values.iter().enumerate().map(|(i, &y)| (((i as u64).wrapping_mul(2_654_435_761) % 100_000) as f64, y)).collect();
        ui.get_mut::<Chart>(c).unwrap().set_data(Vec::new(), vec![Series::points("pontos", &points)]);
    } else {
        ui.set_prop(c, "time_axis", true).unwrap();
        let mut series = Series::new("sensor", values);
        series.point = aylis_controls_charts::PointStyle::None;
        ui.get_mut::<Chart>(c).unwrap().set_data(minute_labels(n), vec![series]);
    }
    ui.layout();
    (ui, c)
}

/// A linha no eixo de datas e a dispersão (29/11). Grava em `medicoes/grafico_milhoes.json`,
/// com o rótulo de `AYLIS_CHART_LABEL` (padrão `depois`) antes do nome do caso.
#[test]
#[ignore = "medição: rode em release (veja o cabeçalho)"]
fn dated_and_scatter_cost() {
    let sizes: Vec<usize> = std::env::var("AYLIS_CHART_POINTS")
        .ok()
        .map(|v| v.split(',').filter_map(|s| s.trim().parse().ok()).collect())
        .unwrap_or_else(|| vec![10_000, 100_000, 1_000_000]);
    let renderer = aylis_skia::SkiaRenderer::new();
    let (w, h) = (WIDTH as u32, HEIGHT as u32);
    let mut pixels = vec![0u32; (w * h) as usize];
    let label = std::env::var("AYLIS_CHART_LABEL").unwrap_or_else(|_| "depois".into());
    let out = concat!(env!("CARGO_MANIFEST_DIR"), "/../../medicoes/grafico_milhoes.json");
    for case in ["datas", "dispersao"] {
        let mut rows = Vec::new();
        for &n in &sizes {
            let started = Instant::now();
            let (mut ui, c) = other_chart(case, n);
            let set_ms = ms(started);
            ui.services_mut().text = Some(Box::new(renderer.text_service()));
            let mut frames = Vec::new();
            for _ in 0..4 {
                let started = Instant::now();
                renderer.render_area_to_pixels(&mut pixels, w, h, 1.0, Color::WHITE, None, |canvas| ui.paint_region(c, canvas, None));
                frames.push(ms(started));
            }
            let first = frames[0];
            let mut rest = frames[1..].to_vec();
            rest.sort_by(f64::total_cmp);
            let ops = record(&mut ui, c).len();
            // `AYLIS_CHART_PNG=pasta`: a imagem do último quadro de cada caso (para olhar).
            if let Some(dir) = std::env::var_os("AYLIS_CHART_PNG") {
                let rgba: Vec<u8> = pixels.iter().flat_map(|p| { let [b, g, r, a] = p.to_le_bytes(); [r, g, b, a.max(255)] }).collect();
                let png = aylis_skia::encode_png(&rgba, w, h).unwrap();
                std::fs::write(std::path::Path::new(&dir).join(format!("{case}-{n}.png")), png).unwrap();
            }
            println!("{case}, {n} pontos: set_data {set_ms} ms, 1º quadro {first} ms, quadro {} ms, {ops} operações", rest[rest.len() / 2]);
            rows.push(json!({ "pontos": n, "set_data_ms": set_ms, "primeiro_quadro_ms": first, "quadro_ms": rest[rest.len() / 2], "operacoes": ops }));
        }
        let mut merged = std::fs::read_to_string(out).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).unwrap_or(json!({}));
        merged[format!("{case}_{label}")] = json!(rows);
        std::fs::write(out, serde_json::to_string_pretty(&merged).unwrap() + "\n").unwrap();
    }
}

/// No eixo de datas (29/11): a linha enorme com as datas em ordem também é reduzida por pixel
/// (as operações não crescem com a série, o pico aparece), e com uma data fora de ordem ela
/// não é reduzida (desenhada ponto por ponto, como antes).
#[test]
fn a_huge_dated_line_is_reduced_when_the_dates_are_in_order() {
    let (mut ui, c) = other_chart("datas", 300_000);
    let (points, lo, hi) = path_extremes(&record(&mut ui, c));
    assert!(points <= 4 * WIDTH as usize + 8, "pontos no caminho: {points}");
    assert!(hi > lo);
    // Uma data fora de ordem: sem redução.
    let mut labels = minute_labels(20_000);
    labels.swap(10, 11);
    let mut series = Series::new("sensor", signal(20_000));
    series.point = aylis_controls_charts::PointStyle::None;
    ui.get_mut::<Chart>(c).unwrap().set_data(labels, vec![series]);
    let (points, _, _) = path_extremes(&record(&mut ui, c));
    assert!(points >= 20_000, "pontos no caminho: {points}");
}

/// A dispersão enorme (29/11): um marcador por célula de 2 px ocupada (bem menos que os
/// pontos, mas ainda a nuvem inteira).
#[test]
fn a_huge_scatter_draws_one_marker_per_cell() {
    let (mut ui, c) = other_chart("dispersao", 300_000);
    let ops = record(&mut ui, c);
    let markers = ops.iter().filter(|op| matches!(op, Op::FillEllipse { .. })).count();
    assert!(markers < 120_000, "marcadores: {markers}");
    assert!(markers > 1000, "marcadores: {markers}");
}
