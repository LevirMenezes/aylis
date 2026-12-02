//! Projeto → Opções do projeto → Windows: o tipo de instalador do Publicar (`.msi` do WiX,
//! `.exe` do NSIS ou do Inno Setup) e o que vai nele: os arquivos ao lado do executável, a
//! pasta de instalação, iniciar com o Windows, atalho na área de trabalho, abrir como
//! administrador (só a escolha, no registro), fechar o app aberto,
//! abrir no fim, a pasta de dados que o desinstalar oferece apagar, se assina ao publicar, o
//! runtime do Visual C++ dentro do executável e o runtime do WebView2.

use aylis_controls::CheckBox;
use aylis_core::{Align, ComponentId, PropValue, Ui};
use aylis_project::WindowsOptions;

use crate::app::{Ids, refresh};
use crate::dialogs::{self, combo, edit, field, text_of};
use crate::state::Shared;
use crate::widgets::{label, muted};

/// Os tipos de instalador (o valor gravado é o que vem antes do espaço).
const INSTALLERS: [&str; 3] = ["msi (WiX)", "nsis (NSIS)", "inno (Inno Setup)"];
/// Como oferecer uma opção na instalação (`autostart`, `desktop_shortcut`): vazio, `on`, `off`.
const OFFERS: [&str; 3] = ["Não oferecer", "Oferecer marcado", "Oferecer desmarcado"];
/// O runtime do WebView2 (`publish.windows.webview2`): vazio ou `fixed`.
const WEBVIEW2: [&str; 2] = ["O do Windows (atualizado pela Microsoft)", "Versão fixa, na pasta WebView2 ao lado do executável"];

fn check(ui: &mut Ui, parent: ComponentId, text: &str, on: bool) -> ComponentId {
    let c = ui.add(CheckBox::new(text), parent);
    ui.control_mut(c).unwrap().set_align(Align::Client);
    let _ = ui.set_prop(c, "checked", on);
    c
}

fn checked(ui: &Ui, id: ComponentId) -> bool {
    matches!(ui.get_prop(id, "checked"), Ok(PropValue::Bool(true)))
}

/// A lista separada por `;` (sem vazios).
fn list(text: &str) -> Vec<String> {
    text.split(';').map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect()
}

fn offer_label(value: &str) -> &'static str {
    match value.to_ascii_lowercase().as_str() {
        "on" | "true" | "yes" => OFFERS[1],
        "off" | "false" | "no" => OFFERS[2],
        _ => OFFERS[0],
    }
}

fn offer_value(label: &str) -> String {
    if label == OFFERS[1] {
        "on".into()
    } else if label == OFFERS[2] {
        "off".into()
    } else {
        String::new()
    }
}

