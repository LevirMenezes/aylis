//! Timers e o toque longo.
//!
//! Um componente com [`Component::timer_interval`] recebe o evento `on_timer` a cada
//! intervalo. O `Ui` confere o intervalo quando o componente é criado e quando uma
//! propriedade dele muda (por nome, como no Object Inspector ou no JSON); quem muda os
//! campos direto chama [`Ui::sync_timer`]. A plataforma chama [`Ui::run_timers`] e dorme
//! até [`Ui::next_wake`], que já inclui o próximo timer: parado, nada consome CPU.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::component::ComponentId;
use crate::event::{EventArgs, PointerEvent};
use crate::timing::{self, TimerPrecision};
use crate::ui::Ui;

/// Tempo segurando o dedo (ou o botão) para virar toque longo, em segundos.
pub const LONG_PRESS_TIME: f64 = 0.5;

/// Quanto o mouse pode ficar fora da âncora e do cartão de hover antes de ele fechar, em
/// segundos: o tempo de atravessar um vão em diagonal sem o cartão sumir.
pub(crate) const HOVER_CARD_GRACE: f64 = 0.3;

/// O cartão de hover em andamento (um por vez, no `Ui`) e a última procura da âncora: o form,
/// o controle sob o mouse, o ponto e a âncora achada (só procura de novo quando um deles muda).
#[derive(Default)]
struct HoverCards {
    current: Option<HoverCard>,
    last: Option<(ComponentId, Option<ComponentId>, crate::PointF, Option<(ComponentId, ComponentId)>)>,
}

#[derive(Clone, Copy, Debug)]
struct HoverCard {
    root: ComponentId,
    anchor: ComponentId,
    card: ComponentId,
    /// Desde quando o mouse está parado na âncora (esperando) ou quando abriu.
    since: f64,
    /// Onde o mouse estava ao começar a contar.
    at: crate::PointF,
    shown: bool,
    /// O cartão já apareceu (a abertura pelo `invoke` do `Popover` vem no `post` seguinte).
    seen: bool,
    /// Fechado por fora com o mouse ainda na âncora: só reabre depois de sair dela.
    dismissed: bool,
    /// Desde quando o mouse está fora da âncora, do cartão e do vão.
    outside: Option<f64>,
}

/// Uma função para rodar uma vez, depois de um tempo ([`Ui::set_timeout`]).
pub(crate) struct Timeout {
    pub(crate) id: u64,
    pub(crate) due: f64,
    pub(crate) job: Box<dyn FnOnce(&mut Ui)>,
}

pub(crate) struct TimerEntry {
    pub(crate) id: ComponentId,
    pub(crate) interval: f64,
    /// Próximo disparo; infinito no timer de thread própria (não entra no despertar da tela).
    pub(crate) next: f64,
    pub(crate) precision: TimerPrecision,
    /// Timer de thread própria: o sinal de parar e a thread (para acordá-la ao parar).
    pub(crate) thread: Option<(Arc<AtomicBool>, std::thread::Thread)>,
}

impl TimerEntry {
    fn start(ui: &Ui, id: ComponentId, interval: f64, precision: TimerPrecision, background: bool) -> Self {
        if precision != TimerPrecision::Normal {
            timing::fine_clock(true);
        }
        let thread = background.then(|| {
            let stop = Arc::new(AtomicBool::new(false));
            let poster = ui.poster();
            let flag = stop.clone();
            let period = Duration::from_secs_f64(interval);
            let spawned = std::thread::Builder::new().name("aylis-timer".into()).spawn(move || {
                let mut next = Instant::now() + period;
                loop {
                    if !timing::park_until(next, precision, &flag) {
                        break;
                    }
                    let now = Instant::now();
                    let late = now.saturating_duration_since(next).as_secs_f64();
                    // A interface acabou (só esta thread ainda tem a fila).
                    if Arc::strong_count(&poster.0) == 1 {
                        break;
                    }
                    let f = flag.clone();
                    poster.post(move |ui| {
                        if !f.load(Ordering::Relaxed) {
                            ui.fire_timer(id, late);
                        }
                    });
                    next += period;
                    if next <= now {
                        next = now + period;
                    }
                }
            });
            match spawned {
                Ok(handle) => (stop, handle.thread().clone()),
                Err(_) => (stop, std::thread::current()),
            }
        });
        let next = if thread.is_some() { f64::INFINITY } else { ui.time + interval };
        Self { id, interval, next, precision, thread }
    }

