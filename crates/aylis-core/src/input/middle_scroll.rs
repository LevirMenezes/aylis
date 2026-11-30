//! A rolagem pelo botão do meio (a do Windows e dos navegadores nele, pedida em 29/11): apertar
//! a roda sobre algo que rola marca a origem, e afastar o mouse dela rola naquela direção, mais
//! rápido quanto mais longe. Apertando e arrastando, para ao soltar; com um clique (apertar e
//! soltar sem afastar), segue até o próximo clique, tecla ou dente da roda.
//!
//! O rolar é a roda sem dentes (como a inércia do toque): vale para tudo o que rola com a roda
//! (`ScrollBox`, `Memo`, listas, grades), sem nada em cada controle. Ligada por padrão no Windows
//! e no navegador; nos outros sistemas o botão do meio cola o texto ou não faz nada, e o app liga
//! por [`ScrollOptions::middle_button`](crate::ScrollOptions).

use crate::canvas::{Brush, Canvas, Stroke};
use crate::component::ComponentId;
use crate::event::WheelEvent;
use crate::geometry::{PointF, RectF};
use crate::component::ControlState;
use crate::ui::Ui;

/// Quanto o mouse pode tremer em volta da origem sem rolar (pontos).
const DEAD_ZONE: f32 = 12.0;
/// A velocidade (pontos por segundo) a cada ponto além da zona parada.
const GAIN: f32 = 9.0;
/// A velocidade máxima (pontos por segundo).
const MAX_SPEED: f32 = 8000.0;
/// O raio da marca da origem (pontos).
pub(crate) const MARK_RADIUS: f32 = 13.0;

/// Uma rolagem pelo botão do meio em andamento (uma por form).
#[derive(Clone, Copy, Debug)]
pub(crate) struct MiddleScroll {
    /// O que rola (o primeiro, de dentro para fora, que rola em algum eixo).
    pub(crate) target: ComponentId,
    /// Onde a roda foi apertada (coordenadas do form).
    origin: PointF,
    /// Onde o mouse está (coordenadas do form).
    pointer: PointF,
    /// Em que eixos rola (horizontal, vertical).
    axes: (bool, bool),
    /// O último passo (tempo do `Ui`).
    time: f64,
    /// Soltou sem afastar: segue até o próximo clique ou tecla.
    sticky: bool,
    /// Saiu da zona parada alguma vez.
    moved: bool,
}

impl MiddleScroll {
    /// A velocidade de agora (pontos por segundo, positiva = para baixo e para a direita, o
    /// sentido em que o mouse saiu da origem).
    fn velocity(&self) -> PointF {
        let axis = |d: f32, on: bool| {
            let past = d.abs() - DEAD_ZONE;
            if !on || past <= 0.0 { 0.0 } else { (past * GAIN).min(MAX_SPEED) * d.signum() }
        };
        PointF::new(axis(self.pointer.x - self.origin.x, self.axes.0), axis(self.pointer.y - self.origin.y, self.axes.1))
    }

    fn moving(&self) -> bool {
        let v = self.velocity();
        v.x != 0.0 || v.y != 0.0
    }

    /// O retângulo da marca (coordenadas do form), com folga para a borda.
    pub(crate) fn mark_rect(&self) -> RectF {
        let r = MARK_RADIUS + 2.0;
        RectF::new(self.origin.x - r, self.origin.y - r, 2.0 * r, 2.0 * r)
    }
}

impl Ui {
    /// O botão do meio foi apertado em `target` (no ponto `at` do form) e ninguém o usou:
    /// começa a rolagem, se algo dali para fora rola. `true` se começou.
    pub(super) fn middle_scroll_start(&mut self, root: ComponentId, target: ComponentId, at: PointF) -> bool {
        if !self.scroll_options().middle_button {
            return false;
        }
        let mut current = Some(target);
        while let Some(id) = current {
            let axes = self.component(id).map_or((false, false), |c| c.scroll_axes());
            if axes.0 || axes.1 {
                let m = MiddleScroll { target: id, origin: at, pointer: at, axes, time: self.time, sticky: false, moved: false };
                self.input_state(root).middle = Some(m);
                self.request_repaint(); // a marca aparece
                return true;
            }
            current = self.parent(id);
        }
        false
    }

    /// Termina a rolagem pelo botão do meio de `root` (se houver). `true` se havia uma.
    pub(super) fn middle_scroll_end(&mut self, root: ComponentId) -> bool {
        if self.input_state(root).middle.take().is_some() {
            self.request_repaint(); // a marca some
            return true;
        }
        false
    }

    /// O mouse andou durante a rolagem pelo botão do meio. `true` se havia uma (o movimento é
    /// dela: nada de realce nem de dica embaixo).
    pub(super) fn middle_scroll_move(&mut self, root: ComponentId, at: PointF) -> bool {
        let now = self.time;
        let Some(m) = self.input_state(root).middle.as_mut() else { return false };
        let was_moving = m.moving();
        m.pointer = at;
        if (at.x - m.origin.x).abs() > DEAD_ZONE || (at.y - m.origin.y).abs() > DEAD_ZONE {
            m.moved = true;
        }
        if !was_moving && m.moving() {
            // Saiu da zona parada: o relógio recomeça daqui (sem um salto do tempo parado) e um
            // quadro liga a animação.
            m.time = now;
            self.repaint_requested = true;
        }
        true
    }

