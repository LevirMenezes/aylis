//! `VideoScope`: os escopos da correção de cor, ligados a um `VideoPlayer` (o `source`):
//!
//! - `waveform` (forma de onda): para cada coluna do quadro, onde caem os brilhos (a luma do
//!   BT.709), de baixo (preto) para cima (branco);
//! - `parade`: a forma de onda de cada canal (vermelho, verde e azul), lado a lado;
//! - `vectorscope`: as cores no círculo (Cb e Cr): o centro é o cinza, a distância é a
//!   saturação, o ângulo é o matiz;
//! - `histogram`: quantos pixels em cada brilho (a luma e os três canais).
//!
//! O escopo lê o quadro que o player mostra (já corrigido) e repinta quando ele muda: o player
//! avisa (`VideoPlayer::watch`), e parado nada se mexe. A análise usa no máximo ~150 mil pixels
//! do quadro (de passo em passo), e o resultado fica guardado até o próximo quadro.

use std::cell::RefCell;

use aylis_core::{Brush, Canvas, Color, Component, ComponentId, ControlBase, Image, PaintCtx, PropEnum, RectF, Stroke, properties};

/// Qual escopo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScopeKind {
    #[default]
    Waveform,
    Parade,
    Vectorscope,
    Histogram,
}

impl PropEnum for ScopeKind {
    const NAMES: &'static [&'static str] = &["waveform", "parade", "vectorscope", "histogram"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Waveform, Self::Parade, Self::Vectorscope, Self::Histogram].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Colunas e linhas da forma de onda (e do vetorscópio: um quadrado de `BINS`).
pub const BINS: usize = 256;

/// Quantos pixels do quadro a análise lê, no máximo.
const SAMPLE: usize = 150_000;

/// A luma do BT.709 de um pixel de 8 bits.
fn luma(r: u8, g: u8, b: u8) -> u8 {
    (0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32).round().clamp(0.0, 255.0) as u8
}

/// Os pixels lidos de passo em passo (no máximo [`SAMPLE`]): (x, y, r, g, b).
fn sampled(pixels: &[u8], width: usize, height: usize, rgba: bool) -> impl Iterator<Item = (usize, usize, u8, u8, u8)> + '_ {
    let total = width * height;
    let step = ((total as f32 / SAMPLE as f32).sqrt().ceil() as usize).max(1);
    let (ri, bi) = if rgba { (0, 2) } else { (2, 0) };
    (0..height).step_by(step).flat_map(move |y| {
        (0..width).step_by(step).filter_map(move |x| {
            let i = (y * width + x) * 4;
            let p = pixels.get(i..i + 4)?;
            Some((x, y, p[ri], p[1], p[bi]))
        })
    })
}

/// A forma de onda: as contagens de `BINS` colunas × 256 brilhos (a linha 0 é o brilho 0).
/// `channel`: `None` a luma, `Some(0..3)` o vermelho, o verde ou o azul.
pub fn waveform(pixels: &[u8], width: usize, height: usize, rgba: bool, channel: Option<usize>) -> Vec<u32> {
    let mut counts = vec![0u32; BINS * 256];
    if width == 0 {
        return counts;
    }
    for (x, _, r, g, b) in sampled(pixels, width, height, rgba) {
        let v = match channel {
            None => luma(r, g, b),
            Some(0) => r,
            Some(1) => g,
            _ => b,
        };
        let col = x * BINS / width;
        counts[v as usize * BINS + col] += 1;
    }
    counts
}

/// O vetorscópio: as contagens num quadrado de `BINS` × `BINS` pelo Cb (x) e o Cr (y, de cima
/// para baixo) do BT.709; o centro é o cinza.
pub fn vectorscope(pixels: &[u8], width: usize, height: usize, rgba: bool) -> Vec<u32> {
    let mut counts = vec![0u32; BINS * BINS];
    for (_, _, r, g, b) in sampled(pixels, width, height, rgba) {
        let (r, g, b) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
        let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        let cb = (b - y) / 1.8556;
        let cr = (r - y) / 1.5748;
        let x = (((cb + 0.5) * BINS as f32) as usize).min(BINS - 1);
        let v = (((0.5 - cr) * BINS as f32) as usize).min(BINS - 1);
        counts[v * BINS + x] += 1;
    }
    counts
}

