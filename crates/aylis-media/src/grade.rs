//! A correção de cor do vídeo: uma etapa fixa do [`VideoPlayer`](crate::VideoPlayer), nunca um
//! shader do app (decisão de 29/11). As contas são as mesmas na placa (o shader do
//! `mf.rs`, no Windows) e na CPU (aqui, a reserva de todas as plataformas), para sair igual em
//! todo lugar.
//!
//! A ordem, sobre os valores do sRGB (de 0 a 1):
//! 1. **lift, gamma e gain**, como nos corretores de cor: `(gain × (v + lift × (1 − v)))^(1/gamma)`.
//!    O lift clareia os escuros sem mexer no branco; o gain escala tudo; o gamma curva os meios.
//!    Cada canal tem os seus (as rodas de cor): o lift do canal soma ao geral, e o gamma e o gain
//!    do canal multiplicam os gerais;
//! 2. **a saturação**, pela luma do BT.709 (0: cinza; 1: igual; 2: o dobro);
//! 3. **o LUT 3D** (um arquivo `.cube`, o formato do Resolve e do Premiere), com a interpolação
//!    trilinear, misturado ao resultado de antes por `lut_amount`.

use std::sync::Arc;

/// Um LUT 3D lido de um `.cube`.
#[derive(Clone, Debug, PartialEq)]
pub struct Lut3d {
    /// Quantos pontos por eixo.
    pub size: usize,
    /// As cores de saída, com o vermelho variando mais rápido (a ordem do `.cube`).
    pub data: Vec<[f32; 3]>,
    pub domain_min: [f32; 3],
    pub domain_max: [f32; 3],
}

impl Lut3d {
    /// Lê um `.cube` (`LUT_3D_SIZE`, `DOMAIN_MIN`/`DOMAIN_MAX` e as linhas `r g b`). O LUT 1D
    /// (`LUT_1D_SIZE`) não é aceito: erro.
    pub fn parse_cube(text: &str) -> Result<Self, String> {
        let mut size = 0usize;
        let (mut min, mut max) = ([0.0f32; 3], [1.0f32; 3]);
        let mut data = Vec::new();
        let triple = |rest: &str| -> Result<[f32; 3], String> {
            let v: Vec<f32> = rest.split_whitespace().map(|t| t.parse::<f32>().map_err(|_| format!("número inválido: {t}"))).collect::<Result<_, _>>()?;
            match v[..] {
                [r, g, b] => Ok([r, g, b]),
                _ => Err(format!("esperava três números: {rest}")),
            }
        };
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (word, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
            match word {
                "TITLE" => {}
                "LUT_3D_SIZE" => size = rest.trim().parse().map_err(|_| format!("LUT_3D_SIZE inválido: {rest}"))?,
                "LUT_1D_SIZE" => return Err("o LUT 1D não é aceito: use um LUT 3D (LUT_3D_SIZE)".into()),
                "DOMAIN_MIN" => min = triple(rest)?,
                "DOMAIN_MAX" => max = triple(rest)?,
                "LUT_3D_INPUT_RANGE" => {
                    let v = triple(&format!("{rest} 0")).map(|t| [t[0], t[1]]).ok();
                    if let Some([lo, hi]) = v {
                        (min, max) = ([lo; 3], [hi; 3]);
                    }
                }
                _ if word.starts_with(|c: char| c.is_ascii_digit() || c == '-' || c == '.') => data.push(triple(line)?),
                // Palavras que não conhecemos (de outros programas): passam.
                _ => {}
            }
        }
        if !(2..=256).contains(&size) {
            return Err(format!("LUT_3D_SIZE fora de 2 a 256: {size}"));
        }
        if data.len() != size * size * size {
            return Err(format!("o LUT tem {} cores, e o tamanho {size} pede {}", data.len(), size * size * size));
        }
        Ok(Self { size, data, domain_min: min, domain_max: max })
    }

