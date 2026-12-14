//! Vistas nativas sobre os controles ([`Component::native_view`](aylis_core::Component::native_view)):
//! o navegador embutido do `WebView`. No desktop e no iOS é o `wry` (WebView2 no Windows,
//! WKWebView no macOS e no iOS, WebKitGTK no Linux), uma vista filha posicionada sobre o
//! controle; no navegador, um `<iframe>` por cima do canvas; no Android, o `WebView` do
//! sistema numa janela-filha da `AylisActivity`, sobre o controle.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use aylis_core::{ComponentId, EventArgs, NativeCommand, NativeView, RectF, Ui, WebMessage};
use winit::window::Window;

/// Eventos que a página mandou, entregues ao `Ui` no loop (`on_load`, `on_navigate`,
/// `on_blocked`, `on_message`): o componente, o evento, o texto e a URL de quem mandou (na
/// mensagem).
type Events = Rc<RefCell<Vec<(ComponentId, &'static str, String, String)>>>;

#[cfg(native_webview)]
struct Hosted {
    view: wry::WebView,
    /// O ambiente com a pasta de dados (vive tanto quanto a vista).
    _context: Option<Box<wry::WebContext>>,
    generation: u64,
    rect: RectF,
    /// As partes que aparecem (`NativeViewSlot::visible_parts`, na janela); `None`: inteira.
    shape: Option<Vec<RectF>>,
    visible: bool,
    /// O JavaScript ligado (`scripts`): só se escolhe ao criar a vista.
    scripts: bool,
    /// Para onde a página pode navegar (o handler do wry consulta na hora).
    navigation: Rc<RefCell<Vec<String>>>,
    /// macOS e iOS: o contêiner que recorta a vista (veja `apple_clip`).
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    clip: apple::Clip,
}

#[cfg(android_webview)]
struct Hosted {
    id: u64,
    /// Pixels por unidade lógica.
    scale: f32,
    generation: u64,
    rect: RectF,
    /// As partes que aparecem (`NativeViewSlot::visible_parts`, na janela); `None`: inteira.
    /// A `AylisActivity` recorta o painel da vista nelas.
    shape: Option<Vec<RectF>>,
    visible: bool,
    /// O JavaScript ligado (`scripts`): só se escolhe ao criar a vista.
    scripts: bool,
}

#[cfg(web_webview)]
struct Hosted {
    frame: web_sys::HtmlIFrameElement,
    /// O canvas do form: o iframe acompanha a posição dele na página.
    canvas: web_sys::HtmlCanvasElement,
    /// Último `left;top;width;height` gravado (evita mexer no DOM à toa).
    placed: RefCell<String>,
    generation: u64,
    rect: RectF,
    /// As partes que aparecem (o recorte dos pais menos os popups por cima), nas coordenadas
    /// de `rect`; `None`: inteira.
    shape: Option<Vec<RectF>>,
    visible: bool,
    _listeners: Vec<wasm_bindgen::closure::Closure<dyn FnMut(web_sys::Event)>>,
}

#[derive(Default)]
pub(crate) struct NativeViews {
    hosted: HashMap<ComponentId, Hosted>,
    /// As que não puderam ser criadas, com a página (`generation`) da tentativa.
    failed: HashMap<ComponentId, u64>,
    events: Events,
    /// A última página de cada vista (no Android, a URL das mensagens).
    #[cfg(android_webview)]
    pages: HashMap<ComponentId, String>,
}

impl NativeViews {
    /// Cria, move, recarrega e tira as vistas conforme os controles; entrega os eventos.
    /// `windows`: cada form com a janela dele, onde o conteúdo começa nela (no navegador, as
    /// janelas flutuantes ficam no mesmo canvas) e se ele aparece (coberto por um maximizado, não).
    pub(crate) fn sync(&mut self, ui: &mut Ui, windows: &[(ComponentId, Rc<Window>, aylis_core::PointF, bool)]) {
        let mut seen = HashSet::new();
        // Com o layout pendente, a visibilidade e o lugar são os do último layout: na abertura,
        // os do tamanho de projeto do form (1200 de largura), antes de a vista do celular
        // esconder o que não cabe. A vista nativa que nascesse aí carregaria a página à toa (o
        // lingote 3D da Landing baixava ~10 MB no celular, onde fica escondido).
        let settled = !ui.needs_layout();
        for (form, window, origin, shown) in windows {
            // O form com zoom: a vista nativa acompanha (posição e tamanho em pontos da janela).
            let zoom = ui.form_zoom(*form);
            // O primeiro da ordem de tabulação do form: só ele recebe o foco ao nascer (antes
            // todo WebView tomava o foco do teclado; o relatório do Tabernáculo, W01).
            let first = ui.tab_order(*form).first().copied();
            for mut slot in ui.native_views(*form) {
                let to_window = |r: RectF| RectF::new(origin.x + r.x * zoom, origin.y + r.y * zoom, r.width * zoom, r.height * zoom);
                // O recorte dos pais e os buracos dos popups abertos por cima (a lista do
                // ComboBox não fica mais debaixo da vista).
                let shape = slot.visible_parts().map(|parts| parts.into_iter().map(to_window).collect::<Vec<_>>());
                slot.rect = to_window(slot.rect);
                slot.visible &= *shown;
                seen.insert(slot.id);
                let NativeView::Web { url, html, generation, navigation, sandbox, background, data_dir, browser_args, scripts } = &slot.view;
                // O JavaScript só se escolhe ao criar a vista: mudou, ela nasce de novo.
                #[cfg(any(native_webview, android_webview))]
                if self.hosted.get(&slot.id).is_some_and(|h| h.scripts != *scripts) {
                    if let Some(h) = self.hosted.remove(&slot.id) {
                        destroy(&h);
                    }
                }
                match self.hosted.get_mut(&slot.id) {
                    Some(h) => {
                        set_navigation(h, navigation);
                        if h.generation != *generation {
                            h.generation = *generation;
                            set_sandbox(h, sandbox);
                            load(h, url, html);
                        }
                        if h.rect != slot.rect || h.shape != shape || cfg!(web_webview) {
                            h.rect = slot.rect;
                            h.shape = shape;
                            place(h);
                        }
                        if h.visible != slot.visible {
                            h.visible = slot.visible;
                            show(h);
                        }
                        for c in &slot.commands {
                            command(h, c);
                        }
                    }
                    // Escondida: só nasce quando aparece (um WebView que o app nunca mostra não
                    // custa nada). E a que falhou não tenta de novo a cada quadro: criar um
                    // WebView2 é lento e bloqueia (a tela caía para 1 quadro por segundo e a
                    // mensagem de erro se repetia); tenta de novo quando a página muda.
                    None if !slot.visible || !settled || self.failed.get(&slot.id) == Some(generation) => {}
                    None => {
                        let page = Page { url, html, navigation, sandbox, background: *background, data_dir, browser_args, scripts: *scripts };
                        if let Some(mut h) = create(window, slot.id, &page, slot.rect, slot.visible, first == Some(slot.id), &self.events) {
                            h.generation = *generation;
                            if shape.is_some() {
                                h.shape = shape;
                                place(&h);
                            }
                            for c in &slot.commands {
                                command(&h, c);
                            }
                            self.hosted.insert(slot.id, h);
                            self.failed.remove(&slot.id);
                        } else {
                            self.failed.insert(slot.id, *generation);
                        }
                    }
                }
            }
        }
        self.hosted.retain(|id, h| {
            let keep = seen.contains(id);
            if !keep {
                destroy(h);
            }
            keep
        });
        #[cfg(android_webview)]
        for (id, kind, text) in crate::android_jni::take_web_events() {
            let id = ComponentId::from_u64(id);
            let name = match kind {
                0 => "on_load",
                1 => "on_navigate",
                _ => "on_message",
            };
            // O WebView do Android não diz quem mandou: vale a página aberta (como no Linux).
            if name != "on_message" {
                self.pages.insert(id, text.clone());
            }
            let page = self.pages.get(&id).cloned().unwrap_or_default();
            self.events.borrow_mut().push((id, name, text, page));
        }
        #[cfg(all(native_webview, target_os = "linux"))]
        pump_gtk();
        let events = std::mem::take(&mut *self.events.borrow_mut());
        for (id, event, text, url) in events {
            // A mensagem vai ao componente, que confere a origem antes do `on_message`.
            if event == "on_message" {
                ui.send_message(id, &WebMessage { text, url });
            } else {
                ui.fire(id, event, &EventArgs::Text(text));
            }
        }
    }

    /// Há vistas que precisam do laço acordado (o GTK no Linux avança junto com o aylis).
    pub(crate) fn needs_pump(&self) -> bool {
        cfg!(all(native_webview, target_os = "linux")) && !self.hosted.is_empty()
    }

}

// ----- desktop: wry ----------------------------------------------------------

#[cfg(native_webview)]
fn bounds(r: RectF) -> wry::Rect {
    use wry::dpi::{LogicalPosition, LogicalSize};
    wry::Rect { position: LogicalPosition::new(r.x as f64, r.y as f64).into(), size: LogicalSize::new(r.width as f64, r.height as f64).into() }
}

/// O que uma vista nova abre (as partes da `NativeView::Web`).
struct Page<'a> {
    url: &'a str,
    html: &'a str,
    #[cfg_attr(not(native_webview), allow(dead_code))]
    navigation: &'a [String],
    #[cfg_attr(not(web_webview), allow(dead_code))]
    sandbox: &'a str,
    #[cfg_attr(not(native_webview), allow(dead_code))]
    background: Option<aylis_core::Color>,
    #[cfg_attr(not(native_webview), allow(dead_code))]
    data_dir: &'a str,
    /// Só o WebView2 (Windows) aceita argumentos do navegador.
    #[cfg_attr(not(all(native_webview, target_os = "windows")), allow(dead_code))]
    browser_args: &'a str,
    /// O JavaScript ligado; no navegador, o `sandbox` já vem sem o `allow-scripts`.
    #[cfg_attr(not(any(native_webview, android_webview)), allow(dead_code))]
    scripts: bool,
}