/// O histograma: quantos pixels em cada um dos 256 brilhos, da luma e dos três canais.
pub fn histogram(pixels: &[u8], width: usize, height: usize, rgba: bool) -> [Vec<u32>; 4] {
    let mut h = [vec![0u32; 256], vec![0u32; 256], vec![0u32; 256], vec![0u32; 256]];
    for (_, _, r, g, b) in sampled(pixels, width, height, rgba) {
        h[0][luma(r, g, b) as usize] += 1;
        h[1][r as usize] += 1;
        h[2][g as usize] += 1;
        h[3][b as usize] += 1;
    }
    h
}

/// As contagens numa imagem RGBA de `cols` × `rows` na cor `color`, com a intensidade pela
/// contagem (na escala do logaritmo: um ponto isolado ainda aparece). `flip`: a linha 0 das
/// contagens fica embaixo.
fn density(counts: &[u32], cols: usize, rows: usize, color: Color, flip: bool, into: &mut [u8], at_col: usize, image_cols: usize) {
    let max = counts.iter().copied().max().unwrap_or(0).max(1) as f32;
    let scale = 1.0 / (1.0 + max).ln();
    for v in 0..rows {
        for c in 0..cols {
            let n = counts[v * cols + c];
            if n == 0 {
                continue;
            }
            let row = if flip { rows - 1 - v } else { v };
            let a = ((1.0 + n as f32).ln() * scale).clamp(0.15, 1.0);
            let i = (row * image_cols + at_col + c) * 4;
            // Somado ao que já está (o parade e o histograma juntam os canais).
            into[i] = into[i].max(color.r);
            into[i + 1] = into[i + 1].max(color.g);
            into[i + 2] = into[i + 2].max(color.b);
            into[i + 3] = into[i + 3].max((a * 255.0) as u8);
        }
    }
}

/// O escopo pronto: a imagem de `kind` de um quadro (BGRA ou RGBA), nas cores dadas.
pub fn render(kind: ScopeKind, pixels: &[u8], width: usize, height: usize, rgba: bool, trace: Color) -> Image {
    // A cor de cada canal no parade e no histograma é a do próprio canal: é o que ele mede.
    let channels = [Color::rgb(255, 64, 64), Color::rgb(64, 220, 64), Color::rgb(80, 120, 255)]; // lint-allow: fixed-color
    match kind {
        ScopeKind::Waveform => {
            let mut out = vec![0u8; BINS * 256 * 4];
            density(&waveform(pixels, width, height, rgba, None), BINS, 256, trace, true, &mut out, 0, BINS);
            Image::rgba(BINS as u32, 256, out)
        }
        ScopeKind::Parade => {
            let cols = BINS * 3;
            let mut out = vec![0u8; cols * 256 * 4];
            for (k, color) in channels.iter().enumerate() {
                density(&waveform(pixels, width, height, rgba, Some(k)), BINS, 256, *color, true, &mut out, k * BINS, cols);
            }
            Image::rgba(cols as u32, 256, out)
        }
        ScopeKind::Vectorscope => {
            let mut out = vec![0u8; BINS * BINS * 4];
            density(&vectorscope(pixels, width, height, rgba), BINS, BINS, trace, false, &mut out, 0, BINS);
            Image::rgba(BINS as u32, BINS as u32, out)
        }
        ScopeKind::Histogram => {
            // Uma coluna por brilho; a altura é a contagem (a maior, no alto).
            let h = histogram(pixels, width, height, rgba);
            let rows = 128;
            let mut out = vec![0u8; 256 * rows * 4];
            for (k, bins) in h.iter().enumerate() {
                let color = if k == 0 { trace } else { channels[k - 1] };
                let max = bins.iter().copied().max().unwrap_or(0).max(1) as f32;
                for (x, &n) in bins.iter().enumerate() {
                    let top = ((n as f32 / max) * rows as f32).round() as usize;
                    for y in 0..top.min(rows) {
                        let i = ((rows - 1 - y) * 256 + x) * 4;
                        let a = if k == 0 { 200 } else { 110 };
                        out[i] = out[i].max(color.r);
                        out[i + 1] = out[i + 1].max(color.g);
                        out[i + 2] = out[i + 2].max(color.b);
                        out[i + 3] = out[i + 3].max(a);
                    }
                }
            }
            Image::rgba(256, rows as u32, out)
        }
    }
}

