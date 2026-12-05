//! Desenho na GPU no iOS: Skia com Metal, num `CAMetalLayer` posto por baixo do conteúdo da
//! view do winit.
//!
//! Antes, o iOS desenhava só na CPU, e o softbuffer (`backends/cg.rs`) alocava um buffer novo a
//! cada quadro, dizia idade 0 (sem repintar só o que mudou, sem as cópias da rolagem) e subia a
//! imagem inteira para o `CALayer`. Na tela 3x do iPhone isso deixava as listas e as transições
//! lentas. Aqui o Skia pinta na GPU (como o Flutter e o Compose fazem no iOS), guarda a imagem
//! do quadro anterior numa textura (repinta só o que mudou) e o quadro vai para a tela pelo
//! `presentDrawable` da fila do Metal.

use std::ffi::c_void;
use std::num::NonZeroU32;
use std::rc::Rc;

use aylis_core::{Color, RectF};
use aylis_skia::metal::MetalBackend as SkiaMetal;
use aylis_skia::{SkiaCanvas, SkiaRenderer};
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2::msg_send;
use objc2_foundation::{CGPoint, CGRect, CGSize};
use winit::event_loop::ActiveEventLoop;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{Window, WindowAttributes};

use crate::Error;

#[link(name = "Metal", kind = "framework")]
unsafe extern "C" {
    fn MTLCreateSystemDefaultDevice() -> *mut AnyObject;
}

#[link(name = "QuartzCore", kind = "framework")]
unsafe extern "C" {}

/// `MTLPixelFormatBGRA8Unorm`.
const BGRA8_UNORM: usize = 80;

pub(crate) struct MetalBackend {
    skia: SkiaMetal,
    /// `id<MTLDevice>`, `id<MTLCommandQueue>` e o `CAMetalLayer` (as três referências são nossas).
    device: *mut AnyObject,
    queue: *mut AnyObject,
    layer: *mut AnyObject,
    /// A view do winit (não é nossa: a janela a guarda).
    view: *mut AnyObject,
    /// O tamanho (pixels) com que o `CAMetalLayer` foi posto.
    size: (u32, u32),
    // A janela vive tanto quanto a camada.
    _window: Rc<Window>,
}

/// Sem as animações implícitas do Core Animation (a camada mudaria de tamanho devagar).
fn without_animation(f: impl FnOnce()) {
    let Some(transaction) = AnyClass::get("CATransaction") else { return f() };
    unsafe {
        let _: () = msg_send![transaction, begin];
        let _: () = msg_send![transaction, setDisableActions: Bool::YES];
    }
    f();
    unsafe {
        let _: () = msg_send![transaction, commit];
    }
}

pub(crate) fn create(event_loop: &ActiveEventLoop, attributes: WindowAttributes) -> Result<(Rc<Window>, MetalBackend), Error> {
    let window = Rc::new(event_loop.create_window(attributes)?);
    let view = match window.window_handle()?.as_raw() {
        RawWindowHandle::UiKit(h) => h.ui_view.as_ptr() as *mut AnyObject,
        _ => return Err("Metal: a janela não é uma UIView".into()),
    };
    let device = unsafe { MTLCreateSystemDefaultDevice() };
    if device.is_null() {
        return Err("Metal: sem aparelho (MTLCreateSystemDefaultDevice)".into());
    }
    let queue: *mut AnyObject = unsafe { msg_send![device, newCommandQueue] };
    if queue.is_null() {
        unsafe {
            let _: () = msg_send![device, release];
        }
        return Err("Metal: sem fila de comandos".into());
    }
    let Some(skia) = (unsafe { SkiaMetal::new(device as *const c_void, queue as *const c_void) }) else {
        unsafe {
            let _: () = msg_send![queue, release];
            let _: () = msg_send![device, release];
        }
        return Err("Metal: o Skia não criou o contexto".into());
    };
    let class = AnyClass::get("CAMetalLayer").ok_or("Metal: sem a classe CAMetalLayer")?;
    let layer: *mut AnyObject = unsafe { msg_send![class, new] };
    if layer.is_null() {
        return Err("Metal: sem o CAMetalLayer".into());
    }
    unsafe {
        let _: () = msg_send![layer, setDevice: device];
        let _: () = msg_send![layer, setPixelFormat: BGRA8_UNORM];
        let _: () = msg_send![layer, setOpaque: Bool::YES];
        // O quadro só é pintado (o Skia não lê a textura da tela): a mais rápida.
        let _: () = msg_send![layer, setFramebufferOnly: Bool::YES];
        // Por baixo das subviews (o teclado, o WebView, a acessibilidade): índice 0.
        let host: *mut AnyObject = msg_send![view, layer];
        let _: () = msg_send![host, insertSublayer: layer, atIndex: 0u32];
    }
    Ok((window.clone(), MetalBackend { skia, device, queue, layer, view, size: (0, 0), _window: window }))
}

