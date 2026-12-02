//! As permissões no Windows (o `PermissionService`): o microfone, a câmera e a localização pela
//! `ConsentStore` (as chaves de "Privacidade e segurança"), e as notificações pelo
//! `ToastNotifier.Setting` do app. O Windows não pergunta aos apps de desktop: o `request`
//! devolve o estado de agora, e o app manda o usuário à tela certa com o `open_settings`.
//!
//! Negada pelo usuário: a chave dele (`HKCU`, a geral ou a dos "apps da área de trabalho") em
//! `Deny`. Negada pela política: a do aparelho (`HKLM`, que só o administrador muda) ou a regra
//! `LetAppsAccess*` da política de grupo.

use aylis_core::platform::{Permission, PermissionService, PermissionState};
use windows::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW};
use windows::core::HSTRING;

pub(crate) struct WindowsPermissions;

/// O texto de um valor do registro (`None`: não existe).
fn reg_text(root: HKEY, key: &str, name: &str) -> Option<String> {
    let (key, name) = (HSTRING::from(key), HSTRING::from(name));
    let mut buffer = [0u16; 64];
    let mut size = std::mem::size_of_val(&buffer) as u32;
    // SAFETY: o buffer e o tamanho dele vivem até o fim; o texto volta terminado em zero.
    let ok = unsafe { RegGetValueW(root, &key, &name, RRF_RT_REG_SZ, None, Some(buffer.as_mut_ptr().cast()), Some(&mut size)) };
    ok.is_ok().then(|| String::from_utf16_lossy(&buffer[..(size as usize / 2).saturating_sub(1)]))
}

/// Um DWORD do registro (`None`: não existe).
fn reg_dword(root: HKEY, key: &str, name: &str) -> Option<u32> {
    let (key, name) = (HSTRING::from(key), HSTRING::from(name));
    let mut value = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: lê um DWORD para `value`, com o tamanho dele em `size`.
    let ok = unsafe { RegGetValueW(root, &key, &name, RRF_RT_REG_DWORD, None, Some((&mut value as *mut u32).cast()), Some(&mut size)) };
    ok.is_ok().then_some(value)
}

/// A capacidade da `ConsentStore` e a regra da política de grupo de cada permissão.
fn capability(permission: Permission) -> Option<(&'static str, &'static str)> {
    match permission {
        Permission::Microphone => Some(("microphone", "LetAppsAccessMicrophone")),
        Permission::Camera => Some(("webcam", "LetAppsAccessCamera")),
        Permission::Location => Some(("location", "LetAppsAccessLocation")),
        _ => None,
    }
}

const STORE: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\";
const POLICY: &str = "SOFTWARE\\Policies\\Microsoft\\Windows\\AppPrivacy";

/// O estado e quem negou (`Some(true)`: a política) de uma capacidade da `ConsentStore`.
fn consent(permission: Permission) -> (PermissionState, Option<bool>) {
    let Some((name, rule)) = capability(permission) else { return (PermissionState::Unavailable, None) };
    // A política de grupo: 2 é "negar sempre".
    if reg_dword(HKEY_LOCAL_MACHINE, POLICY, rule) == Some(2) {
        return (PermissionState::Denied, Some(true));
    }
    let key = format!("{STORE}{name}");
    let deny = |root: HKEY, key: &str| reg_text(root, key, "Value").is_some_and(|v| v.eq_ignore_ascii_case("Deny"));
    if deny(HKEY_LOCAL_MACHINE, &key) {
        return (PermissionState::Denied, Some(true));
    }
    if deny(HKEY_CURRENT_USER, &key) || deny(HKEY_CURRENT_USER, &format!("{key}\\NonPackaged")) {
        return (PermissionState::Denied, Some(false));
    }
    (PermissionState::Granted, None)
}

/// As notificações do app: pelo `ToastNotifier.Setting` com o id do app; sem id, a chave geral
/// das notificações do usuário.
fn notifications() -> (PermissionState, Option<bool>) {
    use windows::UI::Notifications::{NotificationSetting, ToastNotificationManager};
    if let Some(id) = aylis_core::providers::app_user_model_id() {
        if let Ok(setting) = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(id)).and_then(|n| n.Setting()) {
            return match setting {
                NotificationSetting::Enabled => (PermissionState::Granted, None),
                NotificationSetting::DisabledByGroupPolicy | NotificationSetting::DisabledByManifest => (PermissionState::Denied, Some(true)),
                _ => (PermissionState::Denied, Some(false)),
            };
        }
    }
    if reg_dword(HKEY_CURRENT_USER, "Software\\Microsoft\\Windows\\CurrentVersion\\PushNotifications", "ToastEnabled") == Some(0) {
        return (PermissionState::Denied, Some(false));
    }
    (PermissionState::Granted, None)
}

fn read(permission: Permission) -> (PermissionState, Option<bool>) {
    match permission {
        Permission::Notifications => notifications(),
        p if capability(p).is_some() => consent(p),
        _ => (PermissionState::Unavailable, None),
    }
}

/// A tela de "Privacidade e segurança" (ou das notificações) de cada permissão.
pub(crate) fn settings_uri(permission: Permission) -> Option<&'static str> {
    match permission {
        Permission::Microphone => Some("ms-settings:privacy-microphone"),
        Permission::Camera => Some("ms-settings:privacy-webcam"),
        Permission::Location => Some("ms-settings:privacy-location"),
        Permission::Notifications => Some("ms-settings:notifications"),
        _ => None,
    }
}

impl PermissionService for WindowsPermissions {
    fn state(&self, permission: Permission) -> PermissionState {
        read(permission).0
    }

    /// O Windows não pergunta: devolve o estado de agora.
    fn request(&mut self, permissions: Vec<Permission>, done: Box<dyn FnOnce(Vec<(Permission, PermissionState)>) + Send>) {
        done(permissions.into_iter().map(|p| (p, read(p).0)).collect());
    }

    fn denied_by_policy(&self, permission: Permission) -> Option<bool> {
        read(permission).1
    }

    fn open_settings(&mut self, permission: Permission) -> Result<(), String> {
        let uri = settings_uri(permission).ok_or_else(|| aylis_core::messages::t("Esta permissão não tem configuração no Windows."))?;
        aylis_core::platform::LinkService::open_url(&mut crate::links::DesktopLinks, uri)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O microfone, a câmera, a localização e as notificações têm estado no Windows; quem negou
    /// só vem com o estado negado; cada uma abre a sua tela.
    #[test]
    fn windows_reads_the_permissions() {
        let p = WindowsPermissions;
        for perm in [Permission::Microphone, Permission::Camera, Permission::Location, Permission::Notifications] {
            let state = p.state(perm);
            assert!(matches!(state, PermissionState::Granted | PermissionState::Denied), "{perm:?}: {state:?}");
            assert_eq!(p.denied_by_policy(perm).is_some(), state == PermissionState::Denied);
            assert!(settings_uri(perm).is_some_and(|u| u.starts_with("ms-settings:")));
        }
        assert_eq!(p.state(Permission::Contacts), PermissionState::Unavailable);
    }
}
