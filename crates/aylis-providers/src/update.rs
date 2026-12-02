//! A atualização do app por ele mesmo (`aylis::update` e o componente [`Updater`]):
//!
//! 1. [`check`] lê o manifesto que a publicação grava ao lado do executável (`update.json`:
//!    a versão, o endereço do `.exe` novo e o SHA-256 dele) e diz se a versão é mais nova que a
//!    do app;
//! 2. [`download`] baixa o `.exe` para `<app>.exe.new`, ao lado do atual, confere o SHA-256 do
//!    manifesto e, no Windows, a assinatura Authenticode: com o `.exe` atual assinado, o novo
//!    tem de estar assinado, válido e pelo mesmo publicador (o nome do certificado);
//! 3. [`apply`] troca o executável (o atual vira `<app>.exe.old`, o novo toma o lugar), solta
//!    a instância única e abre o novo com os mesmos argumentos, fechando este.
//!
//! Só HTTPS, no manifesto e no arquivo (nem `http://localhost`): o SHA-256 vem do manifesto, e
//! o manifesto só vale se chegou cifrado. Sem SHA-256 no manifesto, nada é baixado. Fora do
//! Windows o componente existe e responde que a atualização não existe na plataforma (o
//! macOS, o Linux e o celular se atualizam pelo pacote ou pela loja).

use std::path::{Path, PathBuf};

use aylis_core::messages::{t, tf};
use aylis_core::prop::PropKind;
use aylis_core::providers::HttpRequest;
use aylis_core::{Component, EventArgs, EventCtx, MethodInfo, PropValue, Ui, properties};

/// O nome do manifesto que a publicação grava ao lado do executável.
pub const MANIFEST_FILE: &str = "update.json";

/// A maior atualização aceita (512 MB).
const MAX_DOWNLOAD: u64 = 512 * 1024 * 1024;

/// O que o manifesto diz da versão publicada.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct UpdateInfo {
    /// A versão publicada (`1.2.0`, `1.2.0-beta.1`).
    pub version: String,
    /// O endereço do `.exe` (relativo ao manifesto, ou `https://` completo).
    pub url: String,
    /// O SHA-256 do `.exe`, em hexadecimal.
    pub sha256: String,
    /// O tamanho, em bytes (0: não informado).
    #[serde(default)]
    pub size: u64,
}

/// O manifesto (`update.json`) do `.exe` publicado: a versão, o nome do arquivo (relativo ao
/// manifesto) e o SHA-256. A publicação grava; o app lê com [`check`].
pub fn manifest_json(version: &str, file_name: &str, bytes: &[u8]) -> String {
    let info = UpdateInfo { version: version.to_string(), url: file_name.to_string(), sha256: sha256_hex(bytes), size: bytes.len() as u64 };
    serde_json::to_string_pretty(&serde_json::json!({ "aylis_update": 1, "version": info.version, "url": info.url, "sha256": info.sha256, "size": info.size }))
        .unwrap_or_default()
}

/// O SHA-256 em hexadecimal minúsculo.
pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// Lê o manifesto (`base` é o endereço dele, para o `url` relativo). Confere os campos: a
/// versão, o SHA-256 com 64 dígitos hexadecimais e o endereço final em `https://`.
pub fn parse_manifest(text: &str, base: &str) -> Result<UpdateInfo, String> {
    let invalid = |why: &str| tf("O manifesto da atualização é inválido: {0}", &[&why]);
    let mut info: UpdateInfo = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| invalid(&e.to_string()))?;
    info.version = info.version.trim().to_string();
    info.sha256 = info.sha256.trim().to_ascii_lowercase();
    if info.version.is_empty() || !info.version.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        return Err(invalid("version"));
    }
    if info.sha256.len() != 64 || !info.sha256.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(invalid("sha256"));
    }
    info.url = resolve(base, info.url.trim());
    require_https(&info.url)?;
    Ok(info)
}

