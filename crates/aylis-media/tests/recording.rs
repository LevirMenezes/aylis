//! Gravar: o MP4 incremental (H.264 + AAC), o microfone com pausa, canais e formatos, o vídeo da
//! câmera com o som e a foto em JPEG fora da thread da tela. Com o hardware desta máquina; pula
//! o que ela não tiver. Os testes da câmera não abrem nem guardam a imagem: conferem que o
//! arquivo foi escrito e o apagam.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use aylis_core::{EventArgs, Ui};
use aylis_media::capture::{AudioInput, RecordFormat, RecordOptions};
use aylis_media::*;

fn temp(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("aylis_rec_{}_{name}", std::process::id()))
}

/// Um MP4 com imagem e som, escrito aos poucos, volta pelo leitor do sistema com o tamanho, a
/// duração e as cores (os quadros são sintéticos).
#[cfg(windows)]
#[test]
fn the_incremental_writer_makes_an_mp4_with_picture_and_sound() {
    let path = temp("writer.mp4");
    let (w, h) = (161, 97); // ímpar: o vídeo fica 160x96
    let mut writer = Mp4Writer::create(&path, Some(VideoTrack { width: w, height: h, fps: 10 }), Some(AudioTrack { rate: 48_000, channels: 2 })).unwrap();
    assert_eq!(writer.video_size(), Some((160, 96)));
    for i in 0..20 {
        let rgba: [u8; 4] = if i < 10 { [255, 0, 0, 255] } else { [0, 0, 255, 255] };
        writer.write_video(&rgba.repeat((w * h) as usize), w, h, false, f64::from(i) / 10.0).unwrap();
        // 100 ms de um tom de 440 Hz por quadro.
        let pcm: Vec<i16> = (0..4_800)
            .flat_map(|n| {
                let s = ((std::f64::consts::TAU * 440.0 * f64::from(i * 4_800 + n) / 48_000.0).sin() * 8_000.0) as i16;
                [s, s]
            })
            .collect();
        writer.write_audio(&pcm).unwrap();
    }
    assert!((writer.audio_time() - 2.0).abs() < 1e-9);
    writer.finish().unwrap();
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(&bytes[4..8], b"ftyp");
    let mut decoder = open_video(&MediaSource::File(path.clone())).unwrap();
    let first = decoder.next_frame().expect("primeiro quadro");
    let info = decoder.info();
    assert_eq!((info.width, info.height), (160, 96));
    assert!((info.duration.unwrap() - 2.0).abs() < 0.25, "duração {:?}", info.duration);
    let red = match first.image.source() {
        aylis_core::ImageSource::Bgra { pixels, width, .. } => {
            let i = ((48 * *width + 80) * 4) as usize;
            pixels[i + 2] > 180 && pixels[i] < 80
        }
        _ => false,
    };
    assert!(red, "o primeiro quadro é vermelho");
    let audio = decoder.audio().expect("a trilha de som");
    drop(decoder);
    let mut source = audio().unwrap();
    let mut samples = Vec::new();
    while source.read(&mut samples) && samples.len() < 48_000 * 2 {}
    assert!(samples.iter().any(|s| s.abs() > 0.1), "o som foi gravado");
    drop(source);
    let _ = std::fs::remove_file(path);
}

