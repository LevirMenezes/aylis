//! Rodar código na thread da interface a partir de outra thread.
//!
//! ```
//! # use aylis_core::Ui;
//! let mut ui = Ui::new();
//! let poster = ui.poster(); // pode ir para outra thread
//! std::thread::spawn(move || {
//!     poster.post(|ui| ui.request_repaint());
//! })
//! .join()
//! .unwrap();
//! assert_eq!(ui.process_posted(), 1);
//! ```
//!
//! A plataforma instala a função que acorda a interface ([`Ui::set_wake`]) e chama
//! [`Ui::process_posted`] quando acorda.
//!
//! Os acordes se juntam: depois do primeiro, os `post` e `wake` seguintes só entram na fila até
//! o [`Ui::process_posted`]. Com muitas threads postando (dezenas de vídeos ao vivo), cada uma
//! acordando por conta própria enchia a fila do sistema de mensagens, que no Windows passam à
//! frente do mouse e do teclado: a entrada parava de chegar.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::ui::Ui;

/// Uma função para rodar na thread da interface.
pub type Job = Box<dyn FnOnce(&mut Ui) + Send>;

/// Acorda a interface (vem da plataforma; pode ser chamada de qualquer thread).
pub type WakeFn = Arc<dyn Fn() + Send + Sync>;

#[derive(Default)]
pub(crate) struct PostQueue {
    jobs: Mutex<VecDeque<Job>>,
    wake: Mutex<Option<WakeFn>>,
    /// Já pediu para acordar e o `process_posted` ainda não rodou: não pede de novo.
    wake_pending: AtomicBool,
    /// Os controles com quadro novo vindo de outra thread ([`Poster::frame_ready`]), lidos pela
    /// tela uma vez por quadro dela ([`Ui::take_ready_frames`]).
    frames: Mutex<Vec<crate::ComponentId>>,
    /// A tela já foi acordada pelos quadros e ainda não desenhou: os quadros seguintes só marcam.
    frames_armed: AtomicBool,
    /// Como acordar a tela pelos quadros (o canal de prioridade baixa da plataforma; sem ele, o
    /// acorde comum).
    frame_wake: Mutex<Option<WakeFn>>,
}

impl PostQueue {
    /// Nada esperando na fila.
    pub(crate) fn is_empty(&self) -> bool {
        self.jobs.lock().map_or(true, |jobs| jobs.is_empty())
    }

    /// Acorda a tela pelos quadros: o canal da plataforma ou, sem ele, o acorde comum.
    fn wake_for_frames(self: &Arc<Self>) {
        let wake = self.frame_wake.lock().ok().and_then(|w| w.clone());
        match wake {
            Some(wake) => wake(),
            None => Poster(self.clone()).wake(),
        }
    }
}

/// Entrega funções para a thread da interface. Barato de clonar; vale de qualquer thread.
#[derive(Clone)]
pub struct Poster(pub(crate) Arc<PostQueue>);

impl Poster {
    /// Agenda `job` para rodar na thread da interface e acorda a interface.
    pub fn post(&self, job: impl FnOnce(&mut Ui) + Send + 'static) {
        if let Ok(mut jobs) = self.0.jobs.lock() {
            jobs.push_back(Box::new(job));
        }
        self.wake();
    }

    /// Só acorda a interface (ela repinta se algo mudou, e roda o que estiver agendado).
    ///
    /// Um acorde pendente vale por todos até o [`Ui::process_posted`]: só o primeiro chama a
    /// função da plataforma.
    pub fn wake(&self) {
        if self.0.wake_pending.swap(true, Ordering::SeqCst) {
            return;
        }
        let wake = self.0.wake.lock().ok().and_then(|w| w.clone());
        match wake {
            Some(wake) => wake(),
            // Ninguém para acordar ainda: o próximo pedido tenta de novo.
            None => self.0.wake_pending.store(false, Ordering::SeqCst),
        }
    }

    /// O controle `id` tem um quadro novo (vídeo, câmera, uma textura feita em outra thread): ele
    /// é repintado no próximo quadro da tela, sem um `post` nem um acorde por quadro.
    ///
    /// A tela lê as marcas uma vez por quadro dela (no ritmo do monitor, ou do `max_paint_rate`
    /// do form), e o controle pinta o que tiver de mais recente: os quadros do meio não custam
    /// nada à thread da tela. Só a primeira marca depois de um quadro desenhado acorda a tela, e
    /// pelo canal de prioridade baixa da plataforma (no Windows, o `WM_PAINT`, que o sistema só
    /// entrega com o mouse e o teclado atendidos). Com 81 câmeras a 15 quadros por segundo, eram
    /// ~1.200 avisos por segundo na fila; agora, no máximo um por quadro da tela.
    pub fn frame_ready(&self, id: crate::ComponentId) {
        if let Ok(mut frames) = self.0.frames.lock()
            && !frames.contains(&id)
        {
            frames.push(id);
        }
        if !self.0.frames_armed.swap(true, Ordering::SeqCst) {
            self.0.wake_for_frames();
        }
    }
}

impl Ui {
    /// Um [`Poster`] para esta interface (para threads de trabalho, áudio, vídeo, rede).
    pub fn poster(&self) -> Poster {
        Poster(self.posted.clone())
    }

    /// A plataforma diz como acordar a interface.
    pub fn set_wake(&mut self, wake: WakeFn) {
        if let Ok(mut w) = self.posted.wake.lock() {
            *w = Some(wake);
        }
    }

