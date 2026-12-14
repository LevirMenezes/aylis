//! Os instaladores `.exe` do Windows (Publicar → Windows → instalador): NSIS e Inno Setup, com
//! as opções de `publish.windows` do projeto. O `.msi` (WiX) fica em `publish.rs`.
//!
//! Os dois instalam por usuário (sem pedir administrador), com atalho no menu Iniciar,
//! desinstalação em Aplicativos e os dados de versão no próprio instalador (sem eles o Windows
//! Defender marcava instaladores como `Program:Win32/Contebrew.A!ml`). Opcionais, do projeto:
//! iniciar com o Windows, atalho na área de trabalho, "Abrir como administrador" (só a escolha,
//! no registro, para o app ler), fechar o app aberto, abrir no fim e perguntar se apaga a pasta
//! de dados ao desinstalar.

use std::path::{Path, PathBuf};
use std::process::Command;

use aylis_project::{Project, WindowsOptions};

use crate::process::{Control, Event, LineKind, Sink, run_tool};

/// Os arquivos de `publish.windows.files` (aceita `pasta/*.dll`), copiados para `out`, ao lado
/// do executável. Devolve as cópias.
pub(super) fn copy_extra_files(project: &Project, out: &Path, sink: Sink) -> Result<Vec<PathBuf>, String> {
    let mut copied = Vec::new();
    for pattern in &project.publish.windows.files {
        let path = project.file(pattern);
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let sources: Vec<PathBuf> = match name.split_once('*') {
            Some((prefix, suffix)) => {
                let dir = path.parent().ok_or_else(|| format!("{pattern}: sem pasta"))?;
                let (prefix, suffix) = (prefix.to_lowercase(), suffix.to_lowercase());
                let mut list: Vec<PathBuf> = std::fs::read_dir(dir)
                    .map_err(|e| format!("{}: {e}", dir.display()))?
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| {
                        p.is_file()
                            && p.file_name().is_some_and(|n| {
                                let n = n.to_string_lossy().to_lowercase();
                                n.len() >= prefix.len() + suffix.len() && n.starts_with(&prefix) && n.ends_with(&suffix)
                            })
                    })
                    .collect();
                list.sort();
                list
            }
            None => vec![path],
        };
        if sources.is_empty() {
            return Err(format!("publish.windows.files: nenhum arquivo em {pattern}"));
        }
        for src in sources {
            let dst = out.join(src.file_name().ok_or_else(|| format!("{}: sem nome", src.display()))?);
            std::fs::copy(&src, &dst).map_err(|e| format!("{}: {e}", src.display()))?;
            copied.push(dst);
        }
    }
    if !copied.is_empty() {
        sink(Event::Line(format!("{} arquivo(s) ao lado do executável", copied.len()), LineKind::Tool));
    }
    Ok(copied)
}

/// O executável é de Windows ARM64: a máquina do cabeçalho PE (`IMAGE_FILE_MACHINE_ARM64`,
/// 0xAA64). Os instaladores saem para a arquitetura do que levam; o que não abre ou não é PE
/// conta como x64.
pub(super) fn is_arm64_exe(path: &Path) -> bool {
    use std::io::Read;
    // O cabeçalho fica no começo (o `e_lfanew` dos executáveis do link.exe é < 0x200).
    let mut head = Vec::with_capacity(4096);
    let Ok(file) = std::fs::File::open(path) else { return false };
    if file.take(4096).read_to_end(&mut head).is_err() {
        return false;
    }
    pe_machine(&head) == Some(0xAA64)
}

/// A máquina do cabeçalho PE (`e_lfanew` em 0x3C, `PE\0\0` e o campo `Machine` em seguida).
fn pe_machine(bytes: &[u8]) -> Option<u16> {
    if bytes.get(..2)? != b"MZ" {
        return None;
    }
    let at = u32::from_le_bytes(bytes.get(0x3C..0x40)?.try_into().ok()?) as usize;
    if bytes.get(at..at + 4)? != b"PE\0\0" {
        return None;
    }
    Some(u16::from_le_bytes(bytes.get(at + 4..at + 6)?.try_into().ok()?))
}

/// A versão com 4 partes numéricas (`0.52.7-beta` → `0.52.7.0`), como os dados de versão pedem.
pub(super) fn version4(version: &str) -> String {
    aylis_build::version4(version)
}

/// Os marcadores de pasta do projeto (`{localappdata}`...) com as variáveis de cada instalador.
fn expand(path: &str, nsis: bool) -> String {
    let pairs: [(&str, &str, &str); 4] = [
        ("{localappdata}", "$LOCALAPPDATA", "{localappdata}"),
        ("{appdata}", "$APPDATA", "{userappdata}"),
        ("{programfiles}", "$PROGRAMFILES64", "{autopf}"),
        ("{documents}", "$DOCUMENTS", "{userdocs}"),
    ];
    let mut out = path.replace('/', "\\");
    for (mark, n, i) in pairs {
        out = out.replace(mark, if nsis { n } else { i });
    }
    out
}

/// Os textos do instalador, no idioma do projeto.
struct Texts {
    /// `pt`, `es` ou `en`.
    code: &'static str,
    autostart: &'static str,
    desktop: &'static str,
    run_as_admin: &'static str,
    running: &'static str,
    /// O app continuou aberto depois do `taskkill` (aberto como administrador, por exemplo).
    still_running: &'static str,
    remove_data: &'static str,
    need_64: &'static str,
    /// O instalador do Windows ARM64 numa máquina que não é ARM64.
    need_arm64: &'static str,
    description: &'static str,
    /// O `--install` do serviço falhou (o executável registra o serviço; [`Plan::service`]).
    service_failed: &'static str,
}

fn texts(locale: &str) -> Texts {
    match locale.split(['-', '_']).next().unwrap_or("").to_ascii_lowercase().as_str() {
        "pt" => Texts {
            code: "pt",
            autostart: "Iniciar com o Windows",
            desktop: "Atalho na área de trabalho",
            run_as_admin: "Abrir como administrador",
            running: "está aberto. Clique em OK para fechar e continuar.",
            still_running: "continua aberto e não pôde ser fechado (talvez esteja rodando como administrador). Feche-o e tente de novo.",
            remove_data: "Apagar também as configurações e os dados?",
            need_64: "precisa do Windows de 64 bits.",
            need_arm64: "é para Windows ARM64 (esta máquina não é ARM).",
            description: "Instalador do",
            service_failed: "O serviço não pôde ser registrado (o nome já está em uso por outro serviço?).",
        },
        "es" => Texts {
            code: "es",
            autostart: "Iniciar con Windows",
            desktop: "Acceso directo en el escritorio",
            run_as_admin: "Abrir como administrador",
            running: "está abierto. Haga clic en Aceptar para cerrarlo y continuar.",
            still_running: "sigue abierto y no se pudo cerrar (quizás se ejecuta como administrador). Ciérrelo e inténtelo de nuevo.",
            remove_data: "¿Borrar también la configuración y los datos?",
            need_64: "necesita Windows de 64 bits.",
            need_arm64: "es para Windows ARM64 (este equipo no es ARM).",
            description: "Instalador de",
            service_failed: "No se pudo registrar el servicio (¿el nombre ya lo usa otro servicio?).",
        },
        _ => Texts {
            code: "en",
            autostart: "Start with Windows",
            desktop: "Desktop shortcut",
            run_as_admin: "Run as administrator",
            running: "is open. Click OK to close it and continue.",
            still_running: "is still open and could not be closed (it may be running as administrator). Close it and try again.",
            remove_data: "Also delete the settings and data?",
            need_64: "needs 64-bit Windows.",
            need_arm64: "is for Windows ARM64 (this computer is not ARM).",
            description: "Installer for",
            service_failed: "The service could not be registered (is the name already used by another service?).",
        },
    }
}

/// O que os dois instaladores precisam do projeto.
struct Plan<'a> {
    app: String,
    publisher: String,
    /// Os direitos (`publish.copyright`; vazio: `© <fabricante>`), como no `.exe`.
    copyright: String,
    version: String,
    version4: String,
    w: &'a WindowsOptions,
    exe: PathBuf,
    exe_name: String,
    /// O executável é de Windows ARM64 ([`is_arm64_exe`]): o instalador só aceita essa máquina.
    arm64: bool,
    extra: Vec<PathBuf>,
    icon: Option<PathBuf>,
    texts: Texts,
    /// O nome do instalador, sem a pasta (`App-1.0.0-setup.exe`).
    out_name: String,
    /// Os prefixos dos `UrlScheme` ligados (prefixo e descrição): registrados e tirados na
    /// desinstalação.
    schemes: Vec<(String, String)>,
    /// Os AppUserModelID que as notificações do app gravam: tirados na desinstalação.
    app_ids: Vec<String>,
    /// O AppUserModelID do app (`publish.windows.app_user_model_id`), gravado nos atalhos.
    aumid: Option<String>,
    /// As chaves de `publish.windows.uninstall_registry`, sem o `HKCU\` (já conferidas).
    uninstall_keys: Vec<String>,
    /// As pastas de dados (`publish.windows.data_dir`) com os marcadores do projeto.
    data_dirs: Vec<String>,
    /// O nome do serviço, num projeto de serviço (`kind: service`): o instalador pede
    /// administrador, instala para todos (Arquivos de Programas, desinstalação no HKLM), sem
    /// atalho nem opções de app, e registra o serviço pelo próprio executável (`--install`; na
    /// atualização e na desinstalação, `--uninstall` antes, que para o serviço e solta o arquivo).
    service: Option<String>,
}