/// O runtime de versão fixa do WebView2 (`publish.windows.webview2 = fixed`): a pasta
/// `WebView2` ao lado do executável, que a publicação põe ali. O wry cria o ambiente sem pasta
/// do navegador, e o carregador do WebView2 (ligado dentro do `.exe`) lê então a
/// `WEBVIEW2_BROWSER_EXECUTABLE_FOLDER`; quem já a definiu (o administrador, um teste) vale.
#[cfg(all(native_webview, target_os = "windows"))]
fn fixed_webview2_runtime() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        const VAR: &str = "WEBVIEW2_BROWSER_EXECUTABLE_FOLDER";
        if std::env::var_os(VAR).is_some() {
            return;
        }
        let Some(dir) = std::env::current_exe().ok().and_then(|exe| exe.parent().map(|d| d.join("WebView2"))) else { return };
        if dir.join("msedgewebview2.exe").is_file() {
            // SAFETY: no Windows, o `SetEnvironmentVariableW` é seguro entre threads (a exigência
            // de `unsafe` vem do `setenv` do POSIX); roda uma vez, antes da primeira vista.
            unsafe { std::env::set_var(VAR, &dir) };
        }
    });
}

#[cfg(native_webview)]
fn create(window: &Rc<Window>, id: ComponentId, page: &Page<'_>, rect: RectF, visible: bool, focused: bool, events: &Events) -> Option<Hosted> {
    #[cfg(target_os = "windows")]
    fixed_webview2_runtime();
    let (e1, e2, e3) = (events.clone(), events.clone(), events.clone());
    let navigation = Rc::new(RefCell::new(page.navigation.to_vec()));
    let allowed = navigation.clone();
    // A pasta de dados (W07): um ambiente próprio, que vive com a vista.
    let mut context = (!page.data_dir.is_empty()).then(|| Box::new(wry::WebContext::new(Some(std::path::PathBuf::from(page.data_dir)))));
    let mut builder = match context.as_deref_mut() {
        Some(ctx) => wry::WebViewBuilder::new_with_web_context(ctx),
        None => wry::WebViewBuilder::new(),
    };
    if let Some(c) = page.background {
        builder = builder.with_background_color((c.r, c.g, c.b, c.a));
    }
    // Sem scripts (a página de outra pessoa): o WebView2 `IsScriptEnabled`, o WKWebView
    // `allowsContentJavaScript`, o WebKitGTK `enable-javascript`.
    if !page.scripts {
        builder = builder.with_javascript_disabled();
    }
    #[cfg(target_os = "windows")]
    if !page.browser_args.is_empty() {
        use wry::WebViewBuilderExtWindows;
        builder = builder.with_additional_browser_args(page.browser_args);
    }
    let mut builder = builder
        .with_bounds(bounds(rect))
        .with_visible(visible)
        .with_focused(focused)
        // A URL de quem mandou (no Linux, a da página principal mesmo vindo de um iframe).
        .with_ipc_handler(move |req| e1.borrow_mut().push((id, "on_message", req.body().clone(), req.uri().to_string())))
        .with_navigation_handler(move |url| {
            let ok = aylis_core::navigation_allowed(&allowed.borrow(), &url);
            e2.borrow_mut().push((id, if ok { "on_navigate" } else { "on_blocked" }, url, String::new()));
            ok
        })
        .with_on_page_load_handler(move |event, url| {
            if matches!(event, wry::PageLoadEvent::Finished) {
                e3.borrow_mut().push((id, "on_load", url, String::new()));
            }
        });
    builder = if !page.url.is_empty() { builder.with_url(page.url) } else { builder.with_html(page.html) };
    #[cfg(target_os = "linux")]
    if gtk::init().is_err() {
        aylis_core::stderr_line!("aylis: WebView: o GTK não iniciou (o WebView no Linux precisa do X11)");
        return None;
    }
    // No iOS o wry põe a vista dentro da do app (não há janela filha).
    #[cfg(target_os = "ios")]
    let built = builder.build(&**window);
    #[cfg(not(target_os = "ios"))]
    let built = builder.build_as_child(&**window);
    match built {
        Ok(view) => {
            #[cfg(any(target_os = "macos", target_os = "ios"))]
            let clip = apple::Clip::wrap(&view);
            let h = Hosted {
                view,
                _context: context,
                generation: 0,
                rect,
                shape: None,
                visible,
                scripts: page.scripts,
                navigation,
                #[cfg(any(target_os = "macos", target_os = "ios"))]
                clip,
            };
            // No iOS o wry não posiciona a vista (ela nasce do tamanho da do app): o contêiner põe.
            #[cfg(any(target_os = "macos", target_os = "ios"))]
            place(&h);
            Some(h)
        }
        Err(e) => {
            aylis_core::stderr_line!("aylis: WebView: {e}");
            None
        }
    }
}

