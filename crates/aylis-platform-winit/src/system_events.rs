//! O que o sistema conta ao app: dormir e voltar, o tema claro ou escuro, o movimento reduzido,
//! a rede, o "não perturbe" e o tempo sem uso (veja `aylis_core::system_state`).
//!
//! Tudo por aviso, sem intervalo: no Windows, o `WM_POWERBROADCAST` e o `WM_SETTINGCHANGE` que
//! chegam às janelas (o `win32::subclass` chama [`power`] e [`settings_changed`]) e o
//! `NetworkStatusChanged` da rede; o tema também pelo `ThemeChanged` do winit (Windows, macOS,
//! a web). Quem avisa de outra thread anota aqui e acorda o laço; o `idle_work` entrega ao `Ui`
//! ([`deliver`]).
//!
//! | | Windows | Linux | macOS | web | Android/iOS |
//! |---|---|---|---|---|---|
//! | dormir/voltar | sim | não | não | não | (o ciclo do app) |
//! | tema | sim | o portal (ao abrir) e o winit | o winit | sim | não |
//! | movimento reduzido | sim | não | não | sim | não |
//! | rede | sim, por aviso | não | não | não | não |
//! | "não perturbe" | sim (ao ler) | não | não | não | não |
//! | tempo sem uso | sim | não | não | não | não |

use std::sync::Mutex;

use aylis_core::platform::Appearance;
use aylis_core::{NetworkState, Poster, SystemEvent, Ui};

/// Os avisos de outras threads ainda não entregues, e quem acorda o laço.
static QUEUE: Mutex<Vec<SystemEvent>> = Mutex::new(Vec::new());
static WAKE: Mutex<Option<Poster>> = Mutex::new(None);
/// As configurações mudaram (o `WM_SETTINGCHANGE`): relê o tema, o movimento e o "não perturbe".
static SETTINGS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn push(event: SystemEvent) {
    if let Ok(mut q) = QUEUE.lock() {
        q.push(event);
    }
    wake();
}

fn wake() {
    if let Some(p) = WAKE.lock().ok().and_then(|w| w.clone()) {
        p.wake();
    }
}

/// Lê o estado de agora e liga os avisos (ao abrir o app).
pub(crate) fn start(ui: &mut Ui) {
    if let Ok(mut w) = WAKE.lock() {
        *w = Some(ui.poster());
    }
    if let Some(a) = appearance() {
        ui.system_event(SystemEvent::Appearance(a));
    }
    if let Some(on) = reduced_motion() {
        ui.system_event(SystemEvent::ReducedMotion(on));
    }
    if let Some(on) = do_not_disturb() {
        ui.system_event(SystemEvent::DoNotDisturb(on));
    }
    if let Some(n) = network() {
        ui.system_event(SystemEvent::Network(n));
    }
    watch_network();
}

/// Entrega ao `Ui` o que chegou desde a última volta do laço.
pub(crate) fn deliver(ui: &mut Ui) {
    if SETTINGS.swap(false, std::sync::atomic::Ordering::Relaxed) {
        if let Some(a) = appearance() {
            ui.system_event(SystemEvent::Appearance(a));
        }
        if let Some(on) = reduced_motion() {
            ui.system_event(SystemEvent::ReducedMotion(on));
        }
        if let Some(on) = do_not_disturb() {
            ui.system_event(SystemEvent::DoNotDisturb(on));
        }
    }
    let events = QUEUE.lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default();
    for e in events {
        ui.system_event(e);
    }
}

/// O tema do winit (o `ThemeChanged` e o da janela ao abrir).
pub(crate) fn theme(theme: winit::window::Theme) {
    push(SystemEvent::Appearance(match theme {
        winit::window::Theme::Dark => Appearance::Dark,
        winit::window::Theme::Light => Appearance::Light,
    }));
}

/// O `WM_SETTINGCHANGE` (qualquer área: o tema, a animação, o modo de foco).
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn settings_changed() {
    SETTINGS.store(true, std::sync::atomic::Ordering::Relaxed);
    wake();
}

/// O `WM_POWERBROADCAST`: dormir (`PBT_APMSUSPEND`) e voltar (`PBT_APMRESUMEAUTOMATIC`,
/// `PBT_APMRESUMESUSPEND`).
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn power(wparam: usize) {
    const PBT_APMSUSPEND: usize = 0x0004;
    const PBT_APMRESUMESUSPEND: usize = 0x0007;
    const PBT_APMRESUMEAUTOMATIC: usize = 0x0012;
    match wparam {
        PBT_APMSUSPEND => push(SystemEvent::Suspend),
        PBT_APMRESUMESUSPEND | PBT_APMRESUMEAUTOMATIC => push(SystemEvent::Resume),
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// Windows

/// O tema dos apps (`AppsUseLightTheme` no registro: 0 é escuro).
#[cfg(windows)]
pub(crate) fn appearance() -> Option<Appearance> {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    use windows::core::w;
    let mut value = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: lê um DWORD do registro do usuário para `value`, com o tamanho dele em `size`.
    let found = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut u32 as *mut _),
            Some(&mut size),
        )
    };
    found.is_ok().then_some(if value == 0 { Appearance::Dark } else { Appearance::Light })
}

/// As "Animações no Windows" desligadas (o `SPI_GETCLIENTAREAANIMATION`): movimento reduzido.
#[cfg(windows)]
pub(crate) fn reduced_motion() -> Option<bool> {
    use windows::Win32::UI::WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW};
    let mut on = windows::core::BOOL::from(true);
    // SAFETY: o `SPI_GETCLIENTAREAANIMATION` escreve um `BOOL` em `on`, que vive até o fim.
    let ok = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut on as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
    ok.is_ok().then_some(!on.as_bool())
}