    /// A cor de saída de `c`, com a interpolação trilinear (as oito vizinhas pelas posições
    /// na lista, sem montar cada canto: é a parte cara da correção na CPU).
    pub fn sample(&self, c: [f32; 3]) -> [f32; 3] {
        let n = self.size;
        let last = (n - 1) as f32;
        let mut base = [0usize; 3];
        let mut f = [0.0f32; 3];
        for k in 0..3 {
            let span = (self.domain_max[k] - self.domain_min[k]).max(f32::EPSILON);
            let t = ((c[k] - self.domain_min[k]) / span).clamp(0.0, 1.0) * last;
            let i = (t as usize).min(n - 2);
            base[k] = i;
            f[k] = t - i as f32;
        }
        let (sg, sb) = (n, n * n);
        let i000 = base[0] + base[1] * sg + base[2] * sb;
        let d = &self.data;
        let (c000, c100, c010, c110) = (d[i000], d[i000 + 1], d[i000 + sg], d[i000 + sg + 1]);
        let (c001, c101, c011, c111) = (d[i000 + sb], d[i000 + sb + 1], d[i000 + sb + sg], d[i000 + sb + sg + 1]);
        let mut out = [0.0f32; 3];
        for k in 0..3 {
            let x00 = c000[k] + (c100[k] - c000[k]) * f[0];
            let x10 = c010[k] + (c110[k] - c010[k]) * f[0];
            let x01 = c001[k] + (c101[k] - c001[k]) * f[0];
            let x11 = c011[k] + (c111[k] - c011[k]) * f[0];
            let y0 = x00 + (x10 - x00) * f[1];
            let y1 = x01 + (x11 - x01) * f[1];
            out[k] = y0 + (y1 - y0) * f[2];
        }
        out
    }
}

/// A correção de um vídeo: o que as propriedades `color_*` do `VideoPlayer` pedem.
#[derive(Clone, Debug, PartialEq)]
pub struct ColorGrade {
    pub lift: f32,
    pub gamma: f32,
    pub gain: f32,
    /// O de cada canal (vermelho, verde, azul): o lift soma ao geral (0: nada), o gamma e o
    /// gain multiplicam os gerais (1: nada).
    pub lift_rgb: [f32; 3],
    pub gamma_rgb: [f32; 3],
    pub gain_rgb: [f32; 3],
    pub saturation: f32,
    pub lut: Option<Arc<Lut3d>>,
    /// Quanto do LUT entra (0: nada; 1: todo).
    pub lut_amount: f32,
}

impl Default for ColorGrade {
    fn default() -> Self {
        Self { lift: 0.0, gamma: 1.0, gain: 1.0, lift_rgb: [0.0; 3], gamma_rgb: [1.0; 3], gain_rgb: [1.0; 3], saturation: 1.0, lut: None, lut_amount: 1.0 }
    }
}

/// A luma do BT.709.
const LUMA: [f32; 3] = [0.2126, 0.7152, 0.0722];

impl ColorGrade {
    /// Não muda nada (o vídeo passa direto, sem custo).
    pub fn is_identity(&self) -> bool {
        (0..3).all(|k| self.channel(k) == (0.0, 1.0, 1.0)) && self.saturation == 1.0 && (self.lut.is_none() || self.lut_amount <= 0.0)
    }

    /// O lift, o gamma e o gain do canal `k` (0 vermelho, 1 verde, 2 azul): o geral com o do
    /// canal.
    pub fn channel(&self, k: usize) -> (f32, f32, f32) {
        (self.lift + self.lift_rgb[k], self.gamma * self.gamma_rgb[k], self.gain * self.gain_rgb[k])
    }

    /// O lift, o gamma e o gain de um valor do canal `k` (a primeira etapa).
    pub fn tone_channel(&self, v: f32, k: usize) -> f32 {
        let (lift, gamma, gain) = self.channel(k);
        let x = (gain * (v + lift * (1.0 - v))).max(0.0);
        if gamma == 1.0 || gamma <= 0.0 { x } else { x.powf(1.0 / gamma) }
    }

    /// O lift, o gamma e o gain gerais de um valor (sem os dos canais).
    pub fn tone(&self, v: f32) -> f32 {
        let x = (self.gain * (v + self.lift * (1.0 - v))).max(0.0);
        if self.gamma == 1.0 || self.gamma <= 0.0 { x } else { x.powf(1.0 / self.gamma) }
    }

    /// A cor corrigida (a referência: a placa e a CPU seguem esta conta). `c` e o resultado
    /// nos valores do sRGB; o resultado não é cortado em 0..1 (o vídeo HDR passa do 1).
    pub fn apply(&self, c: [f32; 3]) -> [f32; 3] {
        let t = [self.tone_channel(c[0], 0), self.tone_channel(c[1], 1), self.tone_channel(c[2], 2)];
        let luma = t[0] * LUMA[0] + t[1] * LUMA[1] + t[2] * LUMA[2];
        let s = self.saturation;
        let mut out = [luma + (t[0] - luma) * s, luma + (t[1] - luma) * s, luma + (t[2] - luma) * s];
        if let Some(lut) = self.lut.as_ref().filter(|_| self.lut_amount > 0.0) {
            let l = lut.sample(out);
            let a = self.lut_amount.min(1.0);
            for k in 0..3 {
                out[k] += (l[k] - out[k]) * a;
            }
        }
        out
    }

