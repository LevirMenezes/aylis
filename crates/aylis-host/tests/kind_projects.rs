//! Console e serviço nas outras linguagens: cria o projeto do tipo, põe no handler gerado um
//! texto escrito no stdout (o `print` do usuário), gera, compila pelo `aylis-tools` e roda pelo
//! aylis-host, sem janela.
//!
//! - **Console:** o `on_create` do DataModule escreve e o programa termina sozinho (a tela e o
//!   backend parados: o `ping`/`pong`), com o texto na saída.
//! - **Serviço:** o `on_start` escreve e manda `close`; o `on_stop` roda mesmo assim, uma vez, e
//!   escreve também.
//!
//! Linguagens sem a ferramenta na máquina são puladas, como em `language_projects.rs`.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use aylis_project::{Language, ProjectKind, codegen};
use aylis_tools::{Control, hostlang};

/// As linhas do corpo, na linguagem: escrever `text` no stdout e, com `close`, fechar o programa.
fn body(lang: Language, text: &str, close: bool) -> String {
    let (print, quit, indent) = match lang {
        Language::Python => (format!("print(\"{text}\", flush=True)"), "aylis.send(\"close\")", "    "),
        Language::TypeScript => (format!("console.log(\"{text}\");"), "aylis.send(\"close\");", "    "),
        Language::CSharp => (format!("System.Console.WriteLine(\"{text}\");"), "aylis.Send(\"close\");", "        "),
        Language::Java => (format!("System.out.println(\"{text}\");"), "aylis.send(\"close\");", "        "),
        Language::Go => (format!("fmt.Println(\"{text}\")"), "app.Send(\"close\", nil)", "\t"),
        Language::Cpp => (format!("std::cout << \"{text}\" << std::endl;"), "app.send(\"close\");", "    "),
        Language::Pascal => (format!("WriteLn('{text}'); Flush(Output);"), "Aylis.Send('close');", "  "),
        Language::Rust => unreachable!(),
    };
    let mut out = format!("{indent}{print}\n");
    if close {
        out.push_str(&format!("{indent}{quit}\n"));
    }
    out
}

/// Põe `lines` no começo do corpo do handler `handler` no fonte `text`.
fn fill(lang: Language, text: &str, handler: &str, lines: &str) -> String {
    // A implementação (no Pascal, a do método, não a declaração na classe).
    let at = match lang {
        Language::Pascal => text.find(&format!(".{handler}(")),
        _ => text.find(&format!("{handler}(")),
    }
    .unwrap_or_else(|| panic!("{}: o handler {handler} não está no fonte\n{text}", lang.name()));
    let open = match lang {
        Language::Python => ":\n",
        Language::Pascal => "begin\n",
        _ => "{\n",
    };
    let start = at + text[at..].find(open).unwrap_or_else(|| panic!("{}: o corpo de {handler}\n{text}", lang.name())) + open.len();
    let mut out = format!("{}{lines}{}", &text[..start], &text[start..]);
    // O `pass` do corpo vazio do Python sai.
    if lang == Language::Python {
        let rest = start + lines.len();
        if out[rest..].starts_with("    pass\n") {
            out.replace_range(rest..rest + "    pass\n".len(), "");
        }
    }
    // O Go precisa do `fmt`.
    if lang == Language::Go && !out.contains("\"fmt\"") {
        out = out.replacen("package forms\n", "package forms\n\nimport \"fmt\"\n", 1);
    }
    out
}

/// Cria, gera, preenche os handlers e compila: o projeto e o comando do backend.
fn prepare(lang: Language, kind: ProjectKind, base: &Path, handlers: &[(&str, String)]) -> Option<(aylis_project::Project, Vec<String>)> {
    // O Python roda o fonte (o `python -u src/main.py` do Executar); as outras compilam.
    let tc = if lang == Language::Python {
        let Some((python, _)) = aylis_tools::env::python() else {
            eprintln!("Python: sem o Python, pulado");
            return None;
        };
        Err(python)
    } else {
        match hostlang::find(lang) {
            Ok(tc) => Ok(tc),
            Err(_) => {
                eprintln!("{}: sem compilador, pulado", lang.name());
                return None;
            }
        }
    };
    let _ = std::fs::remove_dir_all(base);
    std::fs::create_dir_all(base).unwrap();
    let project = aylis_project::create_kind(base, "Tarefa", lang, kind).unwrap();
    codegen::generate(&project).unwrap();
    let source = codegen::form_source(&project, "dmPrincipal").unwrap();
    let mut text = std::fs::read_to_string(&source).unwrap();
    for (handler, lines) in handlers {
        text = fill(lang, &text, handler, lines);
    }
    std::fs::write(&source, &text).unwrap();
    // Gerar de novo não perde o que o usuário escreveu.
    codegen::generate(&project).unwrap();
    assert_eq!(std::fs::read_to_string(&source).unwrap(), text, "{}: gerar de novo manteve o código", lang.name());
    let backend = match tc {
        Err(python) => vec![python, "-u".into(), "src/main.py".into()],
        Ok(tc) => {
            let out = project.dir().join(".aylis/build");
            let mut lines = Vec::new();
            hostlang::build(&project, &tc, &out, false, &Control::default(), &mut |e| lines.push(format!("{e:?}")))
                .unwrap_or_else(|e| panic!("{}: compilação: {e}\n{}", lang.name(), lines.join("\n")))
        }
    };
    Some((project, backend))
}