    /// Para o timer: devolve o relógio fino e encerra a thread.
    pub(crate) fn stop(self) {
        if self.precision != TimerPrecision::Normal {
            timing::fine_clock(false);
        }
        if let Some((flag, thread)) = self.thread {
            flag.store(true, Ordering::Relaxed);
            thread.unpark();
        }
    }
}

/// Os forms fechados pelo usuário (ou pelo [`Ui::close`]) e os timers parados por isso: o
/// [`Timed::timer_stops_when_closed`](crate::Timed::timer_stops_when_closed) volta a contar
/// quando o form abre de novo. Um form que nunca abriu (um DataModule, o form de um teste) não
/// entra aqui: os timers dele contam como sempre.
#[derive(Default)]
struct ClosedFormTimers {
    forms: std::collections::HashSet<ComponentId>,
    paused: Vec<ComponentId>,
}

/// Os componentes com timer mexidos pelo [`Ui::get_mut`]: o [`Ui::run_timers`] seguinte
/// sincroniza o agendamento deles.
#[derive(Default)]
struct TimerSyncPending(Vec<ComponentId>);

impl Ui {
    /// Lembra de sincronizar o timer de `id` (chamado pelo `get_mut`: o componente pode ter
    /// mudado o que o timer usa sem passar pelo `set_prop`).
    pub(crate) fn timer_touched(&mut self, id: ComponentId) {
        if self.component(id).is_some_and(|c| c.timed().is_some()) {
            let pending = &mut self.extension::<TimerSyncPending>().0;
            if !pending.contains(&id) {
                pending.push(id);
            }
        }
    }

    /// Atualiza o agendamento do timer de `id` (depois de mudar `interval`/`enabled`
    /// direto nos campos do componente).
    pub fn sync_timer(&mut self, id: ComponentId) {
        // Pedido de recomeçar (o aviso mostrado de novo): o prazo conta de agora.
        // Pelo `entry_mut`, não pelo `component_mut`: este só lê o pedido, e o `component_mut`
        // marcaria o form inteiro para layout e pintura (cada `set_prop` passa por aqui).
        let restart = self.entry_mut(id).and_then(|e| e.component.as_deref_mut()).and_then(|c| c.timed_mut()).is_some_and(|t| t.timer_take_restart());
        if restart {
            if let Some(i) = self.timers.iter().position(|t| t.id == id) {
                self.timers.remove(i).stop();
            }
        }
        let mut stops_when_closed = false;
        let mut wanted = self.component(id).and_then(|c| {
            let c = c.timed()?;
            let interval = c.timer_interval().filter(|i| *i > 0.0)?;
            stops_when_closed = c.timer_stops_when_closed();
            Some((interval, c.timer_precision(), c.timer_background()))
        });
        // Com o form fechado, o timer fica parado até ele abrir (sistema D1).
        let closed = self.extension_ref::<ClosedFormTimers>().is_some_and(|c| !c.forms.is_empty());
        if closed {
            let paused = wanted.is_some() && stops_when_closed && self.extension_ref::<ClosedFormTimers>().is_some_and(|c| c.forms.contains(&self.root_of(id)));
            let list = &mut self.extension::<ClosedFormTimers>().paused;
            list.retain(|&p| p != id);
            if paused {
                list.push(id);
                wanted = None;
            }
        }
        let position = self.timers.iter().position(|t| t.id == id);
        match (position, wanted) {
            (Some(i), Some((interval, precision, background))) => {
                let t = &self.timers[i];
                if (t.interval - interval).abs() > f64::EPSILON || t.precision != precision || t.thread.is_some() != background {
                    self.timers.remove(i).stop();
                    let entry = TimerEntry::start(self, id, interval, precision, background);
                    self.timers.push(entry);
                }
            }
            (Some(i), None) => self.timers.remove(i).stop(),
            (None, Some((interval, precision, background))) => {
                let entry = TimerEntry::start(self, id, interval, precision, background);
                self.timers.push(entry);
            }
            (None, None) => {}
        }
    }

    /// O form fechou: os timers dele que param com o form fechado param até ele abrir.
    pub(crate) fn timers_form_closed(&mut self, form: ComponentId) {
        self.extension::<ClosedFormTimers>().forms.insert(form);
        let ids: Vec<ComponentId> = self.timers.iter().map(|t| t.id).filter(|&id| self.root_of(id) == form).collect();
        for id in ids {
            self.sync_timer(id);
        }
    }