/// O endereço `url` relativo ao do manifesto (`https://x/app/update.json` + `App.exe` →
/// `https://x/app/App.exe`); um endereço completo fica como está.
pub fn resolve(base: &str, url: &str) -> String {
    if url.contains("://") {
        return url.to_string();
    }
    if let Some(rest) = url.strip_prefix('/') {
        // A raiz do servidor do manifesto.
        let origin_end = base.find("://").map(|i| i + 3).and_then(|start| base[start..].find('/').map(|j| start + j)).unwrap_or(base.len());
        return format!("{}/{rest}", &base[..origin_end]);
    }
    let dir = base.split(['?', '#']).next().unwrap_or(base);
    let dir = &dir[..dir.rfind('/').map_or(dir.len(), |i| i + 1)];
    format!("{dir}{url}")
}

/// Só `https://` (nem o `http://localhost`): o SHA-256 só vale se o manifesto chegou cifrado.
pub fn require_https(url: &str) -> Result<(), String> {
    if url.get(..8).is_some_and(|s| s.eq_ignore_ascii_case("https://")) && url.len() > 8 {
        Ok(())
    } else {
        Err(t("A atualização só baixa por HTTPS."))
    }
}

/// `candidate` é mais nova que `current`: os números (`1.10.0` > `1.9.2`) e, com os mesmos
/// números, a final vence a pré-release (`1.2.0` > `1.2.0-beta.3`), e as pré-releases se
/// comparam por partes (`beta.10` > `beta.9`). Sem versão atual (app sem projeto), qualquer uma.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    if current.trim().is_empty() {
        return true;
    }
    compare(candidate, current) == std::cmp::Ordering::Greater
}

fn compare(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let split = |v: &str| {
        let v = v.trim().split('+').next().unwrap_or("").to_string();
        match v.split_once('-') {
            Some((core, pre)) => (core.to_string(), Some(pre.to_string())),
            None => (v, None),
        }
    };
    let ((core_a, pre_a), (core_b, pre_b)) = (split(a), split(b));
    let numbers = |c: &str| c.split('.').map(|p| p.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    let (na, nb) = (numbers(&core_a), numbers(&core_b));
    for i in 0..na.len().max(nb.len()) {
        match na.get(i).unwrap_or(&0).cmp(nb.get(i).unwrap_or(&0)) {
            Ordering::Equal => {}
            other => return other,
        }
    }
    match (pre_a, pre_b) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(pa), Some(pb)) => {
            let (pa, pb): (Vec<&str>, Vec<&str>) = (pa.split('.').collect(), pb.split('.').collect());
            for i in 0..pa.len().max(pb.len()) {
                let (x, y) = (pa.get(i), pb.get(i));
                let order = match (x, y) {
                    (None, Some(_)) => Ordering::Less,
                    (Some(_), None) => Ordering::Greater,
                    (Some(x), Some(y)) => match (x.parse::<u64>(), y.parse::<u64>()) {
                        (Ok(x), Ok(y)) => x.cmp(&y),
                        _ => x.cmp(y),
                    },
                    (None, None) => Ordering::Equal,
                };
                if order != Ordering::Equal {
                    return order;
                }
            }
            Ordering::Equal
        }
    }
}

/// A atualização existe nesta plataforma (o Windows: o app publicado é um `.exe` que se troca).
pub fn supported() -> bool {
    cfg!(windows)
}

/// Lê o manifesto em `url` (só HTTPS) sem travar a tela; `done` roda na thread do HTTP com o
/// que ele diz. Quem decide se é mais nova é [`is_newer`] (o [`Updater`] já compara).
pub fn check(url: &str, done: impl FnOnce(Result<UpdateInfo, String>) + Send + 'static) {
    if let Err(e) = require_https(url) {
        return done(Err(e));
    }
    let base = url.to_string();
    let mut request = HttpRequest::get(url);
    request.max_response_bytes = 1024 * 1024;
    crate::net::send(
        request,
        Box::new(move |response| {
            done(response.and_then(|r| {
                if !r.ok() {
                    return Err(format!("HTTP {}", r.status));
                }
                parse_manifest(&String::from_utf8_lossy(&r.body), &base)
            }))
        }),
    );
}