impl<'a> Plan<'a> {
    fn new(project: &'a Project, exe: &Path, extra: &[PathBuf]) -> Self {
        let app = project.app_name().to_string();
        let publisher = if project.publish.publisher.is_empty() { app.clone() } else { project.publish.publisher.clone() };
        let icon = Some(project.dir().join(aylis_build::APP_ICON)).filter(|p| p.is_file());
        let copyright = if project.publish.copyright.trim().is_empty() { format!("© {publisher}") } else { project.publish.copyright.trim().to_string() };
        Plan {
            copyright,
            out_name: format!("{}-{}-setup.exe", crate::file_name(&app), project.version()),
            version: project.version().to_string(),
            version4: version4(project.version()),
            w: &project.publish.windows,
            exe_name: exe.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            exe: exe.to_path_buf(),
            arm64: is_arm64_exe(exe),
            extra: extra.to_vec(),
            icon,
            texts: texts(&project.locale),
            app_ids: super::notification_app_ids(project),
            aumid: Some(project.publish.windows.app_user_model_id.trim().to_string()).filter(|id| aylis_project::valid_app_user_model_id(id)),
            uninstall_keys: project.publish.windows.uninstall_registry.iter().filter_map(|k| aylis_project::uninstall_registry_key(k).ok()).collect(),
            data_dirs: project.publish.windows.data_dir.iter().map(|d| d.trim().to_string()).filter(|d| !d.is_empty()).collect(),
            schemes: super::windows_url_schemes(project).into_iter().map(|(s, d)| (s, if d.is_empty() { app.clone() } else { d })).collect(),
            service: Some(project.service_name()).filter(|_| project.kind == aylis_project::ProjectKind::Service),
            app,
            publisher,
        }
    }

    fn install_dir(&self, nsis: bool) -> String {
        let dir = match (self.w.install_dir.is_empty(), self.service.is_some()) {
            (false, _) => self.w.install_dir.clone(),
            // O serviço roda como sistema: fora da pasta de um usuário.
            (true, true) => format!("{{programfiles}}\\{}", self.app),
            (true, false) => format!("{{localappdata}}\\Programs\\{}", self.app),
        };
        expand(&dir, nsis)
    }

    /// A pasta do executável dentro da de instalação (`bin` ou vazia), com `\` no fim se houver.
    fn exe_sub(&self) -> String {
        let sub = self.w.exe_dir.trim_matches(['/', '\\']).replace('/', "\\");
        if sub.is_empty() { sub } else { format!("{sub}\\") }
    }

    fn offers(&self, option: &str) -> Option<bool> {
        // As opções de app (iniciar com o Windows, atalho, administrador) não valem num serviço.
        if self.service.is_some() {
            return None;
        }
        match option.to_ascii_lowercase().as_str() {
            "on" | "true" | "yes" => Some(true),
            "off" | "false" | "no" => Some(false),
            _ => None,
        }
    }
}

/// Confere as opções do Windows que vão para o registro e para os scripts dos instaladores (o
/// AppUserModelID, os protocolos e as chaves apagadas na desinstalação): a publicação para no
/// primeiro erro, com a mensagem, em vez de gerar um instalador que faz outra coisa.
pub fn check_windows_options(w: &WindowsOptions) -> Result<(), String> {
    let id = w.app_user_model_id.trim();
    if !id.is_empty() && !aylis_project::valid_app_user_model_id(id) {
        return Err(format!("AppUserModelID inválido ({id}): só letras, números, '.', '-' e '_', até 128"));
    }
    for scheme in &w.url_schemes {
        aylis_core::platform::check_scheme(scheme).map_err(|e| format!("protocolo {scheme}: {e}"))?;
    }
    for key in &w.uninstall_registry {
        aylis_project::uninstall_registry_key(key)?;
    }
    for dir in &w.data_dir {
        let dir = dir.trim();
        // A desinstalação apaga a pasta inteira: nada de subir (`..`), de aspas que quebrem o
        // script, nem de uma pasta raiz (`{localappdata}` sozinho apagaria os dados de todos os
        // programas).
        let parts = dir.replace('/', "\\").split('\\').filter(|p| !p.trim().is_empty()).count();
        if dir.contains("..") || dir.contains(['"', '\'', '$', '%', '`']) || parts < 2 {
            return Err(format!("pasta de dados {dir}: use uma pasta do app ({{localappdata}}\\App), sem '..' nem aspas"));
        }
    }
    Ok(())
}

/// A função do NSIS que grava o AppUserModelID num atalho já criado (`Push atalho`, `Push id`,
/// `Call AylisSetAppUserModelId`): o `IShellLinkW` carregado pelo `IPersistFile`, a
/// propriedade `System.AppUserModel.ID` pelo `IPropertyStore`, tudo pelo plugin `System` que
/// vem com o NSIS. O `CreateShortcut` do NSIS não tem a opção.
const NSIS_SET_AUMID: &str = r#"Function AylisSetAppUserModelId
  Exch $1
  Exch
  Exch $0
  Push $2
  Push $3
  Push $4
  Push $5
  Push $6
  Push $7
  Push $8
  System::Call 'ole32::CoCreateInstance(g "{00021401-0000-0000-C000-000000000046}", p 0, i 1, g "{000214F9-0000-0000-C000-000000000046}", *p .r2) i .r3'
  ${If} $3 = 0
    System::Call '$2->0(g "{0000010b-0000-0000-C000-000000000046}", *p .r4) i .r3'
    ${If} $3 = 0
      System::Call '$4->5(w r0, i 2) i .r3'
      ${If} $3 = 0
        System::Call '$2->0(g "{886D8EEB-8CF2-4446-8D02-CDBA1DBDCF99}", *p .r5) i .r3'
        ${If} $3 = 0
          System::Call '*(&g16 "{9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3}", &i4 5) p .r6'
          System::Call '*(&w${NSIS_MAX_STRLEN} r1) p .r7'
          System::Call '*(&i2 31, &i6 0, p r7, p 0) p .r8'
          System::Call '$5->6(p r6, p r8) i .r3'
          System::Call '$5->7() i .r3'
          System::Call '$5->2()'
          System::Free $8
          System::Free $7
          System::Free $6
          System::Call '$4->6(p 0, i 1) i .r3'
        ${EndIf}
      ${EndIf}
      System::Call '$4->2()'
    ${EndIf}
    System::Call '$2->2()'
  ${EndIf}
  Pop $8
  Pop $7
  Pop $6
  Pop $5
  Pop $4
  Pop $3
  Pop $2
  Pop $0
  Pop $1
FunctionEnd"#;

/// O AppUserModelID do projeto e o CLSID do ativador das notificações dele (o mesmo que o app
/// registra em execução, [`aylis_core::platform::toast_activator_clsid`]).
fn activator(p: &Plan) -> Option<(String, String)> {
    let id = p.aumid.clone()?;
    let clsid = aylis_core::platform::clsid_text(aylis_core::platform::toast_activator_clsid(&id));
    Some((id, clsid))
}

/// As contas de contêiner de app (ALL APPLICATION PACKAGES e ALL RESTRICTED APPLICATION
/// PACKAGES) que precisam ler a pasta do runtime de versão fixa do WebView2: no Windows 10, da
/// versão 120 em diante, o renderizador roda num AppContainer, e sem esta permissão a página não
/// abre num app Win32 não empacotado (a documentação da Microsoft, "Distribute your app and the
/// WebView2 Runtime" → "The Fixed Version runtime distribution mode", passo 6; o Windows 11 e os
/// apps empacotados, como o MSIX, não precisam).
pub const WEBVIEW2_FIXED_GRANTS: [&str; 2] = ["*S-1-15-2-2:(OI)(CI)(RX)", "*S-1-15-2-1:(OI)(CI)(RX)"];

/// O nome da pasta do runtime de versão fixa do WebView2 entre os arquivos do instalador, se
/// ela vai (uma pasta [`aylis_project::WEBVIEW2_FIXED_DIR`] em `extra`).
pub(super) fn webview2_fixed_dir(extra: &[PathBuf]) -> Option<String> {
    extra
        .iter()
        .filter(|p| p.is_dir())
        .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .find(|n| n.eq_ignore_ascii_case(aylis_project::WEBVIEW2_FIXED_DIR))
}

/// Texto entre aspas no NSIS (`$\"` para as aspas). O `$` fica: os caminhos usam as variáveis
/// do NSIS (`$SMPROGRAMS`), e os textos fixos não têm cifrão.
fn nsis_str(text: &str) -> String {
    format!("\"{}\"", text.replace('"', "$\\\""))
}

/// Gera e compila o instalador do NSIS em `out`.
pub(super) fn nsis(project: &Project, exe: &Path, extra: &[PathBuf], out: &Path, control: &Control, sink: Sink) -> Result<PathBuf, String> {
    let makensis = makensis().ok_or("NSIS não encontrado (instale de nsis.sourceforge.io ou defina NSIS_HOME)")?;
    check_windows_options(&project.publish.windows)?;
    sink(Event::Step("Montando o instalador (NSIS)…".into()));
    let p = Plan::new(project, exe, extra);
    let target = out.join(&p.out_name);
    let script = nsis_script(&p, &target);
    let path = out.join("instalador.nsi");
    // UTF-8 com BOM: o NSIS lê assim os acentos dos textos.
    std::fs::write(&path, format!("\u{feff}{script}")).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&target);
    run_tool(Command::new(&makensis).arg("/V2").arg(&path), control, sink, LineKind::Tool)?;
    let _ = std::fs::remove_file(&path);
    if !target.is_file() {
        return Err("o NSIS terminou sem gerar o instalador".into());
    }
    sink(Event::Line(format!("{} ({})", target.display(), super::size(&target)), LineKind::Tool));
    Ok(target)
}

