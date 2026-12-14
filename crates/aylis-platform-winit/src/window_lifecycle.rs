//! Abrir e fechar as janelas para acompanhar os forms abertos no `Ui`: os atributos, o lugar guardado, a primeira aparição e as opções do `WindowSettings`.

use super::*;

impl App {
    /// Atributos da janela de um form: título, tamanho, borda e posição.
    pub(crate) fn attributes(&self, event_loop: &ActiveEventLoop, form: ComponentId) -> WindowAttributes {
        let (width, height) = self.ui.control(form).map_or((640.0, 480.0), |cb| (cb.width(), cb.height()));
        // Com zoom, a janela cresce junto: o form aparece com o tamanho de projeto.
        let zoom = self.ui.form_zoom(form) as f64;
        // Em pixels físicos (`physical_pixels`), o tamanho do form já é em pixels.
        let physical = self.ui.physical_pixels(form);
        let size: winit::dpi::Size = if physical { PhysicalSize::new(width as f64, height as f64).into() } else { LogicalSize::new(width as f64 * zoom, height as f64 * zoom).into() };
        let mut attributes = Window::default_attributes()
            .with_title(self.title(form))
            .with_inner_size(size)
            // A barra de título do sistema clara ou escura como o tema (no Windows, pelo DWM;
            // o relatório do Tabernáculo, J04).
            .with_theme(Some(if self.ui.theme().dark { winit::window::Theme::Dark } else { winit::window::Theme::Light }));
        // Mostrar sem tomar o foco (`activate_on_show` desligado ou `no_activate`; J05). No
        // Windows, o winit guarda isto para sempre: sem ele, todo `ShowWindow` que ele faz (a
        // janela que volta depois de escondida, e até a troca do nível "sempre por cima") é um
        // `SW_SHOW`, que ativa a janela e tira o teclado do programa em que se digita.
        if !self.takes_focus(form) {
            attributes = attributes.with_active(false);
        }
        match self.enum_prop(form, "border_style").as_str() {
            "single" => {
                attributes = attributes
                    .with_resizable(false)
                    .with_enabled_buttons(WindowButtons::CLOSE | WindowButtons::MINIMIZE);
            }
            "none" => attributes = attributes.with_decorations(false),
            // macOS: a barra do sistema transparente, sem título nem botões, e o conteúdo por
            // baixo dela. A janela continua com moldura, então com os cantos arredondados e a
            // sombra do sistema (sem moldura, sairia reta); `window_corners = square` tira a
            // moldura como nas outras plataformas.
            #[cfg(target_os = "macos")]
            "custom" if self.enum_prop(form, "window_corners") != "square" => {
                use winit::platform::macos::WindowAttributesExtMacOS;
                attributes = attributes
                    .with_resizable(true)
                    .with_titlebar_transparent(true)
                    .with_title_hidden(true)
                    .with_titlebar_buttons_hidden(true)
                    .with_fullsize_content_view(true)
                    .with_movable_by_window_background(false);
            }
            // Barra de título própria (TitleBar): sem a do sistema, redimensionável pelas
            // bordas. No Windows 11 os cantos vêm do DWM (`window_corners`).
            "custom" => attributes = attributes.with_decorations(false).with_resizable(true),
            _ => {}
        }
        // Transparente ou com forma (`transparent`, `window_shape`): o alfa por pixel; com forma,
        // sem a moldura do sistema.
        if self.see_through(form) {
            attributes = attributes.with_transparent(true);
            if self.form_shape(form).is_some() {
                attributes = attributes.with_decorations(false).with_resizable(false);
            }
            // No Direct2D o quadro chega pela composição: sem a superfície do GDI, que apareceria
            // por trás (o fundo branco e a barra de título do sistema) com o desfoque ligado.
            #[cfg(native_d2d)]
            {
                use winit::platform::windows::WindowAttributesExtWindows;
                attributes = attributes.with_no_redirection_bitmap(true);
            }
        }
        if SINGLE_SURFACE {
            return attributes;
        }
        #[cfg(not(any(web, mobile)))]
        {
            attributes = attributes.with_window_icon(self.icon.clone());
        }
        let owner = self.ui.form_owner(form).and_then(|o| self.window_of(o)).map(|w| w.window.clone());
        // Onde a janela estava (o app guardou): vale se ainda cair numa tela ligada. O lugar que
        // a própria plataforma anotou na abertura anterior só vale com `remember_placement`:
        // sem ele, o `position` do form (o `center`) vencia a partir da segunda abertura.
        let remember = matches!(self.ui.get_prop(form, "remember_placement"), Ok(PropValue::Bool(true)));
        let placement = self.ui.window_placement(form).filter(|p| remember || !self.recorded_placements.get(&form).is_some_and(|r| r == p));
        let saved = placement.filter(|p| {
            event_loop.available_monitors().any(|m| {
                let (at, size) = (m.position(), monitors::size(&m));
                p.x + 40 >= at.x && p.y >= at.y && p.x + 40 < at.x + size.width as i32 && p.y + 20 < at.y + size.height as i32
            })
        });
        if let Some(p) = saved.filter(|p| p.width > 0 && p.height > 0) {
            attributes = attributes.with_inner_size(PhysicalSize::new(p.width, p.height));
        }
        if let Some(p) = placement {
            attributes = attributes.with_maximized(p.maximized);
        }
        // Com o lugar guardado, a tela cheia é a do monitor dele (o guardado vale mais que o
        // `monitor` do form, como a posição); o `window_state` pedido ou o guardado ligam.
        let full_saved = saved.is_some_and(|p| p.full_screen);
        // O monitor pedido no form (`monitor`, o índice; -1 = o do dono ou o principal).
        let chosen = match self.ui.get_prop(form, "monitor") {
            Ok(PropValue::Int(i)) if i >= 0 => event_loop.available_monitors().nth(i as usize),
            _ => None,
        };
        // O `window_state` do form (o desenhado vale mais que o guardado). A tela cheia vai para
        // o monitor pedido (J07 do Tabernáculo); sem ele, o da janela.
        match self.enum_prop(form, "window_state").as_str() {
            "maximized" => attributes = attributes.with_maximized(true),
            "full_screen" => {
                let monitor = if saved.is_some() { None } else { chosen.clone() };
                let monitor = monitor.or_else(|| event_loop.primary_monitor());
                attributes = attributes.with_fullscreen(Some(self.full_screen(form, monitor)));
            }
            "normal" if full_saved => attributes = attributes.with_fullscreen(Some(winit::window::Fullscreen::Borderless(None))),
            _ => {}
        }
        let position = match self.enum_prop(form, "position").as_str() {
            _ if saved.is_some() => saved.map(|p| PhysicalPosition::new(p.x, p.y)),
            // `left`/`top` a partir do canto do monitor pedido (sem ele, da área de trabalho).
            "designed" => self.ui.control(form).map(|cb| {
                let origin = chosen.as_ref().map_or(PhysicalPosition::new(0, 0), |m| m.position());
                PhysicalPosition::new(origin.x + cb.left() as i32, origin.y + cb.top() as i32)
            }),
            "default" if chosen.is_none() => None,
            // Num canto da área útil (a do monitor pedido ou do principal; J10 do Tabernáculo).
            corner @ ("top_left" | "top_right" | "bottom_left" | "bottom_right") => {
                let monitor = chosen.clone().or_else(|| event_loop.primary_monitor());
                monitor.map(|m| {
                    let (origin, size) = self.work_rect(&m);
                    let scale = if physical { 1.0 } else { m.scale_factor() };
                    let (w, h) = ((width as f64 * scale) as i32, (height as f64 * scale) as i32);
                    let x = if corner.ends_with("left") { origin.x } else { origin.x + size.width as i32 - w };
                    let y = if corner.starts_with("top") { origin.y } else { origin.y + size.height as i32 - h };
                    PhysicalPosition::new(x, y)
                })
            }
            // Sobre o form principal sem fazer dele o dono, na
            // escala do monitor em que ele está e dentro da área útil desse monitor. Sem a
            // principal aberta (ou sendo ela), o centro da área útil do monitor principal.
            "main_form_center" => {
                let main = self.ui.main_form().filter(|&m| m != form).and_then(|m| self.window_of(m)).map(|w| w.window.clone());
                let monitor = main.as_ref().and_then(|m| m.current_monitor()).or_else(|| event_loop.primary_monitor());
                monitor.map(|monitor| {
                    let work = self.work_rect(&monitor);
                    let scale = if physical { 1.0 } else { monitor.scale_factor() * zoom };
                    let size = ((width as f64 * scale) as i32, (height as f64 * scale) as i32);
                    let over = match main.as_ref() {
                        #[cfg(windows)]
                        Some(m) if m.is_minimized() == Some(true) => win32::normal_rect(m).unwrap_or(work),
                        #[cfg(not(windows))]
                        Some(m) if m.is_minimized() == Some(true) => work,
                        Some(m) => m.outer_position().ok().map_or(work, |p| (p, m.outer_size())),
                        None => work,
                    };
                    centered_inside(over, work, size)
                })
            }
            choice => {
                // Centro do dono (se houver, a escolha for "center" e nenhum monitor foi
                // pedido) ou da área útil do monitor (o pedido ou o principal).
                let area = match owner.as_ref().filter(|_| choice == "center" && chosen.is_none()) {
                    // A dona minimizada: o lugar dela quando aberta (senão o diálogo abria em
                    // ≈ -21000, fora da tela).
                    #[cfg(windows)]
                    Some(o) if o.is_minimized() == Some(true) => {
                        win32::normal_rect(o).or_else(|| event_loop.primary_monitor().map(|m| self.work_rect(&m)))
                    }
                    #[cfg(not(windows))]
                    Some(o) if o.is_minimized() == Some(true) => event_loop.primary_monitor().map(|m| self.work_rect(&m)),
                    Some(o) => o.outer_position().ok().map(|p| (p, o.outer_size())),
                    None => chosen.clone().or_else(|| event_loop.primary_monitor()).map(|m| self.work_rect(&m)),
                };
                let scale = if physical { 1.0 } else { chosen.clone().or_else(|| event_loop.primary_monitor()).map_or(1.0, |m| m.scale_factor()) };
                area.map(|(origin, size)| {
                    let w = (width as f64 * scale) as i32;
                    let h = (height as f64 * scale) as i32;
                    PhysicalPosition::new(origin.x + (size.width as i32 - w) / 2, origin.y + (size.height as i32 - h) / 2)
                })
            }
        };
        if let Some(p) = position {
            attributes = attributes.with_position(p);
        }
        attributes = attributes.with_window_level(self.window_level(form));
        // Linux: o identificador do app (o `app_id` do Wayland e o `WM_CLASS` do X11) é o nome do
        // executável, o mesmo do `.desktop` (o da IDE e o do `.deb` dos apps): sem ele, o GNOME
        // mostrava a janela como "Desconhecido", sem o ícone (testado no Fedora em 20/11).
        // O app do Aylis informa o nome do pacote (`Options::app_id`): o executável publicado
        // tem o nome do app (com espaços), e o `.desktop` não batia (o relatório do player de
        // música, 21/11).
        #[cfg(all(target_os = "linux", not(target_os = "android")))]
        if let Some(id) = crate::keyboard_capture::linux_app_id(&self.options.app_id) {
            use winit::platform::x11::WindowAttributesExtX11;
            attributes = attributes.with_name(id.clone(), id);
        }
        #[cfg(target_os = "windows")]
        if matches!(self.ui.get_prop(form, "show_in_taskbar"), Ok(PropValue::Bool(false))) {
            use winit::platform::windows::WindowAttributesExtWindows;
            attributes = attributes.with_skip_taskbar(true);
        }
        // Windows: a janela de um form aberto por outro é "possuída" por ele (fica por
        // cima dele e minimiza junto).
        #[cfg(target_os = "windows")]
        if let Some(owner) = &owner {
            use winit::platform::windows::WindowAttributesExtWindows;
            use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
            if let Ok(RawWindowHandle::Win32(h)) = owner.window_handle().map(|h| h.as_raw()) {
                attributes = attributes.with_owner_window(h.hwnd.get());
            }
        }
        attributes
    }

