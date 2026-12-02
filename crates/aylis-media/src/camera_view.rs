//! O componente [`CameraView`]: a imagem ao vivo da câmera, desenhada pelo próprio aylis
//! (cantos, controles por cima), com foto em PNG ou JPEG e o vídeo gravado em MP4.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use aylis_core::{Brush, Canvas, Color, Component, ComponentId, ControlBase, EventArgs, EventCtx, Image, ImageFit, ImageSource, MethodInfo, PaintCtx, PropKind, PropValue, RectF, TextAlign, Ui, properties};

use crate::camera::{CameraCaps, CameraQuality, CameraRequest};
use crate::video::{Frame, Frames};

/// A câmera ao vivo. `active` liga; `camera` escolhe (vazio: a primeira; `front` ou `back`:
/// a da tela ou a de trás, no celular; ou o `id` de `cameras()`, que
/// lista); `mirror` espelha (a câmera frontal costuma parecer mais natural assim).
///
/// A qualidade é igual em qualquer aparelho: `quality` (`low` até 640x480, `medium` até
/// 1280x960, `high` até 1920x1440, `max` o maior) pega o maior tamanho do aparelho até o
/// limite, na proporção do sensor; `resolution` (`1920x1080`) pede um tamanho exato, se a
/// câmera tiver. Os limites do aparelho, depois de abrir (`on_ready`): `sizes` (os tamanhos
/// que a câmera entrega, do maior para o menor), `frame_size` (o de agora) e `has_flash`;
/// `torch` acende o flash como lanterna. A qualidade vale no Android, no Windows, no Linux
/// (V4L2) e no navegador (o ideal do `getUserMedia`); flash, no celular e no navegador que deixa.
///
/// **Gravar:** [`CameraView::start_recording`] grava um MP4 (H.264 + AAC) no tamanho cheio da
/// câmera, na thread dela, com o som do microfone (`record_audio`, `microphone`);
/// [`CameraView::stop_recording`] fecha o arquivo e o `on_recorded` avisa com o caminho. No
/// Windows (Media Foundation); nas outras plataformas, o `on_error` diz que não há.
///
/// **Foto:** [`CameraView::photo`] salva na hora (PNG ou JPEG pela extensão);
/// [`CameraView::take_photo`] codifica numa thread e avisa no `on_photo`.
pub struct CameraView {
    pub base: ControlBase,
    /// Qual câmera: vazio, a primeira; `front` ou `back`, a da tela ou a de trás (celular); ou
    /// o `id` de uma da lista de `cameras()`.
    pub camera: String,
    /// Liga a câmera e mostra a imagem ao vivo; desligado, a câmera fecha.
    pub active: bool,
    /// Espelha a imagem na horizontal (a frontal costuma parecer mais natural assim).
    pub mirror: bool,
    /// Como a imagem ocupa o controle: `contain` (inteira), `cover` (cobre, cortando as
    /// bordas), `stretch`, `center` ou `original`.
    pub fit: ImageFit,
    /// O raio dos cantos arredondados, em pontos (0: retos).
    pub radius: f32,
    /// O tamanho pedido: `low` (até 640x480), `medium` (até 1280x960), `high` (até
    /// 1920x1440) ou `max` (o maior do aparelho).
    pub quality: CameraQuality,
    /// Um tamanho exato (`1920x1080`), se a câmera tiver; vazio: vale a `quality`.
    pub resolution: String,
    /// Acende o flash como lanterna (onde houver: veja `has_flash`).
    pub torch: bool,
    /// Grava o som do microfone junto com o vídeo.
    pub record_audio: bool,
    /// O microfone da gravação (o nome ou o `id` da lista do `Microphone`; vazio: o padrão).
    pub microphone: String,
    /// O pedido de gravar ou de parar, para a thread da câmera.
    record: Arc<Mutex<Option<RecordCommand>>>,
    /// Gravando agora (a thread da câmera marca).
    recording: Arc<AtomicBool>,
    /// O que a câmera aberta oferece (a thread da câmera preenche ao abrir).
    caps: Arc<Mutex<Option<CameraCaps>>>,
    /// O `torch` para a thread da câmera (ela aplica quando muda).
    torch_on: Arc<AtomicBool>,
    frames: Arc<Mutex<Frames>>,
    /// O quadro cheio para a foto (a câmera que mostra os quadros reduzidos à tela).
    full: Arc<Mutex<Option<crate::video::FullFrame>>>,
    quit: Arc<AtomicBool>,
    error: Arc<Mutex<Option<String>>>,
    /// A thread da câmera aberta: a próxima espera ela fechar (muitos celulares não abrem
    /// duas câmeras ao mesmo tempo; sem isso, trocar de câmera congelava a imagem).
    #[cfg(not(target_arch = "wasm32"))]
    worker: Option<std::thread::JoinHandle<()>>,
    #[cfg(target_arch = "wasm32")]
    web: Option<crate::web::WebVideo>,
}

