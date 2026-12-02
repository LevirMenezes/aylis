//! [`TimeStretch`]: muda a velocidade do som sem mudar o tom (WSOLA), em Rust puro, igual em
//! todas as plataformas.
//!
//! O som sai em pedaços de 20 ms sobrepostos pela metade (janela de Hann de 40 ms). Cada
//! pedaço é tirado da entrada perto de onde o tempo pedido manda (`velocidade` x o passo de
//! saída), deslocado até ±12 ms para o lugar em que ele mais se parece com a continuação
//! natural do anterior: as ondas se emendam em fase, e a voz não fica "metálica".

/// O esticador de tempo de um fluxo (uma taxa e uma quantidade de canais).
pub struct TimeStretch {
    channels: usize,
    rate: f64,
    /// O tamanho da janela, em quadros (par).
    window: usize,
    /// O passo da saída (metade da janela).
    hop: usize,
    /// Quanto o pedaço pode andar para achar o encaixe, em quadros.
    tolerance: usize,
    hann: Vec<f32>,
    /// A entrada ainda não usada (intercalada).
    input: Vec<f32>,
    /// Onde o próximo pedaço deveria começar (quadros, a partir do começo de `input`).
    pos: f64,
    /// O começo do pedaço anterior (para a continuação natural).
    prev: Option<usize>,
    /// A segunda metade do pedaço anterior, já com a janela, esperando a soma.
    tail: Vec<f32>,
}

impl TimeStretch {
    /// A menor e a maior velocidade.
    pub const MIN_RATE: f64 = 0.25;
    pub const MAX_RATE: f64 = 3.0;