    /// `remember_placement`: a posição guardada do form vira a dele, se ainda cabe nos
    /// monitores de agora (senão ele abre como se não houvesse).
    #[cfg(not(any(web, mobile)))]
    pub(crate) fn restore_remembered(&mut self, form: ComponentId) {
        if !matches!(self.ui.get_prop(form, "remember_placement"), Ok(PropValue::Bool(true))) || self.ui.window_placement(form).is_some() {
            return;
        }
        let name = self.ui.name(form).unwrap_or_default().to_string();
        if let Some(p) = self.placements.get(&name).and_then(|s| aylis_core::monitors::restore_placement(s, self.ui.monitors())) {
            self.ui.set_window_placement(form, p);
        }
    }

    pub(crate) fn open_window(&mut self, event_loop: &ActiveEventLoop, form: ComponentId) -> Result<(), Error> {
        #[cfg(not(any(web, mobile)))]
        self.restore_remembered(form);
        let mut attributes = self.attributes(event_loop, form);
        // O form que já nasce em vários monitores (`span_monitors`): a janela principal nasce
        // no pedaço dela, sem moldura e escondida; as outras abrem logo depois dela, e todas
        // aparecem juntas (`span.rs`).
        let spanned = self.plan_span(form, &mut attributes);
        // Windows: a tela cheia vem depois de a janela e o alvo de desenho existirem. Nascida em
        // tela cheia, sem dona e por cima de tudo, a swap chain é recusada (DXGI_ERROR_INVALID_CALL)
        // e a janela não abre (o relatório do Tabernáculo, R01; na 0.1.0 caía no dxgi.dll).
        #[cfg(windows)]
        let fullscreen_later = attributes.fullscreen.take();
        // Com acessibilidade, a janela nasce invisível: o AccessKit se liga antes de ela
        // aparecer (exigência dele). `AYLIS_ACCESSIBILITY=0` desliga.
        #[cfg(not(web))]
        let accessible = setting("AYLIS_ACCESSIBILITY").as_deref() != Some("0");
        #[cfg(not(web))]
        let hidden = self.ui.take_start_hidden(form);
        // A janela nasce escondida e só aparece com o primeiro quadro pintado (sem o branco da
        // abertura): o AccessKit também se liga antes de ela aparecer (exigência dele), e a falta
        // da animação do Windows (`animation` do `WindowSettings`) já vale na primeira aparição.
        #[cfg(not(web))]
        let attributes = if !cfg!(mobile) { attributes.with_visible(false) } else { attributes };
        // Windows: um form modal tem como dono a janela principal e fica sempre na frente
        // dela, mesmo aberto antes de ela aparecer (a pergunta de confiança ao abrir a IDE).
        // Um modal com a janela principal minimizada: ela volta antes (o modal bloqueia a
        // principal, e minimizada o usuário não vê nem um nem outro).
        #[cfg(not(any(web, mobile)))]
        if self.ui.is_modal(form) {
            if let Some(main) = self.windows.first().filter(|w| w.window.is_minimized() == Some(true)) {
                main.window.set_minimized(false);
            }
        }
        #[cfg(windows)]
        use winit::raw_window_handle::HasWindowHandle;
        #[cfg(windows)]
        let modal_owner = self.ui.form_owner(form).and_then(|o| self.window_of(o)).or_else(|| self.windows.first());
        #[cfg(windows)]
        let attributes = match modal_owner.filter(|_| self.ui.is_modal(form)).map(|w| w.window.window_handle().map(|h| h.as_raw())) {
            Some(Ok(winit::raw_window_handle::RawWindowHandle::Win32(owner))) => {
                use winit::platform::windows::WindowAttributesExtWindows;
                attributes.with_owner_window(owner.hwnd.get())
            }
            _ => attributes,
        };
        #[cfg(not(web))]
        let (window, backend) = create_backend(event_loop, attributes, self.options.renderer, &self.renderer, self.gpu_choice(form), self.present_mode(form), self.color_output(form))?;
        #[cfg(web)]
        let (window, backend) = create_backend(event_loop, attributes, self.options.renderer)?;
        // Windows: as mensagens da janela passam pelos ganchos do app e pela barra de
        // tarefas.
        #[cfg(windows)]
        win32::attach(&window, form);
        // A soltura de arquivos pelo nosso `IDropTarget`: a lista inteira e a posição de cada
        // movimento.
        #[cfg(windows)]
        win_drop::register(&window, self.ui.poster());
        // A escala de agora (o `form_scale`) e, no X11, a janela para o `form_at_screen`.
        self.report_new_window(&window, form);
        // Sempre por cima: o aviso de quando outra janela sempre por cima passa à frente.
        #[cfg(windows)]
        win32::watch_topmost(form, self.window_level(form) == winit::window::WindowLevel::AlwaysOnTop);
        // O fundo que a janela mostra antes do primeiro quadro: a cor do form.
        #[cfg(windows)]
        win32::set_background(form, self.erase_color(form));
        #[cfg(windows)]
        win32::set_window_corners(&window, if window.fullscreen().is_some() { 1 } else { self.corner_preference(form) });
        #[cfg(windows)]
        self.shape_window(&window, form);
        // O `WindowSettings` do form (ou do app), com a janela ainda escondida. Sem ele, a janela
        // fica como o sistema a cria.
        #[cfg(not(any(web, mobile)))]
        if self.ui.window_settings_of(form).is_some() {
            apply_window_options(&window, &self.ui.window_options(form));
        }
        #[cfg(windows)]
        if self.form_opacity(form) < 1.0 {
            win32::set_opacity(&window, self.form_opacity(form));
        }
        // No Linux, antes do primeiro quadro (que faz o `commit` no Wayland).
        #[cfg(all(target_os = "linux", not(target_os = "android")))]
        if self.form_opacity(form) < 1.0 {
            crate::window_reports::set_window_opacity(&window, self.form_opacity(form));
        }
        #[cfg(windows)]
        if let Some(fullscreen) = fullscreen_later.filter(|_| !self.spans_full_screen(form)) {
            window.set_fullscreen(Some(fullscreen));
        }
        if self.enum_prop(form, "window_state") == "minimized" {
            window.set_minimized(true);
        }
        #[cfg(not(web))]
        let access = accessible.then(|| access::Adapter::new(event_loop, &window, self.ui.poster()));
        // A que vai aparecer: com o primeiro quadro (no fim do `open_window`). No Windows ela já
        // fica mostrada, mas encoberta: a swap chain de uma janela escondida descarta o quadro.
        #[cfg(not(web))]
        let reveal = !hidden && !spanned && !cfg!(mobile);
        #[cfg(windows)]
        if reveal {
            win32::set_cloaked(&window, true);
            window.set_visible(true);
        }
        // Nas gravações de uso: qual renderizador cada janela usa (e a placa, no OpenGL e no
        // Direct2D).
        self.ui.set_platform_info("renderizador", backend.name());
        #[cfg(native_d2d)]
        if let Backend::D2d(d2d) = &backend
            && let Some(gpu) = d2d.adapter()
        {
            self.ui.set_platform_info("gpu", &gpu);
            self.ui.set_form_gpu(form, Some(gpu));
        }
        #[cfg(native_d2d)]
        aylis_core::gpu::set_adapter_list(aylis_d2d::adapters);
        #[cfg(native_gpu)]
        if let Some(gpu) = gpu::gl_description() {
            self.ui.set_platform_info("gpu", &gpu);
        }
        // A placa de cada janela no OpenGL (no Wayland, cada uma pode estar numa).
        #[cfg(native_gpu)]
        if let Backend::Gpu(gl) = &backend {
            self.ui.set_form_gpu(form, gl.adapter());
        }
        #[cfg(all(native_gpu, target_os = "linux"))]
        aylis_core::gpu::set_adapter_list(|| gpu_linux::devices().iter().map(gpu_linux::describe).collect());
        let name = self.ui.name(form).unwrap_or_default().to_string();
        self.ui.report(&aylis_core::activity::Activity::Custom { name: "janela_aberta", value: &format!("{name} ({})", backend.name()) });
        self.windows.push(FormWindow {
            #[cfg(not(web))]
            access,
            backend,
            window,
            form,
            pointer: PointF::ZERO,
            cursor: CursorShape::Default,
            cursor_image: 0,
            enabled: true,
            edge: None,
            title: self.title(form),
            limits: [0.0; 4],
            #[cfg(windows)]
            trail: Default::default(),
            last_draw: f64::NEG_INFINITY,
            minimized: false,
            dark_title: self.ui.theme().dark,
            span: None,
            focused: false,
            hovered: false,
            uncloak_after_draw: false,
            clipped_monitor: false,
            options_pending: false,
        });
        let index = self.windows.len() - 1;
        // As que esperavam por esta janela como dona (veja `reown_windows_of`).
        #[cfg(windows)]
        self.adopt_owned_windows(index);
        if spanned {
            // As outras janelas abrem já, e todas aparecem juntas.
            #[cfg(not(web))]
            let show = !hidden;
            #[cfg(web)]
            let show = true;
            self.open_span(event_loop, form, show);
        } else if matches!(self.ui.get_prop(form, "span_monitors"), Ok(PropValue::Bool(true))) {
            // O form que pode virar pedaços (o lugar dele só se sabe com a janela aberta):
            // confere nesta mesma volta do laço, depois de abrir os forms.
            self.span_checks.push(form);
        }
        self.sync_form_size(index);
        // O monitor da janela já vale no `on_window_created` (antes, só na varredura periódica
        // ou ao mover: quem decidia pelo monitor ali via `None`).
        let monitor = self.windows[index].window.current_monitor().and_then(|m| monitors::index_of(self.ui.monitors(), &m));
        self.ui.set_form_monitor(form, monitor);
        // A janela existe (com o alvo de desenho e, no Windows, o HWND em
        // `aylis::platform::win::hwnd`): o `on_show` vem antes dela, então quem precisa da
        // janela (a barra de título, a posição) usa este (o relatório do Tabernáculo, R03).
        self.ui.fire(form, "on_window_created", &aylis_core::EventArgs::None);
        // O primeiro quadro, e só então a janela aparece (sem o branco da abertura).
        #[cfg(not(web))]
        if reveal {
            if let Err(e) = self.redraw(index) {
                self.ui.report(&aylis_core::activity::Activity::Custom { name: "primeiro_quadro", value: &e.to_string() });
            }
            if let Some(w) = self.windows.get(index) {
                #[cfg(windows)]
                win32::set_cloaked(&w.window, false);
                #[cfg(not(windows))]
                w.window.set_visible(true);
                // Mostrada encoberta, a janela não ganhava a ativação ao ser descoberta: o form
                // principal podia abrir atrás de outra janela e sem o teclado.
                // A ativação pedida vem agora, salvo `activate_on_show` desligado ou `no_activate`.
                #[cfg(windows)]
                if self.takes_focus(form) && w.window.is_minimized() != Some(true) {
                    bring_to_front(&self.ui, form, &w.window);
                }
            }
        }
        Ok(())
    }