impl Default for CameraView {
    fn default() -> Self {
        Self {
            base: ControlBase::new(320.0, 240.0),
            camera: String::new(),
            active: false,
            mirror: false,
            fit: ImageFit::Cover,
            radius: 0.0,
            quality: CameraQuality::default(),
            resolution: String::new(),
            torch: false,
            record_audio: true,
            microphone: String::new(),
            record: Arc::default(),
            recording: Arc::default(),
            caps: Arc::default(),
            torch_on: Arc::new(AtomicBool::new(false)),
            frames: Arc::default(),
            full: Arc::default(),
            quit: Arc::new(AtomicBool::new(true)),
            error: Arc::default(),
            #[cfg(not(target_arch = "wasm32"))]
            worker: None,
            #[cfg(target_arch = "wasm32")]
            web: None,
        }
    }
}

impl CameraView {
    /// O que a câmera aberta oferece (`None` antes de abrir ou se o sistema não diz).
    pub fn caps(&self) -> Option<CameraCaps> {
        self.caps.lock().ok()?.clone()
    }

    /// Os tamanhos da câmera aberta, do maior para o menor (`4032x3024;1920x1080;...`).
    pub fn sizes(&self) -> String {
        self.caps().map(|c| c.sizes.iter().map(|(w, h)| format!("{w}x{h}")).collect::<Vec<_>>().join(";")).unwrap_or_default()
    }

    /// O tamanho dos quadros de agora (`1280x960`; vazio antes do primeiro).
    pub fn frame_size(&self) -> String {
        // O tamanho da câmera (o da tela pode ser menor: a câmera reduz para ela).
        self.frames
            .lock()
            .ok()
            .filter(|f| !f.queue.is_empty() && f.info.width > 0)
            .map(|f| format!("{}x{}", f.info.width, f.info.height))
            .unwrap_or_default()
    }

    /// A câmera aberta tem flash (para o `torch`).
    pub fn has_flash(&self) -> bool {
        self.caps().is_some_and(|c| c.has_flash)
    }

    fn set_sizes(&mut self, _: String) {}
    fn set_frame_size(&mut self, _: String) {}
    fn set_has_flash(&mut self, _: bool) {}

    fn request(&self) -> CameraRequest {
        CameraRequest { quality: self.quality, resolution: crate::camera::parse_size(&self.resolution) }
    }

    /// O quadro mais recente (para tirar foto ou analisar).
    pub fn frame(ui: &Ui, id: ComponentId) -> Option<Frame> {
        ui.get::<CameraView>(id)?.frames.lock().ok()?.queue.back().cloned()
    }

    /// O quadro para a foto: no tamanho cheio da câmera, mesmo com a tela mostrando os quadros
    /// reduzidos.
    fn photo_frame(ui: &Ui, id: ComponentId) -> Result<Image, String> {
        let full = ui.get::<CameraView>(id).and_then(|c| c.full.lock().ok()?.clone()).and_then(|f| f());
        let frame = full.or_else(|| Self::frame(ui, id)).ok_or_else(|| aylis_core::messages::t("a câmera ainda não mostrou imagem"))?;
        frame.to_image().ok_or_else(|| aylis_core::messages::t("a câmera ainda não mostrou imagem"))
    }

