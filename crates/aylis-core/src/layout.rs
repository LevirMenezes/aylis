//! Motor de alinhamento.
//!
//! Para cada controle, de cima para baixo na árvore:
//! 1. a área livre começa como o retângulo do controle menos o `padding`;
//! 2. os alinhamentos de encaixe consomem a área, nesta ordem: `MostTop`, `MostBottom`,
//!    `MostLeft`, `MostRight`, `Top`, `Bottom`, `Left`, `Right` (com o mesmo
//!    alinhamento, vale a ordem dos filhos). Cada um usa o próprio tamanho + `margins`;
//! 3. `Client`, `Center`, `VertCenter`, `HorzCenter`, `Horizontal`, `Vertical` e `Fit`
//!    usam a área que sobrou;
//! 4. `Contents` usa o controle inteiro, ignorando o padding;
//! 5. `None` usa `left/top/width/height`, ajustados pelas `anchors` quando o pai muda
//!    de tamanho.
//!
//! Controles invisíveis não ocupam espaço. Margens não afetam controles com `None`.

use crate::align::{Align, Anchors};
use crate::component::{AnchorRef, ComponentId, ControlBase};
use crate::event::EventArgs;
use crate::geometry::{Bounds, PointF, RectF, SizeF};
use crate::ui::Ui;

const DOCK_ORDER: [Align; 8] = [
    Align::MostTop,
    Align::MostBottom,
    Align::MostLeft,
    Align::MostRight,
    Align::Top,
    Align::Bottom,
    Align::Left,
    Align::Right,
];

/// Quantas vezes o [`Ui::update_layout`] refaz o layout num quadro, no máximo.
const LAYOUT_PASSES: usize = 8;

impl Ui {
    /// Recalcula o layout só se algo mudou desde a última vez. O que os `on_resize` mudam
    /// (o app arrumando as teclas pela largura nova) refaz de novo, até assentar: a janela
    /// pinta o quadro com tudo no lugar, e não um com a largura de antes (o relatório do
    /// Tabernáculo, L02). No máximo [`LAYOUT_PASSES`] vezes (um `on_resize` que sempre muda
    /// algo não trava o quadro).
    pub fn update_layout(&mut self) {
        for _ in 0..LAYOUT_PASSES {
            if !self.needs_layout() {
                break;
            }
            self.update_layout_once();
        }
    }

    fn update_layout_once(&mut self) {
        if self.layout_dirty {
            self.layout();
        } else if !self.dirty_forms.is_empty() || !self.dirty_parts.is_empty() {
            // Só os forms que mudaram (refaz o pai do
            // controle, e não a aplicação inteira).
            let _profile = crate::profile::scope(crate::profile::Lane::Layout, || "layout de form".into());
            if !self.views.is_empty() {
                self.apply_views();
            }
            if self.layout_dirty {
                self.layout();
                return;
            }
            let forms: Vec<ComponentId> = self.roots().iter().copied().filter(|r| self.dirty_forms.contains(r)).collect();
            self.dirty_forms.clear();
            let parts = self.parts_to_lay_out(&forms);
            // Onde cada controle estava: depois do layout, só quem mudou de lugar, de tamanho
            // ou de visibilidade é repintado (o que mudou por dentro já marcou a área dele).
            let before: Vec<(ComponentId, Option<RectF>, bool)> = forms.iter().chain(&parts).flat_map(|&f| self.placed(f)).collect();
            if !forms.is_empty() {
                self.layout_roots(&forms);
            }
            if !parts.is_empty() {
                self.layout_parts(&parts);
            }
            for (id, rect, visible) in before {
                if self.absolute_rect(id) != rect || self.cb(id).is_some_and(|cb| cb.visible()) != visible {
                    self.damage(id);
                }
            }
        }
    }

