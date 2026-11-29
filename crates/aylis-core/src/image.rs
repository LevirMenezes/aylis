//! Imagens para desenhar no [`Canvas`](crate::Canvas): um arquivo codificado (PNG, JPEG,
//! WebP, GIF...) ou pixels RGBA prontos (um quadro de vídeo, uma imagem gerada).
//!
//! O core não decodifica nada: guarda os bytes e um identificador único; cada
//! implementação de `Canvas` decodifica e guarda em cache pelo [`Image::id`]. Uma `Image`
//! é barata de clonar e pode ir para outra thread (um decodificador de vídeo, por exemplo).

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, Weak};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::geometry::SizeF;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// As imagens dos arquivos do app em uso, pelo caminho ([`Image::shared_file`]).
static SHARED_FILES: LazyLock<Mutex<HashMap<String, Weak<ImageData>>>> = LazyLock::new(Mutex::default);

/// O maior lado de uma imagem: o tamanho máximo de textura das placas de vídeo (Direct3D 11);
/// acima disso o renderizador não desenha num bitmap só.
pub const MAX_IMAGE_SIDE: u32 = 16_384;
/// A maior área de uma imagem (100 megapixels, cerca de 400 MB em RGBA).
pub const MAX_IMAGE_PIXELS: u64 = 100_000_000;

