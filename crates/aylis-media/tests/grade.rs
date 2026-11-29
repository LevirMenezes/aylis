//! A correção de cor do vídeo (decisão de 29/11): uma etapa fixa do player, na placa (o shader
//! do `mf_grade.rs`, no Windows) e na CPU (a reserva), com a mesma conta.
#![cfg(windows)]

use std::sync::Arc;

use aylis_core::*;
use aylis_media::*;

fn sample() -> MediaSource {
    MediaSource::File(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/sample.mp4"))
}

fn bgra(image: &Image) -> Vec<u8> {
    match image.source() {
        ImageSource::Bgra { pixels, .. } => pixels.clone(),
        other => panic!("esperado BGRA: {other:?}"),
    }
}

/// Um LUT que troca o vermelho pelo azul.
fn swap_lut(n: usize) -> Lut3d {
    let mut data = Vec::new();
    for b in 0..n {
        for g in 0..n {
            for r in 0..n {
                let f = |v: usize| v as f32 / (n - 1) as f32;
                data.push([f(b), f(g), f(r)]);
            }
        }
    }
    Lut3d { size: n, data, domain_min: [0.0; 3], domain_max: [1.0; 3] }
}

/// O mesmo quadro corrigido na placa (a textura, copiada para a CPU) e na CPU (os pixels
/// sem correção passados pelo `ColorGrade`): a mesma imagem, a menos do arredondamento.
#[test]
fn the_gpu_and_the_cpu_grade_alike() {
    let Some(adapter_luid) = mf::video_adapter() else {
        eprintln!("sem placa com decodificação: teste pulado");
        return;
    };
    let gpu = GpuDevice::Direct3D11 { adapter_luid };
    let grade = Arc::new(ColorGrade {
        lift: 0.04,
        gamma: 1.15,
        gain: 0.92,
        lift_rgb: [0.03, 0.0, -0.02],
        gamma_rgb: [0.9, 1.0, 1.1],
        gain_rgb: [1.0, 1.05, 0.95],
        saturation: 1.4,
        lut: Some(Arc::new(swap_lut(17))),
        lut_amount: 0.6,
    });
    let mut plain = open_video(&sample()).unwrap();
    plain.set_decode(VideoDecode::Gpu);
    plain.set_gpu_device(Some(gpu));
    let mut graded = open_video(&sample()).unwrap();
    graded.set_decode(VideoDecode::Gpu);
    graded.set_gpu_device(Some(gpu));
    assert!(graded.set_grade(Some(grade.clone())), "o decodificador do Windows corrige na placa");
    for _ in 0..3 {
        let a = plain.next_frame().expect("quadro sem correção");
        let b = graded.next_frame().expect("quadro corrigido");
        assert!(b.gpu.is_some(), "o quadro corrigido continua na placa");
        let original = bgra(&a.to_image().unwrap());
        let mut cpu = original.clone();
        grade.apply_bgra(&mut cpu);
        let on_gpu = bgra(&b.to_image().unwrap());
        let worst = cpu.iter().zip(&on_gpu).map(|(x, y)| (*x as i32 - *y as i32).abs()).max().unwrap_or(0);
        let mean = cpu.iter().zip(&on_gpu).map(|(x, y)| (*x as i32 - *y as i32).unsigned_abs() as u64).sum::<u64>() as f64 / cpu.len() as f64;
        assert!(worst <= 2 && mean < 0.5, "placa × CPU: pior {worst}, média {mean:.3}");
        let changed = original.iter().zip(&on_gpu).filter(|(x, y)| x != y).count();
        assert!(changed > original.len() / 2, "a correção mudou o quadro");
    }
    // Sem correção de novo: o quadro volta a ser o de sempre.
    assert!(graded.set_grade(None));
    let a = plain.next_frame().unwrap();
    let b = graded.next_frame().unwrap();
    assert_eq!(bgra(&a.to_image().unwrap()), bgra(&b.to_image().unwrap()));
}

/// O custo da correção na CPU (a reserva), num quadro de 1080p e num de 4K, só o lift/gamma/
/// gain e com a saturação e o LUT de 33 (`cargo test --release -p aylis-media --test grade --
/// --ignored --nocapture`).
#[test]
#[ignore]
fn cpu_grade_cost() {
    let full = ColorGrade { lift: 0.04, gamma: 1.15, gain: 0.92, saturation: 1.4, lut: Some(Arc::new(swap_lut(33))), lut_amount: 0.6, ..Default::default() };
    let tone = ColorGrade { lift: 0.04, gamma: 1.15, gain: 0.92, ..Default::default() };
    for (name, w, h) in [("1080p", 1920usize, 1080usize), ("4K", 3840, 2160)] {
        let mut px: Vec<u8> = (0..w * h).flat_map(|i| [(i * 7 % 256) as u8, (i * 13 % 256) as u8, (i * 29 % 256) as u8, 255]).collect();
        for (label, g) in [("lift/gamma/gain", &tone), ("com saturação e LUT", &full)] {
            g.apply_bgra(&mut px);
            let t = std::time::Instant::now();
            for _ in 0..10 {
                g.apply_bgra(&mut px);
            }
            println!("{name}, {label}: {:.2} ms por quadro", t.elapsed().as_secs_f64() * 100.0);
        }
    }
}
