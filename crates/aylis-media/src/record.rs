//! Gravar o som de uma entrada num arquivo: WAV (aqui mesmo), M4A (o AAC do sistema: o
//! Media Foundation no Windows) e Opus num Ogg (o codificador em Rust da feature `opus`).

use std::path::Path;

use crate::capture::{RecordFormat, RecordOptions, write_wav};

/// Salva `samples` (PCM de 16 bits intercalado, `rate` e `channels` da entrada) no formato e
/// nos canais de `options`. Devolve a duração em segundos.
pub(crate) fn save(path: &Path, samples: &[i16], rate: u32, channels: u16, options: RecordOptions) -> Result<f64, String> {
    let out_channels = if options.channels == 0 { channels } else { options.channels.clamp(1, 2) };
    let samples = remix(samples, channels, out_channels);
    let duration = samples.len() as f64 / (f64::from(rate) * f64::from(out_channels));
    match options.format {
        RecordFormat::Wav => write_wav(path, &samples, rate, out_channels)?,
        RecordFormat::M4a => write_m4a(path, &samples, rate, out_channels)?,
        RecordFormat::Opus => write_opus(path, &samples, rate, out_channels)?,
    }
    Ok(duration)
}

/// Troca a quantidade de canais: a média para menos, a cópia do primeiro para mais.
pub(crate) fn remix(samples: &[i16], from: u16, to: u16) -> Vec<i16> {
    let (from, to) = (from.max(1) as usize, to.max(1) as usize);
    if from == to {
        return samples.to_vec();
    }
    let mut out = Vec::with_capacity(samples.len() / from * to);
    for frame in samples.chunks_exact(from) {
        if to < from {
            // Para mono: a média de todos; para estéreo (de mais canais): os dois primeiros.
            if to == 1 {
                let sum: i32 = frame.iter().map(|&s| i32::from(s)).sum();
                out.push((sum / from as i32) as i16);
            } else {
                out.extend_from_slice(&frame[..to]);
            }
        } else {
            out.extend(frame.iter().copied());
            out.extend(std::iter::repeat_n(frame[from - 1], to - from));
        }
    }
    out
}

/// Muda a taxa (o AAC só aceita 44,1 e 48 kHz; o Opus, 48 kHz).
#[cfg_attr(not(any(windows, feature = "opus")), allow(dead_code))]
pub(crate) fn resample(samples: &[i16], rate: u32, channels: u16, to: u32) -> Vec<i16> {
    if rate == to {
        return samples.to_vec();
    }
    let input: Vec<f32> = samples.iter().map(|&s| f32::from(s) / 32768.0).collect();
    let mut converter = crate::audio::Converter::new(rate, channels, to, channels);
    let mut out = std::collections::VecDeque::new();
    converter.process(&input, &mut out, 1.0);
    out.into_iter().map(|s| (s.clamp(-1.0, 1.0) * 32767.0) as i16).collect()
}

#[cfg(windows)]
fn write_m4a(path: &Path, samples: &[i16], rate: u32, channels: u16) -> Result<(), String> {
    let rate_ok = if rate == 44_100 || rate == 48_000 { rate } else { 48_000 };
    let samples = resample(samples, rate, channels, rate_ok);
    let mut writer = crate::mp4_writer::Mp4Writer::create(path, None, Some(crate::mp4_writer::AudioTrack { rate: rate_ok, channels }))?;
    writer.write_audio(&samples)?;
    writer.finish()
}

#[cfg(not(windows))]
fn write_m4a(path: &Path, _: &[i16], _: u32, _: u16) -> Result<(), String> {
    Err(format!("{}: {}", path.display(), aylis_core::messages::t("o M4A só é gravado no Windows por enquanto (use wav ou opus)")))
}

#[cfg(feature = "opus")]
fn write_opus(path: &Path, samples: &[i16], rate: u32, channels: u16) -> Result<(), String> {
    let samples = resample(samples, rate, channels, 48_000);
    crate::opus::write_ogg_opus(path, &samples, channels)
}

#[cfg(not(feature = "opus"))]
fn write_opus(path: &Path, _: &[i16], _: u32, _: u16) -> Result<(), String> {
    Err(format!("{}: {}", path.display(), aylis_core::messages::t("o Opus precisa da feature `opus` do aylis-media")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remixes_channels() {
        assert_eq!(remix(&[100, 300, -100, -300], 2, 1), vec![200, -200]);
        assert_eq!(remix(&[7, 8], 1, 2), vec![7, 7, 8, 8]);
        assert_eq!(remix(&[1, 2, 3, 4, 5, 6], 3, 2), vec![1, 2, 4, 5]);
        assert_eq!(remix(&[1, 2], 2, 2), vec![1, 2]);
    }

    #[test]
    fn resamples_to_48k() {
        let one_second: Vec<i16> = vec![1000; 16_000];
        let out = resample(&one_second, 16_000, 1, 48_000);
        assert!((out.len() as i64 - 48_000).abs() <= 3, "{}", out.len());
    }
}
