//! Renomear um projeto: o `.aylisproj` com o nome novo, o pacote e o executável do Rust, o
//! `main.rs` que chama a biblioteca e o identificador do app no celular, que fica o mesmo.

use aylis_project::rename::{RenameOptions, rename};
use aylis_project::{Language, Project, codegen, create};

fn temp(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("aylis_rename_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn renaming_moves_the_file_and_the_rust_names_and_keeps_the_identifier() {
    let base = temp("rust");
    let project = create(&base, "Vendas", Language::Rust).unwrap();
    codegen::generate(&project).unwrap();
    let identifier = project.identifier();
    let crate_dir = project.code_dir();

    let report = rename(&project.path, "Loja Nova", RenameOptions::default()).unwrap();
    assert_eq!(report.path, project.dir().join("Loja Nova.aylisproj"));
    assert!(!project.path.exists(), "o .aylisproj antigo saiu");
    let renamed = Project::open(&report.path).unwrap();
    assert_eq!(renamed.name, "Loja Nova");
    assert_eq!(renamed.identifier(), identifier, "o app no celular continua o mesmo");
    assert_eq!(renamed.package_name(), "loja_nova");
    assert_eq!(renamed.bin_name(), "loja_nova");
    let main = std::fs::read_to_string(crate_dir.join("src/main.rs")).unwrap();
    assert!(main.contains("loja_nova::app()"), "{main}");
    assert!(!main.contains("vendas::"), "{main}");

    // Gerar de novo não volta nada e não estranha o que mudou.
    codegen::generate(&renamed).unwrap();
    assert_eq!(Project::open(&report.path).unwrap().package_name(), "loja_nova");
    let _ = std::fs::remove_dir_all(base);
}

#[test]
fn a_new_identifier_follows_the_name_and_chosen_names_stay() {
    let base = temp("chosen");
    let project = create(&base, "Vendas", Language::Rust).unwrap();
    codegen::generate(&project).unwrap();
    // Um pacote escolhido no Cargo.toml (como o `noobs` do NoOBS) fica.
    let cargo = project.code_dir().join("Cargo.toml");
    let text = std::fs::read_to_string(&cargo).unwrap().replace("name = \"vendas\"", "name = \"meu_app\"");
    std::fs::write(&cargo, &text).unwrap();
    let main = project.code_dir().join("src/main.rs");
    std::fs::write(&main, std::fs::read_to_string(&main).unwrap().replace("vendas::", "meu_app::")).unwrap();

    let report = rename(&project.path, "Loja", RenameOptions { new_identifier: true }).unwrap();
    let renamed = Project::open(&report.path).unwrap();
    assert_eq!(renamed.package_name(), "meu_app");
    assert_eq!(std::fs::read_to_string(&cargo).unwrap(), text, "o Cargo.toml escolhido não muda");
    assert_eq!(renamed.identifier(), "dev.aylis.loja");
    assert!(report.kept.iter().any(|k| k.contains("meu_app")), "{:?}", report.kept);
    let _ = std::fs::remove_dir_all(base);
}

#[test]
fn other_languages_and_refusals() {
    let base = temp("python");
    let project = create(&base, "Vendas", Language::Python).unwrap();
    codegen::generate(&project).unwrap();
    // Outro .aylisproj com o nome novo na pasta: recusa sem mexer em nada.
    std::fs::write(project.dir().join("Loja.aylisproj"), "{}").unwrap();
    assert!(rename(&project.path, "Loja", RenameOptions::default()).is_err());
    assert!(project.path.exists());
    assert!(rename(&project.path, "Vendas", RenameOptions::default()).is_err(), "o mesmo nome");
    assert!(rename(&project.path, "a/b", RenameOptions::default()).is_err());
    std::fs::remove_file(project.dir().join("Loja.aylisproj")).unwrap();
    let report = rename(&project.path, "Loja", RenameOptions::default()).unwrap();
    assert_eq!(Project::open(&report.path).unwrap().name, "Loja");
    let _ = std::fs::remove_dir_all(base);
}
