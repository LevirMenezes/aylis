//! O componente [`DocViewer`].

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Condvar, Mutex};

use aylis_core::providers::{PdfConversion, Provided};
use aylis_core::{
    Brush, Canvas, Color, Component, ComponentId, ControlBase, EventArgs, EventCtx, FontWeight, GestureEvent, Image, KeyEvent, MethodInfo,
    PaintCtx, PointF, PointerButton, PointerEvent, PropKind, PropValue, RectF, Stroke, TextAlign, TextStyle, Ui, WheelEvent, properties,
};

use crate::office::{self, Block, Sheet};
use crate::pdf::{self, Renderer};

const GAP: f32 = 12.0;
const ROW: f32 = 26.0;
const HEADER: f32 = 24.0;
const ROW_NUMBERS: f32 = 48.0;
const TABS: f32 = 30.0;

/// Por que o documento não abriu (o `error_kind` do [`DocViewer`], lido no `on_error`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DocErrorKind {
    /// Sem erro (o documento abriu, ou nada foi pedido).
    #[default]
    None,
    /// O arquivo não existe (nem no disco, nem nos do app).
    NotFound,
    /// O sistema negou a leitura.
    Permission,
    /// A extensão não é um formato que o visualizador (ou o provedor ligado) lê.
    Unsupported,
    /// O arquivo existe, mas não é o formato que diz ser, está estragado ou passa do limite.
    Corrupt,
    /// O PDF é cifrado (pede senha).
    Password,
}

impl aylis_core::prop::PropEnum for DocErrorKind {
    const NAMES: &'static [&'static str] = &["none", "not_found", "permission", "unsupported", "corrupt", "password"];

    fn from_index(index: usize) -> Option<Self> {
        use DocErrorKind::*;
        [None, NotFound, Permission, Unsupported, Corrupt, Password].get(index).copied()
    }

    fn index(self) -> usize {
        self as usize
    }
}

impl DocErrorKind {
    /// A mensagem para o usuário, no idioma do app e sem o caminho do arquivo.
    pub fn message(self) -> String {
        aylis_core::messages::t(match self {
            DocErrorKind::None => "",
            DocErrorKind::NotFound => "O arquivo não foi encontrado.",
            DocErrorKind::Permission => "Sem permissão para abrir o arquivo.",
            DocErrorKind::Unsupported => "Formato de documento não suportado.",
            DocErrorKind::Corrupt => "O arquivo está corrompido ou não pôde ser lido.",
            DocErrorKind::Password => "O documento está protegido por senha.",
        })
    }

    /// O tipo da falha de leitura do disco.
    fn of_io(error: &std::io::Error) -> DocErrorKind {
        match error.kind() {
            std::io::ErrorKind::NotFound => DocErrorKind::NotFound,
            std::io::ErrorKind::PermissionDenied => DocErrorKind::Permission,
            _ => DocErrorKind::Corrupt,
        }
    }

    /// O tipo da falha de um leitor (o PDF cifrado pede senha; o resto é arquivo estragado).
    fn of_reader(detail: &str) -> DocErrorKind {
        let lower = detail.to_ascii_lowercase();
        if lower.contains("encrypt") || lower.contains("password") || lower.contains("decrypt") { DocErrorKind::Password } else { DocErrorKind::Corrupt }
    }
}

/// Lê o arquivo do app ou do disco; a falha vem com o tipo.
fn read_file(packed: Option<Vec<u8>>, path: &str) -> Result<Vec<u8>, DocErrorKind> {
    match packed {
        Some(bytes) => Ok(bytes),
        None => std::fs::read(path).map_err(|e| DocErrorKind::of_io(&e)),
    }
}

/// O que está aberto.
enum Doc {
    None,
    /// Lendo numa thread (PDF, planilha ou texto grande não congela a tela).
    Loading,
    Error(DocErrorKind),
    Pdf { sizes: Vec<(f32, f32)>, renderer: Renderer },
    Sheets(Vec<Sheet>),
    Text(Vec<Block>),
}