    /// O quadro corrigido (a CPU): pixels BGRA ou RGBA de 8 bits; um arquivo de imagem passa
    /// como está.
    pub fn apply_image(&self, image: &aylis_core::Image) -> aylis_core::Image {
        use aylis_core::{Image, ImageSource};
        match image.source() {
            ImageSource::Bgra { width, height, pixels } => {
                let mut px = pixels.clone();
                self.apply_pixels(&mut px, false);
                Image::bgra(*width, *height, px)
            }
            ImageSource::Rgba { width, height, pixels } => {
                let mut px = pixels.clone();
                self.apply_pixels(&mut px, true);
                Image::rgba(*width, *height, px)
            }
            // Um quadro de vídeo nunca vem em 16 bits; se vier, a correção vai sobre os 8.
            ImageSource::Rgba16 { width, height, pixels } => {
                let mut px = aylis_core::rgba16_to_rgba8(pixels);
                self.apply_pixels(&mut px, true);
                Image::rgba(*width, *height, px)
            }
            ImageSource::Encoded(_) => image.clone(),
        }
    }

    /// Corrige pixels BGRA de 8 bits no lugar (a CPU). O lift, o gamma e o gain vão por uma
    /// tabela de 256 valores; a saturação e o LUT, pixel a pixel, em várias threads fora do
    /// navegador.
    pub fn apply_bgra(&self, pixels: &mut [u8]) {
        self.apply_pixels(pixels, false);
    }