/// O microfone: pausa (o que entra pausado não fica), canais e os três formatos.
#[test]
fn the_microphone_pauses_and_records_in_each_format() {
    let input = match AudioInput::open("") {
        Ok(i) => i,
        Err(e) => {
            eprintln!("sem microfone aqui: {e}");
            return;
        }
    };
    let formats: &[(RecordFormat, &str, u16)] = &[(RecordFormat::Wav, "mono.wav", 1), (RecordFormat::Wav, "stereo.wav", 2), (RecordFormat::M4a, "voz.m4a", 1), (RecordFormat::Opus, "voz.opus", 1)];
    for &(format, name, channels) in formats {
        input.start_recording();
        std::thread::sleep(Duration::from_millis(500));
        input.pause_recording().unwrap();
        assert!(input.is_recording_paused());
        std::thread::sleep(Duration::from_millis(500));
        input.resume_recording().unwrap();
        std::thread::sleep(Duration::from_millis(500));
        let path = temp(name);
        let result = input.stop_recording_as(&path, RecordOptions { format, channels });
        let supported = match format {
            RecordFormat::M4a => cfg!(windows),
            RecordFormat::Opus => cfg!(feature = "opus"),
            RecordFormat::Wav => true,
        };
        if !supported {
            assert!(result.is_err(), "{name}: sem suporte, o erro");
            continue;
        }
        let seconds = result.unwrap();
        assert!((0.75..1.4).contains(&seconds), "{name}: gravou {seconds:.2} s (sem os 0,5 s pausados)");
        let bytes = std::fs::read(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        match format {
            RecordFormat::Wav => {
                assert_eq!(&bytes[..4], b"RIFF");
                assert_eq!(u16::from_le_bytes([bytes[22], bytes[23]]), channels, "{name}: canais");
            }
            RecordFormat::M4a => assert_eq!(&bytes[4..8], b"ftyp", "{name}"),
            RecordFormat::Opus => assert_eq!(&bytes[..4], b"OggS", "{name}"),
        }
    }
    assert!(input.pause_recording().is_err(), "sem gravar, pausar é erro");
}

/// Roda a fila da tela até `done` ou o prazo.
fn pump(ui: &mut Ui, seconds: f64, mut done: impl FnMut(&mut Ui) -> bool) -> bool {
    let began = Instant::now();
    while began.elapsed().as_secs_f64() < seconds {
        ui.process_posted();
        if done(ui) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    false
}

/// A câmera grava um MP4 com o som do microfone e tira uma foto em JPEG numa thread. A imagem
/// não é aberta: só o começo dos arquivos é conferido, e eles são apagados.
#[test]
fn the_camera_records_a_video_and_takes_a_jpeg_photo() {
    if cameras().is_empty() {
        eprintln!("sem câmera aqui");
        return;
    }
    let mut ui = Ui::new();
    register(&mut ui);
    let root = ui.add_root(aylis_controls::Form::new("f", 320.0, 240.0));
    let camera = ui.add(CameraView::default(), root);
    let events = std::rc::Rc::new(std::cell::RefCell::new(Vec::<(String, String)>::new()));
    for name in ["on_ready", "on_error", "on_recorded", "on_photo"] {
        let events = events.clone();
        ui.on(camera, name, move |_, _, args| {
            let text = match args {
                EventArgs::Text(t) => t.clone(),
                _ => String::new(),
            };
            events.borrow_mut().push((name.to_string(), text));
        });
    }
    ui.set_prop(camera, "active", true).unwrap();
    let has = |events: &std::rc::Rc<std::cell::RefCell<Vec<(String, String)>>>, name: &str| events.borrow().iter().find(|(n, _)| n == name).map(|(_, t)| t.clone());
    if !pump(&mut ui, 15.0, |_| has(&events, "on_ready").is_some() || has(&events, "on_error").is_some()) || has(&events, "on_error").is_some() {
        eprintln!("a câmera não abriu (ocupada por outro app?): {:?}", events.borrow());
        return;
    }
    // A foto em JPEG, numa thread: a tela segue livre e o `on_photo` avisa.
    let photo = temp("foto.jpg");
    CameraView::take_photo(&mut ui, camera, &photo.to_string_lossy()).unwrap();
    assert!(pump(&mut ui, 10.0, |_| has(&events, "on_photo").is_some() || has(&events, "on_error").is_some()), "a foto avisou");
    assert_eq!(has(&events, "on_photo").as_deref(), Some(photo.to_string_lossy().as_ref()), "{:?}", events.borrow());
    let head = std::fs::read(&photo).unwrap();
    let _ = std::fs::remove_file(&photo);
    assert_eq!(&head[..3], &[0xFF, 0xD8, 0xFF], "JPEG");

    // O vídeo, com o som do microfone.
    let video = temp("video.mp4");
    CameraView::start_recording(&mut ui, camera, &video.to_string_lossy()).unwrap();
    let recording = pump(&mut ui, 5.0, |ui| CameraView::is_recording(ui, camera));
    if !recording {
        let _ = std::fs::remove_file(&video);
        if cfg!(windows) {
            panic!("não começou a gravar: {:?}", events.borrow());
        }
        assert!(has(&events, "on_error").is_some(), "fora do Windows, o erro avisa");
        return;
    }
    pump(&mut ui, 1.5, |_| false);
    CameraView::stop_recording(&mut ui, camera);
    assert!(pump(&mut ui, 10.0, |_| has(&events, "on_recorded").is_some() || has(&events, "on_error").is_some()), "o fim avisou");
    assert_eq!(has(&events, "on_recorded").as_deref(), Some(video.to_string_lossy().as_ref()), "{:?}", events.borrow());
    assert!(!CameraView::is_recording(&ui, camera));
    let bytes = std::fs::read(&video).unwrap();
    let _ = std::fs::remove_file(&video);
    assert_eq!(&bytes[4..8], b"ftyp", "MP4");
    assert!(bytes.len() > 10_000, "{} bytes", bytes.len());
    ui.set_prop(camera, "active", false).unwrap();
}
