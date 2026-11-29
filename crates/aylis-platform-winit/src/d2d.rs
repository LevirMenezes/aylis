//! Desenho com Direct2D (Windows, sem Skia): direto na janela, acelerado pela GPU.

use std::num::NonZeroU32;
use std::rc::Rc;

use aylis_core::Color;
use aylis_d2d::{D2dCanvas, D2dRenderer, HwndTarget};
use winit::event_loop::ActiveEventLoop;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{Window, WindowAttributes};

use crate::Error;

pub(crate) struct D2dBackend {
    target: HwndTarget,
    /// Na saída HDR, o aviso do Windows de que o HDR do monitor mudou (o brilho do SDR).
    color_watch: Option<crate::win32::ColorWatch>,
    hwnd: isize,
}

impl D2dBackend {
    /// A placa de vídeo em que a janela desenha.
    pub(crate) fn adapter(&self) -> Option<String> {
        self.target.adapter().map(str::to_string)
    }

    /// A janela mudou de lugar: com a placa que segue o monitor, troca se for preciso
    /// (`Ok(true)`: trocou). `force`: confere mesmo sem mudar de monitor (a tela mudou).
    pub(crate) fn follow_monitor(&mut self, renderer: &D2dRenderer, force: bool) -> Result<bool, Error> {
        Ok(self.target.follow_monitor(renderer, force)?)
    }

    /// O `frame_reuse_kb` próprio do form da janela (`None`: o do projeto), passado a cada
    /// quadro: trocar a propriedade em execução vale no quadro seguinte.
    pub(crate) fn set_frame_reuse_kb(&mut self, kb: Option<u32>) {
        self.target.set_frame_reuse_kb(kb);
    }

    /// O `blend_compositor` próprio do form da janela (`None`: o do projeto), a cada quadro.
    pub(crate) fn set_blend_compositor(&mut self, compositor: Option<aylis_core::gpu::BlendCompositor>) {
        self.target.set_blend_compositor(compositor);
    }

    /// O modo de apresentar do form mudou (`Ok(true)`: recriou o alvo).
    pub(crate) fn set_present(&mut self, renderer: &D2dRenderer, present: aylis_core::gpu::PresentMode) -> Result<bool, Error> {
        Ok(self.target.set_present(renderer, present)?)
    }

    /// Relê o HDR do monitor (o sistema avisou): `true` se o branco do SDR ou o brilho mudou.
    pub(crate) fn recheck_hdr(&mut self) -> bool {
        self.target.recheck_hdr()
    }

    /// A profundidade da saída do form mudou (`Ok(true)`: recriou o alvo).
    pub(crate) fn set_color_output(&mut self, renderer: &D2dRenderer, color: aylis_core::gpu::ColorOutput) -> Result<bool, Error> {
        let changed = self.target.set_color_output(renderer, color)?;
        self.color_watch = watch(self.hwnd, color);
        Ok(changed)
    }

    /// A regra de placa do form mudou (`Ok(true)`: trocou de placa).
    pub(crate) fn set_choice(&mut self, renderer: &D2dRenderer, choice: aylis_core::gpu::GpuChoice) -> Result<bool, Error> {
        Ok(self.target.set_choice(renderer, choice)?)
    }
}

/// `vsync = false` apresenta sem esperar o monitor (medições).
pub(crate) fn create(
    event_loop: &ActiveEventLoop,
    attributes: WindowAttributes,
    renderer: &D2dRenderer,
    vsync: bool,
    gpu: aylis_core::gpu::GpuChoice,
    present: aylis_core::gpu::PresentMode,
    color: aylis_core::gpu::ColorOutput,
) -> Result<(Rc<Window>, D2dBackend), Error> {
    let window = event_loop.create_window(attributes)?;
    let RawWindowHandle::Win32(handle) = window.window_handle()?.as_raw() else {
        return Err("Direct2D: a janela não é do Windows".into());
    };
    let size = window.inner_size();
    // Na placa que o form pede (com `monitor`, a do monitor em que a janela nasce).
    let hwnd = handle.hwnd.get();
    let target = renderer.hwnd_target_colored(hwnd, size.width, size.height, vsync, gpu, present, color)?;
    Ok((Rc::new(window), D2dBackend { target, color_watch: watch(hwnd, color), hwnd }))
}

/// O aviso de cor do monitor só na saída HDR (é a única que usa o branco do SDR).
fn watch(hwnd: isize, color: aylis_core::gpu::ColorOutput) -> Option<crate::win32::ColorWatch> {
    (color == aylis_core::gpu::ColorOutput::Hdr).then(|| crate::win32::watch_color(hwnd)).flatten()
}

impl D2dBackend {
    pub(crate) fn draw(
        &mut self,
        renderer: &D2dRenderer,
        (width, height): (NonZeroU32, NonZeroU32),
        scale: f32,
        background: Color,
        parts: Option<(&[aylis_core::ScrollMove], &[aylis_core::RectF])>,
        paint: impl FnOnce(&mut D2dCanvas<'_>, Option<&[aylis_core::RectF]>),
        capture: bool,
    ) -> Result<Option<Vec<u8>>, Error> {
        // A captura (AYLIS_SNAPSHOT) é um segundo desenho fora da tela, inteiro: o alvo da janela
        // não devolve os pixels. Por isso a pintura vai para um ou para o outro.
        if capture {
            return Ok(renderer.render_rgba(width.get(), height.get(), scale, background, |c| paint(c, None)));
        }
        if !self.target.draw_parts(renderer, width.get(), height.get(), scale, background, parts, paint)? {
            // Dispositivo perdido: o alvo foi recriado; o próximo quadro desenha.
        }
        Ok(None)
    }
}