/// Os escopos da correção de cor, como nos editores de vídeo: ligado a um `VideoPlayer` pelo
/// `source`, mostra a forma de onda (`waveform`: o brilho de cada coluna do quadro), o
/// `parade` (a forma de onda do vermelho, do verde e do azul, lado a lado), o vetorscópio
/// (`vectorscope`: o matiz e a saturação no círculo) ou o histograma (`histogram`). Mede o
/// quadro já corrigido (as propriedades `color_*` do player) e acompanha o vídeo, inclusive
/// pausado; parado, não gasta nada.
pub struct VideoScope {
    pub base: ControlBase,
    /// O `VideoPlayer` medido.
    pub source: Option<ComponentId>,
    /// Qual escopo: `waveform`, `parade`, `vectorscope` ou `histogram`.
    pub kind: ScopeKind,
    /// A imagem do último quadro (pelo quadro, o tipo e a cor).
    cache: RefCell<Option<((u64, u64), ScopeKind, Color, Image)>>,
}

impl Default for VideoScope {
    fn default() -> Self {
        Self { base: ControlBase::new(320.0, 200.0), source: None, kind: ScopeKind::Waveform, cache: RefCell::default() }
    }
}

impl VideoScope {
    pub fn new(source: ComponentId, kind: ScopeKind) -> Self {
        Self { source: Some(source), kind, ..Default::default() }
    }
}