fn nsis_script(p: &Plan, target: &Path) -> String {
    let t = &p.texts;
    let app = &p.app;
    let (lang, lang_id) = match t.code {
        "pt" => ("PortugueseBR", "LANG_PORTUGUESEBR"),
        "es" => ("Spanish", "LANG_SPANISH"),
        _ => ("English", "LANG_ENGLISH"),
    };
    let exe_dir = format!("$INSTDIR\\{}", p.exe_sub());
    let exe_dir = exe_dir.trim_end_matches('\\').to_string();
    let exe_target = format!("{exe_dir}\\{}", p.exe_name);
    let uninst = format!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{app}");
    let run_key = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    let autostart = p.offers(&p.w.autostart);
    let desktop = p.offers(&p.w.desktop_shortcut);
    let admin = p.offers(&p.w.run_as_admin);
    let choices = autostart.is_some() || desktop.is_some() || admin.is_some();
    // O serviço instala para todos: o registro da instalação no HKLM.
    let service = p.service.is_some();
    let root = if service { "HKLM" } else { "HKCU" };
    let mut s = String::new();
    let mut line = |text: &str| {
        s.push_str(text);
        s.push('\n');
    };
    line("; Gerado pelo Aylis (Publicar → Windows → instalador NSIS). Não edite: refeito a cada publicação.");
    line("Unicode True");
    line("!include \"MUI2.nsh\"");
    line("!include \"LogicLib.nsh\"");
    line("!include \"Sections.nsh\"");
    line("!include \"x64.nsh\"");
    line("!include \"FileFunc.nsh\"");
    line(&format!("Name {}", nsis_str(app)));
    line(&format!("OutFile {}", nsis_str(&target.display().to_string())));
    line(&format!("InstallDir \"{}\"", p.install_dir(true)));
    line(&format!("InstallDirRegKey {root} {} \"InstallDir\"", nsis_str(&format!("Software\\{app}"))));
    line(if service { "RequestExecutionLevel admin" } else { "RequestExecutionLevel user" });
    line("SetCompressor /SOLID lzma");
    if let Some(icon) = &p.icon {
        line(&format!("!define MUI_ICON {}", nsis_str(&icon.display().to_string())));
        line(&format!("!define MUI_UNICON {}", nsis_str(&icon.display().to_string())));
    }
    line("!define MUI_ABORTWARNING");
    line("!insertmacro MUI_PAGE_DIRECTORY");
    if choices {
        line("!insertmacro MUI_PAGE_COMPONENTS");
    }
    line("!insertmacro MUI_PAGE_INSTFILES");
    line("!insertmacro MUI_UNPAGE_CONFIRM");
    line("!insertmacro MUI_UNPAGE_INSTFILES");
    line(&format!("!insertmacro MUI_LANGUAGE \"{lang}\""));
    // Os dados de versão (Propriedades → Detalhes do instalador).
    line(&format!("VIProductVersion \"{}\"", p.version4));
    line(&format!("VIFileVersion \"{}\"", p.version4));
    for (key, value) in [
        ("ProductName", app.clone()),
        ("CompanyName", p.publisher.clone()),
        ("FileDescription", format!("{} {app}", t.description)),
        ("FileVersion", p.version.clone()),
        ("ProductVersion", p.version.clone()),
        ("LegalCopyright", p.copyright.clone()),
        ("OriginalFilename", p.out_name.clone()),
    ] {
        line(&format!("VIAddVersionKey /LANG=${{{lang_id}}} \"{key}\" {}", nsis_str(&value)));
    }
    if p.w.close_running {
        // O app aberto segura o executável: pergunta e fecha (pelo processo, que é o que
        // segura o arquivo).
        line("!macro AYLIS_CLOSE_APP UN");
        line("Function ${UN}AylisCloseApp");
        line(&format!(
            "  nsExec::ExecToStack '\"$SYSDIR\\cmd.exe\" /c tasklist /FI \"IMAGENAME eq {0}\" /NH | \"$SYSDIR\\findstr.exe\" /I /C:\"{0}\"'",
            p.exe_name
        ));
        line("  Pop $0");
        line("  Pop $1");
        line("  ${If} $0 == 0");
        line(&format!("    MessageBox MB_OKCANCEL|MB_ICONEXCLAMATION {} IDOK +2", nsis_str(&format!("{app} {}", t.running))));
        line("    Abort");
        line(&format!("    nsExec::Exec 'taskkill /F /IM \"{}\" /T'", p.exe_name));
        line("    Pop $0");
        line("    Sleep 800");
        // Continua aberto (o Windows nega encerrar um app de administrador a quem não é): avisa
        // e para, em vez de seguir e falhar ao gravar o executável.
        line(&format!(
            "    nsExec::ExecToStack '\"$SYSDIR\\cmd.exe\" /c tasklist /FI \"IMAGENAME eq {0}\" /NH | \"$SYSDIR\\findstr.exe\" /I /C:\"{0}\"'",
            p.exe_name
        ));
        line("    Pop $0");
        line("    Pop $1");
        line("    ${If} $0 == 0");
        line(&format!("      MessageBox MB_OK|MB_ICONSTOP {}", nsis_str(&format!("{app} {}", t.still_running))));
        line("      Abort");
        line("    ${EndIf}");
        line("  ${EndIf}");
        line("FunctionEnd");
        line("!macroend");
        line("!insertmacro AYLIS_CLOSE_APP \"\"");
        line("!insertmacro AYLIS_CLOSE_APP \"un.\"");
    }
    if p.aumid.is_some() {
        line(NSIS_SET_AUMID);
    }
    line("Function .onInit");
    // O de ARM64 só numa máquina ARM64 (o `x64.nsh` do NSIS 3.04+); o de x64 em qualquer Windows de
    // 64 bits (o ARM64 roda o x64 emulado).
    if p.arm64 {
        line("  ${IfNot} ${IsNativeARM64}");
        line(&format!("    MessageBox MB_OK|MB_ICONSTOP {}", nsis_str(&format!("{app} {}", t.need_arm64))));
    } else {
        line("  ${IfNot} ${RunningX64}");
        line(&format!("    MessageBox MB_OK|MB_ICONSTOP {}", nsis_str(&format!("{app} {}", t.need_64))));
    }
    line("    Abort");
    line("  ${EndIf}");
    if p.w.close_running {
        line("  Call AylisCloseApp");
    }
    if choices {
        line("  Call AylisKeepChoices");
    }
    line("FunctionEnd");
    line(&format!("Section {} SecMain", nsis_str(app)));
    line("  SectionIn RO");
    if service {
        // A atualização: o serviço da versão anterior para e sai (solta o executável).
        line(&format!("  ${{If}} ${{FileExists}} \"{exe_target}\""));
        line(&format!("    nsExec::ExecToLog '\"{exe_target}\" --uninstall'"));
        line("    Pop $0");
        line("  ${EndIf}");
    }
    line(&format!("  SetOutPath \"{exe_dir}\""));
    line(&format!("  File {}", nsis_str(&p.exe.display().to_string())));
    for f in &p.extra {
        // Uma pasta (o runtime de versão fixa do WebView2) vai inteira, com o nome dela.
        let recursive = if f.is_dir() { "/r " } else { "" };
        line(&format!("  File {recursive}{}", nsis_str(&f.display().to_string())));
    }
    // O WebView2 de versão fixa no Windows 10: a leitura para as contas de contêiner de app.
    if let Some(name) = webview2_fixed_dir(&p.extra) {
        for grant in WEBVIEW2_FIXED_GRANTS {
            line(&format!("  nsExec::Exec '\"$SYSDIR\\icacls.exe\" \"{exe_dir}\\{name}\" /grant {grant}'"));
            line("  Pop $0");
        }
    }
    line("  SetOutPath \"$INSTDIR\"");
    line("  WriteUninstaller \"$INSTDIR\\uninstall.exe\"");
    if !service {
        line(&format!("  CreateDirectory {}", nsis_str(&format!("$SMPROGRAMS\\{app}"))));
        line(&format!("  CreateShortcut {} \"{exe_target}\"", nsis_str(&format!("$SMPROGRAMS\\{app}\\{app}.lnk"))));
    }
    if let Some(id) = p.aumid.as_ref().filter(|_| !service) {
        line(&format!("  Push {}", nsis_str(&format!("$SMPROGRAMS\\{app}\\{app}.lnk"))));
        line(&format!("  Push \"{id}\""));
        line("  Call AylisSetAppUserModelId");
    }
    line(&format!("  WriteRegStr {root} {} \"InstallDir\" \"$INSTDIR\"", nsis_str(&format!("Software\\{app}"))));
    for (name, value) in [("DisplayName", nsis_str(app)), ("DisplayVersion", nsis_str(&p.version)), ("Publisher", nsis_str(&p.publisher)), ("DisplayIcon", format!("\"{exe_target}\""))] {
        line(&format!("  WriteRegStr {root} {} \"{name}\" {value}", nsis_str(&uninst)));
    }
    line(&format!("  WriteRegStr {root} {} \"UninstallString\" '\"$INSTDIR\\uninstall.exe\"'", nsis_str(&uninst)));
    line(&format!("  WriteRegDWORD {root} {} \"NoModify\" 1", nsis_str(&uninst)));
    line(&format!("  WriteRegDWORD {root} {} \"NoRepair\" 1", nsis_str(&uninst)));
    if service {
        // O executável registra (e, com início automático, inicia) o serviço.
        line(&format!("  nsExec::ExecToLog '\"{exe_target}\" --install'"));
        line("  Pop $0");
        line("  ${If} $0 != 0");
        line(&format!("    MessageBox MB_OK|MB_ICONSTOP {}", nsis_str(t.service_failed)));
        line("    Abort");
        line("  ${EndIf}");
    }
    for (scheme, description) in p.schemes.iter().filter(|_| !service) {
        let key = format!("Software\\Classes\\{scheme}");
        line(&format!("  WriteRegStr HKCU {} \"\" {}", nsis_str(&key), nsis_str(&format!("URL:{description}"))));
        line(&format!("  WriteRegStr HKCU {} \"URL Protocol\" \"\"", nsis_str(&key)));
        line(&format!("  WriteRegStr HKCU {} \"\" '\"{exe_target}\",0'", nsis_str(&format!("{key}\\DefaultIcon"))));
        line(&format!("  WriteRegStr HKCU {} \"\" '\"{exe_target}\" \"%1\"'", nsis_str(&format!("{key}\\shell\\open\\command"))));
    }
    // O ativador das notificações (o toque com o app fechado, os botões que não abrem o app): o
    // `CustomActivator` do AppUserModelID e o `LocalServer32` do CLSID apontando para o exe.
    if let Some((id, clsid)) = activator(p).filter(|_| !service) {
        let key = format!("Software\\Classes\\AppUserModelId\\{id}");
        line(&format!("  WriteRegStr HKCU {} \"DisplayName\" {}", nsis_str(&key), nsis_str(app)));
        line(&format!("  WriteRegStr HKCU {} \"CustomActivator\" \"{clsid}\"", nsis_str(&key)));
        line(&format!(
            "  WriteRegStr HKCU {} \"\" '\"{exe_target}\" {}'",
            nsis_str(&format!("Software\\Classes\\CLSID\\{clsid}\\LocalServer32")),
            aylis_core::platform::TOAST_ACTIVATED_ARG
        ));
    }
    line("SectionEnd");
    if let Some(on) = autostart {
        let args = if p.w.autostart_args.is_empty() { String::new() } else { format!(" {}", p.w.autostart_args) };
        line(&format!("Section {}{} SecAutostart", if on { "" } else { "/o " }, nsis_str(t.autostart)));
        line(&format!("  WriteRegStr HKCU \"{run_key}\" {} '\"{exe_target}\"{args}'", nsis_str(app)));
        line("SectionEnd");
        // Desmarcado: tira a entrada de uma instalação anterior.
        line("Section \"-AylisAutostartOff\"");
        line("  ${IfNot} ${SectionIsSelected} ${SecAutostart}");
        line(&format!("    DeleteRegValue HKCU \"{run_key}\" {}", nsis_str(app)));
        line("  ${EndIf}");
        line("SectionEnd");
    }
    if let Some(on) = desktop {
        line(&format!("Section {}{} SecDesktop", if on { "" } else { "/o " }, nsis_str(t.desktop)));
        line(&format!("  CreateShortcut {} \"{exe_target}\"", nsis_str(&format!("$DESKTOP\\{app}.lnk"))));
        if let Some(id) = &p.aumid {
            line(&format!("  Push {}", nsis_str(&format!("$DESKTOP\\{app}.lnk"))));
            line(&format!("  Push \"{id}\""));
            line("  Call AylisSetAppUserModelId");
        }
        line("SectionEnd");
    }
    if let Some(on) = admin {
        // Só a escolha, para o app ler: o instalador segue sem pedir administrador.
        let key = nsis_str(&format!("Software\\{app}"));
        line(&format!("Section {}{} SecRunAsAdmin", if on { "" } else { "/o " }, nsis_str(t.run_as_admin)));
        line(&format!("  WriteRegDWORD HKCU {key} \"RunAsAdmin\" 1"));
        line("SectionEnd");
        line("Section \"-AylisRunAsAdminOff\"");
        line("  ${IfNot} ${SectionIsSelected} ${SecRunAsAdmin}");
        line(&format!("    WriteRegDWORD HKCU {key} \"RunAsAdmin\" 0"));
        line("  ${EndIf}");
        line("SectionEnd");
    }
    if choices {
        // Atualização (já instalado): as opções vêm marcadas como o usuário deixou, não no
        // padrão de novo (quem desligou o iniciar com o Windows não o vê religado). Depois
        // das seções, que definem os ${Sec...}.
        line("Function AylisKeepChoices");
        line(&format!("  ReadRegStr $0 HKCU {} \"InstallDir\"", nsis_str(&format!("Software\\{app}"))));
        line("  ${If} $0 != \"\"");
        if autostart.is_some() {
            line(&format!("    ReadRegStr $1 HKCU \"{run_key}\" {}", nsis_str(app)));
            line("    ${If} $1 == \"\"");
            line("      !insertmacro UnselectSection ${SecAutostart}");
            line("    ${Else}");
            line("      !insertmacro SelectSection ${SecAutostart}");
            line("    ${EndIf}");
        }
        if desktop.is_some() {
            line(&format!("    ${{If}} ${{FileExists}} {}", nsis_str(&format!("$DESKTOP\\{app}.lnk"))));
            line("      !insertmacro SelectSection ${SecDesktop}");
            line("    ${Else}");
            line("      !insertmacro UnselectSection ${SecDesktop}");
            line("    ${EndIf}");
        }
        if admin.is_some() {
            // Sem o valor (instalado por uma versão sem a opção): fica o padrão do projeto.
            line("    ClearErrors");
            line(&format!("    ReadRegDWORD $1 HKCU {} \"RunAsAdmin\"", nsis_str(&format!("Software\\{app}"))));
            line("    ${IfNot} ${Errors}");
            line("      ${If} $1 == 1");
            line("        !insertmacro SelectSection ${SecRunAsAdmin}");
            line("      ${Else}");
            line("        !insertmacro UnselectSection ${SecRunAsAdmin}");
            line("      ${EndIf}");
            line("    ${EndIf}");
        }
        line("  ${EndIf}");
        line("FunctionEnd");
    }
    // Abre o app no fim: o `run_after_install` sempre; a atualização pelo `Updater` (em
    // silêncio, com `/RELAUNCH`), também sem ele.
    line("Function .onInstSuccess");
    if service {
        // O serviço não abre como app: o sistema o inicia.
    } else if p.w.run_after_install {
        line(&format!("  Exec '\"{exe_target}\"'"));
    } else {
        line("  ${GetParameters} $R0");
        line("  ClearErrors");
        line("  ${GetOptions} $R0 \"/RELAUNCH\" $R1");
        line("  ${IfNot} ${Errors}");
        line(&format!("    Exec '\"{exe_target}\"'"));
        line("  ${EndIf}");
    }
    line("FunctionEnd");
    if p.w.close_running {
        line("Function un.onInit");
        line("  Call un.AylisCloseApp");
        line("FunctionEnd");
    }
    line("Section \"Uninstall\"");
    if service {
        // Para e tira o serviço antes de apagar o executável.
        line(&format!("  nsExec::ExecToLog '\"{exe_target}\" --uninstall'"));
        line("  Pop $0");
    }
    line(&format!("  Delete \"{exe_target}\""));
    for f in &p.extra {
        if let Some(name) = f.file_name() {
            let remove = if f.is_dir() { "RMDir /r" } else { "Delete" };
            line(&format!("  {remove} \"{exe_dir}\\{}\"", name.to_string_lossy()));
        }
    }
    line(&format!("  RMDir \"{exe_dir}\""));
    line("  Delete \"$INSTDIR\\uninstall.exe\"");
    line("  RMDir \"$INSTDIR\"");
    line(&format!("  Delete {}", nsis_str(&format!("$SMPROGRAMS\\{app}\\{app}.lnk"))));
    line(&format!("  RMDir {}", nsis_str(&format!("$SMPROGRAMS\\{app}"))));
    line(&format!("  Delete {}", nsis_str(&format!("$DESKTOP\\{app}.lnk"))));
    line(&format!("  DeleteRegValue HKCU \"{run_key}\" {}", nsis_str(app)));
    line(&format!("  DeleteRegKey {root} {}", nsis_str(&uninst)));
    line(&format!("  DeleteRegKey {root} {}", nsis_str(&format!("Software\\{app}"))));
    for (scheme, _) in &p.schemes {
        line(&format!("  DeleteRegKey HKCU {}", nsis_str(&format!("Software\\Classes\\{scheme}"))));
    }
    for id in &p.app_ids {
        line(&format!("  DeleteRegKey HKCU {}", nsis_str(&format!("Software\\Classes\\AppUserModelId\\{id}"))));
    }
    if let Some((id, clsid)) = activator(p) {
        if !p.app_ids.contains(&id) {
            line(&format!("  DeleteRegKey HKCU {}", nsis_str(&format!("Software\\Classes\\AppUserModelId\\{id}"))));
        }
        line(&format!("  DeleteRegKey HKCU {}", nsis_str(&format!("Software\\Classes\\CLSID\\{clsid}"))));
    }
    for key in &p.uninstall_keys {
        line(&format!("  DeleteRegKey HKCU {}", nsis_str(key)));
    }
    if !p.data_dirs.is_empty() {
        // Uma pergunta para todas as pastas.
        line(&format!("  MessageBox MB_YESNO|MB_ICONQUESTION {} IDNO aylis_keep_data", nsis_str(t.remove_data)));
        for dir in &p.data_dirs {
            line(&format!("    RMDir /r \"{}\"", expand(dir, true)));
        }
        line("  aylis_keep_data:");
    }
    line("SectionEnd");
    s
}