    /// Os contêineres marcados por [`Ui::invalidate_part`] que ainda pedem layout: fora dos
    /// forms que serão refeitos inteiros (`forms`), sem um ancestral também marcado e à vista
    /// (o ramo escondido fica para quando aparecer, como no layout do form inteiro).
    fn parts_to_lay_out(&mut self, forms: &[ComponentId]) -> Vec<ComponentId> {
        let marked = std::mem::take(&mut self.dirty_parts);
        let mut parts = Vec::new();
        'parts: for &part in &marked {
            if !self.contains(part) || !self.cb(part).is_some_and(|cb| cb.visible()) {
                continue;
            }
            let mut up = self.parent(part);
            while let Some(a) = up {
                if marked.contains(&a) || forms.contains(&a) {
                    continue 'parts;
                }
                if self.parent(a).is_some() && !self.cb(a).is_some_and(|cb| cb.visible()) {
                    continue 'parts;
                }
                up = self.parent(a);
            }
            parts.push(part);
        }
        parts
    }

    /// Refaz o layout só dentro de cada contêiner de `parts` (o lugar e o tamanho deles ficam
    /// como estão), e dispara os `on_resize` de quem mudou de tamanho.
    fn layout_parts(&mut self, parts: &[ComponentId]) {
        let mut resized = Vec::new();
        let mut roots = Vec::new();
        for &part in parts {
            self.realign(part, &mut resized);
            let root = self.root_of(part);
            if !roots.contains(&root) {
                roots.push(root);
            }
        }
        for root in roots {
            self.place_followers(root);
        }
        for &id in &resized {
            self.with_component(id, |c, ctx| c.resized(ctx));
        }
        for id in resized {
            self.queue_event(id, "on_resize", EventArgs::None);
        }
        self.process_events();
    }

    /// Os controles de `root` (sem ele) com a posição no form e a visibilidade.
    fn placed(&self, root: ComponentId) -> Vec<(ComponentId, Option<RectF>, bool)> {
        let mut out = Vec::new();
        let mut stack = self.children(root).to_vec();
        while let Some(id) = stack.pop() {
            out.push((id, self.absolute_rect(id), self.cb(id).is_some_and(|cb| cb.visible())));
            stack.extend(self.children(id));
        }
        out
    }

    /// Recalcula a posição e o tamanho reais de todos os controles. Dispara `on_resize`
    /// nos controles cujo tamanho mudou.
    ///
    /// Um controle raiz (form) fica sempre na origem com o tamanho pedido; `left`/`top`
    /// dele são a posição da janela, que é assunto da plataforma.
    pub fn layout(&mut self) {
        let _profile = crate::profile::scope(crate::profile::Lane::Layout, || "layout".into());
        // A vista de cada form pela largura (as mudanças dela entram antes de alinhar).
        if !self.views.is_empty() {
            self.apply_views();
        }
        self.layout_dirty = false;
        self.dirty_forms.clear();
        self.dirty_parts.clear();
        let roots = self.roots().to_vec();
        self.layout_roots(&roots);
        self.request_repaint();
    }

    /// Alinha os forms `roots` (e dispara os `on_resize` de quem mudou de tamanho).
    fn layout_roots(&mut self, roots: &[ComponentId]) {
        let mut resized = Vec::new();
        for &root in roots {
            // As escalas da vista ativa descem do form para os filhos em `realign`.
            let (text, spacing) = self.view_scales(root);
            if let Some(cb) = self.cb_mut(root) {
                cb.text_scale = text;
                cb.spacing_scale = spacing;
            }
            // Form com `auto_size` (desligado por padrão): a altura sai do conteúdo, e a janela
            // acompanha (`auto_form_height`; L07 do Tabernáculo).
            if let Some(h) = self.auto_form_height(root) {
                if let Some(cb) = self.cb_mut(root) {
                    cb.set_measured_height(h);
                }
            }
            if let Some(cb) = self.cb_mut(root) {
                let old = cb.bounds.size();
                // O mínimo vale também no form: numa janela (ou tela) menor, o que passar fica
                // cortado. O máximo do form é só o da janela (a plataforma limita).
                cb.bounds = RectF::new(0.0, 0.0, cb.width().max(cb.min_width()), cb.height().max(cb.min_height()));
                if cb.bounds.size() != old {
                    resized.push(root);
                }
            }
            self.realign(root, &mut resized);
            self.place_followers(root);
        }
        for &id in &resized {
            self.with_component(id, |c, ctx| c.resized(ctx));
        }
        for id in resized {
            self.queue_event(id, "on_resize", EventArgs::None);
        }
        self.process_events();
    }

    /// O padding dos filhos de `id`: o da propriedade e, num contêiner sem ela, o do estilo do
    /// tema (o `padding` de um `Panel.<nome>`). O form manda; o tema vale quando ele não diz.
    pub(crate) fn layout_padding(&self, id: ComponentId) -> Bounds {
        let Some(cb) = self.cb(id) else { return Bounds::ZERO };
        if cb.padding_set() {
            return cb.padding();
        }
        let Some(component) = self.component(id) else { return cb.padding() };
        if !component.layout_hooks().is_some_and(|l| l.holds_children()) {
            return cb.padding();
        }
        let mut classes = Vec::new();
        component.class_chain(&mut classes);
        let theme = self.theme_of(id);
        match self.mixed_theme(theme, &classes).style_padding(&classes, cb.style()) {
            Some(p) if cb.spacing_scale() != 1.0 => p.scaled(cb.spacing_scale()),
            Some(p) => p,
            None => cb.padding(),
        }
    }

    fn realign(&mut self, id: ComponentId, resized: &mut Vec<ComponentId>) {
        let padding = self.layout_padding(id);
        let Some(cb) = self.cb(id) else { return };
        // O espaço de dentro (com `scale`, o retângulo dividido pela escala).
        let size = cb.inner_size();
        let full = RectF::from_size(size);
        let mut area = full.deflate(padding).deflate(cb.safe_area);
        let scales = (cb.text_scale, cb.spacing_scale);
        let children = self.children(id).to_vec();
        // As escalas da vista do form valem para todos os controles dele (um form embutido
        // com vistas próprias usa as dele).
        for &child in &children {
            let own = if self.views.is_empty() { scales } else { self.own_view_scales(child).unwrap_or(scales) };
            if let Some(cb) = self.cb_mut(child) {
                if (cb.text_scale, cb.spacing_scale) != own {
                    cb.text_scale = own.0;
                    cb.spacing_scale = own.1;
                }
            }
        }
        let old_sizes: Vec<Option<SizeF>> =
            children.iter().map(|&c| self.cb(c).map(|b| b.bounds.size())).collect();

        // `auto_size` de quem encaixa à esquerda ou à direita, dos soltos (`none`) que medem a
        // largura (o Button) e dos encaixados em cima ou embaixo que não esticam na faixa (o
        // `self_align` fora do `stretch`, sem `max_width`: a `band_width` usa a largura própria):
        // a largura sai do conteúdo, antes da altura, que depende dela. O Label solto fica com a
        // largura desenhada (muitos forms centram o texto numa largura fixa): o `auto_width` dele
        // recusa.
        for &child in &children {
            let measures = |cb: &ControlBase| match cb.align() {
                Align::Left | Align::Right | Align::MostLeft | Align::MostRight | Align::None => true,
                Align::Top | Align::Bottom | Align::MostTop | Align::MostBottom => cb.self_align() != crate::align::SelfAlign::Stretch && cb.max_width() <= 0.0,
                _ => false,
            };
            if !self.cb(child).is_some_and(|cb| cb.visible() && cb.auto_size() && measures(cb)) {
                continue;
            }
            let scale = self.cb(child).map_or(1.0, |cb| cb.scale());
            if let Some(w) = self.component(child).and_then(|c| c.layout_hooks()).and_then(|l| l.auto_width(self, child)).map(|w| w * scale) {
                if let Some(cb) = self.cb_mut(child) {
                    let w = cb.clamp_width(w);
                    cb.set_measured_width(w);
                }
            }
        }
        // `auto_width` de um contêiner encaixado à esquerda ou à direita, ou solto: a largura
        // sai dos filhos (desligado por padrão).
        for &child in &children {
            let wants = self.cb(child).is_some_and(|cb| {
                cb.visible() && cb.auto_width() && matches!(cb.align(), Align::Left | Align::Right | Align::MostLeft | Align::MostRight | Align::None)
            });
            if !wants {
                continue;
            }
            if let Some(w) = self.auto_width_of(child) {
                if let Some(cb) = self.cb_mut(child) {
                    cb.set_measured_width(w);
                }
            }
        }
        // `auto_size`: a altura sai do conteúdo, na largura que o filho vai ter.
        for &child in &children {
            let Some(cb) = self.cb(child).filter(|cb| cb.visible() && cb.auto_size()) else { continue };
            let width = match cb.align() {
                Align::Top | Align::Bottom | Align::MostTop | Align::MostBottom => cb.band_width((area.width - cb.margins().horizontal()).max(0.0)),
                Align::None => cb.clamp_width(cb.width()),
                _ => continue,
            };
            if let Some(h) = self.auto_height_of(child, width) {
                if let Some(cb) = self.cb_mut(child) {
                    // A medida respeita a `min_height` e a `max_height`, como a dos encaixados
                    // em `auto_height_inside` (o `min_height` no form segurava só a desses).
                    let h = cb.clamp_height(h);
                    cb.set_measured_height(h);
                }
            }
        }

        let gap = self.component(id).and_then(|c| c.layout_hooks()).map_or(0.0, |l| l.dock_gap()) * scales.1;
        for pass in DOCK_ORDER {
            for &child in &children {
                if let Some(cb) = self.cb_mut(child) {
                    if cb.visible() && cb.align() == pass {
                        dock(cb, &mut area);
                        // O vão depois de cada encaixado, no lado que ele consumiu.
                        if gap > 0.0 {
                            match pass {
                                Align::Top | Align::MostTop => {
                                    area.y += gap;
                                    area.height = (area.height - gap).max(0.0);
                                }
                                Align::Bottom | Align::MostBottom => area.height = (area.height - gap).max(0.0),
                                Align::Left | Align::MostLeft => {
                                    area.x += gap;
                                    area.width = (area.width - gap).max(0.0);
                                }
                                Align::Right | Align::MostRight => area.width = (area.width - gap).max(0.0),
                                _ => {}
                            }
                        }
                    }
                }
            }
        }
        // Contêineres que organizam os filhos (grade, fluxo) cuidam dos que estão soltos.
        let free: Vec<crate::component::ArrangeItem> = children
            .iter()
            .filter_map(|&c| {
                let cb = self.cb(c).filter(|cb| cb.visible() && cb.align() == Align::None)?;
                let mut item = crate::component::ArrangeItem::of(c, cb);
                item.baseline = self.component(c).and_then(|comp| comp.layout_hooks()).and_then(|l| l.baseline(self, c, item.size.height));
                Some(item)
            })
            .collect();
        let arranged = if free.is_empty() { None } else { self.component(id).and_then(|c| c.layout_hooks()).and_then(|l| l.arrange(area, &free)) };
        if let Some(rects) = &arranged {
            for (item, rect) in free.iter().zip(rects) {
                if let Some(cb) = self.cb_mut(item.id) {
                    cb.bounds = *rect;
                }
            }
        }
        for &child in &children {
            if arranged.is_some() && free.iter().any(|f| f.id == child) {
                continue;
            }
            if let Some(cb) = self.cb_mut(child) {
                if cb.visible() && !cb.align().is_dock() {
                    place(cb, area, full);
                } else if !cb.visible() && cb.align() == Align::None {
                    // O escondido não é posto, mas a referência das âncoras nasce agora, com o
                    // pai do tamanho em que foi desenhado: ao aparecer depois de o pai crescer,
                    // ele vai para onde as âncoras mandam (antes, tomava o pai de então como
                    // referência e ficava no lugar do desenho).
                    note_anchor_ref(cb, full.size());
                }
            }
        }

        // Controles presos a um irmão (o Badge no canto do botão).
        for &child in &children {
            let Some((target, fx, fy)) = self.component(child).and_then(|c| c.attach()) else { continue };
            if self.parent(target) != Some(id) || target == child {
                continue;
            }
            let Some(t) = self.cb(target).map(|cb| cb.bounds) else { continue };
            if let Some(cb) = self.cb_mut(child) {
                let (w, h) = (cb.width(), cb.height());
                cb.bounds = RectF::new(t.x + t.width * fx - w / 2.0, t.y + t.height * fy - h / 2.0, w, h);
            }
        }

        // Conectores (canos, fios) presos a dois componentes: em volta do caminho entre eles. Os
        // dois podem estar noutro contêiner (antes, só irmãos: o fio ficava no retângulo padrão).
        for &child in &children {
            let Some(c) = self.component(child).and_then(|c| c.platform_hooks()).and_then(|h| h.connection()) else { continue };
            if c.from == child || c.to == child || c.from == id || c.to == id {
                continue;
            }
            let (Some(a), Some(b)) = (self.rect_in(c.from, id), self.rect_in(c.to, id)) else { continue };
            let points = c.route(a, b);
            let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
            for p in &points {
                (x0, y0, x1, y1) = (x0.min(p.x), y0.min(p.y), x1.max(p.x), y1.max(p.y));
            }
            // Folga para a espessura do cano.
            let pad = 12.0;
            if let Some(cb) = self.cb_mut(child) {
                cb.bounds = RectF::new(x0 - pad, y0 - pad, x1 - x0 + 2.0 * pad, y1 - y0 + 2.0 * pad);
            }
        }

        // Tamanho do conteúdo e rolagem.
        let (padding, offset) = match self.cb(id) {
            Some(cb) => (self.layout_padding(id), cb.scroll_offset()),
            None => return,
        };
        let mut extent = SizeF::new(padding.horizontal(), padding.vertical());
        for &child in &children {
            if let Some(cb) = self.cb(child).filter(|cb| cb.visible()) {
                let m = cb.margins();
                extent.width = extent.width.max(cb.bounds.right() + m.right + padding.right);
                extent.height = extent.height.max(cb.bounds.bottom() + m.bottom + padding.bottom);
            }
        }
        if let Some(cb) = self.cb_mut(id) {
            cb.content_size = extent;
        }
        // Interface espelhada (árabe): os filhos do outro lado (o encaixe à esquerda vai
        // para a direita, o fluxo e a grade correm da direita para a esquerda).
        if self.is_mirrored(id) {
            for &child in &children {
                if let Some(cb) = self.cb_mut(child) {
                    let b = cb.bounds;
                    cb.bounds = RectF::new(size.width - b.right(), b.y, b.width, b.height);
                }
            }
        }
        // O form rola só o que o conteúdo passa da parte visível (o teclado fechou: volta).
        let offset = if offset.y > 0.0 && self.parent(id).is_none() {
            let y = offset.y.min(self.form_scroll_max(id));
            if let Some(cb) = self.cb_mut(id) {
                cb.set_scroll_offset(crate::geometry::PointF::new(offset.x, y));
            }
            crate::geometry::PointF::new(offset.x, y)
        } else if offset != crate::geometry::PointF::ZERO && self.parent(id).is_some() {
            // Um contêiner rolado cujo conteúdo encolheu (uma busca filtrou a lista): a
            // rolagem não passa do fim, senão o que sobrou fica acima da parte visível.
            let size = self.cb(id).map_or(SizeF::new(0.0, 0.0), |cb| cb.inner_size());
            let clamped = crate::geometry::PointF::new(
                offset.x.min((extent.width - size.width).max(0.0)).max(0.0),
                offset.y.min((extent.height - size.height).max(0.0)).max(0.0),
            );
            if clamped != offset {
                if let Some(cb) = self.cb_mut(id) {
                    cb.set_scroll_offset(clamped);
                }
            }
            clamped
        } else {
            offset
        };
        // Os filhos ficam no pixel do aparelho (a rolagem guardada continua a pedida): é o que o
        // `scroll_content` faz a cada passo, e assim o layout e a rolagem por cópia concordam.
        // Sem rolagem (quase todos), nada a perguntar.
        let offset = if offset == crate::geometry::PointF::ZERO { offset } else { self.snap_scroll(id, offset) };
        if let Some(cb) = self.cb_mut(id) {
            cb.laid_out_scroll = offset;
        }
        if offset != crate::geometry::PointF::ZERO {
            for &child in &children {
                if let Some(cb) = self.cb_mut(child) {
                    cb.bounds = cb.bounds.offset(-offset.x, -offset.y);
                }
            }
        }

        for (&child, old) in children.iter().zip(old_sizes) {
            // Escondido: o ramo inteiro fica para quando aparecer (mostrar marca o layout).
            // Telas e abas escondidas (dezenas de textos com altura automática) custavam a
            // cada layout como se estivessem à vista.
            if !self.cb(child).is_some_and(|cb| cb.visible()) {
                continue;
            }
            if let (Some(old), Some(cb)) = (old, self.cb(child)) {
                if cb.bounds.size() != old {
                    resized.push(child);
                }
            }
            self.realign(child, resized);
        }
    }
}