    /// Salva o quadro atual em `path`: JPEG pela extensão `.jpg`/`.jpeg` (qualidade 90), PNG nas
    /// outras. Codifica na hora, na thread de quem chama (para não travar a tela com uma foto de
    /// 12 MP, use [`take_photo`](Self::take_photo)).
    pub fn photo(ui: &Ui, id: ComponentId, path: &std::path::Path) -> Result<(), String> {
        save_photo(&Self::photo_frame(ui, id)?, path)
    }

    /// Tira a foto agora e salva em `path` numa thread (PNG ou JPEG pela extensão): o
    /// `on_photo` avisa com o caminho, ou o `on_error` com o erro.
    pub fn take_photo(ui: &mut Ui, id: ComponentId, path: &str) -> Result<(), String> {
        let image = match Self::photo_frame(ui, id) {
            Ok(i) => i,
            Err(e) => {
                ui.fire(id, "on_error", &EventArgs::Text(e.clone()));
                return Err(e);
            }
        };
        let (poster, path) = (ui.poster(), path.to_string());
        let work = move || {
            let result = save_photo(&image, std::path::Path::new(&path));
            poster.post(move |ui| match result {
                Ok(()) => {
                    ui.fire(id, "on_photo", &EventArgs::Text(path));
                }
                Err(e) => {
                    ui.fire(id, "on_error", &EventArgs::Text(e));
                }
            });
        };
        #[cfg(not(target_arch = "wasm32"))]
        std::thread::Builder::new().name("aylis-photo".into()).spawn(work).map_err(|e| e.to_string())?;
        #[cfg(target_arch = "wasm32")]
        work();
        Ok(())
    }

    /// Começa a gravar em `path` (MP4: H.264 + AAC) no tamanho cheio da câmera, com o som do
    /// microfone se `record_audio`. A câmera precisa estar ligada; o erro também vai para o
    /// `on_error`.
    pub fn start_recording(ui: &mut Ui, id: ComponentId, path: &str) -> Result<(), String> {
        let result = ui.get::<CameraView>(id).ok_or_else(|| "não é um CameraView".to_string()).and_then(|c| c.request_recording(path));
        if let Err(e) = &result {
            ui.fire(id, "on_error", &EventArgs::Text(e.clone()));
        }
        result
    }

    /// Para de gravar: a thread da câmera fecha o arquivo e o `on_recorded` avisa com o caminho.
    pub fn stop_recording(ui: &mut Ui, id: ComponentId) {
        if let Some(c) = ui.get::<CameraView>(id) {
            c.request_stop();
        }
    }

    /// Está gravando.
    pub fn is_recording(ui: &Ui, id: ComponentId) -> bool {
        ui.get::<CameraView>(id).is_some_and(|c| c.recording.load(Ordering::Relaxed))
    }

    fn request_recording(&self, path: &str) -> Result<(), String> {
        if !self.active || self.quit.load(Ordering::Relaxed) {
            return Err(aylis_core::messages::t("a câmera está desligada"));
        }
        if path.trim().is_empty() {
            return Err("start_recording: informe o arquivo".into());
        }
        #[cfg(target_arch = "wasm32")]
        {
            let web = self.web.as_ref().ok_or_else(|| aylis_core::messages::t("a câmera está desligada"))?;
            web.start_recording(path, self.record_audio)?;
            self.recording.store(true, Ordering::Relaxed);
            return Ok(());
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut r = self.record.lock().map_err(|e| e.to_string())?;
            *r = Some(RecordCommand::Start { path: path.into(), audio: self.record_audio, microphone: self.microphone.clone() });
            Ok(())
        }
    }

    fn request_stop(&self) {
        #[cfg(target_arch = "wasm32")]
        if let Some(web) = &self.web {
            web.stop_recording();
            self.recording.store(false, Ordering::Relaxed);
            return;
        }
        if let Ok(mut r) = self.record.lock() {
            *r = Some(RecordCommand::Stop);
        }
    }
}

/// O pedido para a thread da câmera (no navegador, o `MediaRecorder` grava direto).
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
enum RecordCommand {
    Start { path: std::path::PathBuf, audio: bool, microphone: String },
    Stop,
}