/// Texto entre aspas no Inno (as aspas dobradas).
fn inno_str(text: &str) -> String {
    format!("\"{}\"", text.replace('"', "\"\""))
}

/// Gera e compila o instalador do Inno Setup em `out`.
pub(super) fn inno(project: &Project, exe: &Path, extra: &[PathBuf], out: &Path, control: &Control, sink: Sink) -> Result<PathBuf, String> {
    let iscc = iscc().ok_or("Inno Setup não encontrado (instale de jrsoftware.org/isinfo.php; o ISCC.exe vem junto)")?;
    check_windows_options(&project.publish.windows)?;
    sink(Event::Step("Montando o instalador (Inno Setup)…".into()));
    let p = Plan::new(project, exe, extra);
    let target = out.join(&p.out_name);
    let script = inno_script(&p, out, &super::stable_guid(&project.identifier()));
    let path = out.join("instalador.iss");
    // UTF-8 com BOM: o Inno lê assim os acentos dos textos.
    std::fs::write(&path, format!("\u{feff}{script}")).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&target);
    run_tool(Command::new(&iscc).arg("/Qp").arg(&path), control, sink, LineKind::Tool)?;
    let _ = std::fs::remove_file(&path);
    if !target.is_file() {
        return Err("o Inno Setup terminou sem gerar o instalador".into());
    }
    sink(Event::Line(format!("{} ({})", target.display(), super::size(&target)), LineKind::Tool));
    Ok(target)
}