/// Visualizador de documentos: PDF, planilhas (XLSX, XLS, ODS, CSV) e textos (DOCX, ODT).
/// Roda/dedo rolam; Ctrl+roda e a pinça dão zoom. O arquivo é lido fora da thread da tela (o
/// PDF, com o `async_load`, ligado por padrão): o `on_load` avisa quando ele abriu, e o
/// `on_error` traz a falha.
pub struct DocViewer {
    pub base: ControlBase,
    /// Arquivo do aplicativo (`assets/docs/manual.pdf`) ou caminho no disco.
    pub file: String,
    /// 1 = a página na largura do controle (PDF) ou o tamanho normal (planilha, texto).
    pub zoom: f32,
    /// A planilha mostrada (das abas de baixo).
    pub sheet: i64,
    /// O maior conteúdo descompactado aceito, em MB (0: o padrão, 64 para textos e 256 para
    /// planilhas). Arquivos de fora podem ser bombas de ZIP.
    pub max_document_size: i64,
    /// A maior página de PDF rasterizada, em megapixels; acima disso a página sai menos nítida.
    pub max_pixels: i64,
    /// Lê e mede o PDF numa thread (ligado): a tela não para num arquivo grande, e o fim chega no
    /// `on_load` (ou no `on_error`). Desligado, o `load` lê na hora, na thread da tela. Na web,
    /// sem threads, lê na thread da tela de qualquer jeito.
    pub async_load: bool,
    /// O número da página e o total no canto (PDF), ligado por padrão.
    pub page_indicator: bool,
    /// Quem converte para PDF o que o visualizador não lê sozinho (um provedor de documentos,
    /// como o `OfficeConverter`: o Office ou o LibreOffice instalado). Sem ele, ou sem o
    /// programa, os textos e as planilhas são lidos pelo próprio visualizador.
    pub provider: Option<ComponentId>,
    /// Por que o último arquivo não abriu (`none` quando abriu): o `on_error` lê daqui.
    pub error_kind: DocErrorKind,
    /// A página e o zoom do último aviso (`on_page_change`, `on_zoom_change`).
    notified: (usize, f32),
    doc: Doc,
    /// A contagem de páginas do PDF sendo lido: o [`page_count`](Self::page_count) espera por ela.
    pending: Option<Arc<PendingCount>>,
    loaded: String,
    scroll: PointF,
    /// PDF: páginas prontas por (página, escala) e as já pedidas.
    pages: RefCell<HashMap<(usize, u32), Image>>,
    asked: RefCell<HashSet<(usize, u32)>>,
    /// Da última pintura: as abas das planilhas, o tamanho do conteúdo e as larguras das
    /// colunas.
    tabs: RefCell<Vec<(RectF, usize)>>,
    content: std::cell::Cell<(f32, f32)>,
    widths: RefCell<(usize, Vec<f32>)>,
    text_layout: RefCell<(f32, Vec<Line>)>,
}

/// Uma linha já quebrada do texto (ou uma linha de tabela).
#[derive(Clone)]
enum Line {
    Text { text: String, size: f32, bold: bool, y: f32 },
    Row { cells: Vec<String>, y: f32, height: f32, first: bool },
}

impl Default for DocViewer {
    fn default() -> Self {
        let mut base = ControlBase::new(480.0, 600.0);
        base.set_can_focus(true).set_clip_children(true);
        Self {
            base,
            file: String::new(),
            zoom: 1.0,
            sheet: 0,
            max_document_size: 0,
            max_pixels: 64,
            async_load: true,
            page_indicator: true,
            provider: None,
            error_kind: DocErrorKind::None,
            notified: (0, 1.0),
            doc: Doc::None,
            pending: None,
            loaded: String::new(),
            scroll: PointF::ZERO,
            pages: RefCell::default(),
            asked: RefCell::default(),
            tabs: RefCell::default(),
            content: std::cell::Cell::new((0.0, 0.0)),
            widths: RefCell::default(),
            text_layout: RefCell::default(),
        }
    }
}

/// A contagem de páginas de um PDF lido em outra thread, entregue direto a quem espera (o fim que
/// vai pela fila da tela não serviria: o `page_count` roda na thread da tela).
#[derive(Default)]
struct PendingCount {
    count: Mutex<Option<usize>>,
    ready: Condvar,
}

impl PendingCount {
    /// Entrega a contagem (a primeira vale).
    fn set(&self, n: usize) {
        let mut count = self.count.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if count.is_none() {
            *count = Some(n);
            self.ready.notify_all();
        }
    }

    fn wait(&self) -> usize {
        let mut count = self.count.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        loop {
            if let Some(n) = *count {
                return n;
            }
            count = self.ready.wait(count).unwrap_or_else(std::sync::PoisonError::into_inner);
        }
    }
}

/// Solta quem espera a contagem quando a leitura não chega ao fim (a thread caiu num pânico ou
/// nem começou): 0 páginas, em vez de esperar para sempre.
struct CountGuard(Arc<PendingCount>);

impl Drop for CountGuard {
    fn drop(&mut self) {
        self.0.set(0);
    }
}

/// O PDF aberto, com as páginas medidas: o `Renderer` rasteriza cada página numa thread e posta
/// a pronta para a tela.
fn pdf_doc(ui: &Ui, id: ComponentId, bytes: Arc<Vec<u8>>, sizes: Result<Vec<(f32, f32)>, String>, max_pixels: f32) -> Doc {
    let poster = ui.poster();
    let opened = sizes.and_then(|sizes| {
        let renderer = Renderer::new(bytes, max_pixels, move |page| {
            poster.post(move |ui| DocViewer::page_ready(ui, id, page));
        })?;
        Ok(Doc::Pdf { sizes, renderer })
    });
    opened.unwrap_or_else(|e| Doc::Error(DocErrorKind::of_reader(&e)))
}

/// As extensões que o visualizador lê sozinho.
const OWN: [&str; 10] = ["pdf", "xlsx", "xlsm", "xls", "xlsb", "ods", "csv", "tsv", "docx", "odt"];

/// O que sai do arquivo lido fora da thread da tela.
enum Read {
    /// Um PDF (o do arquivo ou o convertido pelo provedor), já medido.
    Pdf(Arc<Vec<u8>>, Vec<(f32, f32)>),
    Doc(Doc),
}