    /// A plataforma diz como acordar a interface pelos quadros novos ([`Poster::frame_ready`]):
    /// um canal que não passa na frente da entrada (no Windows, o `WM_PAINT`). Sem ele, o acorde
    /// comum ([`Ui::set_wake`]).
    pub fn set_frame_wake(&mut self, wake: WakeFn) {
        if let Ok(mut w) = self.posted.frame_wake.lock() {
            *w = Some(wake);
        }
    }

    /// Marca para a pintura os controles com quadro novo ([`Poster::frame_ready`]). A plataforma
    /// chama antes de decidir se pinta; o [`Ui::process_posted`] também. Devolve se havia algum.
    pub fn take_ready_frames(&mut self) -> bool {
        let ids = self.posted.frames.lock().map(|mut f| std::mem::take(&mut *f)).unwrap_or_default();
        for &id in &ids {
            if self.contains(id) {
                self.damage(id);
            }
        }
        // Nada a pintar (os controles escondidos, ou já fora da tela): nenhum quadro vai sair
        // para rearmar, e os quadros seguintes acordam por conta própria.
        if !ids.is_empty() && !self.needs_repaint() {
            self.posted.frames_armed.store(false, Ordering::SeqCst);
        }
        !ids.is_empty()
    }

    /// Um quadro foi desenhado. Sem quadros esperando, o próximo quadro novo volta a acordar a
    /// tela. Com quadros esperando (chegaram enquanto este saía), nada acorda: a tela está
    /// andando e os lê na próxima volta, no ritmo dela ([`Ui::has_ready_frames`]); acordar já
    /// faria a tela pintar a cada quadro que chega, e não a cada quadro do monitor.
    pub(crate) fn rearm_frames(&mut self) {
        self.posted.frames_armed.store(false, Ordering::SeqCst);
        // Um quadro que chegou entre a conferência e o desarme não acordou ninguém: continua
        // armado, e a tela o lê na próxima volta.
        if self.has_ready_frames() {
            self.posted.frames_armed.store(true, Ordering::SeqCst);
        }
    }

    /// Há controles com quadro novo esperando a tela ([`Poster::frame_ready`]).
    pub fn has_ready_frames(&self) -> bool {
        self.posted.frames.lock().is_ok_and(|f| !f.is_empty())
    }

    /// Roda o que outras threads agendaram. Devolve quantas funções rodaram.
    ///
    /// Só as que já estavam na fila: as postadas enquanto estas rodam (de outra thread ou por
    /// uma delas) acordam a interface de novo e ficam para a próxima volta. Com as threads
    /// postando mais rápido do que a interface roda, esvaziar a fila não acabaria nunca, e a
    /// entrada esperaria.
    pub fn process_posted(&mut self) -> usize {
        // Antes de esvaziar a fila: um `post` feito daqui em diante acorda de novo.
        self.posted.wake_pending.store(false, Ordering::SeqCst);
        // Os quadros novos, se a plataforma não leu antes (sem o canal dos quadros, eles acordam
        // por aqui).
        self.take_ready_frames();
        let waiting = self.posted.jobs.lock().map_or(0, |jobs| jobs.len());
        let mut count = 0;
        while count < waiting {
            let job = self.posted.jobs.lock().ok().and_then(|mut jobs| jobs.pop_front());
            let Some(job) = job else { break };
            job(self);
            count += 1;
        }
        // Também os eventos que sobraram da volta anterior (veja `process_events`).
        if count > 0 || self.has_pending_events() {
            self.process_events();
        }
        count
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    /// Muitos `post` (de várias threads) acordam a interface uma vez só até o `process_posted`;
    /// depois dele, o próximo `post` acorda de novo.
    #[test]
    fn many_posts_wake_once_until_processed() {
        let mut ui = Ui::new();
        let wakes = Arc::new(AtomicUsize::new(0));
        let counter = wakes.clone();
        ui.set_wake(Arc::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        }));
        let threads: Vec<_> = (0..8)
            .map(|_| {
                let poster = ui.poster();
                std::thread::spawn(move || {
                    for _ in 0..500 {
                        poster.post(|_| {});
                        poster.wake();
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        assert_eq!(wakes.load(Ordering::SeqCst), 1);
        assert_eq!(ui.process_posted(), 8 * 500);
        ui.poster().post(|_| {});
        assert_eq!(wakes.load(Ordering::SeqCst), 2);
        // Um `post` feito durante o processamento acorda de novo e roda na volta seguinte (não
        // fica esquecido na fila).
        ui.process_posted();
        let poster = ui.poster();
        ui.poster().post(move |_| poster.post(|_| {}));
        assert_eq!(wakes.load(Ordering::SeqCst), 3);
        assert_eq!(ui.process_posted(), 1);
        assert_eq!(wakes.load(Ordering::SeqCst), 4);
        assert_eq!(ui.process_posted(), 1);
    }

    /// Uma função que se posta de novo a cada volta não prende o `process_posted`.
    #[test]
    fn a_job_that_reposts_itself_does_not_hold_the_loop() {
        fn again(ui: &mut Ui) {
            ui.poster().post(again);
        }
        let mut ui = Ui::new();
        ui.poster().post(again);
        assert_eq!(ui.process_posted(), 1);
        assert_eq!(ui.process_posted(), 1);
    }

    /// Sem a função da plataforma, o pedido não fica preso como pendente.
    #[test]
    fn wake_before_set_wake_is_not_lost() {
        let mut ui = Ui::new();
        ui.poster().wake();
        let wakes = Arc::new(AtomicUsize::new(0));
        let counter = wakes.clone();
        ui.set_wake(Arc::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        }));
        ui.poster().wake();
        assert_eq!(wakes.load(Ordering::SeqCst), 1);
    }
}
