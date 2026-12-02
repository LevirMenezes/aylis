//! A velocidade com o tom preservado no player de verdade (a saída de áudio desta máquina, com o
//! volume em zero): em 2x o som acaba na metade do tempo, a posição fica no tempo do arquivo e
//! o tom não muda. Pula sem saída de áudio.

use std::time::{Duration, Instant};

use aylis_core::Ui;
use aylis_media::*;

/// Um tom de `hz` com `seconds` de duração (48 kHz, mono).
struct Tone {
    hz: f64,
    at: u64,
    frames: u64,
}

impl AudioSource for Tone {
    fn sample_rate(&self) -> u32 {
        48_000
    }
    fn channels(&self) -> u16 {
        1
    }
    fn read(&mut self, out: &mut Vec<f32>) -> bool {
        if self.at >= self.frames {
            return false;
        }
        let end = (self.at + 1_024).min(self.frames);
        out.extend((self.at..end).map(|i| ((std::f64::consts::TAU * self.hz * i as f64 / 48_000.0).sin() * 0.5) as f32));
        self.at = end;
        true
    }
    fn seek(&mut self, seconds: f64) {
        self.at = (seconds * 48_000.0) as u64;
    }
    fn duration(&self) -> Option<f64> {
        Some(self.frames as f64 / 48_000.0)
    }
}

/// WAV PCM 16 bits mono com um tom.
fn wav(seconds: f32, hz: f32) -> Vec<u8> {
    let rate = 44_100u32;
    let frames = (rate as f32 * seconds) as u32;
    let mut out = Vec::new();
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + frames * 2).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(frames * 2).to_le_bytes());
    for i in 0..frames {
        let s = ((i as f32 / rate as f32 * hz * std::f32::consts::TAU).sin() * 12_000.0) as i16;
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

#[test]
fn twice_the_speed_ends_in_half_the_time_with_the_same_pitch() {
    let (tx, rx) = std::sync::mpsc::channel();
    let player = match AudioPlayer::start(Box::new(Tone { hz: 300.0, at: 0, frames: 48_000 * 2 }), Some(Box::new(move || tx.send(()).unwrap()))) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("sem saída de áudio ({e})");
            return;
        }
    };
    player.set_volume(0.0);
    player.set_rate(2.0);
    let began = Instant::now();
    player.play();
    std::thread::sleep(Duration::from_millis(500));
    let position = player.position();
    let elapsed = began.elapsed().as_secs_f64();
    println!("em {elapsed:.2} s, a posição {position:.2} s");
    assert!((position - elapsed * 2.0).abs() < 0.3, "a posição anda no tempo do arquivo: {position:.2} em {elapsed:.2} s");
    rx.recv_timeout(Duration::from_secs(5)).expect("on_end");
    let total = began.elapsed().as_secs_f64();
    assert!((0.85..1.5).contains(&total), "2 s de som em 2x tocaram em {total:.2} s");
    // O tom (o mesmo em qualquer velocidade) é conferido no esticador: o teste de unidade da
    // fala sintética.
}

#[test]
fn the_rate_of_the_components() {
    if output_devices().is_empty() {
        eprintln!("sem saída de áudio aqui");
        return;
    }
    let path = std::env::temp_dir().join(format!("aylis_rate_{}.wav", std::process::id()));
    std::fs::write(&path, wav(1.6, 440.0)).unwrap();
    let mut ui = Ui::new();
    register(&mut ui);
    let root = ui.add_root(aylis_controls::Form::new("f", 200.0, 100.0));
    let file = path.to_string_lossy().into_owned();

    // MediaPlayer: 1,6 s em 2x acaba em ~0,8 s.
    let player = ui.add(MediaPlayer::new(file.clone()), root);
    ui.set_prop(player, "volume", 0.0).unwrap();
    ui.set_prop(player, "rate", 2.0).unwrap();
    let ended = std::rc::Rc::new(std::cell::Cell::new(None));
    let e = ended.clone();
    ui.on(player, "on_end", move |_, _, _| e.set(Some(Instant::now())));
    let began = Instant::now();
    MediaPlayer::play(&mut ui, player).unwrap();
    while ended.get().is_none() && began.elapsed() < Duration::from_secs(6) {
        ui.process_posted();
        std::thread::sleep(Duration::from_millis(5));
    }
    let took = ended.get().expect("on_end").duration_since(began).as_secs_f64();
    assert!((0.6..1.3).contains(&took), "1,6 s em 2x tocou em {took:.2} s");
    assert!((MediaPlayer::position(&ui, player) - 1.6).abs() < 0.2, "no fim, a posição é a do arquivo");

    // VideoPlayer só com som: em 0,5x, depois de 0,4 s, a posição ~0,2 s.
    let video = ui.add(VideoPlayer::new(file.clone()), root);
    ui.set_prop(video, "volume", 0.0).unwrap();
    ui.set_prop(video, "rate", 0.5).unwrap();
    VideoPlayer::play(&mut ui, video).unwrap();
    let began = Instant::now();
    while !VideoPlayer::is_ready(&ui, video) && began.elapsed() < Duration::from_secs(5) {
        ui.process_posted();
        std::thread::sleep(Duration::from_millis(5));
    }
    let began = Instant::now();
    std::thread::sleep(Duration::from_millis(600));
    let position = VideoPlayer::position(&ui, video);
    let elapsed = began.elapsed().as_secs_f64();
    assert!((position - elapsed * 0.5).abs() < 0.2, "0,5x: {position:.2} s em {elapsed:.2} s");
    VideoPlayer::stop(&mut ui, video);

    // Sound: a propriedade chega às vozes.
    let sound = ui.add(Sound::default(), root);
    ui.set_prop(sound, "file", file.as_str()).unwrap();
    ui.set_prop(sound, "volume", 0.0).unwrap();
    ui.set_prop(sound, "rate", 3.0).unwrap();
    Sound::play(&mut ui, sound).unwrap();
    let began = Instant::now();
    while Sound::is_playing(&ui, sound) && began.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(10));
    }
    let took = began.elapsed().as_secs_f64();
    assert!(took < 1.2, "1,6 s em 3x tocou em {took:.2} s");
    let _ = std::fs::remove_file(path);
}