    pub(crate) fn sync_windows(&mut self, event_loop: &ActiveEventLoop) {
        let open = self.ui.open_forms();
        if SINGLE_SURFACE {
            // Navegador numa tela larga: a tela fica com o principal e os outros viram janelas
            // por cima (`web_windows`).
            let surface = if self.floating_mode() { open.first() } else { open.last() };
            let Some(&top) = surface else { return };
            if self.windows.is_empty() {
                if let Err(e) = self.open_window(event_loop, top) {
                    self.fail(event_loop, e);
                }
            } else if self.windows[0].form != top {
                // Outro form no topo: a tela passa a mostrar ele.
                self.ui.pointer_cancel(self.windows[0].form);
                self.windows[0].form = top;
                self.windows[0].window.set_title(&self.title(top));
                self.sync_form_size(0);
                self.windows[0].window.request_redraw();
            }
        } else {
            // Fechar a janela é soltar o FormWindow.
            let closing: Vec<ComponentId> = self.windows.iter().map(|w| w.form).filter(|f| !open.contains(f)).collect();
            #[cfg(windows)]
            if !closing.is_empty() {
                self.reown_windows_of(&closing);
            }
            // Esconde antes de soltar: o FormWindow solta a superfície de desenho antes da
            // janela, e por um quadro a janela ficava na tela sem nada desenhado (o piscar
            // preto ou branco ao fechar, visto no editor de print do NoOBS).
            for w in self.windows.iter().filter(|w| closing.contains(&w.form)) {
                w.window.set_visible(false);
            }
            // Os pedaços extras antes da principal, que é a dona deles (o Windows destruiria
            // as extras junto com ela, por baixo do winit).
            for form in &closing {
                self.spans.remove(form);
                self.ui.set_form_pieces(*form, Vec::new());
                self.deactivations.retain(|f| f != form);
            }
            self.windows.retain(|w| !(w.is_extra() && closing.contains(&w.form)));
            self.windows.retain(|w| open.contains(&w.form));
            self.update_keep_awake();
            for form in closing {
                self.ui.set_form_gpu(form, None);
                self.ui.forget_form_window(form);
                #[cfg(windows)]
                win32::watch_topmost(form, false);
                let name = self.ui.name(form).unwrap_or_default().to_string();
                self.ui.report(&aylis_core::activity::Activity::Custom { name: "janela_fechada", value: &name });
            }
            // Os modais por último: a janela do dono já existe quando eles abrem.
            let mut open = open;
            open.sort_by_key(|&f| self.ui.is_modal(f));
            for form in open {
                if self.window_of(form).is_none() {
                    if let Err(e) = self.open_window(event_loop, form) {
                        self.fail(event_loop, e);
                        return;
                    }
                }
            }
            // O caption mudou depois de aberta: o título acompanha.
            let titles: Vec<String> = self.windows.iter().map(|w| self.title(w.form)).collect();
            for (w, title) in self.windows.iter_mut().zip(titles) {
                if w.title != title {
                    w.window.set_title(&title);
                    w.title = title;
                }
            }
            // O mínimo e o máximo do form (ou o zoom) mudaram: a janela acompanha. Só quando
            // mudam (o Windows reaplica o tamanho a cada chamada, e isso vira outro Resized).
            if !SINGLE_SURFACE {
                let limits: Vec<[f64; 4]> = self.windows.iter().map(|w| self.size_limits(w.form)).collect();
                // Os pedaços de um form em vários monitores têm o tamanho do monitor deles.
                for (w, limits) in self.windows.iter_mut().zip(limits).filter(|(w, _)| w.span.is_none()) {
                    if w.limits != limits {
                        let [min_w, min_h, max_w, max_h] = limits;
                        // Em pixels físicos (`physical_pixels`), os limites são pixels.
                        let physical = self.ui.physical_pixels(w.form);
                        let size = |w: f64, h: f64| -> winit::dpi::Size {
                            if physical { PhysicalSize::new(w, h).into() } else { LogicalSize::new(w, h).into() }
                        };
                        w.window.set_min_inner_size((min_w > 0.0 || min_h > 0.0).then(|| size(min_w, min_h)));
                        // Sem máximo num dos lados: grande o bastante para qualquer tela.
                        let open = |v: f64| if v > 0.0 { v } else { 100_000.0 };
                        w.window.set_max_inner_size((max_w > 0.0 || max_h > 0.0).then(|| size(open(max_w), open(max_h))));
                        w.limits = limits;
                    }
                }
            }
            // Form com `auto_size`: a janela fica da altura do conteúdo (L07 do Tabernáculo). Só
            // quando a diferença passa de meio ponto (cada pedido vira outro Resized).
            if !SINGLE_SURFACE {
                let mut applied = Vec::new();
                for w in self.windows.iter().filter(|w| w.span.is_none()) {
                    let Some(want) = self.ui.auto_form_height(w.form) else { continue };
                    let system = if self.ui.physical_pixels(w.form) { 1.0 } else { w.window.scale_factor() };
                    let zoom = system * self.ui.form_zoom(w.form) as f64;
                    let size = w.window.inner_size().to_logical::<f64>(zoom);
                    if (size.height - want as f64).abs() > 0.5 {
                        let wanted = LogicalSize::new(size.width * self.ui.form_zoom(w.form) as f64, want as f64 * self.ui.form_zoom(w.form) as f64);
                        // No Wayland o winit aplica na hora, sem `Resized` (`request_size`).
                        if crate::window_commands::request_size(&w.window, wanted.to_physical::<u32>(system)) {
                            applied.push(w.form);
                        }
                    }
                }
                self.sizes_applied(&applied);
            }
            // Um diálogo do sistema com dona reabilita a dona ao fechar, mesmo debaixo de um modal
            // do Aylis: a conferência abaixo aplica de novo (o relatório do Tabernáculo, J02).
            #[cfg(windows)]
            let resync = win32::take_dialog_closed();
            #[cfg(not(windows))]
            let resync = false;
            for w in &mut self.windows {
                let enabled = !self.ui.input_blocked(w.form);
                if enabled != w.enabled || (resync && !enabled) {
                    w.enabled = enabled;
                    // Windows: a janela debaixo de um modal fica desabilitada (clicar nela
                    // traz o modal para a frente).
                    #[cfg(target_os = "windows")]
                    {
                        use winit::platform::windows::WindowExtWindows;
                        w.window.set_enable(enabled);
                    }
                }
            }
        }
        // O núcleo pede a ativação do form aberto ou trazido à frente; o `no_activate` do
        // `WindowSettings` é da plataforma, e o form com ele não toma o foco nem assim.
        if let Some(form) = self.ui.take_activation().filter(|&f| self.takes_focus(f)) {
            if let Some(w) = self.window_of(form) {
                bring_to_front(&self.ui, form, &w.window);
            }
        }
    }

