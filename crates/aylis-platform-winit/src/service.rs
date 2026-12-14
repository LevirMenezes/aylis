//! O que o sistema faz com um programa sem janela (os projetos `console` e `service`):
//!
//! - o pedido de parar: Ctrl+C, Ctrl+Break e fechar o console no Windows; `SIGTERM`, `SIGINT`
//!   e `SIGHUP` no Linux e no macOS (o `systemctl stop` e o `launchctl` mandam o `SIGTERM`);
//! - no Windows, o serviço de verdade: o despachante do SCM (`StartServiceCtrlDispatcherW`), o
//!   tratador dos pedidos (parar, pausar, continuar, desligar) e o estado informado ao sistema.
//!
//! O laço do programa fica no crate `aylis` (`aylis::service`); aqui só a ponte com o sistema.

/// Um pedido do sistema ao serviço.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServiceControl {
    /// Parar (o `sc stop`, o `systemctl stop`, Ctrl+C no console, o desligamento).
    Stop,
    /// Pausar (só no Windows, e só com o `allow_pause`).
    Pause,
    /// Continuar depois da pausa.
    Continue,
}

/// Quem recebe os pedidos (chamado noutra thread: o `post` do `Ui` leva à da tela).
pub type ControlFn = std::sync::Arc<dyn Fn(ServiceControl) + Send + Sync>;

/// Chama `on_stop` quando o sistema pede para o programa de console parar: no Windows, Ctrl+C,
/// Ctrl+Break, fechar a janela do console, sair do usuário e desligar; no Linux e no macOS, os
/// sinais `SIGTERM`, `SIGINT` e `SIGHUP` (por uma thread que espera os sinais, sem tratador
/// assíncrono). Chame antes de criar outras threads: no Unix elas herdam o bloqueio dos sinais.
/// No celular e no navegador não faz nada.
pub fn on_stop_request(on_stop: ControlFn) {
    #[cfg(windows)]
    windows::on_console_stop(on_stop);
    #[cfg(all(unix, not(any(target_os = "android", target_os = "ios"))))]
    unix::on_signals(on_stop);
    #[cfg(not(any(windows, all(unix, not(any(target_os = "android", target_os = "ios"))))))]
    let _ = on_stop;
}

#[cfg(windows)]
pub use windows::{ServiceStatus, run_windows_service};

#[cfg(all(unix, not(any(target_os = "android", target_os = "ios"))))]
mod unix {
    use super::{ControlFn, ServiceControl};

    pub(super) fn on_signals(on_stop: ControlFn) {
        // SAFETY: o `sigset_t` é zerado e montado pelas funções da libc antes do uso; o
        // `pthread_sigmask` só muda a máscara desta thread (as criadas depois herdam).
        let set = unsafe {
            let mut set: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut set);
            for sig in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
                libc::sigaddset(&mut set, sig);
            }
            libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
            set
        };
        let spawned = std::thread::Builder::new().name("aylis-signals".into()).spawn(move || {
            loop {
                let mut sig: libc::c_int = 0;
                // SAFETY: `set` é um conjunto válido (montado acima) e `sig` recebe o número.
                let r = unsafe { libc::sigwait(&set, &mut sig) };
                if r == 0 {
                    on_stop(ServiceControl::Stop);
                }
            }
        });
        if spawned.is_err() {
            eprintln!("aylis: não consegui esperar os sinais de parar");
        }
    }
}

#[cfg(windows)]
mod windows {
    use std::ffi::c_void;
    use std::sync::{Mutex, OnceLock};

    use super::{ControlFn, ServiceControl};