/// Onde o `.exe` baixado fica até o [`apply`]: `<app>.exe.new`, ao lado do atual (a mesma
/// pasta, para a troca ser só renomear).
pub fn new_path(exe: &Path) -> PathBuf {
    let mut name = exe.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    name.push(".new");
    exe.with_file_name(name)
}

/// Onde o `.exe` antigo fica depois do [`apply`] (`<app>.exe.old`; o Windows deixa renomear o
/// executável em uso, não apagar). A próxima verificação apaga.
pub fn old_path(exe: &Path) -> PathBuf {
    let mut name = exe.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    name.push(".old");
    exe.with_file_name(name)
}

/// Baixa a atualização (só HTTPS) e confere antes de gravar o `.exe.new` ao lado de `exe` (o
/// executável atual): o SHA-256 do manifesto e a assinatura ([`verify_downloaded`]). `done`
/// roda na thread do HTTP com o caminho do arquivo pronto para o [`apply`].
pub fn download(info: &UpdateInfo, exe: &Path, done: impl FnOnce(Result<PathBuf, String>) + Send + 'static) {
    if !supported() {
        return done(Err(t("A atualização automática não existe nesta plataforma.")));
    }
    if let Err(e) = require_https(&info.url) {
        return done(Err(e));
    }
    let mut request = HttpRequest::get(&info.url);
    request.max_response_bytes = MAX_DOWNLOAD;
    request.timeout_ms = 30 * 60 * 1000;
    let (expected, exe) = (info.sha256.clone(), exe.to_path_buf());
    crate::net::send(
        request,
        Box::new(move |response| {
            done(response.and_then(|r| {
                if !r.ok() {
                    return Err(format!("HTTP {}", r.status));
                }
                // O último endereço também é HTTPS (o provedor não desce de https para http,
                // mas a conferência fica aqui também).
                require_https(&r.url).or_else(|e| if r.url.is_empty() { Ok(()) } else { Err(e) })?;
                verify_downloaded(&r.body, &expected, &exe)
            }))
        }),
    );
}

/// Confere os bytes baixados e grava o `.exe.new` ao lado de `exe`: o SHA-256 tem de ser o do
/// manifesto; com `exe` assinado (Authenticode), o novo tem de estar assinado, válido e pelo
/// mesmo publicador. Uma falha apaga o `.new`.
pub fn verify_downloaded(bytes: &[u8], expected_sha256: &str, exe: &Path) -> Result<PathBuf, String> {
    if sha256_hex(bytes) != expected_sha256.trim().to_ascii_lowercase() {
        return Err(t("O arquivo baixado não confere com o SHA-256 do manifesto."));
    }
    let target = new_path(exe);
    std::fs::write(&target, bytes).map_err(|e| tf("Não foi possível trocar o executável: {0}", &[&e.to_string()]))?;
    let checked = match signature(exe) {
        // O atual não é assinado: vale o SHA-256 do manifesto (que veio por HTTPS).
        Signature::Unsigned => Ok(()),
        Signature::Invalid => Ok(()),
        Signature::Valid(publisher) => match signature(&target) {
            Signature::Valid(new) if new == publisher => Ok(()),
            Signature::Valid(new) => Err(tf("O arquivo baixado é de outro publicador ({0}).", &[&new])),
            _ => Err(t("O arquivo baixado não tem assinatura válida.")),
        },
    };
    match checked {
        Ok(()) => Ok(target),
        Err(e) => {
            let _ = std::fs::remove_file(&target);
            Err(e)
        }
    }
}

