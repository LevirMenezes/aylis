//! A entrada de cada janela (mouse, teclado, roda, toque) para o form, e o arrasto entre janelas do app.

use super::*;

impl App {
    /// Trata um evento de entrada da janela `index`. Devolve `false` se não for de entrada.
    pub(crate) fn handle_input(&mut self, index: usize, event: &WindowEvent) -> bool {
        let form = self.windows[index].form;
        // Nos pedaços de um form em vários monitores, a escala do form (`span.rs`).
        let scale = self.input_scale(index);
        self.ui.set_time(self.started.elapsed().as_secs_f64());
        // Navegador com janelas: o ponteiro vai ao form sob ele; o teclado, ao de cima.
        #[cfg(web)]
        if self.floating_mode() {
            if self.floating_input(index, event, scale) {
                // O cursor também segue o ponteiro aqui (sem isso ficava no último valor,
                // a mãozinha depois de um clique).
                self.after_input();
                return true;
            }
            if let Some(&top) = self.ui.open_forms().last() {
                return self.handle_input_for(index, event, top, scale);
            }
        }
        self.handle_input_for(index, event, form, scale)
    }

    /// Durante um arrasto, a janela do app que está por cima no ponto (pela ordem real das
    /// janelas no Windows), quando é a de outro form: o destino está nela, mesmo com o mouse
    /// ainda dentro da janela onde o arrasto começou (uma janela pequena por cima de uma
    /// grande). `None`: a de cima é a do próprio form, de outro programa, ou não dá para saber
    /// (fora do Windows).
    #[cfg(not(any(web, mobile)))]
    pub(crate) fn drag_cover(&self, index: usize, position: winit::dpi::PhysicalPosition<f64>) -> Option<usize> {
        #[cfg(windows)]
        {
            let w = &self.windows[index];
            let origin = w.window.inner_position().ok()?;
            let i = self.app_window_at((origin.x as f64 + position.x) as i32, (origin.y as f64 + position.y) as i32)?;
            (self.windows[i].form != w.form).then_some(i)
        }
        #[cfg(not(windows))]
        {
            let _ = (index, position);
            None
        }
    }

    /// A janela do app (o índice) que está à vista no ponto da tela (pixels físicos), pela ordem
    /// real das janelas; `None` se a de cima é de outro programa, ou está minimizada.
    #[cfg(windows)]
    pub(crate) fn app_window_at(&self, x: i32, y: i32) -> Option<usize> {
        let top = crate::win32::top_level_at(x, y)?;
        let i = self.windows.iter().position(|o| crate::win32::hwnd_of(&o.window).is_some_and(|h| h.0 as isize == top))?;
        (self.windows[i].window.is_minimized() != Some(true)).then_some(i)
    }

    /// Durante um arrasto que começou em `form`, o mouse fora da janela dele (ou dentro, mas
    /// com a janela de outro form por cima: `cover`): acha a outra janela do app sob ele (pela
    /// posição na tela) e passa ao núcleo o form e o ponto nele.
    #[cfg(not(any(web, mobile)))]
    pub(crate) fn drag_between_windows(&mut self, index: usize, form: ComponentId, position: winit::dpi::PhysicalPosition<f64>, cover: Option<usize>) {
        let w = &self.windows[index];
        let size = w.window.inner_size();
        let inside = match w.span {
            // Um form em vários monitores: dentro de qualquer pedaço dele é dentro (o
            // `pointer_move` já levou o ponto ao form).
            Some(_) => {
                let p = self.window_to_form(index, position.x, position.y, self.input_scale(index));
                self.ui.control(form).is_some_and(|cb| p.x >= 0.0 && p.y >= 0.0 && p.x < cb.width() && p.y < cb.height())
            }
            None => position.x >= 0.0 && position.y >= 0.0 && position.x < size.width as f64 && position.y < size.height as f64,
        };
        let Ok(origin) = w.window.inner_position() else { return };
        let screen = (origin.x as f64 + position.x, origin.y as f64 + position.y);
        // Quem solta fora das janelas (a aba que vira janela) precisa saber onde.
        self.ui.set_screen_pointer(Some(aylis_core::ScreenPointer { x: screen.0 as i32, y: screen.1 as i32, scale: w.window.scale_factor() as f32 }));
        let mut over = cover.and_then(|i| {
            let at = self.windows[i].window.inner_position().ok()?;
            let local = (screen.0 - at.x as f64, screen.1 - at.y as f64);
            Some((self.windows[i].form, self.window_to_form(i, local.0, local.1, self.input_scale(i))))
        });
        // Fora da janela de origem: primeiro a janela do app que está à vista no ponto, pela
        // ordem real das janelas (a de cima, quando duas se cobrem). A busca retângulo a
        // retângulo abaixo fica para quando a de cima não é do app ou não dá para saber (o
        // soltar a partir da tela cheia se perdia num app com uma janela por monitor).
        #[cfg(windows)]
        if !inside && over.is_none() {
            over = self.app_window_at(screen.0 as i32, screen.1 as i32).filter(|&i| i != index && self.windows[i].form != form).and_then(|i| {
                let at = self.windows[i].window.inner_position().ok()?;
                let local = (screen.0 - at.x as f64, screen.1 - at.y as f64);
                Some((self.windows[i].form, self.window_to_form(i, local.0, local.1, self.input_scale(i))))
            });
        }
        if !inside && over.is_none() {
            for (i, other) in self.windows.iter().enumerate() {
                if i == index || other.form == form || other.window.is_minimized() == Some(true) {
                    continue;
                }
                let (Ok(at), size) = (other.window.inner_position(), other.window.inner_size()) else { continue };
                let local = (screen.0 - at.x as f64, screen.1 - at.y as f64);
                if local.0 >= 0.0 && local.1 >= 0.0 && local.0 < size.width as f64 && local.1 < size.height as f64 {
                    over = Some((other.form, self.window_to_form(i, local.0, local.1, self.input_scale(i))));
                    break;
                }
            }
        }
        match over {
            Some((other, at)) => self.ui.drag_over_form(form, Some(other), at),
            // Dentro da própria janela o `pointer_move` já cuidou; fora de todas, sem destino.
            None if !inside => self.ui.drag_over_form(form, None, PointF::default()),
            None => {}
        }
    }

