//! Renomear um projeto: o `name` do `.aylisproj`, o próprio arquivo e, no código Rust, o
//! pacote e o executável que saíram do nome. Trocar só a chave `name` deixava o arquivo, o
//! pacote e o executável com o nome antigo, e mudava sem aviso o identificador do app no
//! celular (o padrão sai do nome): o app se instalava como outro, sem os dados do antigo.
//!
//! A pasta do projeto fica como está (o git, o OneDrive e os caminhos guardados apontam para
//! ela). As outras linguagens usam nomes fixos (`app`, `App`), e só os comentários do código
//! gerado citam o nome.

use std::path::{Path, PathBuf};

use crate::{Error, Language, Project, codegen};

/// O que o [`rename`] faz além de trocar o nome.
#[derive(Clone, Copy, Debug, Default)]
pub struct RenameOptions {
    /// Deixa o identificador do app (`com.empresa.app`) seguir o nome novo. Sem isso, um
    /// projeto sem identificador escolhido passa a ter o que já tinha, e o app publicado
    /// continua o mesmo no celular.
    pub new_identifier: bool,
}

/// O que mudou e o que ficou (para mostrar a quem renomeou).
#[derive(Clone, Debug, Default)]
pub struct RenameReport {
    /// O `.aylisproj` com o nome novo.
    pub path: PathBuf,
    pub changed: Vec<String>,
    pub kept: Vec<String>,
}

/// Confere o nome novo de um projeto: vira o nome do arquivo `.aylisproj`.
pub fn validate_name(name: &str) -> Result<(), Error> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("o nome do projeto está vazio".into());
    }
    if trimmed != name {
        return Err("o nome do projeto não pode começar nem terminar com espaço".into());
    }
    if name == "." || name == ".." || name.ends_with('.') {
        return Err(format!("\"{name}\" não serve de nome de arquivo"));
    }
    if let Some(c) = name.chars().find(|c| matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control()) {
        return Err(format!("o nome do projeto não pode ter \"{}\" (vira o nome do arquivo .aylisproj)", c.escape_default()));
    }
    Ok(())
}

/// Renomeia o projeto em `path` para `new_name`. O projeto não pode estar aberto com mudanças
/// por gravar (a IDE salva antes e abre de novo pelo [`RenameReport::path`]).
pub fn rename(path: &Path, new_name: &str, options: RenameOptions) -> Result<RenameReport, Error> {
    validate_name(new_name)?;
    let mut project = Project::open(path)?;
    let old_name = project.name.clone();
    if old_name == new_name {
        return Err(format!("o projeto já se chama \"{new_name}\""));
    }
    let target = project.dir().join(format!("{new_name}.aylisproj"));
    if target.exists() && !same_file(&target, path) {
        return Err(format!("já existe {} na pasta do projeto", target.display()));
    }
    let mut report = RenameReport { path: target.clone(), ..Default::default() };

    // O identificador do app no celular: fica o de antes, a não ser que se peça outro.
    if project.publish.identifier.is_empty() {
        if options.new_identifier {
            report.changed.push("o identificador do app segue o nome novo (no celular, ele se instala como outro app)".into());
        } else {
            project.publish.identifier = project.identifier();
            report.kept.push(format!("o identificador do app ({}), fixado no projeto para o app no celular continuar o mesmo", project.publish.identifier));
        }
    }
    if !project.publish.app_name.is_empty() {
        report.kept.push(format!("o nome do app publicado ({}), escolhido no projeto", project.publish.app_name));
    }

    // O Rust: o pacote, a biblioteca e o executável que saíram do nome antigo.
    let crate_dir = project.code_dir_of(Language::Rust);
    let cargo = crate_dir.join("Cargo.toml");
    let mut writes: Vec<(PathBuf, String)> = Vec::new();
    if let Ok(text) = std::fs::read_to_string(&cargo) {
        let (old_pkg, new_pkg) = (codegen::package_name(&old_name), codegen::package_name(new_name));
        let old_lib = project.lib_name();
        if project.package_name() != old_pkg {
            report.kept.push(format!("o pacote do Cargo ({}), escolhido no Cargo.toml", project.package_name()));
        } else if old_pkg != new_pkg {
            let mut text = text;
            for section in ["[package]", "[lib]", "[[bin]]"] {
                text = set_section_name(&text, section, &old_pkg, &new_pkg);
            }
            report.changed.push(format!("o pacote do Cargo: {old_pkg} → {new_pkg}"));
            if !project.output.name.trim().is_empty() {
                report.kept.push(format!("o nome do executável ({}), escolhido no projeto", project.output.name.trim()));
            }
            writes.push((cargo.clone(), text));
            // Quem usa a biblioteca pelo nome (o `main.rs`, os testes, os exemplos).
            let new_lib = new_pkg.replace('-', "_");
            if old_lib != new_lib {
                for file in rust_users(&crate_dir) {
                    let Ok(source) = std::fs::read_to_string(&file) else { continue };
                    let renamed = rename_crate_paths(&source, &old_lib, &new_lib);
                    if renamed != source {
                        writes.push((file, renamed));
                    }
                }
            }
        }
    }

    for (file, text) in &writes {
        std::fs::write(file, text).map_err(|e| format!("não consegui gravar {}: {e}", file.display()))?;
    }
    project.name = new_name.to_string();
    let old_path = project.path.clone();
    project.path = target.clone();
    project.save()?;
    if !same_file(&old_path, &target) {
        std::fs::remove_file(&old_path).map_err(|e| format!("gravei {}, mas não consegui apagar {}: {e}", target.display(), old_path.display()))?;
    }
    report.changed.insert(0, format!("o projeto: {old_name} → {new_name} ({})", target.file_name().and_then(|n| n.to_str()).unwrap_or_default()));
    Ok(report)
}