impl MetalBackend {
    /// Põe o `CAMetalLayer` do tamanho da view, com `width` × `height` pixels.
    fn fit(&mut self, width: u32, height: u32) {
        if self.size == (width, height) {
            return;
        }
        self.size = (width, height);
        let (layer, view) = (self.layer, self.view);
        without_animation(|| unsafe {
            let bounds: CGRect = msg_send![view, bounds];
            let frame = CGRect::new(CGPoint::new(0.0, 0.0), bounds.size);
            let _: () = msg_send![layer, setFrame: frame];
            if bounds.size.width > 0.0 {
                let _: () = msg_send![layer, setContentsScale: width as f64 / bounds.size.width];
            }
            let _: () = msg_send![layer, setDrawableSize: CGSize::new(width as f64, height as f64)];
        });
    }

    #[allow(clippy::type_complexity, clippy::too_many_arguments)]
    pub(crate) fn draw(
        &mut self,
        renderer: &SkiaRenderer,
        (width, height): (NonZeroU32, NonZeroU32),
        scale: f32,
        background: Color,
        parts: Option<(&[aylis_core::ScrollMove], &[RectF])>,
        paint: impl FnOnce(&mut SkiaCanvas<'_>, Option<&[RectF]>),
        _capture: bool,
    ) -> Result<Option<Vec<u8>>, Error> {
        self.fit(width.get(), height.get());
        let parts = parts.filter(|_| self.skia.keeps_image(width.get(), height.get()));
        objc2::rc::autoreleasepool(|_| {
            // Espera um dos (três) quadros da camada ficar livre: é o ritmo da tela.
            let drawable: *mut AnyObject = unsafe { msg_send![self.layer, nextDrawable] };
            if drawable.is_null() {
                return Err::<(), Error>("Metal: sem quadro livre (nextDrawable)".into());
            }
            let texture: *mut AnyObject = unsafe { msg_send![drawable, texture] };
            let done = unsafe { self.skia.render_parts(renderer, texture as *const c_void, width.get(), height.get(), scale, background, parts, paint) };
            if done.is_none() {
                return Err("Metal: o Skia não pintou na textura do quadro".into());
            }
            unsafe {
                let buffer: *mut AnyObject = msg_send![self.queue, commandBuffer];
                if buffer.is_null() {
                    return Err("Metal: sem buffer de comandos".into());
                }
                let _: () = msg_send![buffer, presentDrawable: drawable];
                let _: () = msg_send![buffer, commit];
            }
            Ok(())
        })?;
        Ok(None)
    }
}

impl Drop for MetalBackend {
    fn drop(&mut self) {
        self.skia.abandon();
        unsafe {
            let _: () = msg_send![self.layer, removeFromSuperlayer];
            let _: () = msg_send![self.layer, release];
            let _: () = msg_send![self.queue, release];
            let _: () = msg_send![self.device, release];
        }
    }
}