fn inno_script(p: &Plan, out: &Path, guid: &str) -> String {
    let t = &p.texts;
    let app = &p.app;
    let messages = match t.code {
        "pt" => "compiler:Languages\\BrazilianPortuguese.isl",
        "es" => "compiler:Languages\\Spanish.isl",
        _ => "compiler:Default.isl",
    };
    let exe_rel = format!("{{app}}\\{}{}", p.exe_sub(), p.exe_name);
    let exe_dir = format!("{{app}}\\{}", p.exe_sub()).trim_end_matches('\\').to_string();
    let autostart = p.offers(&p.w.autostart);
    let desktop = p.offers(&p.w.desktop_shortcut);
    let admin = p.offers(&p.w.run_as_admin);
    let choices = autostart.is_some() || desktop.is_some() || admin.is_some();
    let base = p.out_name.trim_end_matches(".exe");
    let service = p.service.is_some();
    let mut s = String::new();
    let mut line = |text: &str| {
        s.push_str(text);
        s.push('\n');
    };
    line("; Gerado pelo Aylis (Publicar → Windows → instalador Inno Setup). Não edite: refeito a cada publicação.");
    line("[Setup]");
    // O AppId fica igual em todas as versões: a nova substitui a anterior.
    line(&format!("AppId={{{{{guid}}}"));
    line(&format!("AppName={app}"));
    line(&format!("AppVersion={}", p.version));
    line(&format!("AppPublisher={}", p.publisher));
    line(&format!("VersionInfoVersion={}", p.version4));
    line(&format!("VersionInfoProductName={app}"));
    line(&format!("VersionInfoCompany={}", p.publisher));
    line(&format!("VersionInfoDescription={} {app}", t.description));
    line(&format!("VersionInfoCopyright={}", p.copyright));
    line(&format!("DefaultDirName={}", p.install_dir(false)));
    line(&format!("DefaultGroupName={app}"));
    line("DisableProgramGroupPage=yes");
    // O serviço instala para todos (o registro do serviço pede administrador).
    line(if service { "PrivilegesRequired=admin" } else { "PrivilegesRequired=lowest" });
    // O de ARM64 só numa máquina ARM64; o de x64 também nela (emulado).
    let arch = if p.arm64 { "arm64" } else { "x64compatible" };
    line(&format!("ArchitecturesAllowed={arch}"));
    line(&format!("ArchitecturesInstallIn64BitMode={arch}"));
    line(&format!("OutputDir={}", out.display()));
    line(&format!("OutputBaseFilename={base}"));
    if let Some(icon) = &p.icon {
        line(&format!("SetupIconFile={}", icon.display()));
    }
    line(&format!("UninstallDisplayIcon={exe_rel}"));
    line(&format!("UninstallDisplayName={app}"));
    line("Compression=lzma2");
    line("SolidCompression=yes");
    line("WizardStyle=modern");
    // Com o app aberto, o Gerenciador de Reinicialização do Windows mostra e fecha.
    line(&format!("CloseApplications={}", if p.w.close_running { "yes" } else { "no" }));
    line("");
    line("[Languages]");
    line(&format!("Name: \"main\"; MessagesFile: \"{messages}\""));
    if choices {
        line("");
        line("[Tasks]");
        if let Some(on) = autostart {
            line(&format!("Name: \"autostart\"; Description: {}{}", inno_str(t.autostart), if on { "" } else { "; Flags: unchecked" }));
        }
        if let Some(on) = desktop {
            line(&format!("Name: \"desktopicon\"; Description: {}{}", inno_str(t.desktop), if on { "" } else { "; Flags: unchecked" }));
        }
        if let Some(on) = admin {
            line(&format!("Name: \"runasadmin\"; Description: {}{}", inno_str(t.run_as_admin), if on { "" } else { "; Flags: unchecked" }));
        }
    }
    line("");
    line("[Files]");
    line(&format!("Source: {}; DestDir: \"{exe_dir}\"; Flags: ignoreversion", inno_str(&p.exe.display().to_string())));
    for f in &p.extra {
        match f.file_name().filter(|_| f.is_dir()) {
            // Uma pasta (o runtime de versão fixa do WebView2) vai inteira, com o nome dela.
            Some(name) => line(&format!(
                "Source: {}; DestDir: \"{exe_dir}\\{}\"; Flags: ignoreversion recursesubdirs createallsubdirs",
                inno_str(&f.join("*").display().to_string()),
                name.to_string_lossy()
            )),
            None => line(&format!("Source: {}; DestDir: \"{exe_dir}\"; Flags: ignoreversion", inno_str(&f.display().to_string()))),
        }
    }
    if service {
        // O executável para e tira o serviço antes de a desinstalação apagar os arquivos.
        line("");
        line("[UninstallRun]");
        line(&format!("Filename: \"{exe_rel}\"; Parameters: \"--uninstall\"; Flags: runhidden waituntilterminated; RunOnceId: \"AylisService\""));
        line("");
        line("[Code]");
        line("function AylisService(const Args: String): Integer;");
        line("begin");
        line(&format!("  if not Exec(ExpandConstant('{exe_rel}'), Args, '', SW_HIDE, ewWaitUntilTerminated, Result) then"));
        line("    Result := -1;");
        line("end;");
        line("");
        // A atualização: o serviço da versão anterior para e sai (solta o executável).
        line("function PrepareToInstall(var NeedsRestart: Boolean): String;");
        line("begin");
        line("  Result := '';");
        line(&format!("  if FileExists(ExpandConstant('{exe_rel}')) then"));
        line("    AylisService('--uninstall');");
        line("end;");
        line("");
        // O executável registra (e, com início automático, inicia) o serviço.
        line("procedure CurStepChanged(CurStep: TSetupStep);");
        line("begin");
        line("  if (CurStep = ssPostInstall) and (AylisService('--install') <> 0) then");
        line(&format!("    MsgBox('{}', mbError, MB_OK);", t.service_failed.replace('\'', "''")));
        line("end;");
        if !p.data_dirs.is_empty() {
            line("");
            line("procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);");
            line("begin");
            line("  if CurUninstallStep = usPostUninstall then");
            line(&format!("    if MsgBox('{}', mbConfirmation, MB_YESNO) = IDYES then", t.remove_data.replace('\'', "''")));
            line("    begin");
            for dir in &p.data_dirs {
                line(&format!("      DelTree(ExpandConstant('{}'), True, True, True);", expand(dir, false).replace('\'', "''")));
            }
            line("    end;");
            line("end;");
        }
        return s;
    }
    line("");
    line("[Icons]");
    // O AppUserModelID no atalho (o mesmo que o app põe no processo).
    let aumid = p.aumid.as_ref().map(|id| format!("; AppUserModelID: \"{id}\"")).unwrap_or_default();
    line(&format!("Name: \"{{autoprograms}}\\{app}\"; Filename: \"{exe_rel}\"{aumid}"));
    if desktop.is_some() {
        line(&format!("Name: \"{{autodesktop}}\\{app}\"; Filename: \"{exe_rel}\"; Tasks: desktopicon{aumid}"));
    }
    if autostart.is_some() || admin.is_some() || !p.schemes.is_empty() || !p.app_ids.is_empty() || !p.uninstall_keys.is_empty() || p.aumid.is_some() {
        line("");
        line("[Registry]");
    }
    if admin.is_some() {
        // Só a escolha, para o app ler (o Inno lembra a tarefa ao atualizar).
        let key = format!("Software\\{app}");
        line(&format!("Root: HKCU; Subkey: \"{key}\"; ValueType: dword; ValueName: \"RunAsAdmin\"; ValueData: 1; Tasks: runasadmin; Flags: uninsdeletevalue"));
        line(&format!("Root: HKCU; Subkey: \"{key}\"; ValueType: dword; ValueName: \"RunAsAdmin\"; ValueData: 0; Tasks: not runasadmin; Flags: uninsdeletevalue"));
    }
    for (scheme, description) in &p.schemes {
        let key = format!("Software\\Classes\\{scheme}");
        line(&format!("Root: HKCU; Subkey: \"{key}\"; ValueType: string; ValueName: \"\"; ValueData: {}; Flags: uninsdeletekey", inno_str(&format!("URL:{description}"))));
        line(&format!("Root: HKCU; Subkey: \"{key}\"; ValueType: string; ValueName: \"URL Protocol\"; ValueData: \"\""));
        line(&format!("Root: HKCU; Subkey: \"{key}\\DefaultIcon\"; ValueType: string; ValueName: \"\"; ValueData: \"\"\"{exe_rel}\"\",0\""));
        line(&format!("Root: HKCU; Subkey: \"{key}\\shell\\open\\command\"; ValueType: string; ValueName: \"\"; ValueData: \"\"\"{exe_rel}\"\" \"\"%1\"\"\""));
    }
    let activator = activator(p);
    for id in &p.app_ids {
        if activator.as_ref().is_some_and(|(a, _)| a == id) {
            continue;
        }
        // Não cria a chave (quem grava é o app, na primeira notificação): só tira na desinstalação.
        line(&format!("Root: HKCU; Subkey: \"Software\\Classes\\AppUserModelId\\{id}\"; Flags: uninsdeletekey dontcreatekey"));
    }
    // O ativador das notificações (as chaves `{` do Inno dobradas).
    if let Some((id, clsid)) = activator {
        let key = format!("Software\\Classes\\AppUserModelId\\{id}");
        let clsid_inno = clsid.replace('{', "{{");
        line(&format!("Root: HKCU; Subkey: \"{key}\"; ValueType: string; ValueName: \"DisplayName\"; ValueData: {}; Flags: uninsdeletekey", inno_str(app)));
        line(&format!("Root: HKCU; Subkey: \"{key}\"; ValueType: string; ValueName: \"CustomActivator\"; ValueData: \"{clsid_inno}\""));
        line(&format!(
            "Root: HKCU; Subkey: \"Software\\Classes\\CLSID\\{clsid_inno}\\LocalServer32\"; ValueType: string; ValueName: \"\"; ValueData: \"\"\"{exe_rel}\"\" {}\"; Flags: uninsdeletekey",
            aylis_core::platform::TOAST_ACTIVATED_ARG
        ));
        line(&format!("Root: HKCU; Subkey: \"Software\\Classes\\CLSID\\{clsid_inno}\"; Flags: uninsdeletekey dontcreatekey"));
    }
    for key in &p.uninstall_keys {
        // As chaves do app (`publish.windows.uninstall_registry`): só apagadas na desinstalação.
        line(&format!("Root: HKCU; Subkey: \"{key}\"; Flags: uninsdeletekey dontcreatekey"));
    }
    if autostart.is_some() {
        let args = if p.w.autostart_args.is_empty() { String::new() } else { format!(" {}", p.w.autostart_args) };
        let run = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
        line(&format!("Root: HKCU; Subkey: \"{run}\"; ValueType: string; ValueName: \"{app}\"; ValueData: \"\"\"{exe_rel}\"\"{args}\"; Tasks: autostart; Flags: uninsdeletevalue"));
        // Desmarcado: tira a entrada de uma instalação anterior.
        line(&format!("Root: HKCU; Subkey: \"{run}\"; ValueType: none; ValueName: \"{app}\"; Tasks: not autostart; Flags: deletevalue"));
    }
    line("");
    line("[Run]");
    // O WebView2 de versão fixa no Windows 10: a leitura para as contas de contêiner de app
    // (antes de abrir o app).
    if let Some(name) = webview2_fixed_dir(&p.extra) {
        for grant in WEBVIEW2_FIXED_GRANTS {
            line(&format!("Filename: \"{{sys}}\\icacls.exe\"; Parameters: \"\"\"{exe_dir}\\{name}\"\" /grant {grant}\"; Flags: runhidden waituntilterminated"));
        }
    }
    if p.w.run_after_install {
        line(&format!("Filename: \"{exe_rel}\"; Flags: nowait postinstall skipifsilent"));
    }
    // A atualização pelo `Updater` (em silêncio, com `/RELAUNCH`): o app volta aberto.
    line(&format!("Filename: \"{exe_rel}\"; Flags: nowait; Check: AylisRelaunch"));
    line("");
    line("[Code]");
    line("function AylisRelaunch: Boolean;");
    line("begin");
    line("  Result := WizardSilent and (Pos('/RELAUNCH', Uppercase(GetCmdTail)) > 0);");
    line("end;");
    if !p.data_dirs.is_empty() {
        line("");
        line("procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);");
        line("begin");
        line("  if CurUninstallStep = usPostUninstall then");
        line(&format!("    if MsgBox('{}', mbConfirmation, MB_YESNO) = IDYES then", t.remove_data.replace('\'', "''")));
        line("    begin");
        for dir in &p.data_dirs {
            line(&format!("      DelTree(ExpandConstant('{}'), True, True, True);", expand(dir, false).replace('\'', "''")));
        }
        line("    end;");
        line("end;");
    }
    s
}