    const SERVICE_WIN32_OWN_PROCESS: u32 = 0x10;
    const SERVICE_STOPPED: u32 = 1;
    const SERVICE_START_PENDING: u32 = 2;
    const SERVICE_STOP_PENDING: u32 = 3;
    const SERVICE_RUNNING: u32 = 4;
    const SERVICE_PAUSED: u32 = 7;
    const SERVICE_ACCEPT_STOP: u32 = 0x1;
    const SERVICE_ACCEPT_PAUSE_CONTINUE: u32 = 0x2;
    const SERVICE_ACCEPT_SHUTDOWN: u32 = 0x4;
    const SERVICE_CONTROL_STOP: u32 = 1;
    const SERVICE_CONTROL_PAUSE: u32 = 2;
    const SERVICE_CONTROL_CONTINUE: u32 = 3;
    const SERVICE_CONTROL_INTERROGATE: u32 = 4;
    const SERVICE_CONTROL_SHUTDOWN: u32 = 5;
    const NO_ERROR: u32 = 0;
    const ERROR_CALL_NOT_IMPLEMENTED: u32 = 120;
    const ERROR_SERVICE_SPECIFIC_ERROR: u32 = 1066;
    /// O processo não foi iniciado pelo SCM (rodado à mão com `--service`).
    const ERROR_FAILED_SERVICE_CONTROLLER_CONNECT: i32 = 1063;

    #[repr(C)]
    struct ServiceTableEntry {
        name: *mut u16,
        proc_: Option<unsafe extern "system" fn(argc: u32, argv: *mut *mut u16)>,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct RawStatus {
        service_type: u32,
        current_state: u32,
        controls_accepted: u32,
        win32_exit_code: u32,
        service_specific_exit_code: u32,
        check_point: u32,
        wait_hint: u32,
    }

    type HandlerEx = unsafe extern "system" fn(control: u32, event_type: u32, event_data: *mut c_void, context: *mut c_void) -> u32;

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn StartServiceCtrlDispatcherW(table: *const ServiceTableEntry) -> i32;
        fn RegisterServiceCtrlHandlerExW(name: *const u16, handler: Option<HandlerEx>, context: *mut c_void) -> isize;
        fn SetServiceStatus(handle: isize, status: *const RawStatus) -> i32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetConsoleCtrlHandler(handler: Option<unsafe extern "system" fn(ctrl: u32) -> i32>, add: i32) -> i32;
        fn GetLastError() -> u32;
    }

    /// Quem recebe o Ctrl+C do console.
    static CONSOLE_STOP: OnceLock<ControlFn> = OnceLock::new();

    unsafe extern "system" fn console_handler(_ctrl: u32) -> i32 {
        match CONSOLE_STOP.get() {
            Some(f) => {
                f(ServiceControl::Stop);
                // Tratado: o programa para sozinho (o `on_stop` roda e o laço termina).
                1
            }
            None => 0,
        }
    }

    pub(super) fn on_console_stop(on_stop: ControlFn) {
        if CONSOLE_STOP.set(on_stop).is_ok() {
            // SAFETY: o tratador é uma função `extern "system"` estática que só lê o `OnceLock`.
            unsafe { SetConsoleCtrlHandler(Some(console_handler), 1) };
        }
    }

    /// O que o serviço informa ao sistema (o `SetServiceStatus`). Vale de qualquer thread.
    #[derive(Clone, Copy, Debug)]
    pub struct ServiceStatus {
        handle: isize,
    }

    // SAFETY: o `SERVICE_STATUS_HANDLE` é um número do SCM que vale de qualquer thread do
    // processo (a documentação do `SetServiceStatus` não restringe a thread).
    unsafe impl Send for ServiceStatus {}
    unsafe impl Sync for ServiceStatus {}

    impl ServiceStatus {
        fn set(&self, state: u32, accepted: u32, exit_code: u32) {
            let status = RawStatus {
                service_type: SERVICE_WIN32_OWN_PROCESS,
                current_state: state,
                controls_accepted: accepted,
                win32_exit_code: if exit_code == 0 { NO_ERROR } else { ERROR_SERVICE_SPECIFIC_ERROR },
                service_specific_exit_code: exit_code,
                check_point: 0,
                wait_hint: if matches!(state, SERVICE_START_PENDING | SERVICE_STOP_PENDING) { 30_000 } else { 0 },
            };
            // SAFETY: `handle` veio do `RegisterServiceCtrlHandlerExW` e `status` vive na chamada.
            unsafe { SetServiceStatus(self.handle, &status) };
        }

        fn accepted(allow_pause: bool) -> u32 {
            SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SHUTDOWN | if allow_pause { SERVICE_ACCEPT_PAUSE_CONTINUE } else { 0 }
        }