/// A troca: `exe` vira `<exe>.old` (apagando um `.old` de antes) e `downloaded` toma o lugar
/// dele. Se o segundo passo falha, o original volta.
pub fn swap(exe: &Path, downloaded: &Path) -> Result<(), String> {
    let fail = |e: std::io::Error| tf("Não foi possível trocar o executável: {0}", &[&e.to_string()]);
    if !downloaded.is_file() {
        return Err(t("Nenhuma atualização foi baixada."));
    }
    let old = old_path(exe);
    let _ = std::fs::remove_file(&old);
    std::fs::rename(exe, &old).map_err(fail)?;
    if let Err(e) = std::fs::rename(downloaded, exe) {
        let _ = std::fs::rename(&old, exe);
        return Err(fail(e));
    }
    Ok(())
}

/// Aplica a atualização baixada: troca o `.exe` ([`swap`]), solta a instância única, abre o
/// novo com os mesmos argumentos e fecha este app.
pub fn apply(ui: &mut Ui, downloaded: &Path) -> Result<(), String> {
    if !supported() {
        return Err(t("A atualização automática não existe nesta plataforma."));
    }
    let exe = std::env::current_exe().map_err(|e| tf("Não foi possível trocar o executável: {0}", &[&e.to_string()]))?;
    swap(&exe, downloaded)?;
    ui.release_single_instance();
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    if let Err(e) = std::process::Command::new(&exe).args(args).spawn() {
        return Err(tf("Não foi possível trocar o executável: {0}", &[&e.to_string()]));
    }
    ui.terminate();
    Ok(())
}

/// Apaga o `<exe>.old` de uma atualização anterior (o app novo, já aberto, não precisa mais).
pub fn remove_old(exe: &Path) {
    let _ = std::fs::remove_file(old_path(exe));
}

/// A assinatura Authenticode de um arquivo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Signature {
    /// Sem assinatura.
    Unsigned,
    /// Assinado, mas a assinatura não confere (arquivo alterado, certificado não confiável).
    Invalid,
    /// Assinado e válido: o nome do publicador (o do certificado).
    Valid(String),
}

/// A assinatura de `path` (só no Windows; nos outros, [`Signature::Unsigned`]).
pub fn signature(path: &Path) -> Signature {
    #[cfg(windows)]
    {
        authenticode::signature(path)
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Signature::Unsigned
    }
}

#[cfg(windows)]
mod authenticode {
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    use windows::Win32::Foundation::{HANDLE, HWND};
    use windows::Win32::Security::Cryptography::{CERT_NAME_SIMPLE_DISPLAY_TYPE, CertGetNameStringW};
    use windows::Win32::Security::WinTrust::{
        WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_DATA_0, WINTRUST_FILE_INFO, WTD_CACHE_ONLY_URL_RETRIEVAL, WTD_CHOICE_FILE,
        WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY, WTD_UI_NONE, WTHelperGetProvSignerFromChain, WTHelperProvDataFromStateData,
        WinVerifyTrust,
    };
    use windows::core::PCWSTR;

    use super::Signature;

    /// `TRUST_E_NOSIGNATURE`, `TRUST_E_SUBJECT_FORM_UNKNOWN` e `TRUST_E_PROVIDER_UNKNOWN`: o
    /// arquivo não tem assinatura (ou não é um formato assinável).
    const UNSIGNED: [u32; 3] = [0x800B_0100, 0x800B_0003, 0x800B_0001];