    /// O form abriu: os timers parados com o fechamento voltam a contar do começo.
    pub(crate) fn timers_form_opened(&mut self, form: ComponentId) {
        let Some(closed) = self.extension_ref::<ClosedFormTimers>() else { return };
        if !closed.forms.contains(&form) {
            return;
        }
        let state = self.extension::<ClosedFormTimers>();
        state.forms.remove(&form);
        let paused = std::mem::take(&mut state.paused);
        let (mine, others): (Vec<ComponentId>, Vec<ComponentId>) = paused.into_iter().filter(|&id| self.contains(id)).partition(|&id| self.root_of(id) == form);
        self.extension::<ClosedFormTimers>().paused = others;
        for id in mine {
            self.sync_timer(id);
        }
    }

    /// Começa a contar de novo o intervalo do timer de `id`, a partir de agora (o próximo
    /// disparo fica a um intervalo inteiro daqui).
    pub fn restart_timer(&mut self, id: ComponentId) {
        if let Some(i) = self.timers.iter().position(|t| t.id == id) {
            self.timers.remove(i).stop();
        }
        self.sync_timer(id);
    }

    /// Dispara o timer de `id` (`late` = quanto atrasou, em segundos).
    fn fire_timer(&mut self, id: ComponentId, late: f64) {
        let _profile = crate::profile::scope(crate::profile::Lane::Timer, || self.path_of(id));
        let _ = self.with_component(id, |c, ctx| {
            // Sem relógio próprio, o `on_timer` (o padrão do `Timed`).
            match c.timed_mut() {
                Some(t) => {
                    t.timer_late(late);
                    t.timer(ctx);
                }
                None => ctx.fire("on_timer", crate::EventArgs::None),
            }
        });
        // O componente pode ter parado (ou mudado) o próprio timer.
        self.sync_timer(id);
    }

    /// O próximo disparo de um timer `exact` da tela: a plataforma dorme até um pouco antes
    /// e espera ativa até ele ([`timing::SPIN`]).
    pub fn exact_timer_due(&self) -> Option<f64> {
        self.timers.iter().filter(|t| t.precision == TimerPrecision::Exact && t.thread.is_none()).map(|t| t.next).reduce(f64::min)
    }

    /// Roda `job` uma vez, daqui a `ms` milissegundos (como o `setTimeout` do navegador),
    /// na thread da interface. Devolve o número para cancelar com
    /// [`clear_timeout`](Self::clear_timeout).
    pub fn set_timeout(&mut self, ms: u64, job: impl FnOnce(&mut Ui) + 'static) -> u64 {
        self.next_timeout += 1;
        let id = self.next_timeout;
        // Sem pedir quadro: agendar não muda o desenho, e o laço acorda na hora pelo
        // `next_wake` (antes, cada `set_timeout` repintava todas as janelas inteiras).
        self.timeouts.push(Timeout { id, due: self.time + ms as f64 / 1000.0, job: Box::new(job) });
        id
    }

    /// Cancela um [`set_timeout`](Self::set_timeout) que ainda não rodou.
    pub fn clear_timeout(&mut self, id: u64) {
        self.timeouts.retain(|t| t.id != id);
    }