    /// Como o [`apply_bgra`](Self::apply_bgra), na ordem RGBA (`rgba`) ou BGRA.
    pub fn apply_pixels(&self, pixels: &mut [u8], rgba: bool) {
        let (ri, bi) = if rgba { (0, 2) } else { (2, 0) };
        if self.is_identity() {
            return;
        }
        // Uma tabela por canal (as rodas de cor podem ser diferentes).
        let tables: [Vec<f32>; 3] = [0, 1, 2].map(|k| (0..256).map(|i| self.tone_channel(i as f32 / 255.0, k)).collect());
        let [tr, tg, tb] = &tables;
        let simple = self.saturation == 1.0 && (self.lut.is_none() || self.lut_amount <= 0.0);
        let to8 = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        let work = |chunk: &mut [u8]| {
            for p in chunk.chunks_exact_mut(4) {
                let (r, g, b) = (tr[p[ri] as usize], tg[p[1] as usize], tb[p[bi] as usize]);
                if simple {
                    (p[ri], p[1], p[bi]) = (to8(r), to8(g), to8(b));
                    continue;
                }
                // A saturação e o LUT sobre o resultado do lift/gamma/gain (o mesmo do `apply`).
                let luma = r * LUMA[0] + g * LUMA[1] + b * LUMA[2];
                let s = self.saturation;
                let mut out = [luma + (r - luma) * s, luma + (g - luma) * s, luma + (b - luma) * s];
                if let Some(lut) = self.lut.as_ref().filter(|_| self.lut_amount > 0.0) {
                    let l = lut.sample(out);
                    let a = self.lut_amount.min(1.0);
                    for k in 0..3 {
                        out[k] += (l[k] - out[k]) * a;
                    }
                }
                (p[ri], p[1], p[bi]) = (to8(out[0]), to8(out[1]), to8(out[2]));
            }
        };
        #[cfg(not(target_arch = "wasm32"))]
        {
            let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(16);
            let rows = (pixels.len() / 4).div_ceil(threads).max(1) * 4;
            if threads > 1 && pixels.len() > 256 * 1024 {
                std::thread::scope(|s| {
                    for chunk in pixels.chunks_mut(rows) {
                        s.spawn(|| work(chunk));
                    }
                });
                return;
            }
        }
        work(pixels);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Um LUT que troca o vermelho pelo azul (a identidade com os canais girados).
    fn swap_cube(n: usize) -> String {
        let mut s = format!("TITLE \"troca\"\n# comentário\nLUT_3D_SIZE {n}\n");
        for b in 0..n {
            for g in 0..n {
                for r in 0..n {
                    let f = |v: usize| v as f32 / (n - 1) as f32;
                    s.push_str(&format!("{} {} {}\n", f(b), f(g), f(r)));
                }
            }
        }
        s
    }

    #[test]
    fn a_cube_file_is_read_and_sampled() {
        let lut = Lut3d::parse_cube(&swap_cube(17)).unwrap();
        assert_eq!(lut.size, 17);
        let out = lut.sample([0.9, 0.5, 0.1]);
        for (a, b) in out.iter().zip([0.1, 0.5, 0.9]) {
            assert!((a - b).abs() < 1e-5, "{out:?}");
        }
        assert!(Lut3d::parse_cube("LUT_1D_SIZE 4\n0 0 0\n").is_err());
        assert!(Lut3d::parse_cube("LUT_3D_SIZE 2\n0 0 0\n").is_err(), "faltam cores");
    }

    #[test]
    fn lift_gamma_gain_and_saturation() {
        let g = ColorGrade { lift: 0.1, ..Default::default() };
        assert!((g.tone(0.0) - 0.1).abs() < 1e-6 && (g.tone(1.0) - 1.0).abs() < 1e-6, "o lift clareia o preto e deixa o branco");
        let g = ColorGrade { gain: 0.5, ..Default::default() };
        assert!((g.tone(1.0) - 0.5).abs() < 1e-6);
        let g = ColorGrade { gamma: 2.0, ..Default::default() };
        assert!((g.tone(0.25) - 0.5).abs() < 1e-6, "o gamma 2 levanta os meios");
        let g = ColorGrade { saturation: 0.0, ..Default::default() };
        let c = g.apply([1.0, 0.0, 0.0]);
        assert!((c[0] - c[1]).abs() < 1e-6 && (c[1] - c[2]).abs() < 1e-6, "sem saturação, cinza");
        assert!(ColorGrade::default().is_identity());
        // A roda do canal: só o azul ganha lift.
        let g = ColorGrade { lift_rgb: [0.0, 0.0, 0.2], ..Default::default() };
        assert!(!g.is_identity());
        assert_eq!(g.apply([0.0, 0.0, 0.0]), [0.0, 0.0, 0.2]);
    }

    /// A CPU (BGRA de 8 bits) dá o mesmo que a referência, arredondado.
    #[test]
    fn the_cpu_path_matches_the_reference() {
        let lut = Arc::new(Lut3d::parse_cube(&swap_cube(9)).unwrap());
        let g = ColorGrade { lift: 0.05, gamma: 1.2, gain: 0.9, lift_rgb: [0.02, 0.0, -0.03], gamma_rgb: [1.0, 1.1, 0.9], gain_rgb: [1.05, 1.0, 0.95], saturation: 1.3, lut: Some(lut), lut_amount: 0.7 };
        let mut px: Vec<u8> = (0..4096u32).flat_map(|i| [(i * 7 % 256) as u8, (i * 13 % 256) as u8, (i * 29 % 256) as u8, 255]).collect();
        let original = px.clone();
        g.apply_bgra(&mut px);
        for (o, p) in original.chunks(4).zip(px.chunks(4)) {
            let want = g.apply([o[2] as f32 / 255.0, o[1] as f32 / 255.0, o[0] as f32 / 255.0]);
            let to8 = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as i32;
            assert!((p[2] as i32 - to8(want[0])).abs() <= 1 && (p[1] as i32 - to8(want[1])).abs() <= 1 && (p[0] as i32 - to8(want[2])).abs() <= 1);
            assert_eq!(p[3], 255);
        }
    }
}

/// A curva de um vídeo HDR, para o mapeamento de tons ([`hdr_to_sdr`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HdrTransfer {
    /// SMPTE ST 2084 (o HDR10).
    Pq,
    /// ARIB STD-B67 (o HLG, da TV).
    Hlg,
}

impl HdrTransfer {
    /// Os nits (do monitor) de um valor `e` da curva (0 a 1).
    pub fn nits(self, e: f32) -> f32 {
        let e = e.clamp(0.0, 1.0);
        match self {
            HdrTransfer::Pq => {
                let (m1, m2, c1, c2, c3) = (0.159_301_76, 78.843_75, 0.835_937_5, 18.851_563, 18.6875);
                let p = e.powf(1.0 / m2);
                ((p - c1).max(0.0) / (c2 - c3 * p)).powf(1.0 / m1) * 10_000.0
            }
            HdrTransfer::Hlg => {
                // A curva inversa do HLG (a cena) e o OOTF de um monitor de 1000 nits (gama 1,2).
                let (a, b, c) = (0.178_832_77, 0.284_668_92, 0.559_910_7);
                let scene = if e <= 0.5 { e * e / 3.0 } else { (((e - c) / a).exp() + b) / 12.0 };
                1000.0 * scene.powf(1.2)
            }
        }
    }
}