    pub(super) fn signature(path: &Path) -> Signature {
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        let mut file = WINTRUST_FILE_INFO {
            cbStruct: std::mem::size_of::<WINTRUST_FILE_INFO>() as u32,
            pcwszFilePath: PCWSTR(wide.as_ptr()),
            hFile: HANDLE::default(),
            pgKnownSubject: std::ptr::null_mut(),
        };
        let mut data = WINTRUST_DATA {
            cbStruct: std::mem::size_of::<WINTRUST_DATA>() as u32,
            dwUIChoice: WTD_UI_NONE,
            fdwRevocationChecks: WTD_REVOKE_NONE,
            dwUnionChoice: WTD_CHOICE_FILE,
            Anonymous: WINTRUST_DATA_0 { pFile: &mut file },
            dwStateAction: WTD_STATEACTION_VERIFY,
            // Sem ir à rede buscar listas de revogação (a atualização não espera por elas).
            dwProvFlags: WTD_CACHE_ONLY_URL_RETRIEVAL,
            ..Default::default()
        };
        let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        // SAFETY: `data` e `file` (com o caminho em `wide`) vivem até o fecho abaixo; sem
        // janela (`WTD_UI_NONE`), o `HWND` nulo só pede que nada seja mostrado.
        let status = unsafe { WinVerifyTrust(HWND::default(), &mut action, (&mut data as *mut WINTRUST_DATA).cast()) } as u32;
        let result = if status == 0 {
            Signature::Valid(publisher(&data).unwrap_or_default())
        } else if UNSIGNED.contains(&status) {
            Signature::Unsigned
        } else {
            Signature::Invalid
        };
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        // SAFETY: a mesma estrutura da verificação, agora para soltar o estado que ela guardou.
        unsafe { WinVerifyTrust(HWND::default(), &mut action, (&mut data as *mut WINTRUST_DATA).cast()) };
        result
    }

    /// O nome do certificado de quem assinou (o primeiro da cadeia do primeiro assinante).
    fn publisher(data: &WINTRUST_DATA) -> Option<String> {
        // SAFETY: o estado é o da verificação que acabou de passar (ainda aberto); cada ponteiro
        // é conferido antes de ser lido, e nada é guardado depois do fecho.
        unsafe {
            let provider = WTHelperProvDataFromStateData(data.hWVTStateData);
            if provider.is_null() {
                return None;
            }
            let signer = WTHelperGetProvSignerFromChain(provider, 0, false, 0);
            if signer.is_null() || (*signer).csCertChain == 0 || (*signer).pasCertChain.is_null() {
                return None;
            }
            let cert = (*(*signer).pasCertChain).pCert;
            if cert.is_null() {
                return None;
            }
            let mut name = [0u16; 512];
            let n = CertGetNameStringW(cert, CERT_NAME_SIMPLE_DISPLAY_TYPE, 0, None, Some(&mut name)) as usize;
            Some(String::from_utf16_lossy(&name[..n.saturating_sub(1)]))
        }
    }
}

/// O registro do que o manifesto oferece (o `on_update_available`).
pub const UPDATE_INFO: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "UpdateInfo",
    fields: &[("version", PropKind::String), ("url", PropKind::String), ("sha256", PropKind::String), ("size", PropKind::Int)],
};

impl aylis_core::EventValue for UpdateInfo {
    const ARG: aylis_core::EventArg = aylis_core::EventArg::Value(PropKind::Record(&UPDATE_INFO));
    fn from_args(args: &EventArgs) -> Option<Self> {
        args.text().and_then(|t| serde_json::from_str(t).ok())
    }
}

/// Atualiza o app publicado no Windows (o `.exe` que se troca), pelo manifesto que a
/// publicação grava (`update.json`, ao lado do `.exe`; suba os dois para o mesmo endereço).
///
/// - `check()`: lê o manifesto em `manifest_url`; avisa `on_update_available` (com a versão,
///   o endereço, o SHA-256 e o tamanho) ou `on_no_update`;
/// - `download()`: baixa e confere (o SHA-256 e, com o app assinado, a assinatura do mesmo
///   publicador); avisa `on_downloaded`;
/// - `apply()`: troca o `.exe` e abre o novo, fechando este.
///
/// As falhas chegam em `on_error`, com a mensagem para o usuário. Só HTTPS. Fora do Windows,
/// os métodos respondem pelo `on_error` que a plataforma não tem atualização.
#[derive(Default)]
pub struct Updater {
    /// O endereço do manifesto (`https://downloads.empresa.com/app/update.json`).
    pub manifest_url: String,
    /// A versão do app para comparar; vazia: a do projeto.
    pub current_version: String,
    /// A versão que o último `check` achou (vazia: nenhuma mais nova).
    pub available_version: String,
    /// O que o último `check` achou, para o `download`.
    available: Option<UpdateInfo>,
    /// O `.exe` baixado e conferido, para o `apply`.
    downloaded: Option<PathBuf>,
}

