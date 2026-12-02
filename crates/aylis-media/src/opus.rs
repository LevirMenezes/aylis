//! Opus (feature `opus`): o decodificador do `opus-rs` (Rust puro) dentro do Symphonia, para
//! tocar `.opus`/`.ogg` e o som do WebM, e a gravação em Ogg Opus (RFC 7845).

use std::path::Path;
use std::sync::OnceLock;

use symphonia::core::audio::{AsAudioBufferRef, AudioBuffer, AudioBufferRef, Channels, Signal, SignalSpec};
use symphonia::core::codecs::{CODEC_TYPE_OPUS, CodecDescriptor, CodecParameters, CodecRegistry, Decoder, DecoderOptions, FinalizeResult};
use symphonia::core::errors::{Error, Result, unsupported_error};
use symphonia::core::formats::Packet;
use symphonia::core::support_codec;

/// O maior pacote de Opus: 120 ms a 48 kHz.
const MAX_FRAMES: usize = 5_760;

/// Os codecs do Symphonia com o Opus junto (no lugar do `symphonia::default::get_codecs`).
pub(crate) fn codecs() -> &'static CodecRegistry {
    static REGISTRY: OnceLock<CodecRegistry> = OnceLock::new();
    REGISTRY.get_or_init(|| {
        let mut registry = CodecRegistry::new();
        symphonia::default::register_enabled_codecs(&mut registry);
        registry.register_all::<OpusDecoder>();
        registry
    })
}

/// O decodificador de Opus para o Symphonia (mono e estéreo; o Opus multicanal fica de fora).
pub struct OpusDecoder {
    decoder: opus_rs::OpusDecoder,
    params: CodecParameters,
    channels: usize,
    pcm: Vec<f32>,
    buffer: AudioBuffer<f32>,
}

impl Decoder for OpusDecoder {
    fn try_new(params: &CodecParameters, _: &DecoderOptions) -> Result<Self> {
        // Os canais: do cabeçalho OpusHead (o Ogg e o CodecPrivate do WebM), senão do contêiner
        // (o WebM diz só o layout).
        let head = params.extra_data.as_deref().filter(|d| d.len() >= 10 && d.starts_with(b"OpusHead"));
        let channels = head
            .map(|d| usize::from(d[9]))
            .or_else(|| params.channels.map(|c| c.count()))
            .or_else(|| params.channel_layout.map(|l| l.into_channels().count()))
            .unwrap_or(2);
        if !(1..=2).contains(&channels) {
            return unsupported_error("opus: só mono e estéreo");
        }
        let decoder = opus_rs::OpusDecoder::new(48_000, channels).map_err(|e| Error::DecodeError(e))?;
        let layout = if channels == 1 { Channels::FRONT_LEFT } else { Channels::FRONT_LEFT | Channels::FRONT_RIGHT };
        let mut params = params.clone();
        params.with_sample_rate(48_000).with_channels(layout);
        Ok(Self {
            decoder,
            params,
            channels,
            pcm: vec![0.0; MAX_FRAMES * channels],
            buffer: AudioBuffer::new(MAX_FRAMES as u64, SignalSpec::new(48_000, layout)),
        })
    }

    fn supported_codecs() -> &'static [CodecDescriptor] {
        &[support_codec!(CODEC_TYPE_OPUS, "opus", "Opus (opus-rs)")]
    }

    fn reset(&mut self) {
        if let Ok(d) = opus_rs::OpusDecoder::new(48_000, self.channels) {
            self.decoder = d;
        }
    }

    fn codec_params(&self) -> &CodecParameters {
        &self.params
    }

    fn decode(&mut self, packet: &Packet) -> Result<AudioBufferRef<'_>> {
        let n = self.decoder.decode(&packet.data, MAX_FRAMES, &mut self.pcm).map_err(|e| Error::DecodeError(e))?;
        let n = n.min(MAX_FRAMES);
        self.buffer.clear();
        self.buffer.render_reserved(Some(n));
        let ch = self.channels;
        for c in 0..ch {
            let plane = self.buffer.chan_mut(c);
            for (i, s) in plane.iter_mut().enumerate() {
                *s = self.pcm[i * ch + c];
            }
        }
        self.buffer.trim(packet.trim_start() as usize, packet.trim_end() as usize);
        Ok(self.buffer.as_audio_buffer_ref())
    }

    fn finalize(&mut self) -> FinalizeResult {
        FinalizeResult::default()
    }

    fn last_decoded(&self) -> AudioBufferRef<'_> {
        self.buffer.as_audio_buffer_ref()
    }
}

