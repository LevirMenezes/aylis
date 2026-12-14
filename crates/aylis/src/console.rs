//! O laço sem janela dos projetos de console (`kind: console`) e de serviço (veja
//! [`crate::service`]): os DataModules e os componentes não visuais (`Timer`, `ClientDataSet`,
//! `HttpClient`...) rodam como no app de janela, pelo relógio de verdade, sem plataforma de
//! tela.
//!
//! ```ignore
//! fn main() -> Result<(), aylis::Error> {
//!     meu_console::app()?.run_console()
//! }
//! ```
//!
//! O programa termina quando não há mais nada a fazer ([`Ui::is_idle`]: nenhum timer ligado,
//! nada agendado, nenhuma thread que ainda possa postar), como o Node.js, ou quando um handler
//! chama `ui.request_close()`. Ler e escrever no terminal é o `std::io` de sempre
//! (`println!`, `std::io::stdin().read_line`). Um erro de handler que o app não trata vai para
//! o stderr (não há caixa de mensagem).
//!
//! Nas outras linguagens (o backend em outro processo, pelo `aylis-host` ou pela casca
//! publicada), o fim é o mesmo com o backend parado também: a tela pergunta com um `ping` e só
//! termina depois do `pong` sem nenhum evento novo no meio (`aylis_remote::remote_idle`). O que
//! o backend escreve no stdout fora do protocolo (o `print` do usuário) sai no terminal.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use aylis_core::Ui;

use crate::{Application, Error};

impl Application {
    /// Roda o programa sem janela (os projetos de console): o `on_create` dos DataModules do
    /// início e depois o laço, até não haver mais nada agendado ou até `ui.request_close()`.
    /// Veja o [módulo](crate::console).
    pub fn run_console(self) -> Result<(), Error> {
        let mut ui = self.into_console();
        run_loop(&mut ui, true);
        ui.fire_terminate();
        Ok(())
    }

    /// O `Ui` pronto para o laço sem janela: os erros sem tratamento no stderr e o `on_create`
    /// dos DataModules do início.
    pub(crate) fn into_console(mut self) -> Ui {
        let created = std::mem::take(&mut self.created);
        let mut ui = self.ui;
        CONSOLE.with(|c| c.set(true));
        errors_to_stderr(&mut ui);
        aylis_project::fire_created(&mut ui, &created);
        ui
    }
}

thread_local! {
    /// Esta thread roda o laço sem janela (os avisos vão para o stderr, não para uma caixa).
    static CONSOLE: Cell<bool> = const { Cell::new(false) };
}

/// A thread roda um programa sem janela (console ou serviço): o que seria uma caixa de
/// mensagem vai para o stderr.
pub fn is_console() -> bool {
    CONSOLE.with(|c| c.get())
}

/// Marca a thread como a de um programa sem janela (veja [`is_console`]).
pub(crate) fn mark_console() {
    CONSOLE.with(|c| c.set(true));
}

/// O laço sem janela num `Ui` montado à mão (o `aylis-host` com um projeto de console, o
/// backend em outra linguagem): os erros no stderr, o laço até não haver mais nada a fazer
/// (com o backend parado também) ou até `ui.request_close()`, e o `on_terminate`. O
/// `on_create` dos DataModules é de quem montou o `Ui`.
pub fn run_ui(ui: &mut Ui) {
    CONSOLE.with(|c| c.set(true));
    errors_to_stderr(ui);
    run_loop(ui, true);
    ui.fire_terminate();
}

/// Quantos erros sem tratamento já foram ao stderr (o serviço confere depois do `on_start`).
#[derive(Clone, Default)]
pub(crate) struct ErrorCount(Rc<Cell<usize>>);

impl ErrorCount {
    pub(crate) fn get(&self) -> usize {
        self.0.get()
    }
}

/// Sem janela, o erro que o app não trata (nem o `on_exception`) vai para o stderr, no lugar da
/// caixa de mensagem.
pub(crate) fn errors_to_stderr(ui: &mut Ui) -> ErrorCount {
    let count = ErrorCount::default();
    let c = count.clone();
    ui.set_exception_display(move |_, e| {
        c.0.set(c.0.get() + 1);
        eprintln!("erro: {e}");
    });
    count
}

/// Nada mais a fazer: com o backend em outro processo, ele parado também.
fn idle(ui: &mut Ui) -> bool {
    #[cfg(feature = "remote")]
    return aylis_remote::remote_idle(ui);
    #[cfg(not(feature = "remote"))]
    ui.is_idle()
}

/// O laço: o relógio de verdade, os `post` das outras threads, os timers e os eventos. Dorme
/// até o próximo timer ou até alguém postar (nada de espera ativa: parado não gasta). Termina
/// com `ui.request_close()` ou, com `until_idle`, quando não há mais nada a fazer.
pub(crate) fn run_loop(ui: &mut Ui, until_idle: bool) {
    let wake = Arc::new((Mutex::new(false), Condvar::new()));
    let signal = wake.clone();
    ui.set_wake(Arc::new(move || {
        let (flag, cv) = &*signal;
        if let Ok(mut f) = flag.lock() {
            *f = true;
        }
        cv.notify_one();
    }));
    let start = Instant::now();
    // O relógio do `Ui` continua de onde estava (os timers criados na montagem contam dele).
    let base = ui.time();
    loop {
        ui.set_time(base + start.elapsed().as_secs_f64());
        ui.process_posted();
        ui.run_timers();
        ui.process_events();
        if ui.close_requested() || (until_idle && idle(ui)) {
            break;
        }
        let now = base + start.elapsed().as_secs_f64();
        let timeout = ui.next_timer_due().map(|due| Duration::from_secs_f64((due - now).clamp(0.0, 86_400.0)));
        let (flag, cv) = &*wake;
        let Ok(mut woke) = flag.lock() else { break };
        if !*woke {
            woke = match timeout {
                Some(t) => match cv.wait_timeout(woke, t) {
                    Ok((w, _)) => w,
                    Err(_) => break,
                },
                None => match cv.wait(woke) {
                    Ok(w) => w,
                    Err(_) => break,
                },
            };
        }
        *woke = false;
    }
}