#[cfg(native_webview)]
fn load(h: &Hosted, url: &str, html: &str) {
    let _ = if !url.is_empty() { h.view.load_url(url) } else { h.view.load_html(html) };
}

#[cfg(native_webview)]
fn set_navigation(h: &Hosted, navigation: &[String]) {
    if *h.navigation.borrow() != navigation {
        *h.navigation.borrow_mut() = navigation.to_vec();
    }
}

/// O `sandbox` só existe no `<iframe>` do navegador.
#[cfg(native_webview)]
fn set_sandbox(_h: &Hosted, _sandbox: &str) {}

#[cfg(all(native_webview, not(any(target_os = "macos", target_os = "ios"))))]
fn place(h: &Hosted) {
    let _ = h.view.set_bounds(bounds(h.rect));
    shape_window(h);
}

/// macOS e iOS: o contêiner fica no retângulo que envolve as partes que aparecem e recorta a
/// vista (a pintura e o clique fora dele não chegam a ela: o recorte dos pais, como o painel
/// encolhido do Android), e os buracos dos popups do Aylis abertos por cima saem pela máscara
/// da camada. Sem parte que apareça, o contêiner some.
#[cfg(all(native_webview, any(target_os = "macos", target_os = "ios")))]
fn place(h: &Hosted) {
    h.clip.place(&h.view, &apple_clip(h.rect, h.shape.as_deref()));
}