/// Lê o arquivo (fora da tela): pelo provedor, quando ele converte a extensão (e, se a conversão
/// falha, pelo próprio leitor); senão, pelo próprio leitor.
fn read_document(bytes: Vec<u8>, ext: &str, convert: Option<PdfConversion>, (max_sheets, max_text): (usize, usize)) -> Read {
    if let Some(convert) = convert {
        if let Ok(pdf) = convert(&bytes, ext) {
            if let Ok(sizes) = pdf::page_sizes(&pdf) {
                return Read::Pdf(Arc::new(pdf), sizes);
            }
        }
    }
    let doc = match ext {
        "pdf" => {
            return match pdf::page_sizes(&bytes) {
                Ok(sizes) => Read::Pdf(Arc::new(bytes), sizes),
                Err(e) => Read::Doc(Doc::Error(DocErrorKind::of_reader(&e))),
            };
        }
        "docx" | "odt" => office::read_document_with(&bytes, ext, max_text).map_or_else(|e| Doc::Error(DocErrorKind::of_reader(&e)), Doc::Text),
        "xlsx" | "xlsm" | "xls" | "xlsb" | "ods" | "csv" | "tsv" => office::read_sheets_with(&bytes, ext, max_sheets).map_or_else(|e| Doc::Error(DocErrorKind::of_reader(&e)), Doc::Sheets),
        _ => Doc::Error(DocErrorKind::Unsupported),
    };
    Read::Doc(doc)
}

fn extension(file: &str) -> String {
    std::path::Path::new(file).extension().and_then(|e| e.to_str()).unwrap_or_default().to_lowercase()
}

impl DocViewer {
    pub fn new(file: impl Into<String>) -> Self {
        Self { file: file.into(), ..Default::default() }
    }

    /// Quantas páginas (PDF) ou planilhas. Com o PDF ainda sendo lido em outra thread
    /// (`async_load`), espera a contagem real; se a leitura falha, 0 (e o erro vai no
    /// `on_error`).
    pub fn page_count(&self) -> usize {
        match &self.doc {
            Doc::Pdf { sizes, .. } => sizes.len(),
            Doc::Sheets(s) => s.len(),
            Doc::Loading => self.pending.as_ref().map_or(0, |p| p.wait()),
            _ => 0,
        }
    }

    /// O documento ainda está sendo lido em outra thread (o fim chega no `on_load` ou no
    /// `on_error`).
    pub fn loading(&self) -> bool {
        matches!(self.doc, Doc::Loading)
    }

    /// A página do PDF no meio da área visível (a partir de 0).
    pub fn current_page(&self) -> usize {
        let Doc::Pdf { sizes, .. } = &self.doc else { return 0 };
        let middle = self.scroll.y + self.base.bounds().height / 2.0;
        let mut y = GAP;
        for (i, (w, h)) in sizes.iter().enumerate() {
            y += h * self.page_scale(*w) + GAP;
            if y > middle {
                return i;
            }
        }
        sizes.len().saturating_sub(1)
    }

    /// A mensagem do erro ao abrir, se houve (no idioma do app, sem o caminho; o tipo está em
    /// `error_kind`).
    pub fn error(&self) -> Option<String> {
        match &self.doc {
            Doc::Error(kind) => Some(kind.message()),
            _ => None,
        }
    }

    /// Abre o arquivo (`file`) agora. O `aylis` chama sozinho quando `file` muda. Com o
    /// `async_load` (o padrão), o arquivo é lido e convertido numa thread (fora do navegador): o
    /// resultado chega depois, com `on_load` ou `on_error`. Com um provedor de documentos ligado
    /// (`provider`) e o programa dele instalado, o que ele converte vira PDF.
    pub fn load(ui: &mut Ui, id: ComponentId) {
        let Some((file, max_mb, max_pixels, async_load, provider)) =
            ui.get::<DocViewer>(id).map(|d| (d.file.clone(), d.max_document_size, d.max_pixels, d.async_load, d.provider))
        else {
            return;
        };
        let limit = |default: usize| if max_mb > 0 { max_mb as usize * 1024 * 1024 } else { default };
        let limits = (limit(office::MAX_SHEETS), limit(office::MAX_DOCUMENT));
        let max_pixels = (max_pixels.max(1) as f32) * 1_000_000.0;
        let ext = extension(&file);
        // A conversão do provedor, quando ele cobre a extensão e o programa está instalado.
        let convert = provider.and_then(|p| match ui.provided(p) {
            Some(Provided::DocumentConverter(c)) if c.extensions().iter().any(|e| e.eq_ignore_ascii_case(&ext)) => c.pdf_conversion(),
            _ => None,
        });
        if convert.is_none() && !OWN.contains(&ext.as_str()) {
            DocViewer::show(ui, id, file, Doc::Error(DocErrorKind::Unsupported));
            return;
        }
        let packed = ui.services().resources.as_ref().and_then(|r| r.read(&file));
        if !async_load {
            // Na hora, na thread da tela.
            let doc = match read_file(packed, &file).map(|bytes| read_document(bytes, &ext, convert, limits)) {
                Err(kind) => Doc::Error(kind),
                Ok(Read::Pdf(bytes, sizes)) => pdf_doc(ui, id, bytes, Ok(sizes), max_pixels),
                Ok(Read::Doc(doc)) => doc,
            };
            DocViewer::show(ui, id, file, doc);
            return;
        }
        // O arquivo do disco também é lido na thread (um PDF grande numa pasta lenta), e a
        // conversão (segundos, com o programa de fora) também.
        let pending = Arc::new(PendingCount::default());
        let guard = CountGuard(pending.clone());
        let wanted = file.clone();
        let path = file.clone();
        ui.background(
            id,
            move || {
                let guard = guard;
                let read = read_file(packed, &path).map(|bytes| read_document(bytes, &ext, convert, limits));
                guard.0.set(match &read {
                    Ok(Read::Pdf(_, sizes)) => sizes.len(),
                    Ok(Read::Doc(Doc::Sheets(sheets))) => sheets.len(),
                    _ => 0,
                });
                read
            },
            move |ui, read| {
                // Outro arquivo foi pedido no meio: este resultado não vale mais.
                if !ui.get::<DocViewer>(id).is_some_and(|d| d.file == wanted) {
                    return;
                }
                let doc = match read {
                    Err(kind) => Doc::Error(kind),
                    Ok(Read::Pdf(bytes, sizes)) => pdf_doc(ui, id, bytes, Ok(sizes), max_pixels),
                    Ok(Read::Doc(doc)) => doc,
                };
                DocViewer::show(ui, id, wanted, doc);
            },
        );
        // Na web o trabalho já rodou (sem threads) e o fim está na fila; a contagem também já
        // está pronta.
        DocViewer::show(ui, id, file, Doc::Loading);
        if let Some(d) = ui.get_mut::<DocViewer>(id) {
            d.pending = Some(pending);
        }
    }