/// A gravação em andamento, na thread da câmera.
#[cfg(not(target_arch = "wasm32"))]
struct Recorder {
    writer: crate::mp4_writer::Mp4Writer,
    path: std::path::PathBuf,
    /// O microfone aberto para a gravação e o que ele entregou (48 kHz, estéreo).
    _input: Option<crate::capture::AudioInput>,
    tap: Option<crate::output::Tap>,
    began: std::time::Instant,
    samples: Vec<f32>,
    pcm: Vec<i16>,
    /// O tempo do último quadro escrito (um quadro repetido não entra de novo).
    last: f64,
}

#[cfg(not(target_arch = "wasm32"))]
impl Recorder {
    /// Abre o arquivo no tamanho `size` (o cheio da câmera) e o microfone, se pedido.
    fn start(path: std::path::PathBuf, size: (u32, u32), audio: bool, microphone: &str) -> Result<Self, String> {
        let input = if audio {
            match crate::capture::AudioInput::open(microphone) {
                Ok(i) => Some(i),
                // Sem microfone, grava só a imagem (e avisa no terminal).
                Err(e) => {
                    aylis_core::stderr_line!("aylis-media: a gravação segue sem som: {e}");
                    None
                }
            }
        } else {
            None
        };
        let track = crate::mp4_writer::VideoTrack { width: size.0, height: size.1, fps: 30 };
        let sound = input.as_ref().map(|_| crate::mp4_writer::AudioTrack { rate: crate::output::MIX_RATE, channels: crate::output::MIX_CHANNELS });
        let writer = crate::mp4_writer::Mp4Writer::create(&path, Some(track), sound)?;
        let tap = input.as_ref().map(|i| i.tap_with_limit(None));
        Ok(Self { writer, path, _input: input, tap, began: std::time::Instant::now(), samples: Vec::new(), pcm: Vec::new(), last: -1.0 })
    }

    /// Escreve o quadro (se for do tamanho do vídeo ou maior) e o som que chegou.
    fn write(&mut self, frame: &Frame) -> Result<(), String> {
        let time = self.began.elapsed().as_secs_f64();
        if let Some(image) = frame.to_image() {
            let (w, h) = self.writer.video_size().unwrap_or((0, 0));
            let pixels = match image.source() {
                ImageSource::Bgra { width, height, pixels } if *width >= w && *height >= h => Some((*width, *height, pixels, true)),
                ImageSource::Rgba { width, height, pixels } if *width >= w && *height >= h => Some((*width, *height, pixels, false)),
                _ => None,
            };
            // Um quadro menor (a câmera ainda trocando para o tamanho cheio) fica de fora.
            if let Some((width, height, pixels, bgra)) = pixels.filter(|_| time > self.last) {
                self.writer.write_video(pixels, width, height, bgra, time)?;
                self.last = time;
            }
        }
        if let Some(tap) = &self.tap {
            tap.drain(&mut self.samples);
            if !self.samples.is_empty() {
                self.pcm.clear();
                self.pcm.extend(self.samples.iter().map(|s| (s.clamp(-1.0, 1.0) * 32767.0) as i16));
                self.writer.write_audio(&self.pcm)?;
            }
        }
        Ok(())
    }

    fn finish(self) -> Result<std::path::PathBuf, String> {
        let path = self.path.clone();
        self.writer.finish()?;
        Ok(path)
    }
}

/// Codifica a foto: JPEG pela extensão `.jpg`/`.jpeg`, PNG nas outras.
fn save_photo(image: &Image, path: &std::path::Path) -> Result<(), String> {
    let jpeg = path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("jpg") || e.eq_ignore_ascii_case("jpeg"));
    {
        let frame = image;
        let (w, h, rgba) = match frame.source() {
            ImageSource::Rgba { width, height, pixels } => (*width, *height, pixels.clone()),
            ImageSource::Bgra { width, height, pixels } => {
                let mut px = pixels.clone();
                for p in px.chunks_exact_mut(4) {
                    p.swap(0, 2);
                }
                (*width, *height, px)
            }
            ImageSource::Rgba16 { width, height, pixels } => (*width, *height, aylis_core::rgba16_to_rgba8(pixels)),
            ImageSource::Encoded(bytes) => return aylis_core::files::write(&path.to_string_lossy(), bytes).map_err(|e| e.to_string()),
        };
        if jpeg {
            // O JPEG não tem alfa: a foto vai em RGB.
            let rgb: Vec<u8> = rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
            let mut bytes = Vec::new();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 90)
                .encode(&rgb, w, h, image::ExtendedColorType::Rgb8)
                .map_err(|e| format!("foto: {e}"))?;
            return aylis_core::files::write(&path.to_string_lossy(), &bytes).map_err(|e| e.to_string());
        }
        let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
        let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), w, h);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        // A compressão rápida: um PNG de 12 MP no celular levava 20 s na padrão.
        encoder.set_compression(png::Compression::Fast);
        let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
        writer.write_image_data(&rgba).map_err(|e| e.to_string())
    }
}