    /// O gesto do mouse em `form` não vai terminar (o soltar não chega: a janela perdeu o foco
    /// ou a captura com o botão apertado): o arrasto em andamento é cancelado, como no Esc, e o
    /// controle apertado é solto. Antes, só o `pointer_cancel` rodava, e o arrasto ficava ativo.
    pub(crate) fn gesture_lost(&mut self, form: ComponentId) {
        self.pointer_down = false;
        let dragging = self.ui.cancel_drag(form);
        self.ui.pointer_cancel(form);
        if dragging {
            self.after_input();
        }
    }

    /// O resto da entrada, para o form `form`.
    pub(crate) fn handle_input_for(&mut self, index: usize, event: &WindowEvent, form: ComponentId, scale: f64) -> bool {
        let modifiers = self.modifiers;
        let pointer_event = |position: PointF, button, kind| PointerEvent { position, button, kind, modifiers, ..Default::default() };
        match event {
            WindowEvent::ModifiersChanged(m) => self.modifiers = input::modifiers(m.state()),
            WindowEvent::CursorMoved { position, .. } => {
                // O ponto no form (num pedaço de um form em vários monitores, mais a origem dele).
                let p = self.window_to_form(index, position.x, position.y, scale);
                self.windows[index].pointer = p;
                self.windows[index].hovered = true;
                // Janela sem a barra do sistema (`border_style = custom`): as bordas
                // redimensionam.
                let edge = self.resize_edge(index, p);
                if edge != self.windows[index].edge {
                    self.windows[index].edge = edge;
                    let w = &self.windows[index];
                    match edge {
                        Some(d) => w.window.set_cursor(winit::window::CursorIcon::from(d)),
                        None => w.window.set_cursor(self.cursor_of(&w.window, w.cursor)),
                    }
                    // O cursor de imagem volta no `after_input` (a borda trocou o da janela).
                    self.windows[index].cursor_image = u64::MAX;
                }
                // Arrastando com a janela de outro form por cima deste ponto: o destino é ela, e
                // o form de baixo não recebe o movimento (senão o soltar caía nele).
                #[cfg(not(any(web, mobile)))]
                let cover = if edge.is_none() && self.ui.dragging(form) { self.drag_cover(index, *position) } else { None };
                #[cfg(any(web, mobile))]
                let cover: Option<usize> = None;
                if edge.is_none() && cover.is_some() {
                    #[cfg(not(any(web, mobile)))]
                    self.drag_between_windows(index, form, *position, cover);
                } else if edge.is_none() {
                    // Os pontos por onde o mouse passou desde o último evento, antes deste.
                    #[cfg(windows)]
                    {
                        let w = &mut self.windows[index];
                        let points = w.trail.points_before(&w.window, position.x, position.y);
                        for (x, y) in points {
                            let q = self.window_to_form(index, x, y, scale);
                            self.ui.pointer_move(form, pointer_event(q, Default::default(), PointerKind::Mouse));
                        }
                    }
                    self.ui.pointer_move(form, pointer_event(p, Default::default(), PointerKind::Mouse));
                    // Arquivos pedidos pelo `begin_drag_files` e o mouse saiu da janela com o botão
                    // apertado: o arrasto do sistema (soltar no Explorer).
                    #[cfg(windows)]
                    if self.pointer_down && self.ui.files_drag_pending(form) {
                        let size = self.windows[index].window.inner_size();
                        let outside = position.x < 0.0 || position.y < 0.0 || position.x >= f64::from(size.width) || position.y >= f64::from(size.height);
                        if let Some((source, paths)) = outside.then(|| self.ui.take_files_drag(form)).flatten() {
                            self.pointer_down = false;
                            self.ui.pointer_cancel(form);
                            if let Err(e) = self.ui.drag_files_now(source, &paths) {
                                eprintln!("aylis: arrastar os arquivos para fora: {e}");
                            }
                        }
                    }
                    // O arrasto saiu desta janela: o destino pode estar em outra janela do app.
                    #[cfg(not(any(web, mobile)))]
                    if self.ui.dragging(form) {
                        self.drag_between_windows(index, form, *position, None);
                    }
                }
            }
            WindowEvent::CursorLeft { .. } => {
                #[cfg(windows)]
                self.windows[index].trail.reset();
                self.windows[index].hovered = false;
                // Num form em vários monitores, o mouse que passou para o pedaço vizinho
                // continua no form.
                if !self.windows.iter().any(|w| w.form == form && w.hovered) {
                    self.ui.pointer_leave(form)
                }
            }
            // Arquivos arrastados do sistema (um evento por arquivo, todos de uma vez): juntos
            // no `idle_work` (`flush_dropped_files`), num `on_files_drop` só.
            WindowEvent::DroppedFile(path) => {
                let p = self.windows[index].pointer;
                self.dropped_files.push((form, p, path.to_string_lossy().to_string()));
            }
            // Arquivos do sistema passando por cima (um evento por arquivo): a zona sob o mouse
            // se destaca (F03 do Tabernáculo).
            WindowEvent::HoveredFile(path) => {
                self.hovered_files.push(path.to_string_lossy().to_string());
                let p = self.windows[index].pointer;
                self.ui.files_hover(form, p, Some(self.hovered_files.clone()));
            }
            WindowEvent::HoveredFileCancelled => {
                self.hovered_files.clear();
                let p = self.windows[index].pointer;
                self.ui.files_hover(form, p, None);
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, button: winit::event::MouseButton::Left, .. }
                if self.windows[index].edge.is_some() =>
            {
                if let Some(d) = self.windows[index].edge {
                    let _ = self.windows[index].window.drag_resize_window(d);
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let Some(button) = input::button(*button) else { return true };
                let e = pointer_event(self.windows[index].pointer, button, PointerKind::Mouse);
                self.pointer_down = *state == ElementState::Pressed;
                match state {
                    ElementState::Pressed => self.ui.pointer_down(form, e),
                    ElementState::Released => self.ui.pointer_up(form, e),
                }
            }
            WindowEvent::MouseWheel { delta: delta_kind, .. } => {
                // Positivo = rolar para cima / para a esquerda, como no winit.
                let (delta, lines) = self.wheel_delta(delta_kind, scale);
                // No navegador, a posição do próprio evento (sem movimento antes, seria o canto).
                #[cfg(web)]
                if let Some(p) = web::wheel_position() {
                    self.windows[index].pointer = p;
                }
                let e = WheelEvent { position: self.windows[index].pointer, delta, modifiers, lines, ..Default::default() };
                // Ctrl + roda: o controle que pede o zoom pela roda (a imagem que amplia) e, sem
                // ele, o zoom do app (com as teclas de zoom ligadas); sem nenhum, a roda de sempre.
                if !(modifiers.ctrl && self.ui.zoom_wheel(form, e)) {
                    self.ui.wheel(form, e);
                }
            }
            // Android: o analógico e os botões de um controle de jogo chegam como toque e
            // tecla; viram o estado do `Gamepad` e não chegam à tela.
            #[cfg(target_os = "android")]
            WindowEvent::Touch(touch) if android_gamepad::touch(&touch.device_id, touch.phase, touch.location.x, touch.location.y) => {}
            #[cfg(target_os = "android")]
            WindowEvent::KeyboardInput { device_id, event, .. } if android_gamepad::key(device_id, event) => {}
            WindowEvent::Touch(touch) => {
                let p = self.window_to_form(index, touch.location.x, touch.location.y, scale);
                self.windows[index].pointer = p;
                let e = PointerEvent { pointer_id: touch.id, ..pointer_event(p, Default::default(), PointerKind::Touch) };
                match touch.phase {
                    TouchPhase::Started => self.ui.pointer_down(form, e),
                    TouchPhase::Moved => self.ui.pointer_move(form, e),
                    TouchPhase::Ended => {
                        self.ui.pointer_up(form, e);
                        self.ui.pointer_leave(form);
                        self.tapped = true;
                    }
                    TouchPhase::Cancelled => self.ui.pointer_cancel(form),
                }
            }
            // A janela que ganha o foco com uma tecla ainda apertada recebe do winit o aperto
            // dela como "sintético": não é tecla nova (o Enter que abria uma pergunta chegava a
            // ela e a confirmava sozinho). A soltura sintética, ao perder o foco, passa: quem
            // guarda as teclas apertadas fica sabendo que soltaram.
            WindowEvent::KeyboardInput { event, is_synthetic: true, .. } if input::is_pressed(event) => {}
            // Celular: o "voltar" fecha o form de cima (um modal, uma tela aberta com show);
            // no principal, encerra (o Android volta para a tela anterior).
            WindowEvent::KeyboardInput { event, .. }
                if cfg!(mobile)
                    && input::is_pressed(event)
                    && matches!(event.logical_key, winit::keyboard::Key::Named(winit::keyboard::NamedKey::BrowserBack | winit::keyboard::NamedKey::GoBack)) =>
            {
                // Antes, o `on_back` do form do topo: o app que troca de tela por dentro (frames)
                // trata a tecla e nada mais acontece.
                self.ui.back_pressed(|ui| {
                    let top = ui.open_forms().last().copied();
                    match top {
                        Some(f) if ui.is_modal(f) => ui.set_modal_result(f, aylis_core::ModalResult::Cancel),
                        Some(f) if Some(f) != ui.main_form() => {
                            ui.close(f);
                        }
                        // Android: o app vai para segundo plano e volta como estava (como os
                        // apps do Android 12 em diante); no iOS não há "voltar" do sistema.
                        #[cfg(target_os = "android")]
                        _ if android_jni::move_task_to_back() => {}
                        _ => ui.request_close(),
                    }
                });
            }
            WindowEvent::KeyboardInput { event, .. }
                if self.ui.zoom_keys()
                    && (modifiers.ctrl || modifiers.meta)
                    && input::is_pressed(event)
                    && matches!(event.logical_key.to_text(), Some("+" | "=" | "-" | "0")) =>
            {
                match event.logical_key.to_text() {
                    Some("+" | "=") => self.ui.zoom_step(1),
                    Some("-") => self.ui.zoom_step(-1),
                    _ => self.ui.zoom_step(0),
                }
            }
            // Ctrl+Shift+M: o painel de memória (só no app em depuração, que o liga).
            WindowEvent::KeyboardInput { event, .. }
                if modifiers.ctrl
                    && modifiers.shift
                    && input::is_pressed(event)
                    && event.logical_key.to_text().is_some_and(|t| t.eq_ignore_ascii_case("m"))
                    && self.ui.toggle_memory_panel() => {}
            WindowEvent::KeyboardInput { event, .. } => {
                let key = input::key_event(event, modifiers);
                if input::is_pressed(event) {
                    self.ui.key_down(form, key);
                    // Ctrl+A, Alt+F... são atalhos, não texto (o winit manda o "a" junto). Com
                    // AltGr (Ctrl+Alt no Windows) a tecla produz texto, como o @.
                    let shortcut = (modifiers.ctrl != modifiers.alt) || modifiers.meta;
                    if let Some(text) = event.text.as_ref().filter(|t| !shortcut && t.chars().all(|c| !c.is_control())) {
                        self.ui.text_input(form, text);
                        // Com o IME ligado no desktop, a mesma letra pode vir também no `Commit`.
                        IME_LAST_KEY.with(|k| *k.borrow_mut() = Some(text.to_string()));
                    }
                    // O emoji que chegou em dois `VK_PACKET` (o winit perde as duas metades).
                    #[cfg(windows)]
                    if let Some(text) = win32::take_packet_text(form) {
                        self.ui.text_input(form, &text);
                    }
                } else {
                    self.ui.key_up(form, key);
                }
            }
            // Pinça e giro do touchpad (macOS): o mesmo gesto dos dois dedos na tela.
            WindowEvent::PinchGesture { delta, phase, .. } => {
                let delta = if delta.is_finite() { *delta as f32 } else { 0.0 };
                let e = aylis_core::GestureEvent { phase: gesture_phase(*phase), center: self.windows[index].pointer, scale: 1.0 + delta, delta_scale: 1.0 + delta, ..Default::default() };
                self.ui.gesture(form, e);
            }
            WindowEvent::RotationGesture { delta, phase, .. } => {
                let r = -(*delta).to_radians();
                let e = aylis_core::GestureEvent { phase: gesture_phase(*phase), center: self.windows[index].pointer, scale: 1.0, delta_scale: 1.0, rotation: r, delta_rotation: r, ..Default::default() };
                self.ui.gesture(form, e);
            }
            // Texto composto pelo IME (teclado do iOS, acentos e idiomas asiáticos). A letra que já
            // veio pela tecla (o IME ligado sem compor) não entra duas vezes.
            WindowEvent::Ime(Ime::Commit(text)) => {
                let composed = IME_COMPOSING.with(|c| c.replace(false));
                let repeated = IME_LAST_KEY.with(|k| k.borrow_mut().take()).is_some_and(|last| &last == text);
                self.ui.ime_preedit(form, "", None);
                if composed || !repeated {
                    self.ui.text_input(form, text);
                }
            }
            // A composição em curso: desenhada sublinhada no cursor do campo.
            WindowEvent::Ime(Ime::Preedit(text, cursor)) => {
                IME_COMPOSING.with(|c| c.set(!text.is_empty()));
                self.ui.ime_preedit(form, text, *cursor);
            }
            WindowEvent::Ime(Ime::Disabled) => {
                IME_COMPOSING.with(|c| c.set(false));
                self.ui.ime_preedit(form, "", None);
            }
            // O tema do sistema mudou (Windows, macOS, a web).
            WindowEvent::ThemeChanged(theme) => crate::system_events::theme(*theme),
            // A janela coberta por outras (onde o sistema avisa): para de animar.
            WindowEvent::Occluded(occluded) => self.ui.set_form_occluded(form, *occluded),
            // Num form em vários monitores, o foco que passa de um pedaço para outro não sai do
            // form: quem perdeu espera o fim da volta do laço (`App::settle_deactivations`).
            WindowEvent::Focused(focused) if self.windows[index].span.is_some() => {
                self.windows[index].focused = *focused;
                let moved = self.deactivations.contains(&form);
                if *focused {
                    self.deactivations.retain(|&f| f != form);
                    if !moved {
                        self.ui.fire(form, "on_activate", &aylis_core::EventArgs::None);
                    }
                } else if !moved {
                    self.deactivations.push(form);
                }
            }
            WindowEvent::Focused(focused) => {
                self.windows[index].focused = *focused;
                // O mouse preso volta a ficar preso ao voltar para a janela (o Windows solta ao
                // trocar de janela); ao sair dela, solta.
                #[cfg(not(any(web, mobile)))]
                self.apply_cursor_confine(index);
                if !focused {
                    self.gesture_lost(form);
                }
                // `on_activate`/`on_deactivate` do form (um menu fecha ao perder o foco).
                self.ui.fire(form, if *focused { "on_activate" } else { "on_deactivate" }, &aylis_core::EventArgs::None);
            }
            _ => return false,
        }
        self.after_input();
        true
    }

    /// Android: aplica no controle com foco o que o teclado do sistema mandou (texto,
    /// composição, correção, emoji, apagar, Enter).
    #[cfg(target_os = "android")]
    pub(crate) fn apply_keyboard_edits(&mut self) {
        let Some(form) = self.windows.first().map(|w| w.form) else { return };
        use aylis_core::{Key, KeyEvent};
        let press = |ui: &mut Ui, key: Key| {
            let e = KeyEvent { key, ..Default::default() };
            ui.key_down(form, e);
            ui.key_up(form, e);
        };
        for edit in android_jni::take() {
            match edit {
                android_jni::Edit::Text { before, after, text } => {
                    for _ in 0..before {
                        press(&mut self.ui, Key::Backspace);
                    }
                    for _ in 0..after {
                        press(&mut self.ui, Key::Delete);
                    }
                    if !text.is_empty() {
                        self.ui.text_input(form, &text);
                    }
                }
                android_jni::Edit::Key(code) => {
                    let key = match code {
                        66 => Key::Enter,
                        67 => Key::Backspace,
                        112 => Key::Delete,
                        61 => Key::Tab,
                        19 => Key::Up,
                        20 => Key::Down,
                        21 => Key::Left,
                        22 => Key::Right,
                        122 => Key::Home,
                        123 => Key::End,
                        _ => continue,
                    };
                    press(&mut self.ui, key);
                }
            }
        }
        self.after_input();
    }

    /// O tipo de teclado do controle com foco: 0 texto, 1 senha, 2 número, 3 e-mail,
    /// 4 texto sem sugestões nem correção (`keyboard_suggestions` desligado).
    #[cfg(target_os = "android")]
    pub(crate) fn keyboard_kind(&self, form: ComponentId) -> i32 {
        let Some(f) = self.ui.focused(form) else { return 0 };
        if matches!(self.ui.get_prop(f, "password"), Ok(PropValue::Bool(true))) {
            return 1;
        }
        let rules = match self.ui.get_prop(f, "rules") {
            Ok(PropValue::String(r)) => r,
            _ => String::new(),
        };
        if rules.contains("number") || self.ui.component(f).map(|c| c.class_name()) == Some("NumberBox") {
            2
        } else if rules.contains("email") {
            3
        } else if matches!(self.ui.get_prop(f, "keyboard_suggestions"), Ok(PropValue::Bool(false))) {
            4
        } else {
            0
        }
    }

    /// O cursor do sistema para `shape` na `window` (no Windows, as mãos desenhadas).
    pub(crate) fn cursor_of(&self, window: &Window, shape: CursorShape) -> winit::window::Cursor {
        #[cfg(windows)]
        return hand_cursors::cursor(&self.hand_cursors, window.scale_factor(), shape);
        #[cfg(not(windows))]
        {
            let _ = window;
            input::cursor(shape).into()
        }
    }

    /// Atualiza cursores (e, no celular, o teclado virtual) e pede pintura se algo mudou.
    pub(crate) fn after_input(&mut self) {
        // A imagem do arrasto em andamento acompanha o cursor (ou some, se acabou).
        #[cfg(windows)]
        {
            let visual = self.windows.iter().find_map(|w| self.ui.drag_visual(w.form).map(|(v, _)| (v, w.window.scale_factor() as f32)));
            self.drag_window.sync(visual.as_ref().map(|(v, scale)| (v, *scale)));
            // O rótulo também numa janela própria: segue o cursor fora da janela de origem.
            // Embaixo da imagem, ou a 14 pontos do cursor sem ela (como era pintado no form).
            let label = self.windows.iter().find_map(|w| {
                let (text, ..) = self.ui.drag_view(w.form).filter(|(t, ..)| !t.is_empty())?;
                Some((w.form, text, w.window.scale_factor() as f32))
            });
            match label {
                Some((form, text, scale)) => {
                    let below = self.ui.drag_visual(form).map_or(PointF::new(14.0, 14.0), |(v, _)| PointF::new(-v.hotspot.x, v.size.height - v.hotspot.y + 4.0));
                    let m = aylis_core::paint::DRAG_LABEL_MARGIN;
                    let offset = (((below.x - m) * scale).round() as i32, ((below.y - m) * scale).round() as i32);
                    let key = {
                        use std::hash::{Hash, Hasher};
                        let mut h = std::collections::hash_map::DefaultHasher::new();
                        text.hash(&mut h);
                        (h.finish(), (scale * 1000.0) as u32, 0, 0)
                    };
                    let ui = &self.ui;
                    self.label_window.show(key, offset, || ui.render_drag_label(&text, scale).map(|(w, h, rgba)| (w, h, drag_window::premultiplied_bgra(rgba))));
                }
                None => self.label_window.hide(),
            }
        }
        let floating_mode = self.floating_mode();
        #[cfg(windows)]
        let hands = &self.hand_cursors;
        for w in &mut self.windows {
            // Na borda de redimensionar (`border_style = custom`), a seta da borda fica: sem
            // isto, o `cursor_image = u64::MAX` posto ao entrar na borda fazia o cursor do
            // controle voltar logo em seguida, e a seta nunca aparecia. Ao sair da borda, o
            // `u64::MAX` reaplica o cursor do form aqui.
            if w.edge.is_some() {
                continue;
            }
            // Com janelas no navegador, o cursor é o do form sob o ponteiro.
            #[cfg(web)]
            let cursor = if floating_mode { self.floating.cursor(&self.ui) } else { self.ui.cursor(w.form) };
            #[cfg(not(web))]
            let cursor = {
                let _ = floating_mode;
                self.ui.cursor(w.form)
            };
            // O cursor de imagem (`Ui::set_cursor_image`), criado uma vez por imagem; até o
            // `about_to_wait` criar, o da forma.
            let image = if floating_mode { None } else { self.ui.cursor_image(w.form) };
            let custom = image.as_ref().and_then(|i| self.cursor_images.get(i).map(|c| (i.id(), c)));
            let image_id = custom.as_ref().map_or(0, |(id, _)| *id);
            if cursor != w.cursor || image_id != w.cursor_image {
                w.cursor = cursor;
                w.cursor_image = image_id;
                if let Some((_, custom)) = custom {
                    w.window.set_cursor(custom);
                    w.window.set_cursor_visible(true);
                } else {
                    #[cfg(windows)]
                    w.window.set_cursor(hand_cursors::cursor(hands, w.window.scale_factor(), cursor));
                    #[cfg(not(windows))]
                    w.window.set_cursor(input::cursor(cursor));
                    w.window.set_cursor_visible(cursor != CursorShape::None);
                }
            }
        }
        // No desktop, o IME liga enquanto um campo de texto tem o foco (a composição do japonês,
        // do chinês, os acentos do macOS), e a janela de candidatos abre no cursor.
        #[cfg(not(any(web, mobile)))]
        for w in self.windows.iter().filter(|w| !w.is_extra()) {
            let wanted = self.ui.wants_text_input(w.form);
            let was = IME_ON.with(|m| m.borrow_mut().insert(w.form, wanted));
            if was != Some(wanted) {
                w.window.set_ime_allowed(wanted);
            }
            if wanted {
                if let Some(r) = self.ui.focused(w.form).and_then(|f| self.ui.text_caret_rect(f)) {
                    let scale = self.system_scale(self.windows.iter().position(|x| x.form == w.form).unwrap_or(0)) * f64::from(self.ui.form_zoom(w.form));
                    let at = winit::dpi::PhysicalPosition::new((f64::from(r.x) * scale) as i32, (f64::from(r.y) * scale) as i32);
                    let size = winit::dpi::PhysicalSize::new((f64::from(r.width.max(1.0)) * scale) as u32, (f64::from(r.height) * scale) as u32);
                    let key = (at.x, at.y, size.height);
                    if IME_AREA.with(|m| m.borrow_mut().insert(w.form, key)) != Some(key) {
                        w.window.set_ime_cursor_area(at, size);
                    }
                }
            }
        }
        // No celular, o teclado do sistema.
        if cfg!(mobile) {
            if let Some(w) = self.windows.first() {
                let wanted = self.ui.wants_text_input(w.form);
                let tapped = std::mem::take(&mut self.tapped);
                if wanted != self.keyboard || (wanted && tapped) {
                    self.keyboard = wanted;
                    #[cfg(target_os = "android")]
                    let full = android_jni::show_keyboard(wanted, self.keyboard_kind(w.form));
                    #[cfg(not(target_os = "android"))]
                    let full = false;
                    if !full {
                        w.window.set_ime_allowed(wanted);
                    }
                    self.watch_insets_until = Some(Instant::now() + Duration::from_millis(1500));
                }
            }
        }
        if self.ui.needs_repaint() && self.frame_due().is_none() {
            // Só as janelas com o que pintar e que não esperam a vez do `max_paint_rate` (pedir a
            // todas acordava a janela a cada `post` só para ela ver que ainda não era a hora: com
            // 81 vídeos, ~950 pedidos por segundo). Os pedaços extras de um form em vários
            // monitores pintam junto com a principal.
            let forms: Vec<ComponentId> = self.windows.iter().map(|w| w.form).collect();
            let paint = self.ui.forms_to_paint(&forms);
            for w in self.windows.iter().filter(|w| !w.is_extra() && paint.contains(&w.form)) {
                w.window.request_redraw();
            }
        }
    }

    /// Abre e fecha janelas para acompanhar os forms abertos no `Ui`.
    /// O deslocamento de um evento da roda (positivo = para cima / para a esquerda) e se veio
    /// em dentes.
    pub(crate) fn wheel_delta(&self, delta_kind: &MouseScrollDelta, scale: f64) -> (PointF, bool) {
        let step = self.ui.scroll_options().wheel_step;
        match delta_kind {
            // Cada dente vale o passo do app (`Ui::scroll_options`).
            MouseScrollDelta::LineDelta(x, y) => (PointF::new(x * step, y * step), true),
            MouseScrollDelta::PixelDelta(p) => {
                let p = p.to_logical::<f32>(scale);
                match input::wheel_notches(p.x, p.y) {
                    // A roda do mouse no navegador (em pixels, cerca de 100 por dente): vira
                    // dentes, com o passo e o deslize do app.
                    Some((x, y)) => (PointF::new(x * step, y * step), true),
                    // Touchpad: os pixels contínuos, direto.
                    None => (PointF::new(p.x, p.y), false),
                }
            }
        }
    }

    /// Navegador numa tela larga: os forms abertos por cima do principal viram janelas dentro
    /// do canvas (`web_windows`); no celular e numa tela estreita, cada um ocupa a tela.
    pub(crate) fn floating_mode(&self) -> bool {
        #[cfg(web)]
        if let Some(w) = self.windows.first() {
            let logical = surface_size(&w.window).to_logical::<f32>(draw_scale(&w.window));
            return logical.width >= web_windows::MIN_WIDTH;
        }
        false
    }

    /// O ponteiro com janelas no navegador: o `web_windows` entrega ao form sob ele (ou arrasta
    /// e fecha pela barra). `false`: não era do ponteiro.
    #[cfg(web)]
    pub(crate) fn floating_input(&mut self, index: usize, event: &WindowEvent, scale: f64) -> bool {
        use web_windows::Pointer;
        let base = self.windows[index].form;
        let canvas = self.ui.control(base).map_or(aylis_core::SizeF::default(), |cb| aylis_core::SizeF::new(cb.width(), cb.height()));
        let modifiers = self.modifiers;
        let at = |position: PointF, button, kind| PointerEvent { position, button, kind, modifiers, ..Default::default() };
        let mut leave_after = false;
        let pointer = match event {
            WindowEvent::CursorMoved { position, .. } => {
                let p = position.to_logical::<f32>(scale);
                let p = PointF::new(p.x, p.y);
                self.windows[index].pointer = p;
                Pointer::Move(at(p, Default::default(), PointerKind::Mouse))
            }
            WindowEvent::CursorLeft { .. } => Pointer::Leave,
            WindowEvent::MouseInput { state, button, .. } => {
                let Some(button) = input::button(*button) else { return true };
                let e = at(self.windows[index].pointer, button, PointerKind::Mouse);
                if *state == ElementState::Pressed { Pointer::Down(e) } else { Pointer::Up(e) }
            }
            // Ctrl + roda: o zoom do app (o caminho de sempre).
            WindowEvent::MouseWheel { .. } if self.ui.zoom_keys() && modifiers.ctrl => return false,
            WindowEvent::MouseWheel { delta: delta_kind, .. } => {
                let (delta, lines) = self.wheel_delta(delta_kind, scale);
                if let Some(p) = web::wheel_position() {
                    self.windows[index].pointer = p;
                }
                Pointer::Wheel(WheelEvent { position: self.windows[index].pointer, delta, modifiers, lines, ..Default::default() })
            }
            WindowEvent::Touch(touch) => {
                let p = touch.location.to_logical::<f32>(scale);
                let p = PointF::new(p.x, p.y);
                self.windows[index].pointer = p;
                let e = PointerEvent { pointer_id: touch.id, ..at(p, Default::default(), PointerKind::Touch) };
                match touch.phase {
                    TouchPhase::Started => Pointer::Down(e),
                    TouchPhase::Moved => Pointer::Move(e),
                    TouchPhase::Ended => {
                        leave_after = true;
                        self.tapped = true;
                        Pointer::Up(e)
                    }
                    TouchPhase::Cancelled => {
                        let top = self.ui.open_forms().last().copied().unwrap_or(base);
                        self.ui.pointer_cancel(top);
                        return true;
                    }
                }
            }
            _ => return false,
        };
        let mut repaint = self.floating.pointer(&mut self.ui, base, canvas, pointer);
        if leave_after {
            repaint |= self.floating.pointer(&mut self.ui, base, canvas, Pointer::Leave);
        }
        if repaint {
            self.windows[index].window.request_redraw();
        }
        true
    }

    /// Durante o arrasto da janela `index` pela barra de título (só a de um form `dockable`):
    /// diz ao núcleo sobre que janela do app (e que ponto dela) o mouse está, para o destino
    /// acender; fora das janelas do app, ou atrás de outro programa, nenhum.
    #[cfg(windows)]
    pub(crate) fn window_drag_over(&mut self, index: usize) {
        let Some(w) = self.windows.get(index) else { return };
        let form = w.form;
        if !win32::in_size_move(form) || !matches!(self.ui.get_prop(form, "dockable"), Ok(PropValue::Bool(true))) {
            return;
        }
        let Some(hwnd) = win32::hwnd_of(&w.window) else { return };
        let Some((x, y)) = win32::cursor_pos() else { return };
        let over = win32::window_below(hwnd.0 as isize, x, y).and_then(|below| {
            let i = self.windows.iter().position(|o| win32::hwnd_of(&o.window).is_some_and(|h| h.0 as isize == below))?;
            let at = self.windows[i].window.inner_position().ok()?;
            let local = (x as f64 - at.x as f64, y as f64 - at.y as f64);
            Some((self.windows[i].form, self.window_to_form(i, local.0, local.1, self.input_scale(i))))
        });
        self.ui.window_drag_over(form, over);
    }
}

impl App {
    /// Entrega os arquivos soltos desde a última vez: os seguidos do mesmo form (a mesma soltura,
    /// que o winit manda arquivo por arquivo) vão num `drop_files` só.
    pub(crate) fn flush_dropped_files(&mut self) {
        if self.dropped_files.is_empty() {
            return;
        }
        self.hovered_files.clear();
        for (form, p, paths) in group_drops(std::mem::take(&mut self.dropped_files)) {
            if self.ui.contains(form) {
                self.ui.files_hover(form, p, None);
                self.ui.drop_files(form, p, paths);
            }
        }
        self.after_input();
    }