/// O "não perturbe": a apresentação, o jogo em tela cheia, o horário silencioso e o "ocupado"
/// (o `SHQueryUserNotificationState`).
#[cfg(windows)]
pub(crate) fn do_not_disturb() -> Option<bool> {
    use windows::Win32::UI::Shell::{QUNS_ACCEPTS_NOTIFICATIONS, QUNS_APP, SHQueryUserNotificationState};
    // SAFETY: a função só devolve o estado de agora.
    let state = unsafe { SHQueryUserNotificationState() }.ok()?;
    Some(state != QUNS_ACCEPTS_NOTIFICATIONS && state != QUNS_APP)
}

/// Há quantos segundos ninguém mexe no computador (o `GetLastInputInfo`).
#[cfg(windows)]
pub(crate) fn idle_seconds() -> Option<f64> {
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut info = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    // SAFETY: `info` tem o `cbSize` certo e vive até o fim; o `GetTickCount` só lê o relógio.
    unsafe {
        if !GetLastInputInfo(&mut info).as_bool() {
            return None;
        }
        Some(f64::from(GetTickCount().wrapping_sub(info.dwTime)) / 1000.0)
    }
}

/// A rede de agora (a conexão com a internet do Windows).
#[cfg(windows)]
pub(crate) fn network() -> Option<NetworkState> {
    use windows::Networking::Connectivity::{NetworkConnectivityLevel, NetworkInformation};
    let Ok(profile) = NetworkInformation::GetInternetConnectionProfile() else { return Some(NetworkState::None) };
    let level = profile.GetNetworkConnectivityLevel().ok()?;
    Some(if level == NetworkConnectivityLevel::InternetAccess {
        NetworkState::Internet
    } else if level == NetworkConnectivityLevel::None {
        NetworkState::None
    } else {
        NetworkState::Local
    })
}

/// O aviso da rede (o `NetworkStatusChanged`, numa thread do sistema): relê e anota.
#[cfg(windows)]
fn watch_network() {
    use windows::Networking::Connectivity::{NetworkInformation, NetworkStatusChangedEventHandler};
    static WATCHING: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    WATCHING.get_or_init(|| {
        let handler = NetworkStatusChangedEventHandler::new(|_| {
            if let Some(n) = network() {
                push(SystemEvent::Network(n));
            }
            Ok(())
        });
        // O registro vale até o app acabar (o token não é desfeito).
        let _ = NetworkInformation::NetworkStatusChanged(&handler);
    });
}

// ---------------------------------------------------------------------------
// Linux: o tema pelo portal (ao abrir); o resto não informa.

#[cfg(all(target_os = "linux", not(target_os = "android")))]
pub(crate) fn appearance() -> Option<Appearance> {
    let connection = zbus::blocking::Connection::session().ok()?;
    let reply = connection
        .call_method(Some("org.freedesktop.portal.Desktop"), "/org/freedesktop/portal/desktop", Some("org.freedesktop.portal.Settings"), "ReadOne", &("org.freedesktop.appearance", "color-scheme"))
        .ok()?;
    let value: zbus::zvariant::OwnedValue = reply.body().deserialize().ok()?;
    let scheme = u32::try_from(value).ok()?;
    // 1: prefere escuro; 2: prefere claro; 0: sem preferência.
    match scheme {
        1 => Some(Appearance::Dark),
        2 => Some(Appearance::Light),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Navegador: o `prefers-color-scheme` e o `prefers-reduced-motion`.

#[cfg(web)]
fn media(query: &str) -> Option<bool> {
    web_sys::window()?.match_media(query).ok().flatten().map(|m| m.matches())
}

#[cfg(web)]
pub(crate) fn appearance() -> Option<Appearance> {
    media("(prefers-color-scheme: dark)").map(|dark| if dark { Appearance::Dark } else { Appearance::Light })
}

#[cfg(web)]
pub(crate) fn reduced_motion() -> Option<bool> {
    media("(prefers-reduced-motion: reduce)")
}

// ---------------------------------------------------------------------------
// O que cada sistema não informa.

#[cfg(not(any(windows, web, all(target_os = "linux", not(target_os = "android")))))]
pub(crate) fn appearance() -> Option<Appearance> {
    None
}

#[cfg(not(any(windows, web)))]
pub(crate) fn reduced_motion() -> Option<bool> {
    None
}

#[cfg(not(windows))]
pub(crate) fn do_not_disturb() -> Option<bool> {
    None
}

#[cfg(not(windows))]
#[allow(dead_code)]
pub(crate) fn idle_seconds() -> Option<f64> {
    None
}

#[cfg(not(windows))]
pub(crate) fn network() -> Option<NetworkState> {
    None
}

#[cfg(not(windows))]
fn watch_network() {}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    /// O Windows informa o tema, a animação, o "não perturbe", o tempo sem uso e a rede.
    #[test]
    fn windows_reports_the_system_state() {
        assert!(appearance().is_some(), "o tema dos apps");
        assert!(reduced_motion().is_some(), "as animações do Windows");
        assert!(do_not_disturb().is_some(), "o estado das notificações");
        assert!(idle_seconds().is_some_and(|s| s >= 0.0), "o tempo sem uso");
        assert!(network().is_some(), "a rede");
    }

    /// Dormir e voltar viram os eventos do núcleo.
    #[test]
    fn the_power_messages_become_suspend_and_resume() {
        QUEUE.lock().unwrap().clear();
        power(0x0004);
        power(0x0012);
        power(0x000A);
        assert_eq!(*QUEUE.lock().unwrap(), [SystemEvent::Suspend, SystemEvent::Resume]);
        QUEUE.lock().unwrap().clear();
    }
}