impl Ui {
    /// O tamanho preferido do controle, com o tema (padding, fonte) já contado: a largura e a
    /// altura que o `auto_size` daria, ou as declaradas onde o controle não mede (L11 do
    /// Tabernáculo: medir sem somar o tema à mão).
    pub fn preferred_size(&self, id: ComponentId) -> SizeF {
        let Some(cb) = self.cb(id) else { return SizeF::new(0.0, 0.0) };
        let width = self.component(id).and_then(|c| c.layout_hooks()).and_then(|l| l.auto_width(self, id)).map_or(cb.width(), |w| cb.clamp_width(w));
        let height = self.auto_height_of(id, width).map_or(cb.height(), |h| cb.clamp_height(h));
        SizeF::new(width, height)
    }

    /// A altura que o form pede com o `auto_size` ligado (a soma dos encaixados em cima e
    /// embaixo, o que a grade ou o fluxo montam, o padding), na largura dele; `None` sem o
    /// `auto_size`. A plataforma ajusta a janela a ela.
    pub fn auto_form_height(&self, form: ComponentId) -> Option<f32> {
        let cb = self.cb(form).filter(|cb| cb.auto_size() && self.parent(form).is_none())?;
        let h = self.auto_height_of(form, cb.width())?;
        Some(cb.clamp_height(h.max(1.0)))
    }

