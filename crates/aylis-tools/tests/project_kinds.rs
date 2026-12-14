//! Os tipos de projeto compilados e executados como o Executar da IDE (`aylis_tools::run`): o
//! console roda o `on_create` e termina sozinho quando não há mais nada agendado; o serviço, como
//! console, roda o `on_start`, pede para parar e roda o `on_stop`; a biblioteca é carregada pelo
//! `aylis-tool load-library`, que chama a função exportada. Com o Aylis deste repositório (o
//! padrão dos projetos novos é o do crates.io, sem a mudança em teste).

use aylis_project::{Language, Project, ProjectKind, create_kind};
use aylis_tools::Target;
use aylis_tools::process::{Control, Event, LineKind};
use aylis_tools::run::{Options, run};

fn project(kind: ProjectKind, name: &str) -> Project {
    let base = std::env::temp_dir().join(format!("aylis_project_kinds_{}_{}", kind.key(), std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let mut project = create_kind(&base, name, Language::Rust, kind).unwrap();
    project.sdk = aylis_project::codegen::aylis_root().to_string();
    project.save().unwrap();
    aylis_project::codegen::generate(&project).unwrap();
    project
}

/// Troca o corpo de um handler do esqueleto (`let _ = (ui, sender);`) por `body`.
fn handler_body(project: &Project, handler: &str, body: &str) {
    let file = project.code_dir().join("src/forms/principal.rs");
    let text = std::fs::read_to_string(&file).unwrap();
    let at = text.find(&format!("fn {handler}(")).unwrap_or_else(|| panic!("sem o handler {handler}:\n{text}"));
    let stub = "let _ = (ui, sender);";
    let rel = text[at..].find(stub).expect("o corpo do esqueleto");
    let text = format!("{}{}{}", &text[..at + rel], body, &text[at + rel + stub.len()..]);
    std::fs::write(&file, text).unwrap();
}

/// Executa como a IDE e devolve as linhas do programa (e a mensagem final).
fn execute(project: &Project) -> (Result<String, String>, Vec<String>) {
    let mut lines = Vec::new();
    let mut tool = Vec::new();
    let result = run(project, &Options::new(Target::Desktop), &Control::new(), &mut |e| match e {
        Event::Line(line, LineKind::Program | LineKind::ProgramError) => lines.push(line),
        Event::Line(line, _) => tool.push(line),
        Event::Diagnostic(d) => tool.push(format!("{d:?}")),
        _ => {}
    });
    if result.is_err() {
        eprintln!("{}", tool.join("\n"));
    }
    (result, lines)
}

#[test]
fn the_console_runs_without_a_window_and_ends_when_idle() {
    let project = project(ProjectKind::Console, "Console");
    handler_body(&project, "dm_principal_create", "let _ = sender;\n        println!(\"ola do console\");\n        ui.set_timeout(100, |_| println!(\"depois do timer\"));");
    let (result, lines) = execute(&project);
    assert_eq!(result.as_deref(), Ok("Programa terminou."), "{lines:?}");
    // O `set_timeout` rodou: o laço esperou o que estava agendado e terminou sozinho.
    assert_eq!(lines, ["ola do console", "depois do timer"]);
    let _ = std::fs::remove_dir_all(project.dir());
}

#[test]
fn the_service_runs_as_a_console_with_start_and_stop() {
    let project = project(ProjectKind::Service, "Servico");
    handler_body(&project, "svc_events_start", "let _ = sender;\n        println!(\"comecou\");\n        ui.set_timeout(100, aylis::service::stop);");
    handler_body(&project, "svc_events_stop", "let _ = (ui, sender);\n        println!(\"parou\");");
    let (result, lines) = execute(&project);
    assert_eq!(result.as_deref(), Ok("Programa terminou."), "{lines:?}");
    assert_eq!(lines, ["comecou", "parou"]);
    let _ = std::fs::remove_dir_all(project.dir());
}

#[test]
fn the_library_is_loaded_and_the_exported_function_is_called() {
    let mut project = project(ProjectKind::Library, "Biblioteca");
    // Uma função exportada a mais (a do esqueleto abre o form, que precisa de tela).
    let lib = project.code_dir().join("src/lib.rs");
    let mut text = std::fs::read_to_string(&lib).unwrap();
    text.push_str("\n#[unsafe(no_mangle)]\npub extern \"C\" fn hello() -> i32 {\n    aylis::library::call(|| {\n        let app = app()?;\n        println!(\"ola da biblioteca: {}\", app.project.name);\n        Ok(())\n    })\n}\n\n#[unsafe(no_mangle)]\npub extern \"C\" fn fails() -> i32 {\n    aylis::library::call(|| Err(\"recusado\".into()))\n}\n");
    std::fs::write(&lib, text).unwrap();
    project.output.entry = "hello".into();
    project.save().unwrap();
    let (result, lines) = execute(&project);
    assert_eq!(result.as_deref(), Ok("Programa terminou."), "{lines:?}");
    assert_eq!(lines, ["ola da biblioteca: Biblioteca"]);
    // O erro da função chega com a mensagem do `last_error` e o código.
    project.output.entry = "fails".into();
    project.save().unwrap();
    let (result, lines) = execute(&project);
    assert!(result.as_deref().is_ok_and(|r| r.contains("código 1")), "{result:?} {lines:?}");
    assert!(lines.iter().any(|l| l.contains("fails: recusado")), "{lines:?}");
    let _ = std::fs::remove_dir_all(project.dir());
}