    /// Mostra o que foi lido e avisa (`on_load`, `on_error`); `Loading` só marca o arquivo.
    fn show(ui: &mut Ui, id: ComponentId, file: String, doc: Doc) {
        let loading = matches!(doc, Doc::Loading);
        let error = if let Doc::Error(kind) = &doc { Some(*kind) } else { None };
        if let Some(d) = ui.get_mut::<DocViewer>(id) {
            d.doc = doc;
            d.pending = None;
            d.loaded = file;
            d.scroll = PointF::ZERO;
            d.sheet = 0;
            d.error_kind = error.unwrap_or_default();
            d.notified = (0, d.zoom);
            d.pages.borrow_mut().clear();
            d.asked.borrow_mut().clear();
            d.widths.borrow_mut().1.clear();
            d.text_layout.borrow_mut().1.clear();
        }
        if let Some(kind) = error {
            ui.fire(id, "on_error", &EventArgs::Text(kind.message()));
        } else if !loading {
            ui.fire(id, "on_load", &EventArgs::None);
        }
        ui.request_repaint();
    }

    /// O topo da página `index` (PDF) no conteúdo, em pixels da tela.
    fn page_top(&self, index: usize) -> f32 {
        let Doc::Pdf { sizes, .. } = &self.doc else { return 0.0 };
        GAP + sizes.iter().take(index).map(|(w, h)| h * self.page_scale(*w) + GAP).sum::<f32>()
    }

    /// Vai para a página `index` (PDF, a partir de 0; planilhas: a aba).
    pub fn go_to_page(&mut self, index: usize) {
        match &self.doc {
            Doc::Pdf { sizes, .. } => {
                let index = index.min(sizes.len().saturating_sub(1));
                self.scroll.y = (self.page_top(index) - GAP).max(0.0);
                self.clamp_scroll();
            }
            Doc::Sheets(sheets) => {
                self.sheet = index.min(sheets.len().saturating_sub(1)) as i64;
                self.scroll = PointF::ZERO;
            }
            _ => {}
        }
    }

    /// Avisa (`on_page_change`, `on_zoom_change`) o que mudou desde o último aviso.
    fn notify(&mut self, ctx: &mut EventCtx<'_>) {
        let page = if matches!(self.doc, Doc::Sheets(_)) { self.sheet.max(0) as usize } else { self.current_page() };
        let (last_page, last_zoom) = self.notified;
        self.notified = (page, self.zoom);
        if (self.zoom - last_zoom).abs() > f32::EPSILON {
            ctx.fire("on_zoom_change", EventArgs::Value(f64::from(self.zoom).into()));
        }
        if page != last_page {
            ctx.fire("on_page_change", EventArgs::Value((page as i64).into()));
        }
    }

    fn page_ready(ui: &mut Ui, id: ComponentId, (page, scale, w, h, rgba): pdf::Rendered) {
        if let Some(d) = ui.get::<DocViewer>(id) {
            d.pages.borrow_mut().insert((page, scale), Image::rgba(w, h, rgba));
        }
        ui.request_repaint();
    }

    /// Pixels de tela por ponto do PDF para uma página de largura `width` (pontos).
    fn page_scale(&self, width: f32) -> f32 {
        let view = (self.base.bounds().width - 2.0 * GAP).max(50.0);
        view / width.max(1.0) * self.zoom
    }