impl CameraView {
    fn stop(&mut self) {
        self.quit.store(true, Ordering::Relaxed);
        #[cfg(target_arch = "wasm32")]
        {
            self.web = None;
        }
        // Sem câmera, sem foto do último quadro (e os 12 MP guardados vão embora).
        if let Ok(mut full) = self.full.lock() {
            *full = None;
        }
        if let Ok(mut f) = self.frames.lock() {
            f.queue.clear();
        }
    }

    fn start(&mut self, ctx: &mut EventCtx<'_>) {
        self.stop();
        if let Ok(mut e) = self.error.lock() {
            *e = None;
        }
        if ctx.ui.design_mode() {
            return;
        }
        let poster = ctx.ui.poster();
        #[cfg(target_arch = "wasm32")]
        {
            if let Ok(mut c) = self.caps.lock() {
                *c = None;
            }
            match crate::web::WebVideo::open_camera(&self.camera, &self.request(), self.caps.clone(), self.frames.clone(), self.error.clone(), poster, ctx.id) {
                Ok(w) => self.web = Some(w),
                Err(e) => ctx.fire("on_error", EventArgs::Text(e)),
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let quit = Arc::new(AtomicBool::new(false));
            self.quit = quit.clone();
            let previous = self.worker.take();
            let (frames, error, camera, id) = (self.frames.clone(), self.error.clone(), self.camera.clone(), ctx.id);
            let (request, caps, torch, full) = (self.request(), self.caps.clone(), self.torch_on.clone(), self.full.clone());
            let (record, recording) = (self.record.clone(), self.recording.clone());
            if let Ok(mut c) = caps.lock() {
                *c = None;
            }
            if let Ok(mut f) = full.lock() {
                *f = None;
            }
            let spawned = std::thread::Builder::new().name("aylis-camera".into()).spawn(move || {
                if let Some(previous) = previous {
                    let _ = previous.join();
                    // O último quadro da câmera anterior não fica na tela (com o espelho da nova).
                    if let Ok(mut f) = frames.lock() {
                        f.queue.clear();
                    }
                    poster.post(|ui| ui.request_repaint());
                }
                let fail = |e: String| {
                    if let Ok(mut slot) = error.lock() {
                        *slot = Some(e.clone());
                    }
                    poster.post(move |ui| {
                        ui.fire(id, "on_error", &EventArgs::Text(e));
                        ui.request_repaint();
                    });
                };
                let mut decoder = match crate::camera::open_camera_with(&camera, &request) {
                    Ok(d) => d,
                    Err(e) => return fail(e),
                };
                // A lanterna, como estava pedida; depois, a cada quadro, se mudou.
                let mut torch_now = false;
                let mut ready = false;
                if let Ok(mut f) = full.lock() {
                    *f = decoder.full_frame();
                }
                // O tamanho em que a imagem aparece: a câmera pode entregar já reduzida.
                let mut shown = (0, 0);
                let mut recorder: Option<Recorder> = None;
                // Fecha a gravação e avisa (`on_recorded` com o caminho, ou o erro).
                let close = |r: Recorder| {
                    recording.store(false, Ordering::Relaxed);
                    let result = r.finish();
                    poster.post(move |ui| match result {
                        Ok(path) => {
                            ui.fire(id, "on_recorded", &EventArgs::Text(path.to_string_lossy().into_owned()));
                        }
                        Err(e) => {
                    ui.fire(id, "on_error", &EventArgs::Text(e));
                }
                    });
                };
                while !quit.load(Ordering::Relaxed) {
                    let want = frames.lock().map_or((0, 0), |f| f.want);
                    // Gravando, a câmera entrega o tamanho cheio (a tela reduz na pintura).
                    if want != shown && want.0 > 0 && recorder.is_none() {
                        decoder.set_output_size(want.0, want.1);
                        shown = want;
                    }
                    let Some(frame) = decoder.next_frame() else {
                        if let Some(r) = recorder.take() {
                            close(r);
                        }
                        return fail(decoder.error().unwrap_or_else(|| "a câmera parou".into()));
                    };
                    match record.lock().ok().and_then(|mut r| r.take()) {
                        Some(RecordCommand::Start { path, audio, microphone }) => {
                            if let Some(r) = recorder.take() {
                                close(r);
                            }
                            let info = decoder.info();
                            let size = if info.width > 0 { (info.width, info.height) } else { frame.image.known_size().map_or((0, 0), |s| (s.width as u32, s.height as u32)) };
                            decoder.set_output_size(size.0, size.1);
                            shown = size;
                            match Recorder::start(path, size, audio, &microphone) {
                                Ok(r) => {
                                    recording.store(true, Ordering::Relaxed);
                                    recorder = Some(r);
                                }
                                Err(e) => {
                                    shown = (0, 0);
                                    poster.post(move |ui| {
                                        ui.fire(id, "on_error", &EventArgs::Text(e));
                                    });
                                }
                            }
                        }
                        Some(RecordCommand::Stop) => {
                            if let Some(r) = recorder.take() {
                                close(r);
                            }
                            // A tela volta a receber o tamanho dela.
                            shown = (0, 0);
                        }
                        None => {}
                    }
                    if let Some(r) = recorder.as_mut() {
                        if let Err(e) = r.write(&frame) {
                            if let Some(r) = recorder.take() {
                                close(r);
                            }
                            shown = (0, 0);
                            poster.post(move |ui| {
                                        ui.fire(id, "on_error", &EventArgs::Text(e));
                                    });
                        }
                    }
                    let wanted = torch.load(Ordering::Relaxed);
                    if wanted != torch_now {
                        decoder.set_torch(wanted);
                        torch_now = wanted;
                    }
                    if !ready {
                        // O primeiro quadro: os limites do aparelho já são conhecidos.
                        ready = true;
                        if let Ok(mut c) = caps.lock() {
                            *c = decoder.camera_caps();
                        }
                        poster.post(move |ui| {
                            ui.fire(id, "on_ready", &EventArgs::None);
                        });
                    }
                    // Mandaram parar enquanto o quadro chegava: ele não entra (seria o da câmera velha).
                    if quit.load(Ordering::Relaxed) {
                        break;
                    }
                    if let Ok(mut f) = frames.lock() {
                        f.live = true;
                        // O tamanho da câmera (o `info` do decodificador), não o do quadro
                        // reduzido para a tela.
                        let info = decoder.info();
                        let (w, h) = if info.width > 0 {
                            (info.width, info.height)
                        } else {
                            frame.image.known_size().map_or((0, 0), |s| (s.width as u32, s.height as u32))
                        };
                        f.info.width = w;
                        f.info.height = h;
                        f.queue.clear();
                        f.queue.push_back(frame);
                    }
                    // Só a área desta câmera, e um aviso até a tela atender.
                    crate::video::notify_frame(&poster, id);
                }
                // A câmera fechou gravando: o arquivo fecha junto.
                if let Some(r) = recorder.take() {
                    close(r);
                }
            });
            match spawned {
                Ok(handle) => self.worker = Some(handle),
                Err(e) => ctx.fire("on_error", EventArgs::Text(e.to_string())),
            }
        }
    }
}

impl Drop for CameraView {
    fn drop(&mut self) {
        self.quit.store(true, Ordering::Relaxed);
    }
}

impl Component for CameraView {
    fn class_name(&self) -> &'static str {
        "CameraView"
    }