impl Component for VideoScope {
    fn class_name(&self) -> &'static str {
        "VideoScope"
    }

    fn control(&self) -> Option<&ControlBase> {
        Some(&self.base)
    }

    fn control_mut(&mut self) -> Option<&mut ControlBase> {
        Some(&mut self.base)
    }

    properties! {
        source: Option<ComponentId> => "Behavior",
        kind: ScopeKind => "Appearance"
    }

    fn notification(&mut self, freed: ComponentId) {
        if self.source == Some(freed) {
            self.source = None;
        }
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let back = ctx.colors.fill.unwrap_or_else(|| ctx.theme.color("surface_variant"));
        canvas.fill_rect(r, 4.0, &Brush::Solid(back));
        let grid = ctx.theme.color("text_muted").with_opacity(0.35);
        let trace = ctx.colors.accent.unwrap_or_else(|| ctx.theme.color("primary"));
        // A grade: os brilhos de 0, 25, 50, 75 e 100% (o vetorscópio, o círculo e a cruz).
        match self.kind {
            ScopeKind::Vectorscope => {
                let side = r.width.min(r.height);
                let c = RectF::new(r.x + (r.width - side) / 2.0, r.y + (r.height - side) / 2.0, side, side);
                canvas.stroke_ellipse(c.inflate(-2.0), &Stroke::new(grid, 1.0));
                canvas.draw_line(aylis_core::PointF::new(c.x + side / 2.0, c.y), aylis_core::PointF::new(c.x + side / 2.0, c.bottom()), &Stroke::new(grid, 1.0));
                canvas.draw_line(aylis_core::PointF::new(c.x, c.y + side / 2.0), aylis_core::PointF::new(c.right(), c.y + side / 2.0), &Stroke::new(grid, 1.0));
            }
            _ => {
                for k in 0..=4 {
                    let y = r.y + r.height * k as f32 / 4.0;
                    canvas.draw_line(aylis_core::PointF::new(r.x, y), aylis_core::PointF::new(r.right(), y), &Stroke::new(grid, 1.0));
                }
            }
        }
        let Some(src) = self.source else { return };
        let Some(player) = ctx.ui.get::<crate::VideoPlayer>(src) else { return };
        player.watch(ctx.id);
        let Some(frame) = crate::VideoPlayer::current_video_frame(ctx.ui, src) else { return };
        let key = crate::video::frame_key(&frame);
        let mut cache = self.cache.borrow_mut();
        let fresh = cache.as_ref().is_some_and(|(k, kind, color, _)| *k == key && *kind == self.kind && *color == trace);
        if !fresh {
            let Some(image) = frame.to_image() else { return };
            let made = match image.source() {
                aylis_core::ImageSource::Rgba { width, height, pixels } => render(self.kind, pixels, *width as usize, *height as usize, true, trace),
                aylis_core::ImageSource::Bgra { width, height, pixels } => render(self.kind, pixels, *width as usize, *height as usize, false, trace),
                aylis_core::ImageSource::Rgba16 { width, height, pixels } => render(self.kind, &aylis_core::rgba16_to_rgba8(pixels), *width as usize, *height as usize, true, trace),
                aylis_core::ImageSource::Encoded(_) => return,
            };
            *cache = Some((key, self.kind, trace, made));
        }
        let Some((_, _, _, image)) = cache.as_ref() else { return };
        let Some(size) = image.known_size() else { return };
        let dest = match self.kind {
            ScopeKind::Vectorscope => {
                let side = r.width.min(r.height);
                RectF::new(r.x + (r.width - side) / 2.0, r.y + (r.height - side) / 2.0, side, side)
            }
            _ => r,
        };
        canvas.draw_image(image, RectF::new(0.0, 0.0, size.width, size.height), dest, 1.0);
    }

    fn paint_is_pure(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Um quadro de 64 × 4: metade esquerda preta, direita branca.
    fn half(width: usize) -> Vec<u8> {
        let mut px = Vec::new();
        for _ in 0..4 {
            for x in 0..width {
                let v = if x < width / 2 { 0 } else { 255 };
                px.extend_from_slice(&[v, v, v, 255]);
            }
        }
        px
    }

    #[test]
    fn the_waveform_puts_each_column_at_its_brightness() {
        let px = half(64);
        let w = waveform(&px, 64, 4, true, None);
        // A primeira coluna (preta) no brilho 0; a última (branca) no 255.
        assert!(w[0] > 0, "o preto embaixo na esquerda");
        let last = 63 * BINS / 64;
        assert!(w[255 * BINS + last] > 0, "o branco em cima na direita");
        assert_eq!(w[255 * BINS], 0, "nada branco na esquerda");
    }

    #[test]
    fn the_vectorscope_and_the_histogram() {
        // Cinza: tudo no centro do vetorscópio; vermelho puro: longe dele.
        let gray: Vec<u8> = (0..16).flat_map(|_| [128u8, 128, 128, 255]).collect();
        let v = vectorscope(&gray, 4, 4, true);
        let center = (BINS / 2) * BINS + BINS / 2;
        assert_eq!(v[center], 16);
        let red: Vec<u8> = (0..16).flat_map(|_| [255u8, 0, 0, 255]).collect();
        let v = vectorscope(&red, 4, 4, true);
        assert_eq!(v[center], 0);
        let h = histogram(&red, 4, 4, true);
        assert_eq!((h[1][255], h[2][0], h[3][0]), (16, 16, 16));
        assert_eq!(h[0][54], 16, "a luma do vermelho puro (0,2126)");
        // BGRA: o mesmo vermelho na outra ordem.
        let red_bgra: Vec<u8> = (0..16).flat_map(|_| [0u8, 0, 255, 255]).collect();
        assert_eq!(histogram(&red_bgra, 4, 4, false)[1][255], 16);
    }

    #[test]
    fn a_huge_frame_is_sampled() {
        let (w, h) = (3840, 2160);
        let px = vec![100u8; w * h * 4];
        let t = std::time::Instant::now();
        let counts = waveform(&px, w, h, true, None);
        let read: u32 = counts.iter().sum();
        assert!(read as usize <= SAMPLE * 2, "lê no máximo ~{SAMPLE} pixels: {read}");
        assert!(t.elapsed() < std::time::Duration::from_millis(500));
    }
}