    fn zoom_by(&mut self, factor: f32, at: PointF) {
        let old = self.zoom;
        self.zoom = (self.zoom * factor).clamp(0.25, 6.0);
        let k = self.zoom / old;
        // O ponto sob o mouse continua sob ele.
        self.scroll = PointF::new(((self.scroll.x + at.x) * k - at.x).max(0.0), ((self.scroll.y + at.y) * k - at.y).max(0.0));
    }

    fn clamp_scroll(&mut self) {
        let b = self.base.bounds();
        // O PDF se mede pelas páginas (vale antes da primeira pintura, para o `go_to_page`).
        if let Doc::Pdf { sizes, .. } = &self.doc {
            let widest = sizes.iter().map(|(w, _)| w * self.page_scale(*w)).fold(0.0, f32::max);
            self.content.set((widest + 2.0 * GAP, self.page_top(sizes.len())));
        }
        let (w, h) = self.content.get();
        let bottom = if matches!(&self.doc, Doc::Sheets(s) if s.len() > 1) { TABS } else { 0.0 };
        self.scroll.x = self.scroll.x.clamp(0.0, (w - b.width).max(0.0));
        self.scroll.y = self.scroll.y.clamp(0.0, (h - b.height + bottom).max(0.0));
    }

    fn paint_pdf(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>, sizes: &[(f32, f32)], renderer: &Renderer) {
        let r = ctx.rect;
        // O fundo atrás das páginas é do tema; a página é papel (branca, como o PDF).
        canvas.fill_rect(r, 0.0, &Brush::Solid(ctx.theme.color("background")));
        let mut y = GAP;
        let mut widest: f32 = 0.0;
        let mut ready = Vec::new();
        for (i, (pw, ph)) in sizes.iter().enumerate() {
            let s = self.page_scale(*pw);
            let (w, h) = (pw * s, ph * s);
            widest = widest.max(w);
            let x = ((r.width - w) / 2.0).max(GAP) - self.scroll.x;
            let page = RectF::new(r.x + x, r.y + y - self.scroll.y, w, h);
            y += h + GAP;
            if page.bottom() < r.y || page.y > r.bottom() {
                continue;
            }
            canvas.draw_shadow(page, 0.0, &aylis_core::Shadow::new(Color::rgba(0, 0, 0, 90), 8.0, 0.0, 2.0));
            canvas.fill_rect(page, 0.0, &Brush::Solid(Color::WHITE));
            // Rasteriza no dobro (telas de alta densidade), em degraus de 25% do zoom.
            let key = (i, ((s * 2.0 * 4.0).round() / 4.0 * 100.0) as u32);
            let image = self.pages.borrow().get(&key).cloned().or_else(|| {
                // Enquanto não chega: a mesma página em outra escala, se houver.
                self.pages.borrow().iter().find(|((p, _), _)| *p == i).map(|(_, img)| img.clone())
            });
            if let Some(img) = image {
                if let Some(size) = canvas.image_size(&img) {
                    canvas.draw_image(&img, RectF::from_size(size), page, 1.0);
                }
            }
            if !self.pages.borrow().contains_key(&key) && self.asked.borrow_mut().insert(key) {
                if let Some(done) = renderer.request(key.0, key.1) {
                    ready.push(done);
                }
            }
        }
        self.content.set((widest + 2.0 * GAP, y));
        // No navegador a página já veio: guarda depois da pintura.
        if !ready.is_empty() {
            let id = ctx.id;
            ctx.ui.poster().post(move |ui| {
                for p in ready {
                    DocViewer::page_ready(ui, id, p);
                }
            });
        }
        // Página atual.
        if !self.page_indicator {
            return;
        }
        let label = format!("{} / {}", self.current_page() + 1, sizes.len());
        // As cores da dica (`Hint`): invertidas no tema claro, a superfície elevada no escuro.
        let (fill, text) = if ctx.theme.dark { ("surface_2", "text") } else { ("text", "surface") };
        let mut t = ctx.text_style();
        t.color = ctx.theme.color(text);
        t.h_align = TextAlign::Center;
        t.font.size = 12.0;
        let w = canvas.measure_text(&label, &t).width + 20.0;
        let pill = RectF::new(r.right() - w - 12.0, r.bottom() - 34.0, w, 24.0);
        canvas.fill_rect(pill, 12.0, &Brush::Solid(ctx.theme.color(fill)));
        canvas.draw_text(&label, pill, &t);
    }

    fn column_name(mut i: usize) -> String {
        let mut s = String::new();
        loop {
            s.insert(0, (b'A' + (i % 26) as u8) as char);
            if i < 26 {
                return s;
            }
            i = i / 26 - 1;
        }
    }