/// Recorta a janela da vista nas partes que aparecem (`SetWindowRgn`): o recorte dos pais e os
/// buracos dos popups do Aylis abertos por cima. As janelas filhas do WebView2 ficam dentro da
/// região da janela que as contém.
#[cfg(all(native_webview, target_os = "windows"))]
fn shape_window(h: &Hosted) {
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Gdi::{CombineRgn, CreateRectRgn, DeleteObject, RGN_OR, SetWindowRgn};
    use windows::Win32::UI::WindowsAndMessaging::GetClientRect;
    use wry::WebViewExtWindows;
    let view = HWND(h.view.hwnd().0);
    // SAFETY: `view` é a janela viva da vista. As regiões criadas aqui são apagadas depois de
    // somadas, e a final passa a ser do sistema com o `SetWindowRgn` (que apaga a anterior).
    unsafe {
        let Some(parts) = &h.shape else {
            SetWindowRgn(view, None, true);
            return;
        };
        // Pontos da janela para pixels: o tamanho da vista em pixels (o `set_bounds` acima já
        // aplicou) sobre o tamanho em pontos.
        let mut client = RECT::default();
        let _ = GetClientRect(view, &mut client);
        let sx = client.right as f32 / h.rect.width.max(1.0);
        let sy = client.bottom as f32 / h.rect.height.max(1.0);
        let region = CreateRectRgn(0, 0, 0, 0);
        for p in parts {
            let x0 = ((p.x - h.rect.x) * sx).round() as i32;
            let y0 = ((p.y - h.rect.y) * sy).round() as i32;
            let x1 = ((p.right() - h.rect.x) * sx).round() as i32;
            let y1 = ((p.bottom() - h.rect.y) * sy).round() as i32;
            let part = CreateRectRgn(x0, y0, x1, y1);
            CombineRgn(Some(region), Some(region), Some(part), RGN_OR);
            let _ = DeleteObject(part.into());
        }
        SetWindowRgn(view, Some(region), true);
    }
}

/// Linux: recorta a janela X11 da vista (a janela GTK que o wry põe dentro da do form) nas
/// partes que aparecem, na pintura e na entrada (`gtk_widget_shape_combine_region` e
/// `input_shape_combine_region`, a extensão SHAPE do X11): o recorte dos pais e os buracos dos
/// popups do Aylis abertos por cima, como o `SetWindowRgn` no Windows. As coordenadas do GTK
/// são lógicas (as do `set_bounds` do wry), as mesmas da vista.
#[cfg(all(native_webview, target_os = "linux"))]
fn shape_window(h: &Hosted) {
    use gtk::prelude::WidgetExt;
    use wry::WebViewExtUnix;
    // A janela GTK de topo que contém o WebKit (a do wry, sobre a janela X11 filha).
    let Some(top) = h.view.webview().toplevel() else { return };
    let region = h.shape.as_ref().map(|parts| {
        let region = gtk::cairo::Region::create();
        for r in gtk_parts(h.rect, parts) {
            let _ = region.union_rectangle(&gtk::cairo::RectangleInt::new(r.0, r.1, r.2, r.3));
        }
        region
    });
    top.shape_combine_region(region.as_ref());
    top.input_shape_combine_region(region.as_ref());
}

/// As partes que aparecem, relativas ao canto da vista, em `(x, y, largura, altura)` inteiros
/// (as bordas arredondadas uma a uma, para partes vizinhas não deixarem fresta).
#[cfg(any(all(native_webview, target_os = "linux"), test))]
fn gtk_parts(rect: RectF, parts: &[RectF]) -> Vec<(i32, i32, i32, i32)> {
    parts
        .iter()
        .filter_map(|p| {
            let x0 = (p.x - rect.x).round() as i32;
            let y0 = (p.y - rect.y).round() as i32;
            let x1 = (p.right() - rect.x).round() as i32;
            let y1 = (p.bottom() - rect.y).round() as i32;
            (x1 > x0 && y1 > y0).then_some((x0, y0, x1 - x0, y1 - y0))
        })
        .collect()
}

/// Onde ficam, no macOS e no iOS, o contêiner que recorta a vista e a vista dentro dele.
#[derive(Debug, PartialEq)]
#[cfg_attr(not(any(test, all(native_webview, any(target_os = "macos", target_os = "ios")))), allow(dead_code))]
struct AppleClip {
    /// O contêiner, em pontos da janela: o retângulo que envolve as partes que aparecem.
    frame: RectF,
    /// A vista, relativa ao canto do contêiner (o tamanho de sempre: a página não muda de
    /// layout por estar recortada).
    view: RectF,
    /// Os retângulos da máscara, relativos ao canto do contêiner; `None`: sem buraco, o
    /// contêiner já recorta.
    mask: Option<Vec<RectF>>,
}

/// O recorte da vista no macOS e no iOS, das partes que aparecem (`None`: inteira). Volta
/// `None` quando nada aparece (a vista some). Com coordenadas de cima para baixo; o macOS
/// vira o eixo com `flip_y` onde a vista não é flipped.
#[cfg(any(test, all(native_webview, any(target_os = "macos", target_os = "ios"))))]
fn apple_clip(rect: RectF, parts: Option<&[RectF]>) -> Option<AppleClip> {
    let Some(parts) = parts else {
        return Some(AppleClip { frame: rect, view: RectF::new(0.0, 0.0, rect.width, rect.height), mask: None });
    };
    let parts: Vec<RectF> = parts.iter().copied().filter(|p| p.width > 0.0 && p.height > 0.0).collect();
    let first = parts.first()?;
    let (mut x0, mut y0, mut x1, mut y1) = (first.x, first.y, first.right(), first.bottom());
    let mut area = 0.0;
    for p in &parts {
        x0 = x0.min(p.x);
        y0 = y0.min(p.y);
        x1 = x1.max(p.right());
        y1 = y1.max(p.bottom());
        area += p.width * p.height;
    }
    let frame = RectF::new(x0, y0, x1 - x0, y1 - y0);
    let relative = |r: &RectF| RectF::new(r.x - x0, r.y - y0, r.width, r.height);
    // As partes não se sobrepõem: somam menos que o retângulo que as envolve só com buraco.
    let hole = area < frame.width * frame.height - 0.01;
    Some(AppleClip { frame, view: relative(&rect), mask: hole.then(|| parts.iter().map(relative).collect()) })
}

/// O retângulo `r` (de cima para baixo) numa vista de altura `height` com a origem embaixo,
/// como as vistas do macOS que não são flipped.
#[cfg(any(test, all(native_webview, target_os = "macos")))]
fn flip_y(r: RectF, height: f32) -> RectF {
    RectF::new(r.x, height - r.y - r.height, r.width, r.height)
}