    /// Dispara os timers vencidos (`on_timer`) e os toques longos. Chamado pela
    /// plataforma a cada volta do loop. Devolve `true` se algo disparou.
    pub fn run_timers(&mut self) -> bool {
        if self.design_mode {
            return false;
        }
        // Os componentes com timer mexidos direto pelo `get_mut` (o `Snackbar::show` pelo
        // Rust): o agendamento acompanha o que mudou.
        if self.extension_ref::<TimerSyncPending>().is_some_and(|p| !p.0.is_empty()) {
            let pending = std::mem::take(&mut self.extension::<TimerSyncPending>().0);
            for id in pending {
                if self.contains(id) {
                    self.sync_timer(id);
                }
            }
        }
        let now = self.time;
        // Os `set_timeout` vencidos, na ordem do vencimento (os criados agora esperam a
        // próxima volta).
        let mut due_now: Vec<(f64, u64)> = self.timeouts.iter().filter(|t| t.due <= now).map(|t| (t.due, t.id)).collect();
        due_now.sort_by(|a, b| a.0.total_cmp(&b.0));
        let ran_timeout = !due_now.is_empty();
        for (_, id) in due_now {
            // Um anterior pode ter cancelado este.
            if let Some(i) = self.timeouts.iter().position(|t| t.id == id) {
                let t = self.timeouts.remove(i);
                (t.job)(self);
            }
        }
        if ran_timeout {
            self.process_events();
        }
        let due: Vec<(ComponentId, f64)> = self.timers.iter().filter(|t| t.next <= now).map(|t| (t.id, now - t.next)).collect();
        for t in self.timers.iter_mut().filter(|t| t.next <= now) {
            // Atrasou (o app ficou ocupado ou suspenso)? Não dispara em rajada.
            t.next = if now - t.next > t.interval { now + t.interval } else { t.next + t.interval };
        }
        for &(id, late) in &due {
            self.fire_timer(id, late);
        }
        let pressed = self.check_long_press();
        let hint = self.check_hints();
        let card = self.check_hover_cards();
        ran_timeout || !due.is_empty() || pressed || hint || card
    }

    /// O cartão de hover ([`ControlBase::hover_card`](crate::ControlBase::hover_card)): abre
    /// depois do atraso com o mouse parado na âncora e fecha quando o mouse fica fora da âncora,
    /// do cartão e do vão entre eles por mais que [`HOVER_CARD_GRACE`]. Roda a cada volta do
    /// laço (depois dos eventos do mouse); a âncora só é procurada de novo quando o mouse anda.
    fn check_hover_cards(&mut self) -> bool {
        let now = self.time;
        let state = self.extension_ref::<HoverCards>().and_then(|h| h.current);
        // A âncora sob o mouse, em qualquer form.
        let roots: Vec<ComponentId> = self.input.keys().copied().collect();
        let mut found = None;
        for &root in &roots {
            let Some(pointer) = self.pointer_position(root) else { continue };
            let hovered = self.hovered(root);
            let cached = self.extension_ref::<HoverCards>().and_then(|h| h.last).filter(|l| l.0 == root && l.1 == hovered && l.2 == pointer).map(|l| l.3);
            let hit = match cached {
                Some(hit) => hit,
                None => {
                    let hit = self.hover_card_at(root, hovered, pointer);
                    self.extension::<HoverCards>().last = Some((root, hovered, pointer, hit));
                    hit
                }
            };
            if let Some((anchor, card)) = hit {
                found = Some((root, anchor, card, pointer));
                break;
            }
        }
        let open = |ui: &Ui, card: ComponentId| ui.cb(card).is_some_and(|cb| cb.visible());
        let next = match state {
            None => found.map(|(root, anchor, card, at)| HoverCard { root, anchor, card, since: now, at, shown: false, seen: false, dismissed: false, outside: None }),
            Some(s) if !s.shown => match found {
                // Esperando: o mouse andando reinicia a conta (o cartão é para o mouse parado,
                // como a dica); passou do atraso, abre.
                Some((root, anchor, card, at)) if anchor == s.anchor && card == s.card => {
                    let d = at - s.at;
                    let moved = d.x.abs() > 4.0 || d.y.abs() > 4.0;
                    let s = if moved { HoverCard { since: now, at, ..s } } else { s };
                    if !s.dismissed && now >= s.since + self.hover_card_delay(anchor) {
                        let _ = self.invoke(s.card, "popup_hover", &[crate::PropValue::Component(Some(s.anchor))]);
                        Some(HoverCard { root, shown: true, seen: false, since: now, ..s })
                    } else {
                        Some(s)
                    }
                }
                Some((root, anchor, card, at)) => Some(HoverCard { root, anchor, card, since: now, at, shown: false, seen: false, dismissed: false, outside: None }),
                None => None,
            },
            Some(s) => {
                // Aberto. Fechado por fora (Escape, clique fora, `close()`): não reabre enquanto
                // o mouse não sair da âncora.
                let visible = open(self, s.card);
                let s = HoverCard { seen: s.seen || visible, ..s };
                if s.seen && !visible {
                    match found {
                        Some((_, anchor, _, _)) if anchor == s.anchor => Some(HoverCard { shown: false, dismissed: true, ..s }),
                        _ => None,
                    }
                } else {
                    let pointer = self.pointer_position(s.root);
                    let inside = pointer.is_some_and(|p| self.hover_card_region(s.anchor, s.card).iter().any(|r| r.contains(p)))
                        || found.is_some_and(|(_, anchor, _, _)| anchor == s.anchor);
                    match (inside, s.outside) {
                        (true, _) => Some(HoverCard { outside: None, ..s }),
                        (false, None) => Some(HoverCard { outside: Some(now), ..s }),
                        (false, Some(since)) if now < since + HOVER_CARD_GRACE => Some(s),
                        (false, Some(_)) => {
                            let _ = self.invoke(s.card, "close", &[]);
                            // Outra âncora sob o mouse: começa a conta dela.
                            found
                                .filter(|&(_, anchor, _, _)| anchor != s.anchor)
                                .map(|(root, anchor, card, at)| HoverCard { root, anchor, card, since: now, at, shown: false, seen: false, dismissed: false, outside: None })
                        }
                    }
                }
            }
        };
        if next.is_none() && state.is_none() {
            return false;
        }
        let changed = next.map(|n| n.shown) != state.map(|s| s.shown);
        self.extension::<HoverCards>().current = next;
        changed
    }