    fn paint_sheets(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>, sheets: &[Sheet]) {
        let r = ctx.rect;
        let theme = ctx.theme;
        canvas.fill_rect(r, 0.0, &Brush::Solid(theme.color("surface")));
        let index = (self.sheet.max(0) as usize).min(sheets.len().saturating_sub(1));
        let Some(sheet) = sheets.get(index) else { return };
        let z = self.zoom;
        let mut t = ctx.text_style();
        t.font.size *= z;
        let cols = sheet.rows.iter().map(Vec::len).max().unwrap_or(0);
        // Larguras pelo maior texto das 300 primeiras linhas (medidas uma vez por planilha).
        {
            let mut widths = self.widths.borrow_mut();
            if widths.0 != index || widths.1.len() != cols {
                let mut w = vec![60.0f32; cols];
                for row in sheet.rows.iter().take(300) {
                    for (c, cell) in row.iter().enumerate() {
                        w[c] = w[c].max((canvas.measure_text(cell, &ctx.text_style()).width + 16.0).min(320.0));
                    }
                }
                *widths = (index, w);
            }
        }
        let widths: Vec<f32> = self.widths.borrow().1.iter().map(|w| w * z).collect();
        let (row_h, header_h, nums_w) = (ROW * z, HEADER * z, ROW_NUMBERS * z);
        let total_w = nums_w + widths.iter().sum::<f32>();
        let total_h = header_h + sheet.rows.len() as f32 * row_h;
        self.content.set((total_w, total_h));
        let grid = Stroke::new(theme.color("border"), 1.0);
        let head_bg = Brush::Solid(theme.color("background"));
        let bottom = if sheets.len() > 1 { r.bottom() - TABS } else { r.bottom() };
        canvas.save();
        canvas.clip_rect(RectF::new(r.x, r.y, r.width, bottom - r.y));
        // Linhas visíveis.
        let first = ((self.scroll.y / row_h).floor() as usize).min(sheet.rows.len());
        let visible = ((bottom - r.y - header_h) / row_h).ceil() as usize + 1;
        let mut ht = t.clone();
        ht.h_align = TextAlign::Center;
        ht.color = theme.color("text_muted");
        for (n, row) in sheet.rows.iter().enumerate().skip(first).take(visible) {
            let y = r.y + header_h + n as f32 * row_h - self.scroll.y;
            let mut x = r.x + nums_w - self.scroll.x;
            for (c, w) in widths.iter().enumerate() {
                if x + w >= r.x && x <= r.right() {
                    let cell = RectF::new(x, y, *w, row_h);
                    canvas.stroke_rect(cell, 0.0, &grid);
                    if let Some(text) = row.get(c).filter(|s| !s.is_empty()) {
                        let mut ct = t.clone();
                        // Números à direita, como numa planilha.
                        if text.replace(['.', ',', '-'], "").chars().all(|ch| ch.is_ascii_digit()) {
                            ct.h_align = TextAlign::Trailing;
                        }
                        canvas.draw_text(text, cell.inflate(-6.0 * z), &ct);
                    }
                }
                x += w;
            }
            let num = RectF::new(r.x, y, nums_w, row_h);
            canvas.fill_rect(num, 0.0, &head_bg);
            canvas.stroke_rect(num, 0.0, &grid);
            canvas.draw_text(&(n + 1).to_string(), num, &ht);
        }
        // Cabeçalho das colunas.
        let mut x = r.x + nums_w - self.scroll.x;
        for (c, w) in widths.iter().enumerate() {
            let cell = RectF::new(x, r.y, *w, header_h);
            if cell.right() >= r.x && cell.x <= r.right() {
                canvas.fill_rect(cell, 0.0, &head_bg);
                canvas.stroke_rect(cell, 0.0, &grid);
                canvas.draw_text(&Self::column_name(c), cell, &ht);
            }
            x += w;
        }
        canvas.fill_rect(RectF::new(r.x, r.y, nums_w, header_h), 0.0, &head_bg);
        canvas.restore();
        // Abas das planilhas.
        let mut tabs = Vec::new();
        if sheets.len() > 1 {
            let bar = RectF::new(r.x, bottom, r.width, TABS);
            canvas.fill_rect(bar, 0.0, &head_bg);
            canvas.draw_line(PointF::new(bar.x, bar.y), PointF::new(bar.right(), bar.y), &grid);
            let mut x = bar.x + 8.0;
            let mut tt = ctx.text_style();
            tt.h_align = TextAlign::Center;
            for (i, s) in sheets.iter().enumerate() {
                let w = canvas.measure_text(&s.name, &tt).width + 24.0;
                let tab = RectF::new(x, bar.y + 3.0, w, TABS - 6.0);
                if i == index {
                    canvas.fill_rect(tab, 6.0, &Brush::Solid(theme.color("surface")));
                    canvas.stroke_rect(tab, 6.0, &Stroke::new(theme.color("primary"), 1.5));
                    tt.font.weight = FontWeight::SemiBold;
                } else {
                    tt.font.weight = FontWeight::Normal;
                }
                canvas.draw_text(&s.name, tab, &tt);
                tabs.push((tab, i));
                x += w + 4.0;
            }
        }
        *self.tabs.borrow_mut() = tabs;
    }