    /// Um botão foi solto durante a rolagem pelo botão do meio. `true` se o soltar é dela.
    pub(super) fn middle_scroll_release(&mut self, root: ComponentId, button: crate::event::PointerButton) -> bool {
        let Some(m) = self.input_state(root).middle.as_mut() else { return false };
        if button != crate::event::PointerButton::Middle {
            return true;
        }
        if m.moved || m.sticky {
            self.middle_scroll_end(root);
        } else {
            m.sticky = true;
        }
        true
    }

    /// Há rolagem pelo botão do meio andando (a animação continua só enquanto o mouse está
    /// fora da zona parada: com ele parado na origem, nenhum quadro).
    pub(crate) fn is_middle_scrolling(&self) -> bool {
        self.input.values().any(|s| s.middle.is_some_and(|m| m.moving()))
    }

    /// O form `root` está numa rolagem pelo botão do meio (o cursor de mover).
    pub(crate) fn in_middle_scroll(&self, root: ComponentId) -> bool {
        self.input.get(&root).is_some_and(|s| s.middle.is_some())
    }

    /// A marca da origem da rolagem pelo botão do meio de `root` (coordenadas do form).
    pub(crate) fn middle_scroll_mark(&self, root: ComponentId) -> Option<RectF> {
        self.input.get(&root)?.middle.map(|m| m.mark_rect())
    }

    /// Avança as rolagens pelo botão do meio (chamado por [`Ui::tick`]).
    pub(crate) fn tick_middle_scrolls(&mut self) {
        let now = self.time;
        let roots: Vec<ComponentId> = self.input.iter().filter(|(_, s)| s.middle.is_some()).map(|(&r, _)| r).collect();
        for root in roots {
            let Some(mut m) = self.input_state(root).middle else { continue };
            if !self.contains(m.target) || !self.is_effectively_enabled(m.target) {
                self.middle_scroll_end(root);
                continue;
            }
            // Limita o passo: depois de uma pausa, nada de salto.
            let dt = (now - m.time).clamp(0.0, 0.05) as f32;
            m.time = now;
            self.input_state(root).middle = Some(m);
            let v = m.velocity();
            if dt <= 0.0 || (v.x == 0.0 && v.y == 0.0) {
                continue;
            }
            self.update_layout();
            // A roda: positivo = para cima e para a esquerda; o mouse abaixo da origem desce.
            let delta = PointF::new(-v.x * dt, -v.y * dt);
            self.wheel_from(Some(m.target), WheelEvent { position: m.origin, delta, ..Default::default() });
        }
    }

    /// A marca da origem (estilo `Hint` do tema): um círculo com as setas dos eixos que rolam.
    pub(crate) fn paint_middle_mark(&self, root: ComponentId, canvas: &mut dyn Canvas) {
        let Some(m) = self.input.get(&root).and_then(|s| s.middle) else { return };
        let style = self.theme.resolve(&["Hint"], "", ControlState::default());
        let (c, r) = (m.origin, MARK_RADIUS);
        let circle = RectF::new(c.x - r, c.y - r, 2.0 * r, 2.0 * r);
        canvas.fill_ellipse(circle, &Brush::Solid(style.fill.with_opacity(0.92)));
        canvas.stroke_ellipse(circle, &Stroke::new(style.text.with_opacity(0.45), 1.0));
        let ink = Brush::Solid(style.text);
        let d = 2.0;
        canvas.fill_ellipse(RectF::new(c.x - d, c.y - d, 2.0 * d, 2.0 * d), &ink);
        // As setas: a ponta a `far` do centro, a base a `near`, com meia largura `w`.
        let (far, near, w) = (r - 3.0, r - 7.5, 4.0);
        let mut arrow = |tip: PointF, a: PointF, b: PointF| {
            let mut p = crate::path::Path::new();
            p.move_to(tip.x, tip.y).line_to(a.x, a.y).line_to(b.x, b.y).close();
            canvas.fill_path(&p, &ink);
        };
        if m.axes.1 {
            arrow(PointF::new(c.x, c.y - far), PointF::new(c.x - w, c.y - near), PointF::new(c.x + w, c.y - near));
            arrow(PointF::new(c.x, c.y + far), PointF::new(c.x + w, c.y + near), PointF::new(c.x - w, c.y + near));
        }
        if m.axes.0 {
            arrow(PointF::new(c.x - far, c.y), PointF::new(c.x - near, c.y + w), PointF::new(c.x - near, c.y - w));
            arrow(PointF::new(c.x + far, c.y), PointF::new(c.x + near, c.y - w), PointF::new(c.x + near, c.y + w));
        }
    }
}