/// Os bytes em base64 (o alfabeto padrão, com `=`): os pixels que um método devolve pelo
/// protocolo, que só leva texto (`render_rgba`).
pub fn encode_base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, b)| n | (*b as u32) << (16 - 8 * i));
        for i in 0..4 {
            out.push(if i <= chunk.len() { ABC[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

/// O contrário de [`encode_base64`]: os bytes de um texto base64 (o padrão ou o de URL, com ou
/// sem `=`, ignorando espaços e quebras). `None` com um caractere fora do alfabeto.
pub fn decode_base64(text: &str) -> Option<Vec<u8>> {
    let value = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        } as u32)
    };
    let clean: Vec<u8> = text.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=').collect();
    let mut out = Vec::with_capacity(clean.len() * 3 / 4);
    for chunk in clean.chunks(4) {
        let mut n = 0u32;
        for (i, c) in chunk.iter().enumerate() {
            n |= value(*c)? << (18 - 6 * i);
        }
        for i in 0..chunk.len().saturating_sub(1) {
            out.push((n >> (16 - 8 * i) & 0xFF) as u8);
        }
    }
    Some(out)
}

/// A cor dominante de pixels RGBA (`width × height`, sem pré-multiplicar): a mais comum, numa
/// amostra de até ~4 mil pixels agrupados em caixas de cor, sem os quase transparentes, os quase
/// pretos e os quase brancos (o fundo de uma capa, o degradê que segue a foto). Só com esses, a
/// média deles. `None` sem pixels.
pub fn dominant_color(width: u32, height: u32, rgba: &[u8]) -> Option<crate::Color> {
    let total = width as usize * height as usize;
    if total == 0 || rgba.len() < total * 4 {
        return None;
    }
    let step = (total / 4096).max(1);
    // Caixas de 32 níveis por canal (8 × 8 × 8): a soma e a contagem de cada uma.
    let mut boxes = vec![(0u64, 0u64, 0u64, 0u32); 512];
    let mut all = (0u64, 0u64, 0u64, 0u32);
    for px in rgba.chunks_exact(4).step_by(step) {
        let (r, g, b, a) = (px[0] as u64, px[1] as u64, px[2] as u64, px[3]);
        if a < 128 {
            continue;
        }
        all = (all.0 + r, all.1 + g, all.2 + b, all.3 + 1);
        let (max, min) = (r.max(g).max(b), r.min(g).min(b));
        if max < 30 || min > 225 {
            continue;
        }
        let i = ((r >> 5) << 6 | (g >> 5) << 3 | (b >> 5)) as usize;
        let e = &mut boxes[i];
        *e = (e.0 + r, e.1 + g, e.2 + b, e.3 + 1);
    }
    let (r, g, b, n) = boxes.into_iter().max_by_key(|e| e.3).filter(|e| e.3 > 0).unwrap_or(all);
    (n > 0).then(|| crate::Color::rgb((r / n as u64) as u8, (g / n as u64) as u8, (b / n as u64) as u8))
}

/// Os bytes RGBA de uma imagem `width × height`, sem estouro e dentro dos limites. Todo
/// lugar que reserva memória para pixels passa por aqui: as dimensões vêm do próprio arquivo,
/// e um PNG de 1 KB pode declarar 40.000 × 40.000.
pub fn checked_size(width: u32, height: u32) -> Result<usize, String> {
    if width == 0 || height == 0 {
        return Err(format!("imagem vazia ({width} × {height})"));
    }
    if width > MAX_IMAGE_SIDE || height > MAX_IMAGE_SIDE || width as u64 * height as u64 > MAX_IMAGE_PIXELS {
        return Err(format!("imagem grande demais: {width} × {height} (máximo {MAX_IMAGE_SIDE} por lado e {} megapixels)", MAX_IMAGE_PIXELS / 1_000_000));
    }
    usize::try_from(width as u64 * height as u64 * 4).map_err(|_| format!("imagem grande demais: {width} × {height}"))
}

/// O conteúdo de uma [`Image`].
#[derive(Debug, PartialEq)]
pub enum ImageSource {
    /// Arquivo de imagem como está no disco (o canvas decodifica).
    Encoded(Vec<u8>),
    /// Pixels RGBA (4 bytes por pixel, linha a linha, sem pré-multiplicar o alfa).
    Rgba { width: u32, height: u32, pixels: Vec<u8> },
    /// Pixels BGRA (a ordem que decodificadores de vídeo e o Windows costumam entregar),
    /// opacos ou já pré-multiplicados: o Direct2D os usa sem converter.
    Bgra { width: u32, height: u32, pixels: Vec<u8> },
    /// Pixels RGBA de 16 bits por canal (0 a 65535, sem pré-multiplicar o alfa): a imagem médica
    /// e a fotografia de 16 bits. Com a saída de 10 bits ou a HDR (`color_output`), o Direct2D e
    /// o Skia desenham sem perder os tons; nos outros casos (e no navegador, de 8 bits), sai
    /// como a de 8 ([`ImageSource::to_rgba8`]).
    Rgba16 { width: u32, height: u32, pixels: Vec<u16> },
}

impl ImageSource {
    /// Os pixels RGBA de 8 bits (o de 16 bits arredondado; o BGRA trocado de ordem). `None` num
    /// arquivo codificado (quem decodifica é o canvas).
    pub fn to_rgba8(&self) -> Option<(u32, u32, std::borrow::Cow<'_, [u8]>)> {
        match self {
            ImageSource::Rgba { width, height, pixels } => Some((*width, *height, std::borrow::Cow::Borrowed(&pixels[..]))),
            ImageSource::Bgra { width, height, pixels } => Some((*width, *height, std::borrow::Cow::Owned(pixels.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect()))),
            ImageSource::Rgba16 { width, height, pixels } => Some((*width, *height, std::borrow::Cow::Owned(rgba16_to_rgba8(pixels)))),
            ImageSource::Encoded(_) => None,
        }
    }
}

/// Os 16 bits de cada canal levados a 8, arredondando.
pub fn rgba16_to_rgba8(pixels: &[u16]) -> Vec<u8> {
    pixels.iter().map(|&v| ((v as u32 * 255 + 32767) / 65535) as u8).collect()
}

#[derive(Debug)]
struct ImageData {
    id: u64,
    source: ImageSource,
}

/// Imagem para [`Canvas::draw_image`](crate::Canvas::draw_image).
#[derive(Clone, Debug)]
pub struct Image(Arc<ImageData>);

impl Image {
    /// Um arquivo de imagem (PNG, JPEG, WebP, GIF, BMP, ICO; SVG conforme o canvas).
    pub fn encoded(bytes: Vec<u8>) -> Self {
        Self::new(ImageSource::Encoded(bytes))
    }

    /// Um arquivo do app (`assets/images/logo.png`) com os `bytes` lidos dele: os controles
    /// que mostram o mesmo arquivo, com os mesmos bytes, recebem a mesma imagem enquanto
    /// alguém a segura, e o renderizador decodifica e manda à placa uma vez só. Com uma cópia
    /// por controle, uma grade de 400 células com a mesma imagem passava do limite de imagens
    /// de arquivo do cache (256) e cada quadro decodificava de novo o PNG de cada célula (de
    /// 24 para 786 ms). Os bytes conferidos deixam o arquivo trocado (hot reload) virar outra.
    pub fn shared_file(path: &str, bytes: Vec<u8>) -> Self {
        let mut files = SHARED_FILES.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(data) = files.get(path).and_then(Weak::upgrade) {
            if matches!(&data.source, ImageSource::Encoded(b) if *b == bytes) {
                return Self(data);
            }
        }
        let image = Self::encoded(bytes);
        // As soltas saem de tempos em tempos (o mapa fica em até o dobro das vivas).
        if files.len() >= 64 && files.len().is_power_of_two() && !files.contains_key(path) {
            files.retain(|_, data| data.strong_count() > 0);
        }
        files.insert(path.to_string(), Arc::downgrade(&image.0));
        image
    }

    /// Pixels RGBA prontos. `pixels.len()` precisa ser `width * height * 4`.
    pub fn rgba(width: u32, height: u32, pixels: Vec<u8>) -> Self {
        debug_assert_eq!(pixels.len(), width as usize * height as usize * 4);
        Self::new(ImageSource::Rgba { width, height, pixels })
    }

    /// Pixels RGBA de 16 bits por canal (`width * height * 4` valores, sem pré-multiplicar):
    /// veja [`ImageSource::Rgba16`].
    pub fn rgba16(width: u32, height: u32, pixels: Vec<u16>) -> Self {
        debug_assert_eq!(pixels.len(), width as usize * height as usize * 4);
        Self::new(ImageSource::Rgba16 { width, height, pixels })
    }

    /// Pixels BGRA prontos (`width * height * 4` bytes), opacos ou pré-multiplicados: o
    /// caminho mais rápido para quadros de vídeo.
    pub fn bgra(width: u32, height: u32, pixels: Vec<u8>) -> Self {
        debug_assert_eq!(pixels.len(), width as usize * height as usize * 4);
        Self::new(ImageSource::Bgra { width, height, pixels })
    }

    fn new(source: ImageSource) -> Self {
        Self(Arc::new(ImageData { id: NEXT_ID.fetch_add(1, Ordering::Relaxed), source }))
    }

    /// Identificador único (cada imagem criada tem um novo): a chave do cache do canvas.
    pub fn id(&self) -> u64 {
        self.0.id
    }

    /// Uma referência que não segura a imagem: o cache do canvas guarda isto ao lado do que
    /// fez dela (decodificada, na GPU) e solta quando o app solta a imagem.
    pub fn downgrade(&self) -> WeakImage {
        WeakImage(Arc::downgrade(&self.0))
    }

    pub fn source(&self) -> &ImageSource {
        &self.0.source
    }

    /// A cor dominante ([`dominant_color`]) de uma imagem já em pixels; a de um arquivo
    /// codificado fica para quem decodifica (o componente `Image`): `None`.
    pub fn dominant_color(&self) -> Option<crate::Color> {
        match &self.0.source {
            ImageSource::Rgba { width, height, pixels } => dominant_color(*width, *height, pixels),
            other => {
                let (w, h, rgba) = other.to_rgba8()?;
                dominant_color(w, h, &rgba)
            }
        }
    }

    /// Tamanho em pixels, quando já é conhecido sem decodificar (imagens RGBA).
    pub fn known_size(&self) -> Option<SizeF> {
        match &self.0.source {
            ImageSource::Rgba { width, height, .. } | ImageSource::Bgra { width, height, .. } | ImageSource::Rgba16 { width, height, .. } => {
                Some(SizeF::new(*width as f32, *height as f32))
            }
            ImageSource::Encoded(_) => None,
        }
    }
}

/// Referência a uma [`Image`] que não a mantém viva ([`Image::downgrade`]). Um `id` só volta
/// a ser pedido por quem ainda tem a imagem: morta a imagem, o que o cache guardou dela não
/// serve mais para nada (uma prévia trocada a cada meio segundo, por exemplo).
#[derive(Clone, Debug)]
pub struct WeakImage(Weak<ImageData>);

impl WeakImage {
    /// O app ainda tem a imagem?
    pub fn is_alive(&self) -> bool {
        self.0.strong_count() > 0
    }
}

impl PartialEq for Image {
    fn eq(&self, other: &Self) -> bool {
        self.0.id == other.0.id
    }
}

/// Como uma imagem ocupa o retângulo de destino.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImageFit {
    /// Inteira, mantendo a proporção (pode sobrar espaço).
    #[default]
    Contain,
    /// Cobre tudo, mantendo a proporção (pode cortar as bordas).
    Cover,
    /// Estica para o retângulo (pode distorcer).
    Stretch,
    /// Tamanho original, centralizada.
    Center,
    /// Tamanho original, no canto superior esquerdo.
    Original,
}