    /// A altura que o conteúdo de `id` pede na largura `width`, dentro do `min_height` e do
    /// `max_height` dele: a do `auto_size` (o texto quebrado de um Label, a soma dos filhos
    /// encaixados de um contêiner, as linhas de uma lista), sem precisar ligar o `auto_size`
    /// nem esperar o layout. `None`: o controle não existe. Também pelo `invoke`
    /// (`content_height(width)`).
    pub fn content_height(&self, id: ComponentId, width: f32) -> Option<f32> {
        let cb = self.cb(id)?;
        let h = self.auto_height_of(id, width).unwrap_or(cb.height());
        Some(cb.clamp_height(h))
    }

    /// A largura que os filhos de `id` pedem (o `auto_width`): a soma dos encaixados à
    /// esquerda e à direita (com os vãos), mais o maior dos de cima e de baixo ou dos soltos
    /// (até a borda direita de cada um), mais o padding; dentro dos limites dele.
    pub(crate) fn auto_width_of(&self, id: ComponentId) -> Option<f32> {
        let cb = self.cb(id)?;
        let scale = cb.scale();
        let padding = self.layout_padding(id);
        let gap = self.component(id).and_then(|c| c.layout_hooks()).map_or(0.0, |l| l.dock_gap()) * cb.spacing_scale();
        let (mut sides, mut side_count, mut widest) = (0.0f32, 0usize, 0.0f32);
        for &child in self.children(id) {
            let Some(c) = self.cb(child).filter(|c| c.visible()) else { continue };
            let m = c.margins();
            let w = self.measured_width_of(child);
            match c.align() {
                Align::Left | Align::Right | Align::MostLeft | Align::MostRight => {
                    sides += w + m.horizontal();
                    side_count += 1;
                }
                Align::Top | Align::Bottom | Align::MostTop | Align::MostBottom => widest = widest.max(w + m.horizontal()),
                Align::None => widest = widest.max(c.left().max(0.0) + w + m.right),
                _ => {}
            }
        }
        let total = padding.horizontal() + sides + gap * side_count.saturating_sub(1) as f32 + widest;
        Some(cb.clamp_width((total * scale).ceil()))
    }