    /// Quebra o texto em linhas da largura `width`.
    fn layout_text(canvas: &mut dyn Canvas, blocks: &[Block], width: f32, base: &TextStyle, zoom: f32) -> Vec<Line> {
        let mut lines = Vec::new();
        let mut y = 16.0;
        for block in blocks {
            match block {
                Block::Paragraph { text, level } => {
                    let size = match level {
                        0 => base.font.size,
                        1 => base.font.size * 1.8,
                        2 => base.font.size * 1.45,
                        _ => base.font.size * 1.2,
                    } * zoom;
                    let mut style = base.clone();
                    style.font.size = size;
                    if *level > 0 {
                        style.font.weight = FontWeight::Bold;
                        y += size * 0.4;
                    }
                    let line_h = size * 1.45;
                    for para in text.split('\n') {
                        let mut current = String::new();
                        for word in para.split(' ') {
                            let candidate = if current.is_empty() { word.to_string() } else { format!("{current} {word}") };
                            if !current.is_empty() && canvas.measure_text(&candidate, &style).width > width {
                                lines.push(Line::Text { text: std::mem::take(&mut current), size, bold: *level > 0, y });
                                y += line_h;
                                current = word.to_string();
                            } else {
                                current = candidate;
                            }
                        }
                        lines.push(Line::Text { text: current, size, bold: *level > 0, y });
                        y += line_h;
                    }
                    y += size * 0.5;
                }
                Block::Table(rows) => {
                    let height = base.font.size * zoom * 1.9;
                    for (i, row) in rows.iter().enumerate() {
                        let cells = row.iter().map(|c| c.replace('\n', " ")).collect();
                        lines.push(Line::Row { cells, y, height, first: i == 0 });
                        y += height;
                    }
                    y += 12.0;
                }
            }
        }
        lines.push(Line::Text { text: String::new(), size: 0.0, bold: false, y: y + 16.0 });
        lines
    }

    fn paint_text(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>, blocks: &[Block]) {
        let r = ctx.rect;
        let theme = ctx.theme;
        canvas.fill_rect(r, 0.0, &Brush::Solid(theme.color("surface")));
        let margin = 24.0;
        let width = (r.width - 2.0 * margin).max(80.0);
        let key = width * 1000.0 + self.zoom;
        if self.text_layout.borrow().0 != key || self.text_layout.borrow().1.is_empty() {
            *self.text_layout.borrow_mut() = (key, Self::layout_text(canvas, blocks, width, &ctx.text_style(), self.zoom));
        }
        let layout = self.text_layout.borrow();
        let bottom = layout.1.last().map_or(0.0, |l| match l {
            Line::Text { y, .. } => *y,
            Line::Row { y, height, .. } => y + height,
        });
        self.content.set((r.width, bottom));
        let grid = Stroke::new(theme.color("border"), 1.0);
        for line in &layout.1 {
            match line {
                Line::Text { text, size, bold, y } => {
                    let top = r.y + y - self.scroll.y;
                    if top + size * 2.0 < r.y || top > r.bottom() || text.is_empty() {
                        continue;
                    }
                    let mut t = ctx.text_style();
                    t.font.size = *size;
                    if *bold {
                        t.font.weight = FontWeight::Bold;
                    }
                    canvas.draw_text(text, RectF::new(r.x + margin, top, width, size * 1.45), &t);
                }
                Line::Row { cells, y, height, first } => {
                    let top = r.y + y - self.scroll.y;
                    if top + height < r.y || top > r.bottom() || cells.is_empty() {
                        continue;
                    }
                    let w = width / cells.len() as f32;
                    let mut t = ctx.text_style();
                    t.font.size *= self.zoom;
                    if *first {
                        t.font.weight = FontWeight::SemiBold;
                    }
                    for (i, c) in cells.iter().enumerate() {
                        let cell = RectF::new(r.x + margin + w * i as f32, top, w, *height);
                        canvas.stroke_rect(cell, 0.0, &grid);
                        canvas.draw_text(c, cell.inflate(-6.0), &t);
                    }
                }
            }
        }
    }
}