/// O `makensis` do NSIS: o das ferramentas da IDE, o de `NSIS_HOME`, o instalado ou o do PATH.
pub fn makensis() -> Option<PathBuf> {
    let home = std::env::var_os("NSIS_HOME").map(|h| PathBuf::from(h).join("makensis.exe"));
    let installed = ["ProgramFiles(x86)", "ProgramFiles"].iter().filter_map(|v| std::env::var_os(v)).map(|d| PathBuf::from(d).join("NSIS").join("makensis.exe"));
    crate::settings::tool("makensis")
        .into_iter()
        .chain(home)
        .chain(installed)
        .find(|p| p.is_file())
        .or_else(|| crate::hostlang::which("makensis"))
}

/// O `ISCC` do Inno Setup: o das ferramentas da IDE, o instalado ou o do PATH.
pub fn iscc() -> Option<PathBuf> {
    let installed = ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"].iter().filter_map(|v| std::env::var_os(v)).flat_map(|d| {
        let d = PathBuf::from(d);
        [d.join("Inno Setup 6").join("ISCC.exe"), d.join("Programs").join("Inno Setup 6").join("ISCC.exe")]
    });
    crate::settings::tool("iscc").into_iter().chain(installed).find(|p| p.is_file()).or_else(|| crate::hostlang::which("iscc"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_has_four_numeric_parts() {
        assert_eq!(version4("0.52.7-beta"), "0.52.7.0");
        assert_eq!(version4("1.2"), "1.2.0.0");
        assert_eq!(version4("2.0.1.9"), "2.0.1.9");
    }

    /// Os prefixos dos `UrlScheme` ligados vão para os dois instaladores, que tiram na
    /// desinstalação; o desligado e o inválido ficam de fora.
    #[test]
    fn url_schemes_are_registered_and_removed_by_the_installers() {
        let base = std::env::temp_dir().join(format!("aylis_url_schemes_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let project = aylis_project::create(&base, "Loja", aylis_project::Language::Rust).unwrap();
        std::fs::write(
            project.dir().join("forms").join("links.json"),
            r#"{ "root": { "class": "Form", "children": [
                { "class": "UrlScheme", "name": "a", "scheme": "Pedidos", "description": "Pedidos da loja", "active": true },
                { "class": "UrlScheme", "name": "b", "scheme": "desligado", "active": false },
                { "class": "UrlScheme", "name": "c", "scheme": "https", "active": true } ] } }"#,
        )
        .unwrap();
        assert_eq!(super::super::url_schemes(&project), [("pedidos".to_string(), "Pedidos da loja".to_string())]);
        let p = Plan::new(&project, Path::new("C:/build/loja.exe"), &[]);
        let nsis = nsis_script(&p, Path::new("C:/out/Loja-setup.exe"));
        let uninstall = &nsis[nsis.find("Section \"Uninstall\"").unwrap()..];
        assert!(nsis.contains(r#"WriteRegStr HKCU "Software\Classes\pedidos" "URL Protocol" """#), "{nsis}");
        assert!(nsis.contains(r#"WriteRegStr HKCU "Software\Classes\pedidos\shell\open\command" "" '""#) && nsis.contains(r#"loja.exe" "%1"'"#), "{nsis}");
        assert!(uninstall.contains(r#"DeleteRegKey HKCU "Software\Classes\pedidos""#), "{uninstall}");
        assert!(!nsis.contains("desligado") && !nsis.contains(r"Classes\https"));
        let inno = inno_script(&p, Path::new("C:/out"), "{0000}");
        assert!(inno.contains(r#"Subkey: "Software\Classes\pedidos"; ValueType: string; ValueName: ""; ValueData: "URL:Pedidos da loja"; Flags: uninsdeletekey"#), "{inno}");
        assert!(inno.contains(r#"loja.exe"" ""%1"""#), "{inno}");
        assert_eq!(inno.matches("[Registry]").count(), 1);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// As opções do Windows nos três instaladores: o AppUserModelID no atalho, os protocolos sem o
    /// componente, as chaves apagadas na desinstalação e mais de uma pasta de dados.
    #[test]
    fn the_windows_options_reach_the_three_installers() {
        let base = std::env::temp_dir().join(format!("aylis_windows_options_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let mut project = aylis_project::create(&base, "Loja", aylis_project::Language::Rust).unwrap();
        let w = &mut project.publish.windows;
        w.app_user_model_id = "Empresa.Loja".into();
        w.url_schemes = vec!["loja".into()];
        w.uninstall_registry = vec![r"HKCU\Software\Empresa\Loja".into()];
        w.data_dir = vec![r"{localappdata}\Loja".into(), r"{appdata}\Loja".into()];
        w.desktop_shortcut = "on".into();
        assert_eq!(check_windows_options(&project.publish.windows), Ok(()));
        let p = Plan::new(&project, Path::new("C:/build/loja.exe"), &[]);

        let nsis = nsis_script(&p, Path::new("C:/out/Loja-setup.exe"));
        assert!(nsis.contains("Function AylisSetAppUserModelId"), "{nsis}");
        assert_eq!(nsis.matches("Call AylisSetAppUserModelId").count(), 2, "o menu Iniciar e a área de trabalho");
        assert!(nsis.contains("  Push \"Empresa.Loja\""), "{nsis}");
        assert!(nsis.contains(r#"WriteRegStr HKCU "Software\Classes\loja" "URL Protocol" """#), "{nsis}");
        let uninstall = &nsis[nsis.find("Section \"Uninstall\"").unwrap()..];
        assert!(uninstall.contains(r#"DeleteRegKey HKCU "Software\Empresa\Loja""#), "{uninstall}");
        assert_eq!(uninstall.matches("MessageBox MB_YESNO").count(), 1, "uma pergunta para as duas pastas");
        assert!(uninstall.contains(r#"RMDir /r "$LOCALAPPDATA\Loja""#) && uninstall.contains(r#"RMDir /r "$APPDATA\Loja""#), "{uninstall}");

        let inno = inno_script(&p, Path::new("C:/out"), "{0000}");
        assert!(inno.contains(r#"Filename: "{app}\loja.exe"; AppUserModelID: "Empresa.Loja""#), "{inno}");
        assert!(inno.contains(r#"Root: HKCU; Subkey: "Software\Classes\loja"; ValueType: string"#), "{inno}");
        assert!(inno.contains(r#"Root: HKCU; Subkey: "Software\Empresa\Loja"; Flags: uninsdeletekey dontcreatekey"#), "{inno}");
        assert!(inno.contains(r"DelTree(ExpandConstant('{localappdata}\Loja')") && inno.contains(r"DelTree(ExpandConstant('{userappdata}\Loja')"), "{inno}");

        let wxs = super::super::wix_source(&project, Path::new("C:/build/loja.exe"), &[]);
        assert!(wxs.contains(r#"<ShortcutProperty Key="System.AppUserModel.ID" Value="Empresa.Loja" />"#), "{wxs}");
        assert!(wxs.contains(r#"Key="Software\Classes\loja""#), "{wxs}");
        assert!(wxs.contains(r#"<RemoveRegistryKey Root="HKCU" Key="Software\Empresa\Loja" Action="removeOnUninstall" />"#), "{wxs}");

        // O que mexe no registro de outros é recusado antes de gerar.
        for bad in [r"HKCU\Software", r"HKLM\Software\Empresa", r"HKCU\Software\..\Microsoft", r"HKCU\Software\Empresa\\Loja"] {
            let mut w = project.publish.windows.clone();
            w.uninstall_registry = vec![bad.into()];
            assert!(check_windows_options(&w).is_err(), "{bad}");
        }
        let mut w = project.publish.windows.clone();
        w.app_user_model_id = "Empresa App\"".into();
        assert!(check_windows_options(&w).is_err());
        for bad in ["{localappdata}", r"{appdata}\..\Outro", r"C:\", r"{localappdata}\App$"] {
            let mut w = project.publish.windows.clone();
            w.data_dir = vec![bad.into()];
            assert!(check_windows_options(&w).is_err(), "{bad}");
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    /// O AppUserModelID que as notificações gravam no registro sai na desinstalação: o padrão
    /// (do título do form principal) e o `app_id` de uma `Notification`.
    #[test]
    fn the_toast_activator_is_registered_and_removed_by_the_installers() {
        let dir = std::env::temp_dir().join(format!("aylis-activator-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut project = aylis_project::create(&dir, "Loja", aylis_project::Language::Rust).unwrap();
        project.publish.windows.app_user_model_id = "Empresa.Loja".into();
        let exe = dir.join("Loja.exe");
        let plan = Plan::new(&project, &exe, &[]);
        let clsid = aylis_core::platform::clsid_text(aylis_core::platform::toast_activator_clsid("Empresa.Loja"));
        let nsis = nsis_script(&plan, &dir.join("setup.exe"));
        assert!(nsis.contains(&format!(r#"WriteRegStr HKCU "Software\Classes\AppUserModelId\Empresa.Loja" "CustomActivator" "{clsid}""#)), "{nsis}");
        assert!(nsis.contains(&format!(r#"WriteRegStr HKCU "Software\Classes\CLSID\{clsid}\LocalServer32" "" '"$INSTDIR\Loja.exe" --aylis-toast-activated'"#)), "{nsis}");
        assert!(nsis.contains(&format!(r#"DeleteRegKey HKCU "Software\Classes\CLSID\{clsid}""#)), "{nsis}");
        let inno = inno_script(&plan, &dir, "{GUID}");
        let doubled = clsid.replace('{', "{{");
        assert!(inno.contains(&format!(r#"ValueName: "CustomActivator"; ValueData: "{doubled}""#)), "{inno}");
        assert!(inno.contains(&format!(r#"Subkey: "Software\Classes\CLSID\{doubled}\LocalServer32"; ValueType: string; ValueName: ""; ValueData: """{{app}}\Loja.exe"" --aylis-toast-activated"; Flags: uninsdeletekey"#)), "{inno}");
        let wix = super::super::wix_source(&project, &exe, &[]);
        assert!(wix.contains(&format!(r#"Key="Software\Classes\CLSID\{clsid}\LocalServer32""#)), "{wix}");
        assert!(wix.contains(&format!(r#"Name="CustomActivator" Type="string" Value="{clsid}""#)), "{wix}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_notification_app_ids_are_removed_by_the_uninstallers() {
        let base = std::env::temp_dir().join(format!("aylis_notification_ids_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let project = aylis_project::create(&base, "Loja", aylis_project::Language::Rust).unwrap();
        let main = project.read_form(&project.main_form).unwrap();
        let mut main: serde_json::Value = serde_json::from_str(&main).unwrap();
        main["root"]["caption"] = "Minha Loja!".into();
        std::fs::write(project.file(&project.form(&project.main_form).unwrap().file), main.to_string()).unwrap();
        std::fs::write(
            project.dir().join("forms").join("avisos.json"),
            r#"{ "root": { "class": "Form", "children": [
                { "class": "Notification", "name": "a", "app_id": "empresa.loja" },
                { "class": "Notification", "name": "b", "app_name": "Caixa" },
                { "class": "Notification", "name": "c", "app_id": "mau\\id" } ] } }"#,
        )
        .unwrap();
        let ids = super::super::notification_app_ids(&project);
        assert_eq!(ids, ["aylis.caixa", "aylis.minhaloja", "empresa.loja"]);
        let p = Plan::new(&project, Path::new("C:/build/loja.exe"), &[]);
        let nsis = nsis_script(&p, Path::new("C:/out/Loja-setup.exe"));
        let uninstall = &nsis[nsis.find("Section \"Uninstall\"").unwrap()..];
        for id in &ids {
            assert!(uninstall.contains(&format!(r#"DeleteRegKey HKCU "Software\Classes\AppUserModelId\{id}""#)), "{uninstall}");
        }
        let inno = inno_script(&p, Path::new("C:/out"), "{0000}");
        assert!(inno.contains(r#"Root: HKCU; Subkey: "Software\Classes\AppUserModelId\aylis.minhaloja"; Flags: uninsdeletekey dontcreatekey"#), "{inno}");
        assert_eq!(inno.matches("[Registry]").count(), 1);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// "Abrir como administrador": a caixa nos dois instaladores, que só gravam a escolha
    /// (1 ou 0) para o app; o NSIS a mantém ao atualizar e, com o app aberto que não fecha,
    /// avisa e para.
    #[test]
    fn run_as_admin_is_offered_and_saved_for_the_app() {
        let base = std::env::temp_dir().join(format!("aylis_run_as_admin_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let mut project = aylis_project::create(&base, "Loja", aylis_project::Language::Rust).unwrap();
        project.publish.windows.close_running = true;

        let p = Plan::new(&project, Path::new("C:/build/loja.exe"), &[]);
        let nsis = nsis_script(&p, Path::new("C:/out/Loja-setup.exe"));
        assert!(!nsis.contains("RunAsAdmin") && !nsis.contains("MUI_PAGE_COMPONENTS"), "sem a opção, nada: {nsis}");
        assert!(nsis.contains("taskkill") && nsis.contains("MB_ICONSTOP"), "o app que não fecha para a instalação: {nsis}");

        project.publish.windows.run_as_admin = "on".into();
        let p = Plan::new(&project, Path::new("C:/build/loja.exe"), &[]);
        let nsis = nsis_script(&p, Path::new("C:/out/Loja-setup.exe"));
        assert!(nsis.contains(&format!("Section \"{}\" SecRunAsAdmin", p.texts.run_as_admin)), "{nsis}");
        assert!(nsis.contains(r#"WriteRegDWORD HKCU "Software\Loja" "RunAsAdmin" 1"#), "{nsis}");
        assert!(nsis.contains(r#"WriteRegDWORD HKCU "Software\Loja" "RunAsAdmin" 0"#), "{nsis}");
        assert!(nsis.contains("MUI_PAGE_COMPONENTS") && nsis.contains(r#"ReadRegDWORD $1 HKCU "Software\Loja" "RunAsAdmin""#), "{nsis}");
        assert!(nsis.contains("RequestExecutionLevel user"), "o instalador continua sem pedir administrador");
        let inno = inno_script(&p, Path::new("C:/out"), "{0000}");
        assert!(inno.contains(&format!("Name: \"runasadmin\"; Description: \"{}\"\n", p.texts.run_as_admin)), "{inno}");
        assert!(inno.contains(r#"ValueName: "RunAsAdmin"; ValueData: 1; Tasks: runasadmin"#), "{inno}");
        assert!(inno.contains(r#"ValueName: "RunAsAdmin"; ValueData: 0; Tasks: not runasadmin"#), "{inno}");
        assert!(inno.contains("PrivilegesRequired=lowest"));

        project.publish.windows.run_as_admin = "off".into();
        let p = Plan::new(&project, Path::new("C:/build/loja.exe"), &[]);
        assert!(nsis_script(&p, Path::new("C:/out/Loja-setup.exe")).contains(&format!("Section /o \"{}\" SecRunAsAdmin", p.texts.run_as_admin)));
        assert!(inno_script(&p, Path::new("C:/out"), "{0000}").contains(&format!("Description: \"{}\"; Flags: unchecked", p.texts.run_as_admin)));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// O projeto em outra linguagem: a pasta do app inteira (a tela, o `backend/` com as
    /// subpastas e o WebView2 de versão fixa) vai nos três instaladores, e o WebView2 ganha a
    /// leitura das contas de contêiner de app (o Windows 10 com o runtime 120+).
    #[test]
    fn the_app_folder_and_the_fixed_webview2_go_into_the_three_installers() {
        let base = std::env::temp_dir().join(format!("aylis_installer_folders_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let project = aylis_project::create(&base, "Loja", aylis_project::Language::Go).unwrap();
        let app = base.join("saida").join("Loja");
        std::fs::create_dir_all(app.join("backend").join("dados")).unwrap();
        std::fs::create_dir_all(app.join(aylis_project::WEBVIEW2_FIXED_DIR)).unwrap();
        std::fs::write(app.join("Loja.exe"), b"MZ").unwrap();
        std::fs::write(app.join("backend").join("app.exe"), b"MZ").unwrap();
        std::fs::write(app.join("backend").join("dados").join("a.txt"), b"a").unwrap();
        std::fs::write(app.join("vcruntime140.dll"), b"MZ").unwrap();
        let exe = app.join("Loja.exe");
        let extra = super::super::beside_exe(&app, &exe).unwrap();
        assert_eq!(extra, [app.join("WebView2"), app.join("backend"), app.join("vcruntime140.dll")], "tudo menos o executável, em ordem");
        assert_eq!(webview2_fixed_dir(&extra).as_deref(), Some("WebView2"));
        let p = Plan::new(&project, &exe, &extra);

        let nsis = nsis_script(&p, &base.join("Loja-setup.exe"));
        assert!(nsis.contains(&format!("File /r {}", nsis_str(&app.join("backend").display().to_string()))), "{nsis}");
        assert!(nsis.contains(r#"nsExec::Exec '"$SYSDIR\icacls.exe" "$INSTDIR\WebView2" /grant *S-1-15-2-2:(OI)(CI)(RX)'"#), "{nsis}");
        assert!(nsis.contains(r#"/grant *S-1-15-2-1:(OI)(CI)(RX)'"#), "{nsis}");
        let uninstall = &nsis[nsis.find("Section \"Uninstall\"").unwrap()..];
        assert!(uninstall.contains(r#"RMDir /r "$INSTDIR\backend""#), "{uninstall}");

        let inno = inno_script(&p, &base, "{0000}");
        assert!(inno.contains(r#"DestDir: "{app}\backend"; Flags: ignoreversion recursesubdirs createallsubdirs"#), "{inno}");
        assert!(inno.contains(r#"Filename: "{sys}\icacls.exe"; Parameters: """{app}\WebView2"" /grant *S-1-15-2-2:(OI)(CI)(RX)"; Flags: runhidden waituntilterminated"#), "{inno}");

        let wxs = super::super::wix_source(&project, &exe, &extra);
        assert!(wxs.contains(r#"<Directory Id="ExtraDir1" Name="backend" />"#), "{wxs}");
        assert!(wxs.contains(r#"ExeCommand="&quot;[System64Folder]icacls.exe&quot; &quot;[INSTALLFOLDER]WebView2&quot; /grant *S-1-15-2-1:(OI)(CI)(RX)""#), "{wxs}");
        assert!(wxs.contains(r#"<Custom Action="AylisWebView2Acl0" Before="InstallFinalize" Condition="NOT REMOVE" />"#), "{wxs}");

        // Sem o WebView2 de versão fixa, nenhum icacls.
        let plain: Vec<PathBuf> = extra.iter().filter(|e| !e.ends_with("WebView2")).cloned().collect();
        let p = Plan::new(&project, &exe, &plain);
        assert!(!nsis_script(&p, &base.join("Loja-setup.exe")).contains("icacls"));
        assert!(!inno_script(&p, &base, "{0000}").contains("icacls"));
        assert!(!super::super::wix_source(&project, &exe, &plain).contains("icacls"));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Um executável de Windows ARM64 (pela máquina do cabeçalho PE) sai com o instalador de
    /// ARM64: o NSIS e o Inno só aceitam uma máquina ARM64; o de x64 continua como antes.
    #[test]
    fn an_arm64_exe_gets_an_arm64_installer() {
        let pe = |machine: u16| {
            let mut b = vec![0u8; 0x100];
            b[..2].copy_from_slice(b"MZ");
            b[0x3C..0x40].copy_from_slice(&0x80u32.to_le_bytes());
            b[0x80..0x84].copy_from_slice(b"PE\0\0");
            b[0x84..0x86].copy_from_slice(&machine.to_le_bytes());
            b
        };
        assert_eq!(pe_machine(&pe(0xAA64)), Some(0xAA64));
        assert_eq!(pe_machine(&pe(0x8664)), Some(0x8664));
        assert_eq!(pe_machine(b"MZ"), None, "curto demais");
        assert_eq!(pe_machine(b"#!/bin/sh\n"), None);

        let base = std::env::temp_dir().join(format!("aylis_arm64_installer_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let project = aylis_project::create(&base, "Loja", aylis_project::Language::Rust).unwrap();
        let (arm, x64) = (base.join("arm.exe"), base.join("x64.exe"));
        std::fs::write(&arm, pe(0xAA64)).unwrap();
        std::fs::write(&x64, pe(0x8664)).unwrap();
        assert!(is_arm64_exe(&arm) && !is_arm64_exe(&x64) && !is_arm64_exe(&base.join("nao-existe.exe")));

        let p = Plan::new(&project, &arm, &[]);
        let nsis = nsis_script(&p, &base.join("Loja-setup.exe"));
        assert!(nsis.contains("${IfNot} ${IsNativeARM64}") && !nsis.contains("${RunningX64}"), "{nsis}");
        let inno = inno_script(&p, &base, "{0000}");
        assert!(inno.contains("ArchitecturesAllowed=arm64\n") && inno.contains("ArchitecturesInstallIn64BitMode=arm64\n"), "{inno}");

        let p = Plan::new(&project, &x64, &[]);
        assert!(nsis_script(&p, &base.join("Loja-setup.exe")).contains("${IfNot} ${RunningX64}"));
        assert!(inno_script(&p, &base, "{0000}").contains("ArchitecturesAllowed=x64compatible\n"));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn folder_marks_become_each_installer_variables() {
        assert_eq!(expand("{localappdata}/NoOBS", true), "$LOCALAPPDATA\\NoOBS");
        assert_eq!(expand("{localappdata}/NoOBS", false), "{localappdata}\\NoOBS");
        assert_eq!(expand("{programfiles}\\App", false), "{autopf}\\App");
    }

    /// A atualização pelo `Updater` roda o instalador em silêncio com `/RELAUNCH`: o NSIS e o
    /// Inno abrem o app no fim, também sem o `run_after_install`.
    #[test]
    fn the_silent_update_reopens_the_app() {
        let base = std::env::temp_dir().join(format!("aylis_relaunch_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let mut project = aylis_project::create(&base, "Loja", aylis_project::Language::Rust).unwrap();
        project.publish.windows.run_after_install = false;
        let p = Plan::new(&project, Path::new("C:/build/loja.exe"), &[]);
        let nsis = nsis_script(&p, Path::new("C:/out/Loja-setup.exe"));
        assert!(nsis.contains("${GetOptions} $R0 \"/RELAUNCH\" $R1") && nsis.contains("!include \"FileFunc.nsh\""), "{nsis}");
        let inno = inno_script(&p, Path::new("C:/out"), "{0000}");
        assert!(inno.contains("Check: AylisRelaunch") && inno.contains("function AylisRelaunch: Boolean;"), "{inno}");
        assert_eq!(inno.matches("[Code]").count(), 1, "uma seção [Code] só");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// O instalador de um serviço (NSIS e Inno): pede administrador, instala em Arquivos de
    /// Programas, sem atalho nem opções de app, e registra o serviço pelo próprio executável
    /// (`--install`), com o `--uninstall` antes da atualização e na desinstalação.
    #[test]
    fn the_service_installers_register_the_service_with_the_exe() {
        let base = std::env::temp_dir().join(format!("aylis_service_installers_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let mut project = aylis_project::create_kind(&base, "Coletor", aylis_project::Language::Rust, aylis_project::ProjectKind::Service).unwrap();
        project.publish.windows.desktop_shortcut = "on".into();
        project.publish.windows.run_after_install = true;
        let p = Plan::new(&project, Path::new("C:/build/coletor.exe"), &[]);
        assert!(p.service.is_some());

        let nsis = nsis_script(&p, Path::new("C:/out/Coletor-setup.exe"));
        assert!(nsis.contains("RequestExecutionLevel admin"), "{nsis}");
        assert!(nsis.contains(r#"InstallDir "$PROGRAMFILES64\Coletor""#), "{nsis}");
        assert!(nsis.contains(r#"nsExec::ExecToLog '"$INSTDIR\coletor.exe" --install'"#), "{nsis}");
        assert!(nsis.contains(r#"WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Coletor""#), "{nsis}");
        assert!(!nsis.contains("CreateShortcut") && !nsis.contains("MUI_PAGE_COMPONENTS"), "sem atalho nem opções: {nsis}");
        let main = &nsis[nsis.find("Section \"Coletor\" SecMain").unwrap()..nsis.find("SectionEnd").unwrap()];
        assert!(main.find("--uninstall").unwrap() < main.find("File ").unwrap(), "a atualização tira o serviço antes de copiar: {main}");
        let uninstall = &nsis[nsis.find("Section \"Uninstall\"").unwrap()..];
        assert!(uninstall.find("--uninstall").unwrap() < uninstall.find("Delete ").unwrap(), "{uninstall}");
        let success = &nsis[nsis.find("Function .onInstSuccess").unwrap()..];
        assert!(!success[..success.find("FunctionEnd").unwrap()].contains("Exec"), "não abre o serviço como app");

        let inno = inno_script(&p, Path::new("C:/out"), "{0000}");
        assert!(inno.contains("PrivilegesRequired=admin") && inno.contains(r"DefaultDirName={autopf}\Coletor"), "{inno}");
        assert!(inno.contains("AylisService('--install')") && inno.contains("AylisService('--uninstall')"), "{inno}");
        assert!(inno.contains(r#"Filename: "{app}\coletor.exe"; Parameters: "--uninstall"; Flags: runhidden waituntilterminated; RunOnceId: "AylisService""#), "{inno}");
        assert!(!inno.contains("[Icons]") && !inno.contains("[Tasks]"), "{inno}");

        // Os scripts compilam de verdade (com as ferramentas na máquina; sem elas, pula).
        let exe = base.join("coletor.exe");
        std::fs::write(&exe, b"MZ").unwrap();
        let out = base.join("out");
        std::fs::create_dir_all(&out).unwrap();
        let p = Plan::new(&project, &exe, &[]);
        match iscc() {
            Some(iscc) => {
                let script = base.join("servico.iss");
                std::fs::write(&script, format!("\u{feff}{}", inno_script(&p, &out, "6F1D2C3B-0000-4000-8000-000000000002"))).unwrap();
                let run = Command::new(&iscc).arg("/Qp").arg(&script).output().unwrap();
                let log = format!("{}{}", String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
                assert!(run.status.success() && out.join(&p.out_name).is_file(), "{log}");
            }
            None => eprintln!("sem o Inno Setup: o .iss não foi compilado"),
        }
        match makensis() {
            Some(makensis) => {
                let target = out.join("nsis-setup.exe");
                let script = base.join("servico.nsi");
                std::fs::write(&script, format!("\u{feff}{}", nsis_script(&p, &target))).unwrap();
                let run = Command::new(&makensis).arg("/V2").arg(&script).output().unwrap();
                let log = format!("{}{}", String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
                assert!(run.status.success() && target.is_file(), "{log}");
            }
            None => eprintln!("sem o NSIS: o .nsi não foi compilado"),
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    /// O script do Inno (com o `/RELAUNCH` e as escolhas) compila no ISCC de verdade; sem o
    /// Inno Setup na máquina, pula.
    #[test]
    fn the_inno_script_compiles_with_iscc() {
        let Some(iscc) = iscc() else {
            eprintln!("sem o Inno Setup: pulado");
            return;
        };
        let base = std::env::temp_dir().join(format!("aylis_iscc_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let mut project = aylis_project::create(&base.join("proj"), "Loja", aylis_project::Language::Rust).unwrap();
        project.publish.windows.run_after_install = false;
        let exe = base.join("loja.exe");
        std::fs::write(&exe, b"MZ").unwrap();
        let out = base.join("out");
        std::fs::create_dir_all(&out).unwrap();
        let p = Plan::new(&project, &exe, &[]);
        let script = base.join("instalador.iss");
        std::fs::write(&script, format!("\u{feff}{}", inno_script(&p, &out, "6F1D2C3B-0000-4000-8000-000000000001"))).unwrap();
        let run = Command::new(&iscc).arg("/Qp").arg(&script).output().unwrap();
        let log = format!("{}{}", String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
        assert!(run.status.success(), "{log}");
        assert!(out.join(&p.out_name).is_file(), "o instalador: {log}");
        let _ = std::fs::remove_dir_all(&base);
    }
}