    /// A largura de um filho para a soma do `auto_width`: a dos filhos dele (com `auto_width`),
    /// a medida pelo controle (com `auto_size`) ou a declarada.
    fn measured_width_of(&self, id: ComponentId) -> f32 {
        let Some(cb) = self.cb(id) else { return 0.0 };
        if cb.auto_width() {
            return self.auto_width_of(id).unwrap_or(cb.width());
        }
        if cb.auto_size() {
            if let Some(w) = self.component(id).and_then(|c| c.layout_hooks()).and_then(|l| l.auto_width(self, id)) {
                return cb.clamp_width(w * cb.scale());
            }
        }
        cb.width()
    }

    /// A altura do conteúdo de `id` na largura `width` (o `auto_size`): a que o controle
    /// mede ou, num contêiner, a soma dos filhos encaixados em cima e embaixo (sem nenhum, só
    /// o padding: uma lista vazia não ocupa lugar).
    fn auto_height_of(&self, id: ComponentId, width: f32) -> Option<f32> {
        // Com `scale`, o conteúdo é medido no espaço de dentro e ocupa a escala vezes isso.
        let scale = self.cb(id).map_or(1.0, |cb| cb.scale());
        if scale != 1.0 {
            return self.auto_height_inside(id, width / scale).map(|h| (h * scale).ceil());
        }
        self.auto_height_inside(id, width)
    }

    /// A altura do conteúdo de `id` na largura `width` (no espaço de dentro dele).
    fn auto_height_inside(&self, id: ComponentId, width: f32) -> Option<f32> {
        if let Some(h) = self.component(id).and_then(|c| c.layout_hooks()).and_then(|l| l.auto_height(self, id, width)) {
            return Some(h.ceil());
        }
        let cb = self.cb(id)?;
        // Um controle que não é contêiner, sem filhos e sem `auto_height`, não tem o que medir:
        // fica com a altura declarada (a conta de contêiner dava 0, e o rádio sumia no fluxo).
        let container = self.component(id).and_then(|c| c.layout_hooks()).is_some_and(|l| l.holds_children());
        if !container && self.children(id).is_empty() {
            return None;
        }
        let padding = self.layout_padding(id);
        let inner = width - padding.horizontal();
        let mut total = padding.vertical();
        let gap = self.component(id).and_then(|c| c.layout_hooks()).map_or(0.0, |l| l.dock_gap()) * cb.spacing_scale();
        let mut docked = 0usize;
        for &child in self.children(id) {
            let Some(c) = self.cb(child).filter(|c| c.visible() && matches!(c.align(), Align::Top | Align::Bottom | Align::MostTop | Align::MostBottom)) else { continue };
            let m = c.margins();
            let h = if c.auto_size() { self.auto_height_of(child, c.band_width((inner - m.horizontal()).max(0.0))).unwrap_or(c.height()) } else { c.height() };
            let h = c.clamp_height(h);
            total += h + m.vertical();
            docked += 1;
        }
        // Os vãos entre os encaixados (L05).
        total += gap * docked.saturating_sub(1) as f32;
        // Os encaixados dos lados e o do meio ficam na sobra entre os de cima e os de baixo: a
        // sobra precisa caber o mais alto deles (um botão à direita de um texto numa linha). Os
        // dos lados contam a altura declarada (ou a medida, com `auto_size`); o do meio, só com
        // `auto_size`, na largura que os lados deixam. Os `MostLeft`/`MostRight` vão do topo à base.
        let mut side_width = 0.0f32;
        let mut tallest = 0.0f32;
        let mut full_height = 0.0f32;
        for &child in self.children(id) {
            let Some(c) = self.cb(child).filter(|c| c.visible() && matches!(c.align(), Align::Left | Align::Right | Align::MostLeft | Align::MostRight)) else { continue };
            let m = c.margins();
            side_width += c.width() + m.horizontal();
            let h = if c.auto_size() { self.auto_height_of(child, c.width()).unwrap_or(c.height()) } else { c.height() };
            let h = c.clamp_height(h) + m.vertical();
            if matches!(c.align(), Align::MostLeft | Align::MostRight) {
                full_height = full_height.max(h + padding.vertical());
            } else {
                tallest = tallest.max(h);
            }
        }
        for &child in self.children(id) {
            let Some(c) = self.cb(child).filter(|c| c.visible() && c.align() == Align::Client && c.auto_size()) else { continue };
            let m = c.margins();
            let h = self.auto_height_of(child, (inner - side_width - m.horizontal()).max(0.0)).unwrap_or(c.height());
            tallest = tallest.max(c.clamp_height(h) + m.vertical());
        }
        total = (total + tallest).max(full_height);
        // Um contêiner que organiza os soltos (grade, fluxo): mais a altura do que ele monta
        // nesta largura (a grade com `row_height`, o fluxo pelos tamanhos dos filhos).
        let free: Vec<crate::component::ArrangeItem> = self
            .children(id)
            .iter()
            .filter_map(|&c| {
                let cb = self.cb(c).filter(|cb| cb.visible() && cb.align() == Align::None)?;
                let mut item = crate::component::ArrangeItem::of(c, cb);
                item.baseline = self.component(c).and_then(|comp| comp.layout_hooks()).and_then(|l| l.baseline(self, c, item.size.height));
                Some(item)
            })
            .collect();
        if !free.is_empty() {
            let area = RectF::new(0.0, 0.0, inner.max(0.0), 0.0);
            if let Some(rects) = self.component(id).and_then(|c| c.layout_hooks()).and_then(|l| l.arrange(area, &free)) {
                let bottom = rects.iter().zip(&free).map(|(r, f)| r.bottom() + f.margins.bottom).fold(0.0f32, f32::max);
                total += bottom;
            }
        }
        Some(total)
    }
}