    /// Os passos do `IDropTarget` do Windows (`win_drop`): o destaque segue o mouse e a soltura
    /// chega inteira, no ponto dela.
    #[cfg(windows)]
    pub(crate) fn deliver_file_drags(&mut self) {
        let events = win_drop::take();
        if events.is_empty() {
            return;
        }
        for e in events {
            let Some(index) = self.windows.iter().position(|w| win32::hwnd_of(&w.window).is_some_and(|h| h.0 as isize == e.hwnd)) else { continue };
            let form = self.windows[index].form;
            let scale = self.input_scale(index);
            let p = self.window_to_form(index, e.at.0 as f64, e.at.1 as f64, scale);
            match e.kind {
                win_drop::DropKind::Hover(paths) => self.ui.files_hover(form, p, Some(paths)),
                win_drop::DropKind::Leave => self.ui.files_hover(form, p, None),
                win_drop::DropKind::Drop(paths) => {
                    self.windows[index].pointer = p;
                    self.ui.files_hover(form, p, None);
                    self.ui.drop_files(form, p, paths);
                }
            }
        }
        self.after_input();
    }
}

/// Junta os arquivos seguidos do mesmo form numa soltura só (o ponto é o do primeiro).
fn group_drops(drops: Vec<(ComponentId, PointF, String)>) -> Vec<(ComponentId, PointF, Vec<String>)> {
    let mut groups: Vec<(ComponentId, PointF, Vec<String>)> = Vec::new();
    for (form, p, path) in drops {
        match groups.last_mut() {
            Some((f, _, paths)) if *f == form => paths.push(path),
            _ => groups.push((form, p, vec![path])),
        }
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O winit manda a soltura arquivo por arquivo: os seguidos do mesmo form viram uma lista só
    /// (um `on_files_drop`), e os de outro form, outra.
    #[test]
    fn the_files_of_one_drop_go_together() {
        let (a, b) = (ComponentId::from_u64(1), ComponentId::from_u64(2));
        let p = PointF::new(3.0, 4.0);
        let drops = vec![(a, p, "x.txt".to_string()), (a, PointF::ZERO, "y.txt".to_string()), (b, p, "z.txt".to_string())];
        assert_eq!(group_drops(drops), vec![(a, p, vec!["x.txt".to_string(), "y.txt".to_string()]), (b, p, vec!["z.txt".to_string()])]);
    }
}

thread_local! {
    /// O IME está compondo (houve `Preedit` desde o último `Commit`).
    static IME_COMPOSING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// O texto da última tecla entregue (o `Commit` igual, sem compor, é a mesma letra).
    static IME_LAST_KEY: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
    /// O IME ligado em cada form e o último lugar dado à janela de candidatos.
    static IME_ON: std::cell::RefCell<std::collections::HashMap<ComponentId, bool>> = std::cell::RefCell::new(std::collections::HashMap::new());
    static IME_AREA: std::cell::RefCell<std::collections::HashMap<ComponentId, (i32, i32, u32)>> = std::cell::RefCell::new(std::collections::HashMap::new());
}