/// O vídeo HDR mostrado numa tela comum (o SDR): os valores RGBA de 8 bits com a curva dele, nas
/// cores do BT.2020, vão para o sRGB do BT.709, com o mapeamento de tons. O branco de referência
/// do HDR (203 nits, o BT.2408) vira o branco da tela; até 80% dele fica como está, e o que passa
/// é comprimido aos poucos até o pico, sem cortar seco. Sem isso, o vídeo PQ saía lavado e
/// apagado. A mesma conta para quem não tem a do sistema (o GStreamer).
pub fn hdr_to_sdr(pixels: &mut [u8], transfer: HdrTransfer, rgba: bool) {
    // As 256 entradas da curva, em múltiplos do branco de referência (203 nits).
    let lin: Vec<f32> = (0..256).map(|i| transfer.nits(i as f32 / 255.0) / REFERENCE_WHITE).collect();
    // O sRGB de saída por uma tabela de 4096 passos do linear (0 a 1).
    let enc: Vec<u8> = (0..4096)
        .map(|i| {
            let v = i as f32 / 4095.0;
            let e = if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
            (e * 255.0).round() as u8
        })
        .collect();
    let (ri, bi) = if rgba { (0, 2) } else { (2, 0) };
    for p in pixels.chunks_exact_mut(4) {
        let (r, g, b) = (lin[p[ri] as usize], lin[p[1] as usize], lin[p[bi] as usize]);
        // Do BT.2020 para o BT.709 (as cores fora do 709 são cortadas).
        let r7 = 1.660_491 * r - 0.587_641 * g - 0.072_85 * b;
        let g7 = -0.124_551 * r + 1.132_9 * g - 0.008_349 * b;
        let b7 = -0.018_151 * r - 0.100_579 * g + 1.118_73 * b;
        let m = r7.max(g7).max(b7).max(1e-6);
        let k = tone_map(m) / m;
        let to = |v: f32| enc[((v * k).clamp(0.0, 1.0) * 4095.0) as usize];
        (p[ri], p[1], p[bi]) = (to(r7), to(g7), to(b7));
    }
}

/// O branco de referência do HDR em nits (o BT.2408): vira o branco da tela comum.
const REFERENCE_WHITE: f32 = 203.0;

/// A compressão dos claros: até `KNEE` como está; acima, a curva que chega a 1 sem quebra (a
/// derivada é 1 no joelho).
fn tone_map(m: f32) -> f32 {
    const KNEE: f32 = 0.8;
    if m <= KNEE {
        return m;
    }
    let over = m - KNEE;
    KNEE + over / (1.0 + over / (1.0 - KNEE))
}

#[cfg(test)]
mod hdr_tests {
    use super::*;

    #[test]
    fn the_hdr_curves_reach_their_nits() {
        assert!((HdrTransfer::Pq.nits(1.0) - 10_000.0).abs() < 1.0);
        // O PQ de 100 nits é ~0,508.
        assert!((HdrTransfer::Pq.nits(0.508) - 100.0).abs() < 3.0, "{}", HdrTransfer::Pq.nits(0.508));
        assert!((HdrTransfer::Hlg.nits(1.0) - 1000.0).abs() < 5.0);
        assert_eq!(HdrTransfer::Pq.nits(0.0), 0.0);
    }

    /// O branco de referência no PQ (203 nits, ~0,58) sai quase branco; o pico (1000 nits) não
    /// passa do branco; o preto fica preto.
    #[test]
    fn hdr_maps_to_sdr() {
        let white_pq = (0.58f32 * 255.0).round() as u8;
        let peak_pq = (0.752f32 * 255.0).round() as u8;
        let mut px = vec![white_pq, white_pq, white_pq, 255, peak_pq, peak_pq, peak_pq, 255, 0, 0, 0, 255];
        hdr_to_sdr(&mut px, HdrTransfer::Pq, true);
        assert!(px[0] > 235 && px[0] == px[1] && px[1] == px[2], "o branco de referência: {:?}", &px[..4]);
        assert!(px[4] >= px[0], "o pico mais claro que o branco do SDR");
        assert_eq!(&px[8..11], &[0, 0, 0]);
        assert_eq!(px[3], 255);
    }
}