/// Roda o aylis-host com o projeto, com prazo: a saída e o erro.
fn run(lang: Language, project: &aylis_project::Project, backend: &[String]) -> (String, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_aylis-host"))
        .current_dir(project.code_dir())
        .arg("--project")
        .arg(&project.path)
        .arg("--")
        .args(backend)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        if child.try_wait().unwrap().is_some() {
            break;
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            let output = child.wait_with_output().unwrap();
            panic!("{}: não terminou em 120 s\n{}\n{}", lang.name(), String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let output = child.wait_with_output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    assert!(output.status.success(), "{}: o host falhou\n{stdout}\n{stderr}", lang.name());
    (stdout, stderr)
}

fn base(lang: Language, kind: &str) -> PathBuf {
    std::env::temp_dir().join(format!("aylis_kind_{kind}_{}_{}", lang.name().replace(['#', '+', ' '], "x"), std::process::id()))
}

fn console(lang: Language) {
    let dir = base(lang, "console");
    let Some((project, backend)) = prepare(lang, ProjectKind::Console, &dir, &[("dm_principal_create", body(lang, "ola do console", false))]) else { return };
    let (stdout, stderr) = run(lang, &project, &backend);
    assert!(stdout.contains("ola do console"), "{}: o print do on_create na saída\n{stdout}\n{stderr}", lang.name());
    assert!(!stderr.contains("linha inválida"), "{}: o print é saída do programa, não linha inválida\n{stderr}", lang.name());
    let _ = std::fs::remove_dir_all(&dir);
}

fn service(lang: Language) {
    let dir = base(lang, "service");
    let handlers = [("svc_events_start", body(lang, "servico comecou", true)), ("svc_events_stop", body(lang, "servico parou", false))];
    let Some((project, backend)) = prepare(lang, ProjectKind::Service, &dir, &handlers) else { return };
    let (stdout, stderr) = run(lang, &project, &backend);
    assert!(stdout.contains("servico comecou"), "{}: o on_start\n{stdout}\n{stderr}", lang.name());
    assert_eq!(stdout.matches("servico parou").count(), 1, "{}: o on_stop uma vez, mesmo fechando por conta própria\n{stdout}\n{stderr}", lang.name());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn python_console() {
    console(Language::Python);
}

#[test]
fn python_service() {
    service(Language::Python);
}

#[test]
fn typescript_console() {
    console(Language::TypeScript);
}

#[test]
fn typescript_service() {
    service(Language::TypeScript);
}

#[test]
fn csharp_console() {
    console(Language::CSharp);
}

#[test]
fn csharp_service() {
    service(Language::CSharp);
}

#[test]
fn java_console() {
    console(Language::Java);
}

#[test]
fn java_service() {
    service(Language::Java);
}

#[test]
fn go_console() {
    console(Language::Go);
}

#[test]
fn go_service() {
    service(Language::Go);
}

#[test]
fn cpp_console() {
    console(Language::Cpp);
}

#[test]
fn cpp_service() {
    service(Language::Cpp);
}

#[test]
fn pascal_console() {
    console(Language::Pascal);
}

#[test]
fn pascal_service() {
    service(Language::Pascal);
}

/// A biblioteca só existe em Rust: nas outras, o projeto é recusado com o motivo.
#[test]
fn the_library_is_refused_outside_rust() {
    let dir = std::env::temp_dir().join(format!("aylis_kind_library_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for lang in [Language::Python, Language::TypeScript, Language::CSharp, Language::Java, Language::Go, Language::Cpp, Language::Pascal] {
        let error = aylis_project::create_kind(&dir, "Biblioteca", lang, ProjectKind::Library).err().unwrap_or_else(|| panic!("{}: a biblioteca devia ser recusada", lang.name()));
        assert!(error.to_string().contains("só em Rust"), "{}: {error}", lang.name());
    }
    let _ = std::fs::remove_dir_all(&dir);
}