pub fn open(ui: &mut Ui, state: &Shared, ids: &Ids) {
    let Some(project) = state.borrow().project.clone() else { return };
    let w = project.publish.windows.clone();
    let d = dialogs::new_dialog(ui, "Windows", 680.0, 948.0);
    let line = field(ui, d.body, "Instalador");
    let current = match w.kind() {
        aylis_project::WindowsInstaller::Msi => INSTALLERS[0],
        aylis_project::WindowsInstaller::Nsis => INSTALLERS[1],
        aylis_project::WindowsInstaller::Inno => INSTALLERS[2],
    };
    let installer = combo(ui, line, &INSTALLERS, current);
    let line = field(ui, d.body, "");
    let note = label(ui, line, "O .msi instala em Arquivos de Programas; NSIS e Inno Setup instalam por usuário, com as opções abaixo.", Align::Client, 0.0);
    let _ = ui.set_prop(note, "wrap", true);
    muted(ui, note);
    ui.control_mut(line).unwrap().set_height(36.0);
    let line = field(ui, d.body, "Arquivos ao lado do executável");
    let files = edit(ui, line, &w.files.join("; "));
    let _ = ui.set_prop(files, "placeholder", "runtime/*.dll; licencas/LEIAME.txt");
    let line = field(ui, d.body, "Pasta de instalação");
    let install_dir = edit(ui, line, &w.install_dir);
    let _ = ui.set_prop(install_dir, "placeholder", format!("{{localappdata}}\\Programs\\{}", project.app_name()));
    let line = field(ui, d.body, "Subpasta do executável");
    let exe_dir = edit(ui, line, &w.exe_dir);
    let _ = ui.set_prop(exe_dir, "placeholder", "bin");
    let line = field(ui, d.body, "Iniciar com o Windows");
    let autostart = combo(ui, line, &OFFERS, offer_label(&w.autostart));
    let line = field(ui, d.body, "Argumentos ao iniciar com o Windows");
    let autostart_args = edit(ui, line, &w.autostart_args);
    let _ = ui.set_prop(autostart_args, "placeholder", "/autostart");
    let line = field(ui, d.body, "Atalho na área de trabalho");
    let desktop = combo(ui, line, &OFFERS, offer_label(&w.desktop_shortcut));
    let line = field(ui, d.body, "Abrir como administrador");
    let run_as_admin = combo(ui, line, &OFFERS, offer_label(&w.run_as_admin));
    let line = field(ui, d.body, "");
    let note = label(ui, line, "O instalador só grava a escolha em HKCU\\Software\\<app>\\RunAsAdmin (1 ou 0); o app lê e decide como elevar.", Align::Client, 0.0);
    let _ = ui.set_prop(note, "wrap", true);
    muted(ui, note);
    ui.control_mut(line).unwrap().set_height(36.0);
    let line = field(ui, d.body, "");
    let close_running = check(ui, line, "Fechar o app aberto antes de instalar e de desinstalar", w.close_running);
    let line = field(ui, d.body, "");
    let run_after = check(ui, line, "Abrir o app no fim da instalação", w.run_after_install);
    let line = field(ui, d.body, "Pasta de dados (desinstalar pergunta se apaga)");
    let data_dir = edit(ui, line, &w.data_dir.join("; "));
    let _ = ui.set_prop(data_dir, "placeholder", format!("{{localappdata}}\\{}; {{appdata}}\\{}", project.app_name(), project.app_name()));
    // O AppUserModelID (atalho e processo), os protocolos sem o componente e as chaves do
    // registro apagadas na desinstalação.
    let line = field(ui, d.body, "AppUserModelID (atalho e notificações)");
    let aumid = edit(ui, line, &w.app_user_model_id);
    let _ = ui.set_prop(aumid, "placeholder", "Empresa.App");
    let line = field(ui, d.body, "Protocolos de URL");
    let schemes = edit(ui, line, &w.url_schemes.join("; "));
    let _ = ui.set_prop(schemes, "placeholder", "meuapp; meuapp-dev");
    let line = field(ui, d.body, "Chaves do registro apagadas ao desinstalar");
    let registry = edit(ui, line, &w.uninstall_registry.join("; "));
    let _ = ui.set_prop(registry, "placeholder", format!("HKCU\\Software\\{}", project.app_name()));
    let line = field(ui, d.body, "");
    let marks = label(ui, line, "Nas pastas: {localappdata}, {appdata}, {programfiles} e {documents}.", Align::Client, 0.0);
    muted(ui, marks);
    let line = field(ui, d.body, "");
    let sign = check(ui, line, "Assinar o executável e o instalador ao publicar", !w.skip_signing);
    let _ = ui.set_prop(sign, "hint", "Com o certificado das Opções da IDE (Assinatura); sem certificado, a publicação só avisa");
    // O app que se atualiza trocando só o .exe: o runtime do Visual C++ dentro dele e o do
    // WebView2 escolhido.
    let line = field(ui, d.body, "");
    let static_crt = check(ui, line, "Runtime do Visual C++ dentro do executável (sem DLLs ao lado)", w.static_crt);
    let _ = ui.set_prop(static_crt, "hint", "O +crt-static no .cargo/config.toml do projeto; a primeira compilação refaz as dependências. Com o Skia, pede o LLVM");
    let line = field(ui, d.body, "WebView2");
    let webview2 = combo(ui, line, &WEBVIEW2, if w.webview2_runtime() == aylis_project::WebView2Runtime::Fixed { WEBVIEW2[1] } else { WEBVIEW2[0] });

    let read = move |ui: &Ui| -> WindowsOptions {
        let kind = dialogs::combo_text(ui, installer);
        WindowsOptions {
            installer: if kind == INSTALLERS[0] { String::new() } else { kind.split(' ').next().unwrap_or_default().to_string() },
            files: list(&text_of(ui, files)),
            install_dir: text_of(ui, install_dir).trim().to_string(),
            exe_dir: text_of(ui, exe_dir).trim().to_string(),
            autostart: offer_value(&dialogs::combo_text(ui, autostart)),
            autostart_args: text_of(ui, autostart_args).trim().to_string(),
            desktop_shortcut: offer_value(&dialogs::combo_text(ui, desktop)),
            run_as_admin: offer_value(&dialogs::combo_text(ui, run_as_admin)),
            close_running: checked(ui, close_running),
            run_after_install: checked(ui, run_after),
            data_dir: list(&text_of(ui, data_dir)),
            app_user_model_id: text_of(ui, aumid).trim().to_string(),
            url_schemes: list(&text_of(ui, schemes)),
            uninstall_registry: list(&text_of(ui, registry)),
            skip_signing: !checked(ui, sign),
            static_crt: checked(ui, static_crt),
            webview2: if dialogs::combo_text(ui, webview2) == WEBVIEW2[1] { "fixed".into() } else { String::new() },
        }
    };
    let (state, ids) = (state.clone(), *ids);
    let check = read;
    dialogs::run(
        ui,
        d,
        // O que vai para o registro e para o script do instalador é conferido antes de gravar.
        move |ui| {
            let w = check(ui);
            let id = w.app_user_model_id.trim();
            if !id.is_empty() && !aylis_project::valid_app_user_model_id(id) {
                return Err("AppUserModelID: só letras, números, '.', '-' e '_' (Empresa.App)".into());
            }
            for scheme in &w.url_schemes {
                aylis_core::platform::check_scheme(scheme).map_err(|e| format!("{scheme}: {e}"))?;
            }
            for key in &w.uninstall_registry {
                aylis_project::uninstall_registry_key(key)?;
            }
            Ok(())
        },
        move |ui| {
            let w = read(ui);
            let mut st = state.borrow_mut();
            let Some(mut p) = st.project.clone() else { return };
            p.publish.windows = w;
            st.status = match p.save() {
                Ok(()) => "Opções do Windows salvas".into(),
                Err(e) => format!("⚠ {e}"),
            };
            st.project = Some(p);
            drop(st);
            refresh(ui, &state, &ids);
        },
    );
}