/// A faixa horizontal de um controle em cima ou embaixo: a largura (a da faixa ou, com
/// `self_align`, a dele; dentro dos limites) e o x (no começo, no meio ou no fim; passando
/// da área, encostado à esquerda e o resto cortado).
fn band(cb: &ControlBase, area: &RectF) -> (f32, f32) {
    let m = cb.margins();
    let available = (area.width - m.horizontal()).max(0.0);
    let w = cb.band_width(available);
    (area.x + m.left + cb.band_offset(available, w), w)
}

/// A faixa vertical de um controle à esquerda ou à direita: o y e a altura.
fn column(cb: &ControlBase, area: &RectF) -> (f32, f32) {
    let m = cb.margins();
    let available = (area.height - m.vertical()).max(0.0);
    let h = cb.band_height(available);
    (area.y + m.top + cb.band_offset(available, h), h)
}

/// Encaixa o controle numa borda da área livre e diminui a área.
fn dock(cb: &mut ControlBase, area: &mut RectF) {
    let m = cb.margins();
    match cb.align() {
        Align::Top | Align::MostTop => {
            let (x, w) = band(cb, area);
            let h = ratio_height(cb, w);
            cb.bounds = RectF::new(x, area.y + m.top, w, h);
            // Continua empilhando além da borda (o que passar fica fora da área;
            // um ScrollBox rola até lá).
            let used = h + m.vertical();
            area.y += used;
            area.height = (area.height - used).max(0.0);
        }
        Align::Bottom | Align::MostBottom => {
            let (x, w) = band(cb, area);
            let h = ratio_height(cb, w);
            cb.bounds = RectF::new(x, area.bottom() - m.bottom - h, w, h);
            area.height = (area.height - h - m.vertical()).max(0.0);
        }
        Align::Left | Align::MostLeft => {
            let (y, h) = column(cb, area);
            let w = ratio_width(cb, h);
            cb.bounds = RectF::new(area.x + m.left, y, w, h);
            let used = w + m.horizontal();
            area.x += used;
            area.width = (area.width - used).max(0.0);
        }
        Align::Right | Align::MostRight => {
            let (y, h) = column(cb, area);
            let w = ratio_width(cb, h);
            cb.bounds = RectF::new(area.right() - m.right - w, y, w, h);
            area.width = (area.width - w - m.horizontal()).max(0.0);
        }
        _ => {}
    }
}

/// Posiciona os alinhamentos que não consomem espaço.
fn place(cb: &mut ControlBase, area: RectF, full: RectF) {
    let m = cb.margins();
    let (w, h) = (cb.width(), cb.height());
    let inner = area.deflate(m);
    let ratio = cb.aspect_ratio();
    cb.bounds = match cb.align() {
        Align::Client | Align::Center if ratio > 0.0 => {
            // Cabe na área mantendo a proporção, no meio.
            let (fw, fh) = if inner.width / inner.height.max(0.01) > ratio { (inner.height * ratio, inner.height) } else { (inner.width, inner.width / ratio) };
            RectF::new(inner.x + (inner.width - fw) / 2.0, inner.y + (inner.height - fh) / 2.0, fw, fh)
        }
        Align::Client => {
            let w = cb.clamp_width(inner.width);
            RectF::new(inner.x + ((inner.width - w) / 2.0).max(0.0), inner.y, w, cb.clamp_height(inner.height))
        }
        Align::Contents => full.deflate(m),
        Align::Center => {
            let (w, h) = (cb.clamp_width(w), cb.clamp_height(h));
            RectF::new(inner.x + (inner.width - w) / 2.0, inner.y + (inner.height - h) / 2.0, w, h)
        }
        Align::VertCenter => {
            let w = cb.clamp_width(inner.width);
            let h = ratio_height(cb, w);
            RectF::new(inner.x, inner.y + (inner.height - h) / 2.0, w, h)
        }
        Align::HorzCenter => {
            let h = cb.clamp_height(inner.height);
            let w = ratio_width(cb, h);
            RectF::new(inner.x + (inner.width - w) / 2.0, inner.y, w, h)
        }
        Align::Horizontal => {
            let w = cb.clamp_width(inner.width);
            RectF::new(inner.x, cb.top(), w, ratio_height(cb, w))
        }
        Align::Vertical => {
            let h = cb.clamp_height(inner.height);
            RectF::new(cb.left(), inner.y, ratio_width(cb, h), h)
        }
        Align::Fit => {
            let scale = if w > 0.0 && h > 0.0 { (inner.width / w).min(inner.height / h) } else { 0.0 };
            let (fw, fh) = (w * scale, h * scale);
            RectF::new(inner.x + (inner.width - fw) / 2.0, inner.y + (inner.height - fh) / 2.0, fw, fh)
        }
        Align::None => {
            let r = anchored(cb, full.size());
            let (w, h) = (cb.clamp_width(r.width), cb.clamp_height(r.height));
            if ratio > 0.0 { RectF::new(r.x, r.y, w, w / ratio) } else { RectF::new(r.x, r.y, w, h) }
        }
        _ => cb.bounds,
    };
}