// ---------------------------------------------------------------------------
// Gravar em Ogg Opus

/// O CRC das páginas do Ogg (polinômio 0x04C11DB7, sem reflexão).
fn ogg_crc(data: &[u8]) -> u32 {
    static TABLE: OnceLock<[u32; 256]> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        let mut t = [0u32; 256];
        for (i, v) in t.iter_mut().enumerate() {
            let mut r = (i as u32) << 24;
            for _ in 0..8 {
                r = if r & 0x8000_0000 != 0 { (r << 1) ^ 0x04C1_1DB7 } else { r << 1 };
            }
            *v = r;
        }
        t
    });
    data.iter().fold(0u32, |crc, &b| (crc << 8) ^ table[((crc >> 24) as u8 ^ b) as usize])
}

/// Escreve as páginas do Ogg de um fluxo só.
struct OggWriter {
    out: Vec<u8>,
    serial: u32,
    sequence: u32,
}

impl OggWriter {
    /// Uma página com `packets` inteiros; `flags`: 2 começo, 4 fim.
    fn page(&mut self, packets: &[&[u8]], granule: u64, flags: u8) {
        let mut lacing = Vec::new();
        for p in packets {
            lacing.extend(std::iter::repeat_n(255u8, p.len() / 255));
            lacing.push((p.len() % 255) as u8);
        }
        let start = self.out.len();
        self.out.extend_from_slice(b"OggS");
        self.out.push(0);
        self.out.push(flags);
        self.out.extend_from_slice(&granule.to_le_bytes());
        self.out.extend_from_slice(&self.serial.to_le_bytes());
        self.out.extend_from_slice(&self.sequence.to_le_bytes());
        self.out.extend_from_slice(&[0; 4]);
        self.out.push(lacing.len() as u8);
        self.out.extend_from_slice(&lacing);
        for p in packets {
            self.out.extend_from_slice(p);
        }
        let crc = ogg_crc(&self.out[start..]);
        self.out[start + 22..start + 26].copy_from_slice(&crc.to_le_bytes());
        self.sequence += 1;
    }
}

/// O atraso do codificador a 48 kHz (o "pre-skip" do cabeçalho).
const PRE_SKIP: u16 = 312;