impl Component for DocViewer {
    fn class_name(&self) -> &'static str {
        "DocViewer"
    }

    fn control(&self) -> Option<&ControlBase> {
        Some(&self.base)
    }

    fn control_mut(&mut self) -> Option<&mut ControlBase> {
        Some(&mut self.base)
    }

    properties! {
        file: String => "Behavior",
        zoom: f32 => "Appearance",
        sheet: i64 => "Behavior",
        max_document_size: i64 => "Behavior",
        max_pixels: i64 => "Behavior",
        async_load: bool => "Behavior",
        page_indicator: bool => "Appearance",
        provider: Option<ComponentId> => "Behavior",
        error_kind: DocErrorKind => "Behavior";
        events: on_load: (), on_error: String, on_change: i64, on_page_change: i64, on_zoom_change: f64
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("go_to_page", &[PropKind::Int], None).params(&["page"]),
            MethodInfo::new("next_page", &[], None),
            MethodInfo::new("previous_page", &[], None),
            MethodInfo::new("zoom_in", &[], None),
            MethodInfo::new("zoom_out", &[], None),
            MethodInfo::new("current_page", &[], Some(PropKind::Int)),
            MethodInfo::new("page_count", &[], Some(PropKind::Int)),
        ];
        METHODS
    }

    /// A página (a partir de 0) e o zoom pelos métodos; o `on_page_change` e o `on_zoom_change`
    /// avisam como na roda e na pinça.
    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        let page = || if matches!(self.doc, Doc::Sheets(_)) { self.sheet.max(0) as usize } else { self.current_page() };
        match method {
            "go_to_page" => {
                let n = args.first().and_then(|v| v.to_i64().ok()).unwrap_or(0).max(0) as usize;
                self.go_to_page(n);
            }
            "next_page" => {
                let n = page() + 1;
                self.go_to_page(n);
            }
            "previous_page" => {
                let n = page().saturating_sub(1);
                self.go_to_page(n);
            }
            "zoom_in" | "zoom_out" => {
                let b = self.base.bounds();
                let center = PointF::new(b.width / 2.0, b.height / 2.0);
                self.zoom_by(if method == "zoom_in" { 1.25 } else { 0.8 }, center);
                self.clamp_scroll();
            }
            "current_page" => return Ok(PropValue::Int(page() as i64)),
            "page_count" => return Ok(PropValue::Int(self.page_count() as i64)),
            _ => return Err(format!("DocViewer não tem o método '{method}'")),
        }
        self.notify(ctx);
        ctx.repaint();
        Ok(PropValue::Null)
    }

    fn notification(&mut self, freed: ComponentId) {
        if self.provider == Some(freed) {
            self.provider = None;
        }
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        match name {
            "sheet" => {
                self.scroll = PointF::ZERO;
                ctx.repaint();
            }
            "zoom" => {
                self.zoom = self.zoom.clamp(0.25, 6.0);
                ctx.repaint();
            }
            // Outro provedor: o arquivo é lido de novo (convertido por ele, ou não).
            "provider" => {
                self.loaded.clear();
                ctx.repaint();
            }
            _ => {}
        }
    }

    fn wheel(&mut self, ctx: &mut EventCtx<'_>, event: &WheelEvent) {
        if event.modifiers.ctrl {
            self.zoom_by(if event.delta.y > 0.0 { 1.1 } else { 1.0 / 1.1 }, event.position);
        } else if event.modifiers.shift && !event.touch {
            self.scroll.x -= event.delta.y;
        } else {
            self.scroll.x -= event.delta.x;
            self.scroll.y -= event.delta.y;
        }
        self.clamp_scroll();
        self.notify(ctx);
        ctx.repaint();
        ctx.set_handled();
    }

    fn gesture(&mut self, ctx: &mut EventCtx<'_>, event: &GestureEvent) {
        self.scroll = PointF::new(self.scroll.x - event.pan.x, self.scroll.y - event.pan.y);
        self.zoom_by(event.delta_scale.max(0.01), event.center);
        self.clamp_scroll();
        self.notify(ctx);
        ctx.repaint();
        ctx.set_handled();
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        let page = self.base.bounds().height - 40.0;
        match event.key {
            aylis_core::Key::Down => self.scroll.y += 40.0,
            aylis_core::Key::Up => self.scroll.y -= 40.0,
            aylis_core::Key::PageDown | aylis_core::Key::Space => self.scroll.y += page,
            aylis_core::Key::PageUp => self.scroll.y -= page,
            aylis_core::Key::Home => self.scroll = PointF::ZERO,
            aylis_core::Key::End => self.scroll.y = f32::MAX,
            _ => return,
        }
        self.clamp_scroll();
        self.notify(ctx);
        ctx.repaint();
        ctx.set_handled();
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if event.button != PointerButton::Primary {
            return;
        }
        let hit = self.tabs.borrow().iter().find(|(r, _)| r.contains(event.position)).map(|(_, i)| *i);
        if let Some(i) = hit {
            self.sheet = i as i64;
            self.scroll = PointF::ZERO;
            ctx.fire("on_change", EventArgs::Value((i as i64).into()));
            self.notify(ctx);
            ctx.repaint();
        }
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        if self.loaded != self.file && !ctx.design && !self.file.is_empty() {
            let id = ctx.id;
            ctx.ui.poster().post(move |ui| DocViewer::load(ui, id));
        }
        canvas.save();
        canvas.clip_rect(r);
        match &self.doc {
            Doc::Pdf { sizes, renderer } => self.paint_pdf(canvas, ctx, sizes, renderer),
            Doc::Sheets(s) => self.paint_sheets(canvas, ctx, s),
            Doc::Text(b) => self.paint_text(canvas, ctx, b),
            Doc::Error(kind) => {
                canvas.fill_rect(r, 0.0, &Brush::Solid(ctx.theme.color("surface")));
                let mut t = ctx.text_style();
                t.h_align = TextAlign::Center;
                t.wrap = true;
                t.color = ctx.theme.color("error");
                canvas.draw_text(&format!("⚠ {}", kind.message()), r.inflate(-16.0), &t);
            }
            Doc::None | Doc::Loading => {
                canvas.fill_rect(r, 0.0, &Brush::Solid(ctx.theme.color("surface")));
                let mut t = ctx.text_style();
                t.h_align = TextAlign::Center;
                t.color = ctx.theme.color("text_muted");
                let text = match (&self.doc, self.file.is_empty()) {
                    (_, true) => "DocViewer (PDF, XLSX, ODS, CSV, DOCX, ODT)".to_string(),
                    (Doc::Loading, _) => format!("{} {}…", aylis_core::messages::t("Carregando"), self.file),
                    _ => format!("📄 {}", self.file),
                };
                canvas.draw_text(&text, r, &t);
            }
        }
        canvas.restore();
    }
}