impl crate::prop::PropEnum for ImageFit {
    const NAMES: &'static [&'static str] = &["contain", "cover", "stretch", "center", "original"];

    fn from_index(index: usize) -> Option<Self> {
        [Self::Contain, Self::Cover, Self::Stretch, Self::Center, Self::Original].get(index).copied()
    }

    fn index(self) -> usize {
        self as usize
    }
}

impl ImageFit {
    /// Retângulos de origem (na imagem) e de destino para desenhar uma imagem de tamanho
    /// `image` dentro de `dest`.
    pub fn place(self, image: SizeF, dest: crate::RectF) -> (crate::RectF, crate::RectF) {
        use crate::RectF;
        let full = RectF::from_size(image);
        if image.width <= 0.0 || image.height <= 0.0 {
            return (full, dest);
        }
        let centered = |w: f32, h: f32| RectF::new(dest.x + (dest.width - w) / 2.0, dest.y + (dest.height - h) / 2.0, w, h);
        match self {
            ImageFit::Stretch => (full, dest),
            ImageFit::Contain => {
                let s = (dest.width / image.width).min(dest.height / image.height);
                (full, centered(image.width * s, image.height * s))
            }
            ImageFit::Cover => {
                // Corta a imagem para a proporção do destino.
                let s = (dest.width / image.width).max(dest.height / image.height);
                let (w, h) = (dest.width / s, dest.height / s);
                (RectF::new((image.width - w) / 2.0, (image.height - h) / 2.0, w, h), dest)
            }
            ImageFit::Center => (full, centered(image.width, image.height)),
            ImageFit::Original => (full, RectF::new(dest.x, dest.y, image.width, image.height)),
        }
    }
}