/// A altura do controle: a pedida, ou a que sai da largura com `aspect_ratio` (dentro da
/// `min_height`/`max_height`).
fn ratio_height(cb: &ControlBase, width: f32) -> f32 {
    let ratio = cb.aspect_ratio();
    cb.clamp_height(if ratio > 0.0 { (width.max(0.0) / ratio).max(0.0) } else { cb.height() })
}

/// A largura do controle: a pedida, ou a que sai da altura com `aspect_ratio` (dentro da
/// `min_width`/`max_width`).
fn ratio_width(cb: &ControlBase, height: f32) -> f32 {
    let ratio = cb.aspect_ratio();
    cb.clamp_width(if ratio > 0.0 { height.max(0.0) * ratio } else { cb.width() })
}

/// Posição de um controle com `Align::None`, considerando as âncoras.
fn anchored(cb: &mut ControlBase, parent: SizeF) -> RectF {
    let requested = RectF::new(cb.left(), cb.top(), cb.width(), cb.height());
    let anchors = cb.anchors();
    if anchors == Anchors::default() {
        return requested;
    }
    // Guarda o tamanho do pai na primeira vez; daí em diante, as âncoras aplicam a
    // diferença em relação a ele. Mudar posição/tamanho/âncoras zera a referência.
    let reference = *cb.anchor_ref.get_or_insert(AnchorRef { parent, rect: requested });
    let dw = parent.width - reference.parent.width;
    let dh = parent.height - reference.parent.height;
    let (x, width) = axis(
        reference.rect.x,
        reference.rect.width,
        dw,
        anchors.contains(Anchors::LEFT),
        anchors.contains(Anchors::RIGHT),
    );
    let (y, height) = axis(
        reference.rect.y,
        reference.rect.height,
        dh,
        anchors.contains(Anchors::TOP),
        anchors.contains(Anchors::BOTTOM),
    );
    RectF::new(x, y, width.max(0.0), height.max(0.0))
}

/// Guarda a referência das âncoras de `cb` (o pai com o tamanho `parent`), se ainda não há.
fn note_anchor_ref(cb: &mut ControlBase, parent: SizeF) {
    if cb.anchors() != Anchors::default() && cb.anchor_ref.is_none() {
        let rect = RectF::new(cb.left(), cb.top(), cb.width(), cb.height());
        cb.anchor_ref = Some(AnchorRef { parent, rect });
    }
}

/// Um eixo das âncoras: (posição, tamanho) dado quanto o pai cresceu.
fn axis(pos: f32, len: f32, delta: f32, near: bool, far: bool) -> (f32, f32) {
    match (near, far) {
        (true, true) => (pos, len + delta),
        (false, true) => (pos + delta, len),
        (true, false) => (pos, len),
        (false, false) => (pos + delta / 2.0, len),
    }
}

impl Ui {
    /// Prende um controle flutuante do form (a lista de um combo, o calendário de um campo de
    /// data) ao controle que o abriu: a rolagem de um contêiner o leva junto, e ele some
    /// enquanto o alvo está fora da parte visível. Chame depois de pôr a posição dele.
    pub fn follow(&mut self, id: ComponentId, target: ComponentId) {
        if let Some(cb) = self.cb_mut(id) {
            cb.follow = Some(crate::component::Follow { target, at: None, hidden: false });
        }
        // Só o layout do form dele (antes, o de todos, e todas as janelas pediam quadro).
        self.invalidate_form(id);
    }

    /// Solta o controle preso por [`Ui::follow`]: para de acompanhar o alvo e o layout não
    /// mexe mais na posição nem na visibilidade dele. Chame ao fechar um flutuante que fica
    /// vivo depois de fechado (o `Popover`).
    pub fn unfollow(&mut self, id: ComponentId) {
        if let Some(cb) = self.cb_mut(id) {
            cb.unfollow();
        }
    }

    /// A parte do controle que aparece (recortada pelos contêineres que recortam os filhos),
    /// relativa ao form; `None` se está toda escondida pela rolagem.
    pub fn shown_rect(&self, id: ComponentId) -> Option<RectF> {
        let mut rect = self.absolute_rect(id)?;
        let mut parent = self.parent(id);
        while let Some(p) = parent {
            let cb = self.cb(p)?;
            if !cb.visible() {
                return None;
            }
            if cb.clip_children() || self.parent(p).is_none() {
                rect = rect.intersect(self.absolute_rect(p)?)?;
            }
            parent = self.parent(p);
        }
        Some(rect)
    }

    fn place_followers(&mut self, root: ComponentId) {
        for child in self.children(root).to_vec() {
            let Some(follow) = self.cb(child).and_then(|cb| cb.follow) else { continue };
            let target = follow.target;
            let Some(t) = self.absolute_rect(target) else { continue };
            // A distância é a da posição pedida ao abrir (o alvo ainda onde estava).
            let at = follow.at.unwrap_or_else(|| self.cb(child).map_or(PointF::ZERO, |cb| PointF::new(cb.left() - t.x, cb.top() - t.y)));
            let shown = self.shown_rect(target).is_some();
            if let Some(cb) = self.cb_mut(child) {
                let size = cb.bounds.size();
                cb.bounds = RectF::new(t.x + at.x, t.y + at.y, size.width, size.height);
                // Esconde enquanto o alvo está fora da vista e mostra de novo só o que ele
                // mesmo escondeu: fechado pelo dono (`set_visible(false)`) continua fechado.
                let mut hidden = follow.hidden;
                if !shown && cb.visible() {
                    cb.set_visible(false);
                    hidden = true;
                } else if shown && hidden {
                    cb.set_visible(true);
                    hidden = false;
                }
                cb.follow = Some(crate::component::Follow { target, at: Some(at), hidden });
            }
        }
        // O dono escondido ou desligado por um caminho que não passa pelo `set_prop` (uma aba
        // trocada): a camada dele fecha.
        self.close_popups_of_unusable(None);
    }

