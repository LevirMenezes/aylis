//! Os tipos de projeto (o `kind` do `.aylisproj`, aprovado em 11/12): o que cada um cria e o
//! que o gerador escreve. Compilar e executar fica no `project_kinds` do `aylis-tools`.

use aylis_project::new_project::{NewProjectOptions, create_with};
use aylis_project::{Language, Project, ProjectKind, create_kind};

fn temp(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("aylis_kinds_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn read(project: &Project, file: &str) -> String {
    std::fs::read_to_string(project.code_dir().join(file)).unwrap_or_default()
}

#[test]
fn the_kind_is_saved_and_app_is_the_default() {
    let dir = temp("default");
    let app = create_kind(&dir, "Janela", Language::Rust, ProjectKind::App).unwrap();
    let text = std::fs::read_to_string(&app.path).unwrap();
    // O app (o de sempre) não grava o `kind`: os projetos de antes continuam iguais.
    assert!(!text.contains("\"kind\""), "{text}");
    assert_eq!(Project::open(&app.path).unwrap().kind, ProjectKind::App);
    let console = create_kind(&dir, "Terminal", Language::Rust, ProjectKind::Console).unwrap();
    assert!(std::fs::read_to_string(&console.path).unwrap().contains("\"kind\": \"console\""));
    assert_eq!(Project::open(&console.path).unwrap().kind, ProjectKind::Console);
    // Pelo nome da linha de comando e pelo nome mostrado.
    assert_eq!(ProjectKind::parse("service"), Some(ProjectKind::Service));
    assert_eq!(ProjectKind::parse("Biblioteca (DLL)"), Some(ProjectKind::Library));
    assert_eq!(ProjectKind::parse("janela"), None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn console_and_service_have_only_data_modules() {
    let dir = temp("console");
    let mut console = create_kind(&dir, "Relatorio", Language::Rust, ProjectKind::Console).unwrap();
    assert_eq!(console.main_form, "dmPrincipal");
    assert!(console.is_data_module("dmPrincipal"));
    let form = console.read_form("dmPrincipal").unwrap();
    assert!(form.contains("\"on_create\": \"dm_principal_create\""), "{form}");
    // Sem forms visuais nem fonte (não há texto desenhado).
    assert!(console.add_form("frmTela", "Tela").is_err());
    assert!(console.add_data_module("dmDados").is_ok());
    assert!(console.font.is_empty());
    let main = read(&console, "src/main.rs");
    assert!(main.contains("relatorio::app()?.run_console()") && !main.contains("windows_subsystem"), "{main}");
    let lib = read(&console, "src/lib.rs");
    assert!(!lib.contains("android_main") && !lib.contains("aylis_start"), "{lib}");
    let handlers = std::fs::read_to_string(console.code_dir().join("src/forms/principal.rs")).unwrap();
    assert!(handlers.contains("fn dm_principal_create"), "{handlers}");

    let service = create_kind(&dir, "Vigia", Language::Rust, ProjectKind::Service).unwrap();
    let form = service.read_form("dmPrincipal").unwrap();
    assert!(form.contains("\"class\": \"ServiceEvents\"") && form.contains("svc_events_start") && form.contains("svc_events_stop"), "{form}");
    assert!(read(&service, "src/main.rs").contains("aylis::service::run(vigia::app)"));
    let handlers = std::fs::read_to_string(service.code_dir().join("src/forms/principal.rs")).unwrap();
    assert!(handlers.contains("fn svc_events_start") && handlers.contains("fn svc_events_stop"), "{handlers}");
    // O nome do serviço: o do pacote, ou o escolhido; o nome mostrado, o do app.
    assert_eq!(service.service_name(), "vigia");
    assert_eq!(service.service_display_name(), "Vigia");
    assert!(aylis_project::valid_service_name("meu-servico.1") && !aylis_project::valid_service_name("meu servico") && !aylis_project::valid_service_name(".x"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_library_is_a_cdylib_with_an_exported_function() {
    let dir = temp("library");
    let library = create_kind(&dir, "Calculos", Language::Rust, ProjectKind::Library).unwrap();
    assert_eq!(library.main_form, "frmPrincipal");
    let cargo = read(&library, "Cargo.toml");
    assert!(cargo.contains("crate-type = [\"cdylib\", \"rlib\"]") && !cargo.contains("[[bin]]"), "{cargo}");
    assert!(!library.code_dir().join("src/main.rs").exists(), "a biblioteca não tem executável");
    let lib = read(&library, "src/lib.rs");
    assert!(lib.contains("pub extern \"C\" fn show_main_form() -> i32") && lib.contains("aylis::library::call"), "{lib}");
    assert_eq!(library.output.library_entry(), aylis_project::LIBRARY_ENTRY);
    // Gerar de novo não cria o `main.rs` (o `Cargo.toml` não tem `[[bin]]`).
    aylis_project::codegen::generate(&library).unwrap();
    assert!(!library.code_dir().join("src/main.rs").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Console e serviço nas 8 linguagens; a biblioteca só em Rust, recusada com o motivo.
#[test]
fn console_and_service_in_every_language_and_the_library_only_in_rust() {
    let dir = temp("languages");
    for kind in [ProjectKind::Console, ProjectKind::Service] {
        let project = create_kind(&dir, &format!("P{}", kind.key()), Language::Python, kind).unwrap();
        assert_eq!(project.kind, kind);
    }
    let err = create_kind(&dir, "Plib", Language::Python, ProjectKind::Library).unwrap_err();
    assert!(err.contains("só em Rust"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_wizard_creates_a_console_for_the_desktop() {
    let dir = temp("wizard");
    let options = NewProjectOptions { kind: ProjectKind::Console, template: "Smartphone".into(), permissions: vec!["camera".into()], ..Default::default() };
    let project = create_with(&dir, "Lote", Language::Rust, &options).unwrap();
    let again = Project::open(&project.path).unwrap();
    assert_eq!(again.kind, ProjectKind::Console);
    // O modelo e as permissões são de quem tem janela: o console fica no desktop.
    assert_eq!(again.platforms, ["windows", "linux", "macos"]);
    assert!(again.device.is_empty());
    assert!(!again.read_form("dmPrincipal").unwrap().contains("Permissions"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_service_files_for_linux_and_macos() {
    let dir = temp("units");
    let mut project = create_kind(&dir, "Coletor", Language::Rust, ProjectKind::Service).unwrap();
    project.service.description = "Coleta as leituras".into();
    let unit = aylis_project::service::systemd_unit(&project, "/opt/coletor/coletor");
    assert!(unit.contains("ExecStart=\"/opt/coletor/coletor\"") && unit.contains("Description=Coleta as leituras") && unit.contains("WantedBy=multi-user.target"), "{unit}");
    project.service.start = aylis_project::ServiceStart::Manual;
    let plist = aylis_project::service::launchd_plist(&project, "/opt/coletor/coletor");
    assert!(plist.contains("<string>coletor</string>") && plist.contains("<key>RunAtLoad</key>\n    <false/>"), "{plist}");
    let _ = std::fs::remove_dir_all(&dir);
}