impl Updater {
    fn current(&self) -> String {
        if self.current_version.trim().is_empty() { aylis_core::providers::app_version() } else { self.current_version.trim().to_string() }
    }
}

impl Component for Updater {
    fn class_name(&self) -> &'static str {
        "Updater"
    }

    properties! {
        manifest_url: String => "Behavior",
        current_version: String => "Behavior",
        available_version: String => "Behavior";
        events: on_update_available: UpdateInfo, on_no_update: (), on_downloaded: String, on_error: String
    }

    fn default_event(&self) -> Option<&'static str> {
        Some("on_update_available")
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const METHODS: &[MethodInfo] = &[MethodInfo::new("check", &[], None), MethodInfo::new("download", &[], None), MethodInfo::new("apply", &[], None)];
        METHODS
    }

    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, _args: &[PropValue]) -> Result<PropValue, String> {
        let (id, poster) = (ctx.id, ctx.ui.poster());
        match method {
            "check" => {
                if !supported() {
                    ctx.fire("on_error", EventArgs::Text(t("A atualização automática não existe nesta plataforma.")));
                    return Ok(PropValue::Null);
                }
                if let Ok(exe) = std::env::current_exe() {
                    remove_old(&exe);
                }
                let current = self.current();
                check(&self.manifest_url, move |result| {
                    poster.post(move |ui| {
                        let newer = result.map(|info| is_newer(&info.version, &current).then_some(info));
                        if let Some(u) = ui.get_mut::<Updater>(id) {
                            u.available = newer.as_ref().ok().cloned().flatten();
                            u.available_version = u.available.as_ref().map(|i| i.version.clone()).unwrap_or_default();
                        }
                        match newer {
                            Ok(Some(info)) => {
                                ui.fire(id, "on_update_available", &EventArgs::Text(serde_json::to_string(&info).unwrap_or_default()));
                            }
                            Ok(None) => {
                                ui.fire(id, "on_no_update", &EventArgs::None);
                            }
                            Err(e) => {
                                ui.fire(id, "on_error", &EventArgs::Text(e));
                            }
                        }
                    });
                });
            }
            "download" => {
                let (Some(info), Ok(exe)) = (self.available.clone(), std::env::current_exe()) else {
                    ctx.fire("on_error", EventArgs::Text(t("Nenhuma atualização foi baixada.")));
                    return Ok(PropValue::Null);
                };
                let version = info.version.clone();
                download(&info, &exe, move |result| {
                    poster.post(move |ui| match result {
                        Ok(path) => {
                            if let Some(u) = ui.get_mut::<Updater>(id) {
                                u.downloaded = Some(path);
                            }
                            ui.fire(id, "on_downloaded", &EventArgs::Text(version));
                        }
                        Err(e) => {
                            ui.fire(id, "on_error", &EventArgs::Text(e));
                        }
                    });
                });
            }
            "apply" => {
                let Some(path) = self.downloaded.clone() else {
                    ctx.fire("on_error", EventArgs::Text(t("Nenhuma atualização foi baixada.")));
                    return Ok(PropValue::Null);
                };
                // A troca e o fechamento rodam fora deste método (o `terminate` precisa do `Ui`
                // inteiro, com este componente de volta nele).
                ctx.ui.poster().post(move |ui| {
                    if let Err(e) = apply(ui, &path) {
                        ui.fire(id, "on_error", &EventArgs::Text(e));
                    }
                });
            }
            _ => return Err(format!("Updater não tem o método '{method}'")),
        }
        Ok(PropValue::Null)
    }
}