/// O contêiner das plataformas da Apple: uma vista simples entre a do app e o WKWebView.
#[cfg(all(native_webview, any(target_os = "macos", target_os = "ios")))]
mod apple {
    use super::{AppleClip, RectF};
    use objc2_06::MainThreadOnly;
    use objc2_06::rc::Retained;
    use objc2_core_foundation::{CGPoint, CGRect, CGSize};
    use objc2_core_graphics::CGMutablePath;
    use objc2_quartz_core::{CALayer, CAShapeLayer};
    #[cfg(target_os = "macos")]
    use objc2_app_kit::NSView as View;
    #[cfg(target_os = "ios")]
    use objc2_ui_kit::UIView as View;

    pub(super) struct Clip {
        view: Retained<View>,
    }

    #[cfg(target_os = "macos")]
    fn superview(view: &View) -> Option<Retained<View>> {
        // SAFETY: só lê o pai de uma vista viva (o `unsafe` do AppKit é pelo retorno sem
        // garantia de tipo em subclasses, e aqui o tipo é `NSView` mesmo).
        unsafe { view.superview() }
    }

    #[cfg(target_os = "ios")]
    fn superview(view: &View) -> Option<Retained<View>> {
        view.superview()
    }

    fn cg(r: RectF) -> CGRect {
        CGRect::new(CGPoint::new(r.x as f64, r.y as f64), CGSize::new(r.width as f64, r.height as f64))
    }

    impl Clip {
        /// Põe o contêiner onde o wry pôs a vista e a vista dentro dele.
        pub(super) fn wrap(web: &wry::WebView) -> Clip {
            #[cfg(target_os = "macos")]
            use wry::WebViewExtMacOS;
            #[cfg(target_os = "ios")]
            use wry::WebViewExtIOS;
            let inner = web.webview();
            let inner: &View = &inner;
            let view = View::initWithFrame(View::alloc(inner.mtm()), inner.frame());
            #[cfg(target_os = "macos")]
            {
                view.setWantsLayer(true);
                if let Some(layer) = view.layer() {
                    layer.setMasksToBounds(true);
                }
            }
            #[cfg(target_os = "ios")]
            view.setClipsToBounds(true);
            if let Some(parent) = superview(inner) {
                parent.addSubview(&view);
            }
            // Tirada da do app e posta no contêiner (o `addSubview` muda o pai).
            view.addSubview(inner);
            Clip { view }
        }

        /// O contêiner e a vista no lugar, a máscara dos buracos e, no iOS, o toque.
        pub(super) fn place(&self, web: &wry::WebView, clip: &Option<AppleClip>) {
            #[cfg(target_os = "macos")]
            use wry::WebViewExtMacOS;
            #[cfg(target_os = "ios")]
            use wry::WebViewExtIOS;
            let Some(clip) = clip else {
                self.view.setHidden(true);
                return;
            };
            let inner = web.webview();
            let inner: &View = &inner;
            // macOS: a vista do winit é flipped (origem em cima); o contêiner, não (origem
            // embaixo), e o eixo vira dentro dele.
            #[cfg(target_os = "macos")]
            let (frame, view, mask) = {
                let frame = match superview(&self.view) {
                    Some(p) if !p.isFlipped() => super::flip_y(clip.frame, p.frame().size.height as f32),
                    _ => clip.frame,
                };
                let flip = |r: RectF| if self.view.isFlipped() { r } else { super::flip_y(r, clip.frame.height) };
                (frame, flip(clip.view), clip.mask.as_ref().map(|m| m.iter().map(|r| flip(*r)).collect::<Vec<_>>()))
            };
            #[cfg(target_os = "ios")]
            let (frame, view, mask) = (clip.frame, clip.view, clip.mask.clone());
            self.view.setFrame(cg(frame));
            inner.setFrame(cg(view));
            self.view.setHidden(false);
            #[cfg(target_os = "macos")]
            let Some(layer) = self.view.layer() else { return };
            #[cfg(target_os = "ios")]
            let layer = self.view.layer();
            set_mask(&layer, frame, mask.as_deref());
            // iOS: com um popup do Aylis aberto por cima, o toque não vai à página e chega à
            // vista do app (no buraco, o popup; fora, o Aylis fecha o popup), como no Android.
            // O macOS não tem como deixar passar só o clique no buraco (limitação documentada).
            #[cfg(target_os = "ios")]
            self.view.setUserInteractionEnabled(mask.is_none());
        }

        pub(super) fn remove(&self) {
            self.view.removeFromSuperview();
        }
    }

    /// A máscara da camada: um `CAShapeLayer` com a união dos retângulos (uma camada nova a
    /// cada mudança, sem animação implícita), na escala da tela da camada.
    fn set_mask(layer: &CALayer, frame: RectF, parts: Option<&[RectF]>) {
        let Some(parts) = parts else {
            // SAFETY: tirar a máscara é sempre válido.
            unsafe { layer.setMask(None) };
            return;
        };
        let path = CGMutablePath::new();
        for p in parts {
            // SAFETY: o caminho é novo e a transformação nula é aceita (identidade).
            unsafe { CGMutablePath::add_rect(Some(&path), std::ptr::null(), cg(*p)) };
        }
        let shape = CAShapeLayer::new();
        shape.setFrame(cg(RectF::new(0.0, 0.0, frame.width, frame.height)));
        shape.setContentsScale(layer.contentsScale());
        shape.setPath(Some(&path));
        // SAFETY: a camada da máscara é nova e não está em outra árvore de camadas.
        unsafe { layer.setMask(Some(&shape)) };
    }
}