    /// Encerra o laço. O `Poll` antes do `exit()`: o winit chama o `about_to_wait` e logo depois
    /// espera por mensagens sem olhar o `exit()`; com o `Wait` da volta anterior, o processo
    /// dormiria até a próxima mensagem do sistema (o relatório do Tabernáculo, R02).
    pub(crate) fn quit(&mut self, event_loop: &ActiveEventLoop) {
        #[cfg(not(any(web, mobile)))]
        self.placements.flush();
        event_loop.set_control_flow(ControlFlow::Poll);
        event_loop.exit();
    }

    /// A cor com que a janela do form é apagada antes do quadro (a do fundo dele; a do tema se
    /// ele não pinta fundo); `None` na janela transparente.
    #[cfg(windows)]
    pub(crate) fn erase_color(&self, form: ComponentId) -> Option<aylis_core::Color> {
        if self.see_through(form) {
            return None;
        }
        // O `fill` do próprio form vale mais que o do estilo dele.
        let own = match self.ui.get_prop(form, "fill") {
            Ok(PropValue::Color(c)) if c.a == 255 => Some(c),
            _ => None,
        };
        let fill = own.unwrap_or_else(|| self.ui.background_color(form));
        Some(if fill.a == 255 { fill } else { self.ui.theme().color("background") })
    }

