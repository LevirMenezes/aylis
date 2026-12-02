//! Os campos de publicação novos do `.aylisproj`: a versão do `Cargo.toml`
//! (`publish.version_from_cargo`), o `User-Agent` do HTTP e as opções do instalador do Windows
//! (o AppUserModelID, os protocolos, as chaves apagadas e as pastas de dados em lista).

use aylis_core::Ui;
use aylis_project::{Language, Project, create, install, uninstall_registry_key, valid_app_user_model_id};

fn new_project(tag: &str) -> Project {
    let base = std::env::temp_dir().join(format!("aylis_publish_options_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    create(&base, "Loja Nova", Language::Rust).unwrap()
}

#[test]
fn the_published_version_comes_from_the_cargo_manifest() {
    let mut project = new_project("cargo");
    let rust = project.code_dir_of(Language::Rust);
    std::fs::create_dir_all(rust.join("src")).unwrap();
    std::fs::write(rust.join("src").join("main.rs"), "fn main() {}\n").unwrap();
    std::fs::write(rust.join("Cargo.toml"), "[package]\nname = \"loja\"\nversion = \"3.4.5-beta.1\"\nedition = \"2021\"\n\n[workspace]\n").unwrap();
    project.publish.version = "1.0.0".into();
    // Desligada (o padrão, que nem é gravado): a do projeto.
    project.save().unwrap();
    assert!(!std::fs::read_to_string(&project.path).unwrap().contains("version_from_cargo"));
    assert_eq!(project.published_version().unwrap(), "1.0.0");
    project.publish.version_from_cargo = true;
    project.save().unwrap();
    assert!(Project::open(&project.path).unwrap().publish.version_from_cargo);
    assert_eq!(project.published_version().unwrap(), "3.4.5-beta.1");
    assert_eq!(project.with_published_version().unwrap().version(), "3.4.5-beta.1");
    // O `version.workspace = true`, resolvido pelo `cargo metadata`, e o build.rs (que lê o JSON).
    std::fs::write(
        rust.join("Cargo.toml"),
        "[package]\nname = \"loja\"\nversion.workspace = true\nedition = \"2021\"\n\n[workspace]\n\n[workspace.package]\nversion = \"7.1.0\"\n",
    )
    .unwrap();
    assert_eq!(project.published_version().unwrap(), "7.1.0");
    let value = aylis_build::tagged_project(&project.path).expect("a versão do Cargo.toml no .aylisproj embutido");
    assert_eq!(value["publish"]["version"], "7.1.0");
    // Um Cargo.toml quebrado para a publicação com a mensagem.
    std::fs::write(rust.join("Cargo.toml"), "[package\n").unwrap();
    let error = project.published_version().unwrap_err();
    assert!(error.contains("Cargo.toml"), "{error}");
    let _ = std::fs::remove_dir_all(project.dir());
}

#[test]
fn the_user_agent_is_the_app_name_and_version_unless_the_project_sets_one() {
    let mut project = new_project("agent");
    project.publish.version = "1.2.0".into();
    assert_eq!(project.user_agent(), "LojaNova/1.2.0", "sem espaços no nome");
    project.publish.app_name = "Caixa".into();
    assert_eq!(project.user_agent(), "Caixa/1.2.0");
    project.publish.windows.app_user_model_id = "Empresa.Caixa".into();
    project.save().unwrap();
    // A partida (os valores do processo: um teste só mexe neles, para não correr com outro).
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    install(&mut ui, &project).unwrap();
    assert_eq!(aylis_core::providers::http_user_agent(), "Caixa/1.2.0", "a partida põe o do projeto");
    assert_eq!(aylis_core::providers::app_user_model_id().as_deref(), Some("Empresa.Caixa"), "para a plataforma pôr no processo");
    project.publish.user_agent = "Caixa/1.2 (empresa)".into();
    assert_eq!(project.user_agent(), "Caixa/1.2 (empresa)");
    // Em execução (o `HttpClient` chega aqui pelo método `set_http_user_agent`).
    ui.set_http_user_agent("Outro/9\r\nX-Injetado: 1");
    assert_eq!(ui.http_user_agent(), "Outro/9X-Injetado: 1", "sem quebra de linha");
    ui.set_http_user_agent("");
    assert_eq!(ui.http_user_agent(), aylis_core::providers::DEFAULT_USER_AGENT);
    let _ = std::fs::remove_dir_all(project.dir());
}

#[test]
fn the_windows_options_are_saved_and_checked() {
    let mut project = new_project("windows");
    // A pasta de dados de antes (um texto) ainda abre, como lista.
    let text = std::fs::read_to_string(&project.path).unwrap();
    let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
    value["publish"] = serde_json::json!({ "windows": { "data_dir": "{localappdata}\\Loja" } });
    std::fs::write(&project.path, value.to_string()).unwrap();
    let reopened = Project::open(&project.path).unwrap();
    assert_eq!(reopened.publish.windows.data_dir, [r"{localappdata}\Loja"]);
    project.publish.windows.data_dir = vec![r"{localappdata}\Loja".into(), r"{appdata}\Loja".into()];
    project.publish.windows.app_user_model_id = "Empresa.Loja".into();
    project.publish.windows.url_schemes = vec!["loja".into()];
    project.publish.windows.uninstall_registry = vec![r"HKCU\Software\Empresa\Loja".into()];
    project.save().unwrap();
    assert_eq!(Project::open(&project.path).unwrap().publish.windows, project.publish.windows);

    assert!(valid_app_user_model_id("Empresa.Loja_2-x"));
    for bad in ["", "Empresa Loja", ".Loja", "Loja.", "a\"b", r"a\b"] {
        assert!(!valid_app_user_model_id(bad), "{bad}");
    }
    assert_eq!(uninstall_registry_key(r"HKCU\Software\Empresa\Loja").unwrap(), r"Software\Empresa\Loja");
    assert_eq!(uninstall_registry_key("HKEY_CURRENT_USER/Software/Empresa/").unwrap(), r"Software\Empresa");
    for bad in [r"HKCU\Software", r"HKCU\Software\", r"HKLM\Software\Empresa", r"HKCU\Software\..\Microsoft", r"HKCU\Software\a\\b", r"HKCU\Software\a$b", r"HKCU\System\a"] {
        assert!(uninstall_registry_key(bad).is_err(), "{bad}");
    }
    let _ = std::fs::remove_dir_all(project.dir());
}