/// O quadro de um `.ico` com vários tamanhos que melhor serve para `size` pixels: o menor que
/// tem pelo menos `size` (reduzir sai melhor que ampliar), ou o maior, se nenhum chegar lá.
/// Devolve um `.ico` só com ele, que os decodificadores leem como qualquer `.ico`. `None` se
/// `bytes` não for um `.ico` com mais de um quadro (aí vale o arquivo como está).
///
/// O ícone da bandeja usava o primeiro quadro, e a 150% (24 pixels) um de 16 ampliado saía
/// borrado (o relatório do Tabernáculo, C41).
pub fn ico_frame_for_size(bytes: &[u8], size: u32) -> Option<Vec<u8>> {
    let u16_at = |i: usize| -> Option<u16> { Some(u16::from_le_bytes(bytes.get(i..i + 2)?.try_into().ok()?)) };
    let u32_at = |i: usize| -> Option<u32> { Some(u32::from_le_bytes(bytes.get(i..i + 4)?.try_into().ok()?)) };
    if u16_at(0)? != 0 || u16_at(2)? != 1 {
        return None;
    }
    let count = u16_at(4)? as usize;
    if count < 2 {
        return None;
    }
    // (largura, bits por pixel, a entrada de 16 bytes, os dados).
    let mut frames = Vec::with_capacity(count);
    for i in 0..count {
        let at = 6 + i * 16;
        let entry = bytes.get(at..at + 16)?;
        let width = if entry[0] == 0 { 256 } else { entry[0] as u32 };
        let (len, offset) = (u32_at(at + 8)? as usize, u32_at(at + 12)? as usize);
        let data = bytes.get(offset..offset.checked_add(len)?)?;
        frames.push((width, u16_at(at + 6)?, entry, data));
    }
    // Do mesmo tamanho, o de mais cores.
    let best = frames
        .iter()
        .filter(|f| f.0 >= size)
        .min_by_key(|f| (f.0, std::cmp::Reverse(f.1)))
        .or_else(|| frames.iter().max_by_key(|f| (f.0, f.1)))?;
    let mut out = Vec::with_capacity(22 + best.3.len());
    out.extend_from_slice(&[0, 0, 1, 0, 1, 0]);
    out.extend_from_slice(&best.2[..12]);
    out.extend_from_slice(&22u32.to_le_bytes());
    out.extend_from_slice(best.3);
    Some(out)
}