    /// O form aceita ganhar o foco quando a janela aparece ou se move: não, com o
    /// `activate_on_show` desligado ou o `no_activate` do `WindowSettings` (o painel de avisos
    /// que não tira o teclado de quem está usando).
    #[cfg_attr(any(web, mobile), allow(dead_code))]
    pub(crate) fn takes_focus(&self, form: ComponentId) -> bool {
        if matches!(self.ui.get_prop(form, "activate_on_show"), Ok(PropValue::Bool(false))) {
            return false;
        }
        !(self.ui.window_settings_of(form).is_some() && self.ui.window_options(form).no_activate)
    }

    /// A animação do sistema na janela do form (o `animation` do `WindowSettings`).
    #[cfg_attr(any(web, mobile), allow(dead_code))]
    pub(crate) fn window_animation(&self, form: ComponentId) -> bool {
        self.ui.window_options(form).animation
    }

    /// Um `WindowSettings` do form `form` mudou em execução: as janelas que usam as opções dele
    /// (as do próprio form e, se for o do app, as dos outros forms) recebem as opções de novo. A
    /// janela escondida fica para o `Show` ([`App::apply_pending_options`]).
    #[cfg(not(any(web, mobile)))]
    pub(crate) fn update_window_options(&mut self, form: ComponentId) {
        for index in 0..self.windows.len() {
            let w = &self.windows[index];
            let uses = w.form == form || self.ui.window_settings_of(w.form).is_some_and(|s| self.ui.root_of(s) == form);
            if !uses {
                continue;
            }
            if self.window_shown(index) {
                apply_window_options(&w.window, &self.ui.window_options(w.form));
                #[cfg(windows)]
                self.shape_window(&w.window, w.form);
            } else {
                self.windows[index].options_pending = true;
            }
        }
    }