#[cfg(native_webview)]
fn show(h: &Hosted) {
    let refocus = !h.visible && holds_focus(h);
    let _ = h.view.set_visible(h.visible);
    if refocus {
        give_focus_back(h);
    }
}

/// O foco do teclado do sistema está na vista (ou numa janela dentro dela). O WebView2 toma o
/// foco quando a página põe o cursor num campo, mesmo sem clique; escondida ou liberada, a
/// vista continuava com ele, e o teclado ia para uma janela que não aparece.
#[cfg(all(native_webview, target_os = "windows"))]
fn holds_focus(h: &Hosted) -> bool {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;
    use windows::Win32::UI::WindowsAndMessaging::IsChild;
    use wry::WebViewExtWindows;
    let view = HWND(h.view.hwnd().0);
    // SAFETY: só leituras; `view` é a janela viva da vista, e `IsChild` aceita qualquer valor.
    unsafe {
        let focus = GetFocus();
        !focus.is_invalid() && (focus == view || IsChild(view, focus).as_bool())
    }
}

/// O WebKit do Linux e o do macOS devolvem o foco sozinhos ao esconder a vista.
#[cfg(all(native_webview, not(target_os = "windows")))]
fn holds_focus(_h: &Hosted) -> bool {
    false
}

/// O foco do teclado volta à janela do form: o `Ui` continua com o controle que tinha o foco
/// no form, e as teclas voltam a ele.
#[cfg(native_webview)]
fn give_focus_back(h: &Hosted) {
    let _ = h.view.focus_parent();
}

#[cfg(native_webview)]
fn command(h: &Hosted, c: &NativeCommand) {
    let _ = match c {
        NativeCommand::Eval(js) => h.view.evaluate_script(js),
        NativeCommand::Back => h.view.go_back(),
        NativeCommand::Forward => h.view.evaluate_script("history.forward()"),
        NativeCommand::Reload => h.view.reload(),
    };
}

#[cfg(native_webview)]
fn destroy(h: &Hosted) {
    if holds_focus(h) {
        give_focus_back(h);
    }
    // O contêiner sai junto (o wry tira a vista dele ao liberar).
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    h.clip.remove();
}

/// Linux: o WebKitGTK precisa do laço do GTK andando (o aylis chama a cada volta).
#[cfg(all(native_webview, target_os = "linux"))]
fn pump_gtk() {
    while gtk::events_pending() {
        gtk::main_iteration_do(false);
    }
}

// ----- Android: o WebView do sistema na AylisActivity -----------------------------

#[cfg(android_webview)]
fn create(window: &Rc<Window>, id: ComponentId, page: &Page<'_>, rect: RectF, visible: bool, focused: bool, _events: &Events) -> Option<Hosted> {
    let _ = focused;
    let (url, html) = (page.url, page.html);
    if !crate::android_jni::has_webview() {
        static WARNED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if !WARNED.swap(true, std::sync::atomic::Ordering::Relaxed) {
            aylis_core::stderr_line!("aylis: WebView: precisa da AylisActivity (publique pela IDE ou pelo aylis-tool)");
        }
        return None;
    }
    let h = Hosted { id: id.to_u64(), scale: window.scale_factor() as f32, generation: 0, rect, shape: None, visible, scripts: page.scripts };
    crate::android_jni::web_create(h.id, page.scripts);
    load(&h, url, html);
    place(&h);
    Some(h)
}

#[cfg(android_webview)]
fn load(h: &Hosted, url: &str, html: &str) {
    crate::android_jni::web_load(h.id, url, html);
}

/// No Android a navegação não passa pelo aylis (o WebView do sistema decide): a lista vale
/// só para as mensagens. Documentado no `WebView`.
#[cfg(android_webview)]
fn set_navigation(_h: &Hosted, _navigation: &[String]) {}

#[cfg(android_webview)]
fn set_sandbox(_h: &Hosted, _sandbox: &str) {}

/// A posição, o tamanho e as partes que aparecem, em pixels da janela: a `AylisActivity`
/// encolhe o painel ao que aparece e recorta os buracos dos popups do Aylis (como o
/// `SetWindowRgn` no Windows e o `clip-path` no navegador).
#[cfg(android_webview)]
fn place(h: &Hosted) {
    let s = h.scale;
    let px = |v: f32| (v * s).round() as i32;
    let parts = h.shape.as_deref().map(|parts| pixel_parts(parts, s));
    crate::android_jni::web_bounds(h.id, px(h.rect.x), px(h.rect.y), px(h.rect.width), px(h.rect.height), h.visible, parts.as_deref());
}

/// As partes em pixels da janela, `x, y, largura, altura` em sequência (o `int[]` da
/// `AylisActivity.webBounds`); as bordas arredondadas uma a uma, e as vazias ficam de fora.
#[cfg(any(android_webview, test))]
fn pixel_parts(parts: &[RectF], scale: f32) -> Vec<i32> {
    let px = |v: f32| (v * scale).round() as i32;
    let mut out = Vec::with_capacity(parts.len() * 4);
    for p in parts {
        let (x0, y0, x1, y1) = (px(p.x), px(p.y), px(p.right()), px(p.bottom()));
        if x1 > x0 && y1 > y0 {
            out.extend([x0, y0, x1 - x0, y1 - y0]);
        }
    }
    out
}

#[cfg(android_webview)]
fn show(h: &Hosted) {
    place(h);
}

#[cfg(android_webview)]
fn command(h: &Hosted, c: &NativeCommand) {
    match c {
        NativeCommand::Eval(js) => crate::android_jni::web_command(h.id, 0, js),
        NativeCommand::Back => crate::android_jni::web_command(h.id, 1, ""),
        NativeCommand::Forward => crate::android_jni::web_command(h.id, 2, ""),
        NativeCommand::Reload => crate::android_jni::web_command(h.id, 3, ""),
    }
}