    /// A âncora com cartão sob o mouse: o controle mais fundo com `hover_card` entre os de
    /// dentro do controle sob o mouse que contêm o ponto (os que não recebem o mouse, como o
    /// `Label` e o `Avatar`) ou, sem nenhum, ele mesmo ou o pai mais próximo com cartão.
    /// Desce como um teste de clique, só pelos filhos que contêm o ponto.
    fn hover_card_at(&self, root: ComponentId, hovered: Option<ComponentId>, p: crate::PointF) -> Option<(ComponentId, ComponentId)> {
        let card_of = |c: ComponentId| self.cb(c).and_then(|cb| cb.hover_card()).filter(|&card| card != c && self.contains(card));
        let start = hovered?;
        let mut below = None;
        let mut cur = start;
        while let Some(next) = self
            .children(cur)
            .iter()
            .rev()
            .copied()
            .find(|&c| self.cb(c).is_some_and(|cb| cb.visible()) && self.absolute_rect(c).is_some_and(|r| r.contains(p)))
        {
            if let Some(card) = card_of(next) {
                below = Some((next, card));
            }
            cur = next;
        }
        if below.is_some() {
            return below;
        }
        let mut cur = Some(start);
        while let Some(c) = cur {
            if let Some(card) = card_of(c) {
                return Some((c, card));
            }
            if c == root {
                break;
            }
            cur = self.parent(c);
        }
        None
    }

    /// O atraso do cartão da âncora, em segundos: o `hover_delay` dela ou o da dica.
    fn hover_card_delay(&self, anchor: ComponentId) -> f64 {
        match self.cb(anchor).map_or(0.0, |cb| cb.hover_delay()) {
            ms if ms > 0.0 => ms as f64 / 1000.0,
            _ => self.hint_delay(),
        }
    }

    /// Onde o mouse mantém o cartão aberto: a âncora, o cartão e o vão entre eles (a faixa
    /// que o mouse atravessa de um para o outro).
    fn hover_card_region(&self, anchor: ComponentId, card: ComponentId) -> Vec<crate::RectF> {
        let (Some(a), Some(c)) = (self.absolute_rect(anchor), self.absolute_rect(card)) else { return Vec::new() };
        let span = |a0: f32, a1: f32, c0: f32, c1: f32| if a1 <= c0 { Some((a1, c0)) } else if c1 <= a0 { Some((c1, a0)) } else { None };
        let mut out = vec![a, c];
        // Na vertical (embaixo ou em cima): a faixa entre as duas, na largura em comum (ou na
        // da âncora, sem largura em comum); na horizontal, o mesmo de lado.
        if let Some((top, bottom)) = span(a.y, a.bottom(), c.y, c.bottom()) {
            let (x0, x1) = (a.x.max(c.x), a.right().min(c.right()));
            let (x0, x1) = if x1 > x0 { (x0, x1) } else { (a.x.min(c.x), a.right().max(c.right())) };
            out.push(crate::RectF::new(x0, top, x1 - x0, bottom - top));
        } else if let Some((left, right)) = span(a.x, a.right(), c.x, c.right()) {
            let (y0, y1) = (a.y.max(c.y), a.bottom().min(c.bottom()));
            let (y0, y1) = if y1 > y0 { (y0, y1) } else { (a.y.min(c.y), a.bottom().max(c.bottom())) };
            out.push(crate::RectF::new(left, y0, right - left, y1 - y0));
        }
        out
    }