    /// A janela `index` está na tela (no Windows, pelo sistema: o app pode tê-la mostrado pela
    /// API dele, sem o winit saber).
    #[cfg(not(any(web, mobile)))]
    pub(crate) fn window_shown(&self, index: usize) -> bool {
        let Some(w) = self.windows.get(index) else { return false };
        #[cfg(windows)]
        return win32::is_shown(&w.window);
        #[cfg(not(windows))]
        return w.window.is_visible() != Some(false);
    }

    /// O núcleo fica sabendo das janelas escondidas (pelo `Hide` ou pela API do sistema, com o
    /// form aberto): a animação de um form fora da tela não pede quadro (o minimizado já vem pelo
    /// `window_resized`).
    #[cfg(not(any(web, mobile)))]
    pub(crate) fn sync_hidden_windows(&mut self) {
        for index in 0..self.windows.len() {
            if self.windows[index].is_extra() {
                continue;
            }
            let form = self.windows[index].form;
            let hidden = !self.window_shown(index);
            if hidden != self.ui.is_hidden(form) {
                self.ui.set_form_hidden(form, hidden);
            }
        }
    }

    /// Aplica as opções que esperavam a janela `index` aparecer (veja `update_window_options`).
    #[cfg(not(any(web, mobile)))]
    pub(crate) fn apply_pending_options(&mut self, index: usize) {
        let Some(w) = self.windows.get_mut(index) else { return };
        if !std::mem::take(&mut w.options_pending) {
            return;
        }
        let w = &self.windows[index];
        apply_window_options(&w.window, &self.ui.window_options(w.form));
        #[cfg(windows)]
        self.shape_window(&w.window, w.form);
    }
}

