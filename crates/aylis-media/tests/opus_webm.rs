//! O Opus dentro de um WebM (o som de um vídeo do navegador ou de uma mensagem de voz) toca pelo
//! Symphonia com a feature `opus`. O WebM é montado aqui, com os pacotes do codificador.

use aylis_media::{AudioSource, SymphoniaSource};

/// Um elemento EBML: o id (já com o marcador de tamanho dele) e o tamanho em 8 bytes.
fn element(id: &[u8], body: &[u8]) -> Vec<u8> {
    let mut out = id.to_vec();
    out.push(0x01);
    out.extend_from_slice(&(body.len() as u64).to_be_bytes()[1..]);
    out.extend_from_slice(body);
    out
}

fn uint(id: &[u8], value: u64) -> Vec<u8> {
    element(id, &value.to_be_bytes())
}

fn float(id: &[u8], value: f64) -> Vec<u8> {
    element(id, &value.to_be_bytes())
}

/// Um WebM só com a trilha de Opus (48 kHz, `channels`) e os `packets` de 20 ms.
fn webm(packets: &[Vec<u8>], channels: u8) -> Vec<u8> {
    let mut head = b"OpusHead".to_vec();
    head.extend_from_slice(&[1, channels]);
    head.extend_from_slice(&312u16.to_le_bytes());
    head.extend_from_slice(&48_000u32.to_le_bytes());
    head.extend_from_slice(&[0, 0, 0]);
    let header = [
        uint(&[0x42, 0x86], 1),
        uint(&[0x42, 0xF7], 1),
        uint(&[0x42, 0xF2], 4),
        uint(&[0x42, 0xF3], 8),
        element(&[0x42, 0x82], b"webm"),
        uint(&[0x42, 0x87], 4),
        uint(&[0x42, 0x85], 2),
    ]
    .concat();
    let info = element(&[0x15, 0x49, 0xA9, 0x66], &[uint(&[0x2A, 0xD7, 0xB1], 1_000_000), float(&[0x44, 0x89], packets.len() as f64 * 20.0)].concat());
    let audio = element(&[0xE1], &[float(&[0xB5], 48_000.0), uint(&[0x9F], u64::from(channels))].concat());
    let entry = element(
        &[0xAE],
        &[
            uint(&[0xD7], 1),
            uint(&[0x73, 0xC5], 1),
            uint(&[0x83], 2),
            element(&[0x86], b"A_OPUS"),
            element(&[0x63, 0xA2], &head),
            uint(&[0x56, 0xAA], 6_500_000),
            audio,
        ]
        .concat(),
    );
    let tracks = element(&[0x16, 0x54, 0xAE, 0x6B], &entry);
    let mut cluster = uint(&[0xE7], 0);
    for (i, p) in packets.iter().enumerate() {
        let mut block = vec![0x81];
        block.extend_from_slice(&((i * 20) as i16).to_be_bytes());
        block.push(0x80);
        block.extend_from_slice(p);
        cluster.extend(element(&[0xA3], &block));
    }
    let cluster = element(&[0x1F, 0x43, 0xB6, 0x75], &cluster);
    let segment = element(&[0x18, 0x53, 0x80, 0x67], &[info, tracks, cluster].concat());
    [element(&[0x1A, 0x45, 0xDF, 0xA3], &header), segment].concat()
}

#[test]
fn opus_in_webm_plays() {
    // 1 s de um lá (440 Hz), mono, em pacotes de 20 ms.
    let mut encoder = opus_rs::OpusEncoder::new(48_000, 1, opus_rs::Application::Audio).unwrap();
    encoder.bitrate_bps = 48_000;
    let mut packets = Vec::new();
    let mut out = vec![0u8; 4_000];
    for f in 0..50 {
        let frame: Vec<f32> = (0..960).map(|i| ((std::f64::consts::TAU * 440.0 * f64::from(f * 960 + i) / 48_000.0).sin() * 0.4) as f32).collect();
        let n = encoder.encode(&frame, 960, &mut out).unwrap();
        packets.push(out[..n].to_vec());
    }
    let mut source = SymphoniaSource::open(webm(&packets, 1), Some("webm")).expect("o WebM abre");
    assert_eq!(source.sample_rate(), 48_000);
    let mut samples = Vec::new();
    while source.read(&mut samples) {}
    assert_eq!(source.channels(), 1);
    let seconds = samples.len() as f64 / 48_000.0;
    assert!((0.9..1.05).contains(&seconds), "{seconds:.3} s");
    let middle = &samples[samples.len() / 4..samples.len() * 3 / 4];
    let crossings = middle.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
    let hz = crossings as f64 / (middle.len() as f64 / 48_000.0);
    assert!((hz - 440.0).abs() < 6.0, "{hz:.1} Hz");
}