/// Codifica `samples` (PCM de 16 bits intercalado, 48 kHz, 1 ou 2 canais) em Ogg Opus.
pub(crate) fn write_ogg_opus(path: &Path, samples: &[i16], channels: u16) -> std::result::Result<(), String> {
    let ch = channels.clamp(1, 2) as usize;
    let mut encoder = opus_rs::OpusEncoder::new(48_000, ch, opus_rs::Application::Audio).map_err(|e| format!("opus: {e}"))?;
    // 48 kbps em mono, 96 em estéreo: a voz fica limpa, e a música também.
    encoder.bitrate_bps = 48_000 * ch as i32;
    let mut ogg = OggWriter { out: Vec::new(), serial: 0x4179_6C73, sequence: 0 };
    let mut head = Vec::with_capacity(19);
    head.extend_from_slice(b"OpusHead");
    head.push(1);
    head.push(ch as u8);
    head.extend_from_slice(&PRE_SKIP.to_le_bytes());
    head.extend_from_slice(&48_000u32.to_le_bytes());
    head.extend_from_slice(&0i16.to_le_bytes());
    head.push(0);
    ogg.page(&[&head], 0, 2);
    let vendor = b"Aylis";
    let mut tags = Vec::new();
    tags.extend_from_slice(b"OpusTags");
    tags.extend_from_slice(&(vendor.len() as u32).to_le_bytes());
    tags.extend_from_slice(vendor);
    tags.extend_from_slice(&0u32.to_le_bytes());
    ogg.page(&[&tags], 0, 0);
    // Quadros de 20 ms; o último completado com silêncio (o granule do fim corta).
    const FRAME: usize = 960;
    let total = samples.len() / ch;
    let mut packets: Vec<Vec<u8>> = Vec::new();
    let mut input = vec![0.0f32; FRAME * ch];
    let mut packet = vec![0u8; 4_000];
    let mut granule = u64::from(PRE_SKIP);
    let frames = total.div_ceil(FRAME).max(1);
    for f in 0..frames {
        input.iter_mut().for_each(|s| *s = 0.0);
        let from = f * FRAME * ch;
        let to = ((f + 1) * FRAME * ch).min(samples.len());
        for (i, s) in samples[from.min(to)..to].iter().enumerate() {
            input[i] = f32::from(*s) / 32768.0;
        }
        let n = encoder.encode(&input, FRAME, &mut packet).map_err(|e| format!("opus: {e}"))?;
        packets.push(packet[..n].to_vec());
        let last = f + 1 == frames;
        granule = if last { u64::from(PRE_SKIP) + total as u64 } else { granule + FRAME as u64 };
        // Uma página por segundo (50 pacotes), ou no fim.
        if packets.len() == 50 || last {
            let refs: Vec<&[u8]> = packets.iter().map(Vec::as_slice).collect();
            ogg.page(&refs, granule, if last { 4 } else { 0 });
            packets.clear();
        }
    }
    std::fs::write(path, ogg.out).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use crate::audio::AudioSource;

    #[test]
    fn the_ogg_crc_matches_the_reference() {
        // O CRC-32/MPEG-2 sem o xor final (o do Ogg) da sequência de conferência.
        assert_eq!(super::ogg_crc(b""), 0);
        assert_eq!(super::ogg_crc(b"123456789"), 0x89A1_897F);
    }

    /// Um lá (440 Hz) gravado em Ogg Opus volta pelo Symphonia com a duração e o tom.
    #[test]
    fn an_ogg_opus_recording_plays_back() {
        let seconds = 1.5;
        let n = (48_000.0 * seconds) as usize;
        let tone: Vec<i16> = (0..n).flat_map(|i| {
            let s = ((std::f64::consts::TAU * 440.0 * i as f64 / 48_000.0).sin() * 12_000.0) as i16;
            [s, s]
        }).collect();
        let path = std::env::temp_dir().join(format!("aylis_opus_{}.opus", std::process::id()));
        super::write_ogg_opus(&path, &tone, 2).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[..4], b"OggS");
        assert!(bytes.len() < n * 4 / 8, "comprimido: {} bytes", bytes.len());
        let mut source = crate::SymphoniaSource::open_file(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!((source.sample_rate(), source.channels()), (48_000, 2));
        let mut out = Vec::new();
        while source.read(&mut out) {}
        let frames = out.len() / 2;
        assert!((frames as f64 - n as f64).abs() < 48_000.0 * 0.03, "{frames} quadros, esperados {n}");
        // O tom: as passagens por zero do canal esquerdo no meio.
        let left: Vec<f32> = out.chunks(2).map(|f| f[0]).collect();
        let middle = &left[frames / 4..frames * 3 / 4];
        let crossings = middle.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
        let hz = crossings as f64 / (middle.len() as f64 / 48_000.0);
        assert!((hz - 440.0).abs() < 5.0, "{hz} Hz");
    }
}
