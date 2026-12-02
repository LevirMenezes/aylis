//! As entradas e as saídas como registros (o padrão e o de comunicação marcados) e o loopback
//! que exclui o próprio app. Com o hardware desta máquina; pula o que ela não tiver.

use std::time::Duration;

use aylis_core::Ui;
use aylis_media::capture::{AudioInput, EXCLUDE_SELF, HAS_EXCLUDE_SELF, LOOPBACK_PREFIX};
use aylis_media::*;

#[test]
fn inputs_and_outputs_are_records_with_default_and_communications() {
    let inputs = input_devices();
    println!("entradas: {inputs:#?}");
    let microphones: Vec<_> = inputs.iter().filter(|i| !i.is_loopback).collect();
    for m in &microphones {
        assert!(!m.name.is_empty() && !m.id.is_empty(), "{m:?}");
        assert!(!m.name.starts_with(LOOPBACK_PREFIX));
    }
    assert!(microphones.iter().filter(|m| m.is_default).count() <= 1, "no máximo um padrão");
    assert!(microphones.iter().filter(|m| m.is_communications).count() <= 1, "no máximo um de comunicação");
    if !microphones.is_empty() && cfg!(windows) {
        assert_eq!(microphones.iter().filter(|m| m.is_default).count(), 1, "o Windows sempre tem um padrão");
        assert_eq!(microphones.iter().filter(|m| m.is_communications).count(), 1, "e um de comunicação");
    }
    // O id abre a mesma entrada que o nome.
    if let Some(m) = microphones.iter().find(|m| m.is_default) {
        match AudioInput::open(&m.id) {
            Ok(input) => assert!(input.format().0 >= 8_000),
            Err(e) => eprintln!("o microfone padrão não abriu ({e})"),
        }
    }
    for l in inputs.iter().filter(|i| i.is_loopback) {
        assert!(l.name.starts_with(LOOPBACK_PREFIX), "{l:?}");
        assert!(!l.is_default && !l.is_communications);
    }
    assert_eq!(inputs.iter().any(|i| i.name == EXCLUDE_SELF), HAS_EXCLUDE_SELF, "o exclude-self só onde existe");

    let outputs = output_devices();
    println!("saídas: {outputs:#?}");
    assert!(outputs.iter().filter(|o| o.is_default).count() <= 1);
    assert!(outputs.iter().filter(|o| o.is_communications).count() <= 1);
    if !outputs.is_empty() && cfg!(windows) {
        assert_eq!(outputs.iter().filter(|o| o.is_communications).count(), 1);
    }

    // O componente: a lista em JSON (o registro `InputDevice`), igual à da função.
    let mut ui = Ui::new();
    register(&mut ui);
    let root = ui.add_root(aylis_controls::Form::new("f", 200.0, 100.0));
    let mic = ui.add(Microphone::default(), root);
    let text = ui.get_prop(mic, "devices").unwrap().to_str().unwrap().to_string();
    let parsed: Vec<serde_json::Value> = serde_json::from_str(&text).unwrap();
    assert_eq!(parsed.len(), inputs.len(), "{text}");
    for (field, _) in INPUT_DEVICE_RECORD.fields {
        assert!(parsed.iter().all(|r| r.get(field).is_some()), "o campo {field} em {text}");
    }
}

/// A energia de `hz` no som (Goertzel), relativa à energia total.
fn tone_share(samples: &[f32], rate: f64, hz: f64) -> f64 {
    let left: Vec<f64> = samples.chunks(2).map(|f| f64::from(f[0])).collect();
    if left.is_empty() {
        return 0.0;
    }
    let k = 2.0 * (std::f64::consts::TAU * hz / rate).cos();
    let (mut s1, mut s2) = (0.0, 0.0);
    for x in &left {
        let s = x + k * s1 - s2;
        s2 = s1;
        s1 = s;
    }
    let power = s1 * s1 + s2 * s2 - k * s1 * s2;
    let total: f64 = left.iter().map(|x| x * x).sum::<f64>() * left.len() as f64 / 2.0;
    if total <= 1e-12 { 0.0 } else { power / total }
}

/// Uma fonte com um tom de `hz` sem fim.
struct Tone {
    hz: f64,
    at: u64,
}

impl AudioSource for Tone {
    fn sample_rate(&self) -> u32 {
        48_000
    }
    fn channels(&self) -> u16 {
        2
    }
    fn read(&mut self, out: &mut Vec<f32>) -> bool {
        for _ in 0..960 {
            let s = ((std::f64::consts::TAU * self.hz * self.at as f64 / 48_000.0).sin() * 0.5) as f32;
            out.extend_from_slice(&[s, s]);
            self.at += 1;
        }
        true
    }
    fn seek(&mut self, _: f64) {}
}

#[test]
fn the_exclude_self_loopback_does_not_hear_this_app() {
    if !HAS_EXCLUDE_SELF {
        // Nas outras plataformas ele não existe e abrir dá erro.
        assert!(AudioInput::open(EXCLUDE_SELF).is_err());
        return;
    }
    let Some(default) = output_devices().into_iter().find(|o| o.is_default) else {
        eprintln!("sem saída de áudio aqui");
        return;
    };
    let exclude = match AudioInput::open(EXCLUDE_SELF) {
        Ok(i) => i,
        Err(e) => {
            eprintln!("o loopback por processo não abriu (Windows anterior ao 10 2004?): {e}");
            return;
        }
    };
    assert_eq!(exclude.format(), (48_000, 2));
    let all = AudioInput::open(&format!("{LOOPBACK_PREFIX}{}", default.name)).expect("o loopback da saída padrão");
    let (tap_exclude, tap_all) = (exclude.tap_with_limit(None), all.tap_with_limit(None));
    // Um tom de 1.234 Hz bem baixinho, tocado por este processo.
    let player = match AudioPlayer::start(Box::new(Tone { hz: 1234.0, at: 0 }), None) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("sem saída de áudio ({e})");
            return;
        }
    };
    player.set_volume(0.04);
    player.play();
    std::thread::sleep(Duration::from_millis(1200));
    drop(player);
    let (mut heard_all, mut heard_exclude) = (Vec::new(), Vec::new());
    tap_all.drain(&mut heard_all);
    tap_exclude.drain(&mut heard_exclude);
    let (share_all, share_exclude) = (tone_share(&heard_all, 48_000.0, 1234.0), tone_share(&heard_exclude, 48_000.0, 1234.0));
    println!("loopback da saída: {} quadros, tom {share_all:.3}; sem o app: {} quadros, tom {share_exclude:.3}", heard_all.len() / 2, heard_exclude.len() / 2);
    assert!(share_all > 0.2, "o loopback da saída ouve o tom deste app");
    assert!(share_exclude < 0.05, "o exclude-self não ouve");
}