    /// Dicas que venceram o tempo de espera: abre (repinta).
    fn check_hints(&mut self) -> bool {
        let now = self.time;
        let delay = self.hint_delay();
        let mut opened = Vec::new();
        for (&root, state) in self.input.iter_mut() {
            if let Some(h) = state.hint.as_mut().filter(|h| !h.shown && now >= h.since + delay) {
                h.shown = true;
                opened.push(root);
            }
        }
        // Só a janela da dica que abriu.
        for &root in &opened {
            self.repaint_form(root);
        }
        !opened.is_empty()
    }

    /// Nada mais pode acontecer sem a entrada do usuário: nenhum timer ligado, nenhum
    /// `set_timeout`, nada na fila do `post` nem evento esperando, e nenhum
    /// [`Poster`](crate::Poster) vivo fora do `Ui` (uma thread, um provedor de rede, o
    /// `aylis::background` que ainda pode postar). O laço sem janela do console termina assim,
    /// como o Node.js quando não há mais nada agendado.
    pub fn is_idle(&self) -> bool {
        self.is_idle_besides(0)
    }

    /// Como o [`is_idle`](Self::is_idle), sem contar `posters` [`Poster`](crate::Poster)s que se
    /// sabe que só leem (a thread que lê um backend em outro processo: quem diz se ele ainda
    /// trabalha é ele, pelo `ping`).
    pub fn is_idle_besides(&self, posters: usize) -> bool {
        self.timers.is_empty()
            && self.timeouts.is_empty()
            && !self.has_pending_events()
            && self.posted.is_empty()
            && std::sync::Arc::strong_count(&self.posted) <= 1 + posters
    }

    /// Quando o próximo timer ou `set_timeout` vence (em [`Ui::time`]), para o laço sem janela
    /// dormir até lá.
    pub fn next_timer_due(&self) -> Option<f64> {
        self.timers.iter().map(|t| t.next).filter(|n| n.is_finite()).chain(self.timeouts.iter().map(|t| t.due)).reduce(f64::min)
    }

    /// Próximo horário de um timer ou de um toque longo.
    pub(crate) fn timers_wake(&self) -> Option<f64> {
        let timer = self.timers.iter().map(|t| t.next).filter(|n| n.is_finite()).chain(self.timeouts.iter().map(|t| t.due)).reduce(f64::min);
        let delay = self.hint_delay();
        // O cartão de hover: a hora de abrir (esperando) ou de fechar (o mouse fora).
        let card = self.extension_ref::<HoverCards>().and_then(|h| h.current).and_then(|s| match (s.shown, s.outside) {
            (false, _) if !s.dismissed => Some(s.since + self.hover_card_delay(s.anchor)),
            (true, Some(since)) => Some(since + HOVER_CARD_GRACE),
            _ => None,
        });
        let press = self
            .input
            .values()
            .flat_map(|s| [s.long_press_due(), s.hint_due(delay)])
            .flatten()
            .chain(card)
            .reduce(f64::min);
        match (timer, press) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    /// Toque longo vencido: dispara `on_long_press` e, no toque, abre o menu de contexto.
    fn check_long_press(&mut self) -> bool {
        let now = self.time;
        let roots: Vec<ComponentId> = self.input.keys().copied().collect();
        let mut any = false;
        for root in roots {
            let Some((target, position, touch)) = self.input.get_mut(&root).and_then(|s| s.take_long_press(now)) else {
                continue;
            };
            // Só o dedo (ou a caneta): o mouse parado com o botão apertado não é toque longo
            // (o relatório do Tabernáculo, J18).
            if !touch || !self.contains(target) {
                continue;
            }
            any = true;
            let local = self.local_point(target, position);
            let event = PointerEvent { position: local, kind: crate::event::PointerKind::Touch, ..Default::default() };
            self.fire(target, "on_long_press", &EventArgs::Pointer(event));
            // Abriu um menu: o soltar do dedo não dá o foco ao controle (fecharia o menu) nem
            // escolhe o item que ficou embaixo dele.
            if self.contains(target) && self.open_context_menu(target, position, true) {
                self.mark_press_menu(root, target);
            }
            self.repaint_form(root);
        }
        any
    }
}