#[cfg(android_webview)]
fn destroy(h: &Hosted) {
    crate::android_jni::web_command(h.id, 4, "");
}

// ----- navegador: <iframe> -------------------------------------------------------

#[cfg(web_webview)]
fn create(window: &Rc<Window>, id: ComponentId, page: &Page<'_>, rect: RectF, visible: bool, focused: bool, events: &Events) -> Option<Hosted> {
    let _ = focused;
    use wasm_bindgen::JsCast;
    use wasm_bindgen::closure::Closure;
    use winit::platform::web::WindowExtWebSys;

    let (url, html) = (page.url, page.html);
    let document = web_sys::window()?.document()?;
    let frame: web_sys::HtmlIFrameElement = document.create_element("iframe").ok()?.dyn_into().ok()?;
    if !page.sandbox.is_empty() {
        let _ = frame.set_attribute("sandbox", page.sandbox);
    }
    let style = frame.style();
    let _ = style.set_property("position", "absolute");
    let _ = style.set_property("border", "0");
    let canvas = window.canvas()?;
    // O iframe vai no corpo da página, posicionado sobre o canvas (veja `place`).
    let _ = document.body()?.append_child(&frame);
    let mut listeners = Vec::new();
    let e1 = events.clone();
    let f1 = frame.clone();
    let on_load = Closure::<dyn FnMut(web_sys::Event)>::new(move |_| {
        let src = f1.src();
        e1.borrow_mut().push((id, "on_load", src, String::new()));
    });
    let _ = frame.add_event_listener_with_callback("load", on_load.as_ref().unchecked_ref());
    listeners.push(on_load);
    // Mensagens da página (parent.postMessage) só deste iframe.
    let e2 = events.clone();
    let f2 = frame.clone();
    let on_message = Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| {
        let Ok(m) = e.dyn_into::<web_sys::MessageEvent>() else { return };
        let from_frame = match (m.source(), f2.content_window()) {
            (Some(s), Some(w)) => js_sys::Object::is(&s, &w),
            _ => false,
        };
        if from_frame {
            let text = m.data().as_string().unwrap_or_else(|| js_sys::JSON::stringify(&m.data()).map(String::from).unwrap_or_default());
            // A origem que o navegador garante (`null` num `srcdoc` ou sandbox sem
            // `allow-same-origin`).
            e2.borrow_mut().push((id, "on_message", text, m.origin()));
        }
    });
    let _ = web_sys::window()?.add_event_listener_with_callback("message", on_message.as_ref().unchecked_ref());
    listeners.push(on_message);
    let h = Hosted { frame, canvas, placed: RefCell::new(String::new()), generation: 0, rect, shape: None, visible, _listeners: listeners };
    load(&h, url, html);
    place(&h);
    show(&h);
    Some(h)
}

/// No navegador a navegação dentro do `<iframe>` não passa pelo aylis (o `sandbox` limita).
#[cfg(web_webview)]
fn set_navigation(_h: &Hosted, _navigation: &[String]) {}

#[cfg(web_webview)]
fn set_sandbox(h: &Hosted, sandbox: &str) {
    let _ = if sandbox.is_empty() { h.frame.remove_attribute("sandbox") } else { h.frame.set_attribute("sandbox", sandbox) };
}

#[cfg(web_webview)]
fn load(h: &Hosted, url: &str, html: &str) {
    if !url.is_empty() {
        let _ = h.frame.remove_attribute("srcdoc");
        h.frame.set_src(url);
    } else {
        let _ = h.frame.set_attribute("srcdoc", html);
    }
}

#[cfg(web_webview)]
fn place(h: &Hosted) {
    // Posição do canvas na página (ele pode estar centralizado, ou a página rolada).
    let (Some(window), b) = (web_sys::window(), h.canvas.get_bounding_client_rect()) else { return };
    let x = b.left() + window.scroll_x().unwrap_or(0.0) + h.rect.x as f64;
    let y = b.top() + window.scroll_y().unwrap_or(0.0) + h.rect.y as f64;
    // O recorte dos pais (a caixa rolada) menos os popups abertos por cima: o que passa dele
    // não aparece por cima do resto, e a lista do ComboBox aparece por cima da vista.
    let inset = clip_path(h.rect, h.shape.as_deref());
    let key = format!("{x};{y};{};{};{inset}", h.rect.width, h.rect.height);
    if *h.placed.borrow() == key {
        return;
    }
    let style = h.frame.style();
    let _ = style.set_property("clip-path", &inset);
    let _ = style.set_property("left", &format!("{x}px"));
    let _ = style.set_property("top", &format!("{y}px"));
    let _ = style.set_property("width", &format!("{}px", h.rect.width));
    let _ = style.set_property("height", &format!("{}px", h.rect.height));
    *h.placed.borrow_mut() = key;
}

/// O `clip-path` das partes que aparecem: um polígono só, cada parte um retângulo ligado ao
/// canto por uma ponte de largura zero (a regra `evenodd` com partes sem sobreposição deixa
/// cada uma por dentro, e as pontes, idas e voltas, não ocupam nada).
#[cfg(any(web_webview, test))]
fn clip_path(rect: RectF, parts: Option<&[RectF]>) -> String {
    let Some(parts) = parts else { return String::from("none") };
    let mut points = vec![String::from("0px 0px")];
    for p in parts {
        let (x0, y0, x1, y1) = (p.x - rect.x, p.y - rect.y, p.right() - rect.x, p.bottom() - rect.y);
        for (x, y) in [(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)] {
            points.push(format!("{x}px {y}px"));
        }
        points.push(String::from("0px 0px"));
    }
    format!("polygon(evenodd, {})", points.join(", "))
}