        /// O serviço começou (depois do `on_start`).
        pub fn running(&self, allow_pause: bool) {
            self.set(SERVICE_RUNNING, Self::accepted(allow_pause), 0);
        }

        /// O serviço está pausado (depois do `on_pause`).
        pub fn paused(&self, allow_pause: bool) {
            self.set(SERVICE_PAUSED, Self::accepted(allow_pause), 0);
        }

        /// Parando (o `on_stop` rodando).
        pub fn stopping(&self) {
            self.set(SERVICE_STOP_PENDING, 0, 0);
        }

        /// Parou: `exit_code` 0 é normal; outro número, um erro do serviço (aparece no
        /// Visualizador de Eventos). Depois disto o processo termina.
        pub fn stopped(&self, exit_code: u32) {
            self.set(SERVICE_STOPPED, 0, exit_code);
        }
    }

    /// O corpo do serviço e quem recebe os pedidos, passados ao `ServiceMain` (que o SCM chama
    /// sem contexto).
    type Body = Box<dyn FnOnce(ServiceStatus, &dyn Fn(ControlFn)) + Send>;
    static BODY: Mutex<Option<Body>> = Mutex::new(None);
    static CONTROL: OnceLock<ControlFn> = OnceLock::new();

    unsafe extern "system" fn handler(control: u32, _event_type: u32, _data: *mut c_void, _context: *mut c_void) -> u32 {
        let request = match control {
            SERVICE_CONTROL_STOP | SERVICE_CONTROL_SHUTDOWN => ServiceControl::Stop,
            SERVICE_CONTROL_PAUSE => ServiceControl::Pause,
            SERVICE_CONTROL_CONTINUE => ServiceControl::Continue,
            SERVICE_CONTROL_INTERROGATE => return NO_ERROR,
            _ => return ERROR_CALL_NOT_IMPLEMENTED,
        };
        if let Some(f) = CONTROL.get() {
            f(request);
        }
        NO_ERROR
    }

    unsafe extern "system" fn service_main(_argc: u32, _argv: *mut *mut u16) {
        let Some(body) = BODY.lock().ok().and_then(|mut b| b.take()) else { return };
        // O nome é ignorado num serviço `SERVICE_WIN32_OWN_PROCESS`; vazio basta.
        let name = [0u16];
        // SAFETY: `name` termina em zero e vive na chamada; `handler` é uma função estática.
        let handle = unsafe { RegisterServiceCtrlHandlerExW(name.as_ptr(), Some(handler), std::ptr::null_mut()) };
        if handle == 0 {
            return;
        }
        let status = ServiceStatus { handle };
        status.set(SERVICE_START_PENDING, 0, 0);
        body(status, &|f| {
            let _ = CONTROL.set(f);
        });
    }

    /// Roda o programa como serviço do Windows: entrega ao SCM o `ServiceMain`, que chama `body`
    /// numa thread do sistema com o estado a informar e a função que liga quem recebe os
    /// pedidos. Volta quando o serviço informa `stopped`. Erro quando o processo não foi iniciado
    /// pelo SCM (rodado à mão com `--service`).
    pub fn run_windows_service(body: impl FnOnce(ServiceStatus, &dyn Fn(ControlFn)) + Send + 'static) -> Result<(), String> {
        if let Ok(mut b) = BODY.lock() {
            *b = Some(Box::new(body));
        }
        let mut name = [0u16];
        let table = [ServiceTableEntry { name: name.as_mut_ptr(), proc_: Some(service_main) }, ServiceTableEntry { name: std::ptr::null_mut(), proc_: None }];
        // SAFETY: a tabela termina na entrada nula e vive até o despachante voltar.
        if unsafe { StartServiceCtrlDispatcherW(table.as_ptr()) } != 0 {
            return Ok(());
        }
        // SAFETY: sem argumentos; lê o erro desta thread.
        let code = unsafe { GetLastError() } as i32;
        Err(if code == ERROR_FAILED_SERVICE_CONTROLLER_CONNECT {
            "o --service é para o sistema iniciar o serviço; para testar, rode sem ele (como console)".into()
        } else {
            format!("o despachante de serviços do Windows falhou: {}", std::io::Error::from_raw_os_error(code))
        })
    }
}