    pub fn new(sample_rate: u32, channels: u16) -> Self {
        let channels = channels.max(1) as usize;
        let window = ((f64::from(sample_rate.max(8_000)) * 0.040) as usize) & !1;
        let hop = window / 2;
        let tolerance = (f64::from(sample_rate.max(8_000)) * 0.012) as usize;
        // Hann periódica: com passo da metade, as janelas somam 1.
        let hann = (0..window).map(|i| (0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / window as f64).cos()) as f32).collect();
        Self { channels, rate: 1.0, window, hop, tolerance, hann, input: Vec::new(), pos: 0.0, prev: None, tail: vec![0.0; hop * channels] }
    }

    /// A velocidade (1: a normal; 2: o dobro), entre [`MIN_RATE`](Self::MIN_RATE) e
    /// [`MAX_RATE`](Self::MAX_RATE).
    pub fn set_rate(&mut self, rate: f64) {
        self.rate = if rate.is_finite() { rate.clamp(Self::MIN_RATE, Self::MAX_RATE) } else { 1.0 };
    }

    pub fn rate(&self) -> f64 {
        self.rate
    }

    pub fn channels(&self) -> u16 {
        self.channels as u16
    }

    /// Esquece o que estava no meio (depois de uma busca).
    pub fn reset(&mut self) {
        self.input.clear();
        self.pos = 0.0;
        self.prev = None;
        self.tail.iter_mut().for_each(|s| *s = 0.0);
    }

    /// Recebe `input` (intercalado) e acrescenta em `out` o que já dá para tocar.
    pub fn process(&mut self, input: &[f32], out: &mut Vec<f32>) {
        self.input.extend_from_slice(input);
        let ch = self.channels;
        loop {
            let frames = self.input.len() / ch;
            let target = self.pos.round().max(0.0) as usize;
            if target + self.tolerance + self.window > frames {
                break;
            }
            let start = match self.prev {
                Some(p) => self.best_start(target, p + self.hop),
                None => target,
            };
            let hop = self.hop;
            for i in 0..hop {
                let w = self.hann[i];
                let at = (start + i) * ch;
                for c in 0..ch {
                    out.push(self.tail[i * ch + c] + self.input[at + c] * w);
                }
            }
            for i in 0..hop {
                let w = self.hann[hop + i];
                let at = (start + hop + i) * ch;
                for c in 0..ch {
                    self.tail[i * ch + c] = self.input[at + c] * w;
                }
            }
            self.prev = Some(start);
            self.pos += hop as f64 * self.rate;
            // Joga fora o que nenhum pedaço vai usar mais (de vez em quando, para não mover a
            // memória a cada passo).
            let next = self.pos.round().max(0.0) as usize;
            let drop = start.min(next.saturating_sub(self.tolerance));
            if drop >= self.window * 4 {
                self.input.drain(..drop * ch);
                self.pos -= drop as f64;
                self.prev = Some(start - drop);
            }
        }
    }

    /// O fim do som: toca o que ficou na espera e recomeça.
    pub fn flush(&mut self, out: &mut Vec<f32>) {
        let silence = vec![0.0; (self.tolerance + self.window) * self.channels];
        self.process(&silence, out);
        out.extend_from_slice(&self.tail);
        self.reset();
    }

    /// O começo, entre `target` ± a tolerância, cujo começo mais se parece com o da continuação
    /// natural do pedaço anterior (a correlação normalizada; uma busca grossa e depois a fina).
    fn best_start(&self, target: usize, natural: usize) -> usize {
        let low = target.saturating_sub(self.tolerance);
        let high = target + self.tolerance;
        let len = self.hop;
        let score = |s: usize, step: usize| {
            let (mut dot, mut energy) = (0.0f32, 1e-9f32);
            let mut i = 0;
            while i < len {
                let a = self.mono(s + i);
                dot += a * self.mono(natural + i);
                energy += a * a;
                i += step;
            }
            dot / energy.sqrt()
        };
        let mut best = (target, f32::MIN);
        let mut s = low;
        while s <= high {
            let v = score(s, 4);
            if v > best.1 {
                best = (s, v);
            }
            s += 2;
        }
        let coarse = best.0;
        best.1 = f32::MIN;
        for s in coarse.saturating_sub(2).max(low)..=(coarse + 2).min(high) {
            let v = score(s, 1);
            if v > best.1 {
                best = (s, v);
            }
        }
        best.0
    }

    fn mono(&self, frame: usize) -> f32 {
        let at = frame * self.channels;
        let sum: f32 = self.input[at..at + self.channels].iter().sum();
        sum / self.channels as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Uma "fala" sintética: pulsos glotais a 140 Hz passados por dois formantes (como um
    /// "a"), com a força subindo e descendo em sílabas de 200 ms.
    fn speech(rate: u32, seconds: f64) -> Vec<f32> {
        let n = (f64::from(rate) * seconds) as usize;
        let f0 = 140.0;
        let mut out = Vec::with_capacity(n);
        let (mut y1, mut y2, mut z1, mut z2) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        let resonator = |f: f64, bw: f64| {
            let r = (-std::f64::consts::PI * bw / f64::from(rate)).exp();
            (2.0 * r * (std::f64::consts::TAU * f / f64::from(rate)).cos(), -r * r)
        };
        let (a1, a2) = resonator(800.0, 90.0);
        let (b1, b2) = resonator(1200.0, 110.0);
        let period = f64::from(rate) / f0;
        for i in 0..n {
            let t = i as f64 / f64::from(rate);
            let pulse = if (i as f64 % period) < 1.0 { 1.0 } else { 0.0 };
            let y = pulse + a1 * y1 + a2 * y2;
            y2 = y1;
            y1 = y;
            let z = y + b1 * z1 + b2 * z2;
            z2 = z1;
            z1 = z;
            let syllable = 0.55 + 0.45 * (std::f64::consts::TAU * t / 0.2).sin();
            out.push((z * syllable * 0.02) as f32);
        }
        out
    }

    /// A fundamental pela autocorrelação (entre 60 e 400 Hz), no meio do som.
    fn pitch(samples: &[f32], rate: u32) -> f64 {
        let mid = samples.len() / 2;
        let frame = &samples[mid - 2048..mid + 2048];
        let (min_lag, max_lag) = ((f64::from(rate) / 400.0) as usize, (f64::from(rate) / 60.0) as usize);
        let energy: f32 = frame.iter().map(|s| s * s).sum();
        let mut best = (min_lag, f32::MIN);
        for lag in min_lag..=max_lag {
            let r: f32 = frame[..frame.len() - lag].iter().zip(&frame[lag..]).map(|(a, b)| a * b).sum::<f32>() / energy;
            if r > best.1 {
                best = (lag, r);
            }
        }
        f64::from(rate) / best.0 as f64
    }

    fn stretch(input: &[f32], rate: u32, speed: f64, block: usize) -> Vec<f32> {
        let mut s = TimeStretch::new(rate, 1);
        s.set_rate(speed);
        let mut out = Vec::new();
        for chunk in input.chunks(block) {
            s.process(chunk, &mut out);
        }
        s.flush(&mut out);
        out
    }

    #[test]
    fn speech_at_twice_the_speed_takes_half_the_time_with_the_same_pitch() {
        let rate = 48_000;
        let input = speech(rate, 4.0);
        let original = pitch(&input, rate);
        assert!((original - 140.0).abs() < 3.0, "a fala sintética: {original} Hz");
        for (speed, block) in [(2.0, 1024), (0.5, 777), (1.5, 4096), (3.0, 333), (0.25, 2048)] {
            let out = stretch(&input, rate, speed, block);
            let expected = input.len() as f64 / speed;
            // O fim leva uma janela e a tolerância a mais (o silêncio do `flush`).
            let slack = f64::from(rate) * 0.1;
            assert!((out.len() as f64 - expected).abs() < slack, "{speed}x: {} quadros, esperados {expected}", out.len());
            let p = pitch(&out, rate);
            assert!((p - original).abs() < original * 0.03, "{speed}x: o tom foi de {original:.1} para {p:.1} Hz");
        }
    }

    #[test]
    fn stereo_keeps_the_channels_apart() {
        let rate = 16_000;
        let mono = speech(rate, 1.0);
        let stereo: Vec<f32> = mono.iter().flat_map(|&s| [s, -s]).collect();
        let mut s = TimeStretch::new(rate, 2);
        s.set_rate(1.7);
        let mut out = Vec::new();
        s.process(&stereo, &mut out);
        s.flush(&mut out);
        assert_eq!(out.len() % 2, 0);
        assert!(out.chunks(2).all(|f| (f[0] + f[1]).abs() < 1e-5), "o direito é o esquerdo invertido");
        assert!(out.iter().any(|s| s.abs() > 0.001));
    }

    #[test]
    fn the_rate_is_limited() {
        let mut s = TimeStretch::new(44_100, 2);
        s.set_rate(10.0);
        assert_eq!(s.rate(), TimeStretch::MAX_RATE);
        s.set_rate(0.0);
        assert_eq!(s.rate(), TimeStretch::MIN_RATE);
        s.set_rate(f64::NAN);
        assert_eq!(s.rate(), 1.0);
    }
}