#[cfg(web_webview)]
fn show(h: &Hosted) {
    let _ = h.frame.style().set_property("display", if h.visible { "block" } else { "none" });
}

#[cfg(web_webview)]
fn command(h: &Hosted, c: &NativeCommand) {
    // Só funciona em página do mesmo site (a política do navegador).
    let Some(w) = h.frame.content_window() else { return };
    match c {
        NativeCommand::Eval(js) => {
            if let Ok(eval) = js_sys::Reflect::get(&w, &"eval".into()) {
                if let Ok(f) = wasm_bindgen::JsCast::dyn_into::<js_sys::Function>(eval) {
                    let _ = f.call1(&w, &js.into());
                }
            }
        }
        NativeCommand::Back => {
            let _ = w.history().map(|h| h.back());
        }
        NativeCommand::Forward => {
            let _ = w.history().map(|h| h.forward());
        }
        NativeCommand::Reload => {
            let _ = w.location().reload();
        }
    }
}

#[cfg(web_webview)]
fn destroy(h: &Hosted) {
    h.frame.remove();
}

#[cfg(test)]
mod tests {
    use aylis_core::RectF;

    /// O `clip-path` do `<iframe>`: inteira sem nada; com um popup por cima, um polígono que
    /// passa pelas partes que ficam (o canto da vista em `0 0`).
    #[test]
    fn the_clip_path_traces_the_parts_that_show() {
        let rect = RectF::new(100.0, 50.0, 200.0, 100.0);
        assert_eq!(super::clip_path(rect, None), "none");
        let parts = [RectF::new(100.0, 90.0, 200.0, 60.0), RectF::new(200.0, 50.0, 100.0, 40.0)];
        assert_eq!(
            super::clip_path(rect, Some(&parts)),
            "polygon(evenodd, 0px 0px, 0px 40px, 200px 40px, 200px 100px, 0px 100px, 0px 40px, 0px 0px, \
             100px 0px, 200px 0px, 200px 40px, 100px 40px, 100px 0px, 0px 0px)"
        );
    }

    /// O recorte do GTK (Linux): as partes relativas ao canto da vista, em inteiros, e as que
    /// arredondam para nada ficam de fora.
    #[test]
    fn the_gtk_shape_is_relative_to_the_view() {
        let rect = RectF::new(100.0, 50.0, 200.0, 100.0);
        let parts = [RectF::new(100.0, 90.4, 200.0, 59.6), RectF::new(200.0, 50.0, 100.0, 40.4), RectF::new(150.0, 60.0, 0.2, 10.0)];
        assert_eq!(super::gtk_parts(rect, &parts), vec![(0, 40, 200, 60), (100, 0, 100, 40)]);
    }

    /// As partes do Android: em pixels da janela, `x, y, largura, altura` em sequência, as
    /// vizinhas sem fresta depois de arredondar.
    #[test]
    fn the_android_parts_are_window_pixels() {
        let parts = [RectF::new(10.0, 20.0, 30.0, 10.5), RectF::new(10.0, 30.5, 30.0, 9.5)];
        assert_eq!(super::pixel_parts(&parts, 2.0), vec![20, 40, 60, 21, 20, 61, 60, 19]);
        assert!(super::pixel_parts(&[RectF::new(5.0, 5.0, 0.1, 10.0)], 2.0).is_empty());
    }

    /// O recorte do macOS e do iOS: inteira, o contêiner é a vista; só com o recorte dos pais,
    /// o contêiner encolhe e a vista fica no lugar, sem máscara; com um buraco, a máscara tem as
    /// partes; sem parte que apareça, nada (a vista some).
    #[test]
    fn the_apple_clip_wraps_the_parts_that_show() {
        use super::{AppleClip, apple_clip};
        let rect = RectF::new(100.0, 50.0, 200.0, 100.0);
        assert_eq!(apple_clip(rect, None), Some(AppleClip { frame: rect, view: RectF::new(0.0, 0.0, 200.0, 100.0), mask: None }));
        // A caixa rolada mostra só a metade de baixo.
        let clipped = [RectF::new(100.0, 100.0, 200.0, 50.0)];
        assert_eq!(
            apple_clip(rect, Some(&clipped)),
            Some(AppleClip { frame: clipped[0], view: RectF::new(0.0, -50.0, 200.0, 100.0), mask: None })
        );
        // A lista de um combo cobre o canto de cima à esquerda.
        let parts = [RectF::new(100.0, 90.0, 200.0, 60.0), RectF::new(200.0, 50.0, 100.0, 40.0)];
        assert_eq!(
            apple_clip(rect, Some(&parts)),
            Some(AppleClip {
                frame: rect,
                view: RectF::new(0.0, 0.0, 200.0, 100.0),
                mask: Some(vec![RectF::new(0.0, 40.0, 200.0, 60.0), RectF::new(100.0, 0.0, 100.0, 40.0)]),
            })
        );
        assert_eq!(apple_clip(rect, Some(&[])), None);
        assert_eq!(apple_clip(rect, Some(&[RectF::new(120.0, 60.0, 0.0, 10.0)])), None);
    }

    /// O eixo Y das vistas do macOS que não são flipped: a origem embaixo.
    #[test]
    fn the_macos_y_axis_flips_from_the_bottom() {
        assert_eq!(super::flip_y(RectF::new(0.0, 40.0, 200.0, 60.0), 100.0), RectF::new(0.0, 0.0, 200.0, 60.0));
        assert_eq!(super::flip_y(RectF::new(100.0, 0.0, 100.0, 40.0), 100.0), RectF::new(100.0, 60.0, 100.0, 40.0));
        assert_eq!(super::flip_y(RectF::new(0.0, -50.0, 200.0, 100.0), 50.0), RectF::new(0.0, 0.0, 200.0, 100.0));
    }
}
