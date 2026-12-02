//! O `system_roots` do `.aylisproj`: desligado por padrão (e não gravado); ligado, a partida
//! põe o TLS do HTTP do app nas raízes do sistema (`aylis_core::providers::system_roots`).

use aylis_core::Ui;
use aylis_project::*;

#[test]
fn the_project_turns_on_the_system_roots_at_startup() {
    let base = std::env::temp_dir().join(format!("aylis_system_roots_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let mut project = create(&base, "Loja", Language::Rust).unwrap();
    assert!(!project.system_roots);
    let saved = serde_json::to_string(&project).unwrap();
    assert!(!saved.contains("system_roots"), "o padrão não é gravado: {saved}");

    project.system_roots = true;
    project.save().unwrap();
    let reopened = Project::open(&project.path).unwrap();
    assert!(reopened.system_roots);
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    install(&mut ui, &reopened).unwrap();
    assert!(aylis_core::providers::system_roots());

    // Desligado de novo: a próxima partida volta às raízes embutidas.
    project.system_roots = false;
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    install(&mut ui, &project).unwrap();
    assert!(!aylis_core::providers::system_roots());
    let _ = std::fs::remove_dir_all(&base);
}