/// O canto de uma janela de `size` centrada sobre `over` (a principal) e puxada para dentro
/// de `work` (a área útil do monitor): a principal perto da borda não leva a janela para fora.
/// Maior que a área, fica no canto de cima e à esquerda dela.
fn centered_inside(
    over: (PhysicalPosition<i32>, PhysicalSize<u32>),
    work: (PhysicalPosition<i32>, PhysicalSize<u32>),
    size: (i32, i32),
) -> PhysicalPosition<i32> {
    let (o, os) = over;
    let (w, ws) = work;
    let x = o.x + (os.width as i32 - size.0) / 2;
    let y = o.y + (os.height as i32 - size.1) / 2;
    let x = x.min(w.x + ws.width as i32 - size.0).max(w.x);
    let y = y.min(w.y + ws.height as i32 - size.1).max(w.y);
    PhysicalPosition::new(x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn main_form_center_stays_inside_the_work_area() {
        let work = (PhysicalPosition::new(0, 0), PhysicalSize::new(1920, 1040));
        // A principal no meio: o centro dela.
        let over = (PhysicalPosition::new(400, 200), PhysicalSize::new(800, 600));
        assert_eq!(centered_inside(over, work, (400, 300)), PhysicalPosition::new(600, 350));
        // A principal encostada à direita e embaixo: a janela volta para dentro da área.
        let over = (PhysicalPosition::new(1700, 900), PhysicalSize::new(800, 600));
        assert_eq!(centered_inside(over, work, (400, 300)), PhysicalPosition::new(1520, 740));
        // Num segundo monitor (à esquerda, origem negativa).
        let work = (PhysicalPosition::new(-1280, 0), PhysicalSize::new(1280, 984));
        let over = (PhysicalPosition::new(-1300, -50), PhysicalSize::new(200, 100));
        assert_eq!(centered_inside(over, work, (400, 300)), PhysicalPosition::new(-1280, 0));
        // Maior que a área: o canto de cima e à esquerda.
        assert_eq!(centered_inside(over, work, (2000, 2000)), PhysicalPosition::new(-1280, 0));
    }
}