    fn control(&self) -> Option<&ControlBase> {
        Some(&self.base)
    }

    fn control_mut(&mut self) -> Option<&mut ControlBase> {
        Some(&mut self.base)
    }

    properties! {
        camera: String => "Behavior",
        active: bool => "Behavior",
        mirror: bool => "Appearance",
        fit: ImageFit => "Appearance",
        radius: f32 => "Appearance",
        quality: CameraQuality => "Behavior",
        resolution: String => "Behavior",
        torch: bool => "Behavior",
        record_audio: bool => "Behavior",
        microphone: String => "Behavior";
        events: on_error: String, on_ready: (), on_recorded: String, on_photo: String;
        computed: sizes: String => sizes / set_sizes, frame_size: String => frame_size / set_frame_size, has_flash: bool => has_flash / set_has_flash
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("take_photo", &[PropKind::String], None).params(&["path"]),
            MethodInfo::new("start_recording", &[PropKind::String], None).params(&["path"]),
            MethodInfo::new("stop_recording", &[], None),
            MethodInfo::new("is_recording", &[], Some(PropKind::Bool)),
        ];
        METHODS
    }

    /// Pelo protocolo e nas outras linguagens: a foto sai pelo `on_photo`, o vídeo pelo
    /// `on_recorded`.
    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        let path = args.first().and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
        match method {
            "take_photo" => {
                let id = ctx.id;
                ctx.ui.poster().post(move |ui| {
                    let _ = CameraView::take_photo(ui, id, &path);
                });
                Ok(PropValue::Null)
            }
            "start_recording" => self.request_recording(&path).map(|_| PropValue::Null),
            "stop_recording" => {
                self.request_stop();
                Ok(PropValue::Null)
            }
            "is_recording" => Ok(PropValue::Bool(self.recording.load(Ordering::Relaxed))),
            _ => Err(format!("CameraView não tem o método '{method}'")),
        }
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        if name == "torch" {
            self.torch_on.store(self.torch, Ordering::Relaxed);
            #[cfg(target_arch = "wasm32")]
            if let Some(web) = &self.web {
                web.set_torch(self.torch);
            }
            return;
        }
        // Trocar a qualidade com a câmera ligada reabre nela.
        if matches!(name, "active" | "camera") || (matches!(name, "quality" | "resolution") && self.active) {
            if self.active {
                self.start(ctx);
            } else {
                self.stop();
            }
            ctx.repaint();
        }
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        // O tamanho em pixels em que a imagem aparece: a câmera entrega já perto dele (um
        // quadro de 12 MP numa tela de 1080 px de largura é desperdício).
        if let Ok(mut f) = self.frames.lock() {
            let scale = canvas.device_scale().max(0.1);
            f.want = ((r.width * scale).round().max(0.0) as u32, (r.height * scale).round().max(0.0) as u32);
        }
        canvas.save();
        if self.radius > 0.0 {
            canvas.clip_round_rect(r, self.radius);
        } else {
            canvas.clip_rect(r);
        }
        canvas.fill_rect(r, 0.0, &Brush::Solid(ctx.colors.fill.unwrap_or(Color::rgb(0x11, 0x11, 0x11))));
        let frame = self.frames.lock().ok().and_then(|f| f.queue.back().cloned());
        match frame {
            Some(frame) => {
                if let Some(size) = canvas.image_size(&frame.image) {
                    let (src, dest) = self.fit.place(size, r);
                    if self.mirror {
                        canvas.save();
                        canvas.translate(r.x * 2.0 + r.width, 0.0);
                        canvas.scale(-1.0, 1.0);
                        canvas.draw_image(&frame.image, src, dest, 1.0);
                        canvas.restore();
                    } else {
                        canvas.draw_image(&frame.image, src, dest, 1.0);
                    }
                }
            }
            None => {
                let mut t = ctx.text_style();
                t.color = ctx.colors.text.unwrap_or(Color::WHITE.with_opacity(0.8));
                t.h_align = TextAlign::Center;
                t.wrap = true;
                let text = match self.error.lock().ok().and_then(|e| e.clone()) {
                    Some(e) => format!("⚠ {e}"),
                    None if self.active => "…".into(),
                    None => "📷".into(),
                };
                canvas.draw_text(&text, RectF::new(r.x + 12.0, r.y, r.width - 24.0, r.height), &t);
            }
        }
        canvas.restore();
    }
}