/// Os dois caminhos são o mesmo arquivo (no Windows, só a caixa das letras muda).
fn same_file(a: &Path, b: &Path) -> bool {
    a == b || (cfg!(windows) && a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase())
}

/// Troca o `name = "old"` das seções `section` de um `Cargo.toml` por `new` (as outras linhas e
/// os comentários ficam como estão).
fn set_section_name(text: &str, section: &str, old: &str, new: &str) -> String {
    let mut inside = false;
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            inside = trimmed == section;
        } else if inside {
            let value = trimmed.strip_prefix("name").map(str::trim_start).and_then(|r| r.strip_prefix('=')).map(|v| v.trim().trim_matches('"').trim_matches('\''));
            if value == Some(old) {
                out.push_str(&line.replacen(old, new, 1));
                continue;
            }
        }
        out.push_str(line);
    }
    out
}

/// Os fontes do crate que usam a biblioteca pelo nome: o `main.rs`, os de `src/bin`, `tests`,
/// `examples` e `benches`.
fn rust_users(crate_dir: &Path) -> Vec<PathBuf> {
    let mut files = vec![crate_dir.join("src").join("main.rs")];
    let mut stack: Vec<PathBuf> = ["src/bin", "tests", "examples", "benches"].iter().map(|d| crate_dir.join(d)).collect();
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                files.push(path);
            }
        }
    }
    files.retain(|f| f.is_file());
    files
}

/// Troca o caminho `old::...` (e o `use old;`) por `new`, só onde `old` é a palavra inteira.
fn rename_crate_paths(source: &str, old: &str, new: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut rest = source;
    while let Some(at) = rest.find(old) {
        let before = rest[..at].chars().next_back();
        let after = &rest[at + old.len()..];
        let word = !before.is_some_and(|c| c.is_alphanumeric() || c == '_');
        let path = after.starts_with("::") || after.trim_start().starts_with(';');
        out.push_str(&rest[..at]);
        out.push_str(if word && path { new } else { old });
        rest = after;
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_name_lines_of_the_sections_change() {
        let cargo = "[package]\nname = \"vendas\"\nversion = \"1.0.0\"\n\n[lib]\npath = \"src/lib.rs\"\n\n[[bin]]\nname = \"vendas\"\npath = \"src/main.rs\"\n\n[dependencies]\nvendas_util = \"1\"\n";
        let mut text = cargo.to_string();
        for section in ["[package]", "[lib]", "[[bin]]"] {
            text = set_section_name(&text, section, "vendas", "loja");
        }
        assert_eq!(text, cargo.replace("name = \"vendas\"", "name = \"loja\""));
    }

    #[test]
    fn crate_paths_are_renamed_as_whole_words() {
        let source = "fn main() -> Result<(), aylis::Error> {\n    vendas::app()?.run()\n}\nuse vendas;\nlet x = minhas_vendas::y; // vendas sem caminho\n";
        let renamed = rename_crate_paths(source, "vendas", "loja");
        assert_eq!(renamed, "fn main() -> Result<(), aylis::Error> {\n    loja::app()?.run()\n}\nuse loja;\nlet x = minhas_vendas::y; // vendas sem caminho\n");
    }

    #[test]
    fn names_that_cannot_be_files_are_refused() {
        for bad in ["", " Vendas", "Vendas.", "a/b", "a:b", "..", "a*b"] {
            assert!(validate_name(bad).is_err(), "{bad:?}");
        }
        for good in ["Vendas", "Vendas Web", "Loja-2", "Café"] {
            assert!(validate_name(good).is_ok(), "{good:?}");
        }
    }
}
