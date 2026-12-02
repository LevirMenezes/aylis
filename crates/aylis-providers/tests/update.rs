//! A atualização do app (`aylis_providers::update` e o `Updater`): o manifesto que a publicação
//! grava, só HTTPS, a versão mais nova, o SHA-256, a assinatura do mesmo publicador e a troca do
//! `.exe`.

use aylis_core::{EventArgs, PropValue, Ui};
use aylis_providers::update::*;

fn temp_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("aylis_update_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn the_manifest_is_read_back_with_the_url_next_to_it_and_only_over_https() {
    let json = manifest_json("1.4.0", "Loja.exe", b"o executavel");
    let info = parse_manifest(&json, "https://downloads.exemplo.com/loja/update.json").unwrap();
    assert_eq!(info.version, "1.4.0");
    assert_eq!(info.url, "https://downloads.exemplo.com/loja/Loja.exe");
    assert_eq!(info.sha256, sha256_hex(b"o executavel"));
    assert_eq!(info.size, 12);
    assert_eq!(resolve("https://x.com/a/b/update.json?v=2", "/c/App.exe"), "https://x.com/c/App.exe");
    // Nada por http (nem o localhost), e sem SHA-256 nada vale.
    assert!(parse_manifest(&json, "http://downloads.exemplo.com/update.json").is_err());
    let plain = r#"{"version": "1.4.0", "url": "http://x.com/Loja.exe", "sha256": "00"}"#;
    assert!(parse_manifest(plain, "https://x.com/update.json").is_err());
    let no_hash = r#"{"version": "1.4.0", "url": "Loja.exe", "sha256": ""}"#;
    assert!(parse_manifest(no_hash, "https://x.com/update.json").is_err());
    assert!(require_https("http://localhost/update.json").is_err());
    assert!(require_https("https://localhost/update.json").is_ok());
}

#[test]
fn newer_versions_follow_the_numbers_and_the_pre_releases() {
    assert!(is_newer("1.10.0", "1.9.2"));
    assert!(is_newer("1.2.0", "1.2.0-beta.3"));
    assert!(is_newer("1.2.0-beta.10", "1.2.0-beta.9"));
    assert!(is_newer("1.2.0.1", "1.2.0"));
    assert!(!is_newer("1.2.0", "1.2.0"));
    assert!(!is_newer("1.2.0-beta.1", "1.2.0"));
    assert!(!is_newer("1.0.9", "1.1"));
    assert!(is_newer("0.1.0", ""), "o app sem versão aceita qualquer uma");
}

#[test]
fn the_download_must_match_the_hash_and_the_exe_is_swapped() {
    let dir = temp_dir("swap");
    let exe = dir.join("Loja.exe");
    std::fs::write(&exe, b"versao velha").unwrap();
    // O SHA-256 errado: nada fica gravado.
    let wrong = verify_downloaded(b"versao nova", &sha256_hex(b"outra coisa"), &exe);
    assert!(wrong.unwrap_err().contains("SHA-256"));
    assert!(!new_path(&exe).exists());
    // O certo (o atual não é assinado: vale o SHA-256 que veio por HTTPS).
    assert_eq!(signature(&exe), Signature::Unsigned);
    let downloaded = verify_downloaded(b"versao nova", &sha256_hex(b"versao nova"), &exe).unwrap();
    assert_eq!(downloaded, new_path(&exe));
    swap(&exe, &downloaded).unwrap();
    assert_eq!(std::fs::read(&exe).unwrap(), b"versao nova");
    assert_eq!(std::fs::read(old_path(&exe)).unwrap(), b"versao velha");
    assert!(!downloaded.exists());
    remove_old(&exe);
    assert!(!old_path(&exe).exists());
    // Sem arquivo baixado, a troca não mexe em nada.
    assert!(swap(&exe, &new_path(&exe)).is_err());
    assert_eq!(std::fs::read(&exe).unwrap(), b"versao nova");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Com o `.exe` atual assinado, só entra o assinado pelo mesmo publicador (o Git para Windows,
/// assinado com Authenticode embutido, faz o papel do app quando está instalado).
#[cfg(windows)]
#[test]
fn a_signed_app_only_takes_a_file_signed_by_the_same_publisher() {
    let git = std::path::Path::new(r"C:\Program Files\Git\cmd\git.exe");
    let Signature::Valid(publisher) = signature(git) else {
        eprintln!("sem um .exe com assinatura embutida nesta máquina: pulado");
        return;
    };
    assert!(!publisher.is_empty());
    let dir = temp_dir("signed");
    let exe = dir.join("App.exe");
    std::fs::copy(git, &exe).unwrap();
    assert_eq!(signature(&exe), Signature::Valid(publisher.clone()));
    let signed = std::fs::read(&exe).unwrap();
    // O mesmo publicador: aceito.
    let ok = verify_downloaded(&signed, &sha256_hex(&signed), &exe).unwrap();
    std::fs::remove_file(&ok).unwrap();
    // Sem assinatura: recusado, e o `.new` não fica.
    let unsigned = b"MZ sem assinatura".to_vec();
    let refused = verify_downloaded(&unsigned, &sha256_hex(&unsigned), &exe).unwrap_err();
    assert!(refused.contains("assinatura"), "{refused}");
    assert!(!new_path(&exe).exists());
    // Assinado, mas alterado depois: inválido.
    let mut tampered = signed.clone();
    let middle = tampered.len() / 3;
    tampered[middle] ^= 0xFF;
    let refused = verify_downloaded(&tampered, &sha256_hex(&tampered), &exe).unwrap_err();
    assert!(refused.contains("assinatura"), "{refused}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// O componente pelo nome (o que vale em todas as linguagens): o `check` fora do HTTPS e o
/// `apply` sem nada baixado avisam pelo `on_error`.
#[test]
fn the_updater_component_reports_through_on_error() {
    let mut ui = Ui::new();
    ui.register_class::<Updater>("System");
    let updater = ui.create("Updater", None).unwrap();
    ui.set_prop(updater, "manifest_url", "http://downloads.exemplo.com/update.json").unwrap();
    let errors = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let seen = errors.clone();
    ui.on(updater, "on_error", move |_, _, args: &EventArgs| seen.borrow_mut().push(args.text().unwrap_or_default().to_string()));
    ui.invoke(updater, "check", &[]).unwrap();
    ui.process_posted();
    ui.invoke(updater, "apply", &[]).unwrap();
    ui.process_posted();
    let expected_check = if supported() { "A atualização só baixa por HTTPS." } else { "A atualização automática não existe nesta plataforma." };
    assert_eq!(*errors.borrow(), [expected_check, "Nenhuma atualização foi baixada."]);
    assert_eq!(ui.get_prop(updater, "available_version").unwrap(), PropValue::String(String::new()));
    assert!(ui.invoke(updater, "outro", &[]).is_err());
}