    /// Rola o conteúdo de `id` até `offset` (`base` é o `ControlBase` dele, que num método de
    /// evento está fora do `Ui`). Sem layout pendente, os filhos diretos só andam a diferença
    /// e os pixels já pintados andam junto ([`Ui::scroll_children_damage`]: só a faixa que
    /// aparece é pintada, quando dá para copiar): refazer o layout do form a cada passo da
    /// rolagem media de novo todos os textos da página (a Landing no celular: ~300 medidas por
    /// quadro), e repintar a caixa inteira custava 15 a 27 ms por quadro no celular. Com
    /// layout pendente, ele refaz tudo com a rolagem nova. O que a caixa desenha por cima dos
    /// filhos (a barra) ela marca com [`Ui::damage_part`].
    ///
    /// Os filhos andam em pixels inteiros do aparelho ([`Ui::snap_scroll`]; a rolagem guardada
    /// continua a pedida): com 2,625 pixels por ponto (muitos Android), um passo de pontos
    /// inteiros não caía em pixels inteiros, a cópia não valia e cada passo repintava a caixa.
    pub fn scroll_content(&mut self, id: ComponentId, base: &mut ControlBase, offset: PointF) {
        let before = base.laid_out_scroll;
        let mut moved_by_position = Vec::new();
        base.set_scroll_offset(offset);
        if self.needs_layout() || self.control(id).is_some() {
            // Dentro do `Ui` (fora de um evento), o `ControlBase` passado é uma cópia: o
            // layout lê o de verdade.
            self.invalidate_form(id);
            return;
        }
        let offset = self.snap_scroll(id, offset);
        let (dx, dy) = (before.x - offset.x, before.y - offset.y);
        let moved = dx != 0.0 || dy != 0.0;
        if moved {
            for child in self.children(id).to_vec() {
                if let Some(cb) = self.cb_mut(child) {
                    cb.bounds = cb.bounds.offset(dx, dy);
                }
            }
            moved_by_position = self.shift_painted(id, dx, dy);
        }
        base.laid_out_scroll = offset;
        // Uma janela presa a algo dentro da caixa (a lista de um ComboBox) acompanha.
        let root = self.root_of(id);
        self.place_followers(root);
        if moved {
            let b = base.bounds();
            self.scroll_children_damage(id, RectF::new(0.0, 0.0, b.width, b.height), PointF::new(dx, dy));
            // Quem pinta pela posição na janela não anda junto com a cópia: repinta inteiro.
            for c in moved_by_position {
                self.damage(c);
            }
        } else {
            self.damage(id);
        }
    }

    /// Onde os descendentes de `id` desenharam na última pintura anda `(dx, dy)` com eles: a
    /// cópia da rolagem leva os pixels junto, e a próxima pintura por parte não confunde o
    /// lugar antigo com desenho que passou da área ([`crate::ink`]).
    /// Devolve os que pintam pela posição na janela ([`crate::Component::paints_by_position`]), que a
    /// cópia não serve.
    fn shift_painted(&self, id: ComponentId, dx: f32, dy: f32) -> Vec<ComponentId> {
        let mut by_position = Vec::new();
        let mut stack: Vec<ComponentId> = self.children(id).to_vec();
        while let Some(c) = stack.pop() {
            if let Some(entry) = self.entry(c) {
                let mut v = entry.visual.borrow_mut();
                v.ink = v.ink.map(|r| r.offset(dx, dy));
                v.plain = v.plain.offset(dx, dy);
            }
            if self.component(c).is_some_and(|k| k.paints_by_position()) {
                by_position.push(c);
            }
            stack.extend_from_slice(self.children(c));
        }
        by_position
    }
}

/// Os idiomas escritos da direita para a esquerda (árabe, hebraico, persa, urdu...).
pub fn is_right_to_left_language(code: &str) -> bool {
    let base = code.split(['-', '_']).next().unwrap_or("").to_lowercase();
    matches!(base.as_str(), "ar" | "he" | "iw" | "fa" | "ur" | "ps" | "sd" | "ug" | "yi" | "dv" | "ckb")
}

impl Ui {
    /// Espelha a interface (da direita para a esquerda, como em árabe): as posições, os
    /// encaixes (Left vira Right), o desenho de cada controle (a caixa do CheckBox à
    /// direita, a seta do ComboBox à esquerda; textos e imagens continuam legíveis) e o
    /// mouse. Os campos de texto ficam só no lugar espelhado (o cursor segue o texto).
    /// [`ControlBase::set_keep_left_to_right`] deixa um controle e os filhos como estão.
    pub fn set_right_to_left(&mut self, on: bool) {
        if self.rtl != on {
            self.rtl = on;
            self.invalidate();
        }
    }

    pub fn right_to_left(&self) -> bool {
        self.rtl
    }

    /// O controle está espelhado: a interface está e nem ele nem um pai pediu para ficar
    /// da esquerda para a direita.
    pub fn is_mirrored(&self, id: ComponentId) -> bool {
        if !self.rtl {
            return false;
        }
        let mut current = Some(id);
        while let Some(c) = current {
            if self.cb(c).is_some_and(|cb| cb.keep_left_to_right) {
                return false;
            }
            current = self.parent(c);
        }
        true
    }

    /// O desenho e o mouse do próprio controle espelhados (os campos de texto, não).
    pub(crate) fn flips_content(&self, id: ComponentId) -> bool {
        self.is_mirrored(id) && !self.component(id).is_some_and(|c| c.accepts_text())
    }
}
