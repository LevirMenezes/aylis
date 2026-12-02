//! O `"base"` de um tema apontando para outro tema do projeto (`themes/`): a regra entre a
//! biblioteca e o projeto, a cadeia (a base da base), o ciclo e os caminhos recusados.

use std::collections::HashMap;

use aylis_core::Color;
use aylis_json::{ThemeBase, load_theme, load_theme_with, theme_base, theme_chain};

/// Os arquivos de um projeto de mentira, e quais foram lidos.
struct Project {
    files: HashMap<String, String>,
    read: Vec<String>,
}

impl Project {
    fn new(files: &[(&str, &str)]) -> Self {
        Project { files: files.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(), read: Vec::new() }
    }

    fn reader(&mut self) -> impl FnMut(&str) -> Option<String> + '_ {
        |path| {
            self.read.push(path.to_string());
            self.files.get(path).cloned()
        }
    }
}

const BRAND: &str = r##"{ "name": "Marca", "base": "Aylis Dark", "colors": { "primary": "#FF0000" } }"##;

#[test]
fn base_is_a_project_theme_with_or_without_json() {
    for base in ["marca", "marca.json", "marca.JSON"] {
        let mut p = Project::new(&[("themes/marca.json", BRAND)]);
        let json = format!(r##"{{ "name": "App", "base": "{base}", "colors": {{ "accent": "#00FF00" }} }}"##);
        let theme = load_theme_with(&json, Some("themes/app.json"), &mut p.reader()).unwrap_or_else(|e| panic!("{base}: {e}"));
        assert_eq!(theme.name, "App");
        assert_eq!(theme.color("primary"), Color::from_hex("#FF0000").unwrap(), "da base do projeto");
        assert_eq!(theme.color("accent"), Color::from_hex("#00FF00").unwrap(), "do próprio arquivo");
        assert!(theme.dark, "o escuro vem do Aylis Dark, a base da base");
        assert_eq!(p.read, ["themes/marca.json"]);
    }
}

#[test]
fn library_name_wins_unless_the_json_suffix_is_given() {
    assert_eq!(theme_base("Aylis Dark"), Ok(ThemeBase::Library("Aylis Dark".into())));
    assert_eq!(theme_base("Aylis Dark.json"), Ok(ThemeBase::File("themes/Aylis Dark.json".into())));
    assert_eq!(theme_base("marca"), Ok(ThemeBase::File("themes/marca.json".into())));

    // Um arquivo com o nome de um tema da biblioteca: sem `.json`, vale o da biblioteca.
    let file = r##"{ "name": "Falso", "colors": { "primary": "#123456" } }"##;
    let mut p = Project::new(&[("themes/Aylis Dark.json", file)]);
    let theme = load_theme_with(r#"{ "base": "Aylis Dark" }"#, None, &mut p.reader()).unwrap();
    assert!(theme.dark);
    assert!(p.read.is_empty(), "a biblioteca não lê o projeto");
    let theme = load_theme_with(r#"{ "base": "Aylis Dark.json" }"#, None, &mut p.reader()).unwrap();
    assert_eq!(theme.color("primary"), Color::from_hex("#123456").unwrap());
}

#[test]
fn chain_of_project_themes_is_followed_and_listed() {
    let middle = r##"{ "name": "Meio", "base": "marca", "radius": { "md": 11 } }"##;
    let mut p = Project::new(&[("themes/marca.json", BRAND), ("themes/meio.json", middle)]);
    let json = r#"{ "name": "Topo", "base": "meio" }"#;
    let theme = load_theme_with(json, Some("themes/topo.json"), &mut p.reader()).unwrap();
    assert_eq!(theme.color("primary"), Color::from_hex("#FF0000").unwrap());
    assert_eq!(theme.radius.get("md"), Some(&11.0));
    let chain = theme_chain(json, Some("themes/topo.json"), &mut p.reader()).unwrap();
    assert_eq!(
        chain,
        [ThemeBase::File("themes/meio.json".into()), ThemeBase::File("themes/marca.json".into()), ThemeBase::Library("Aylis Dark".into())]
    );
    let labels: Vec<&str> = chain.iter().map(ThemeBase::label).collect();
    assert_eq!(labels, ["meio", "marca", "Aylis Dark"]);
    assert!(theme_chain(BRAND, None, &mut p.reader()).unwrap().len() == 1);
    assert!(theme_chain(r#"{ "name": "Só" }"#, None, &mut p.reader()).unwrap().is_empty());
}

#[test]
fn cycle_is_refused_showing_the_chain() {
    let a = r#"{ "name": "A", "base": "b" }"#;
    let b = r#"{ "name": "B", "base": "a.json" }"#;
    let mut p = Project::new(&[("themes/a.json", a), ("themes/b.json", b)]);
    let e = load_theme_with(a, Some("themes/a.json"), &mut p.reader()).unwrap_err().to_string();
    assert!(e.contains("herança circular de temas: themes/a.json → themes/b.json → themes/a.json"), "{e}");
    let e = theme_chain(a, Some("themes/a.json"), &mut p.reader()).unwrap_err().to_string();
    assert!(e.contains("themes/a.json → themes/b.json → themes/a.json"), "{e}");
    // O próprio arquivo como base.
    let own = r#"{ "base": "a" }"#;
    let e = load_theme_with(own, Some("themes/a.json"), &mut Project::new(&[("themes/a.json", own)]).reader()).unwrap_err().to_string();
    assert!(e.contains("themes/a.json → themes/a.json"), "{e}");
}

#[test]
fn base_paths_outside_themes_are_refused() {
    for base in ["../segredo", "sub/marca", "sub\\marca", "C:/x", "/etc/x", "..json", ".oculto", "c:marca"] {
        let mut p = Project::new(&[]);
        let json = format!(r#"{{ "base": {} }}"#, serde_json::to_string(base).unwrap());
        let e = load_theme_with(&json, None, &mut p.reader()).unwrap_err().to_string();
        assert!(e.contains("sem pasta nem '..'"), "{base}: {e}");
        assert!(p.read.is_empty(), "{base}: nada é lido");
    }
}

#[test]
fn missing_project_base_and_load_theme_without_project() {
    let mut p = Project::new(&[]);
    let e = load_theme_with(r#"{ "base": "marca" }"#, None, &mut p.reader()).unwrap_err().to_string();
    assert!(e.contains("themes/marca.json") && e.contains("não existe no projeto"), "{e}");
    // Sem projeto, só a biblioteca (como antes).
    let e = load_theme(r#"{ "base": "marca" }"#).unwrap_err().to_string();
    assert!(e.contains("não existe na biblioteca"), "{e}");
    // Um erro dentro da base diz em que arquivo.
    let mut p = Project::new(&[("themes/marca.json", r#"{ "colors": { "primary": "vermelhoo" } }"#)]);
    let e = load_theme_with(r#"{ "base": "marca" }"#, None, &mut p.reader()).unwrap_err().to_string();
    assert!(e.contains("themes/marca.json"), "{e}");
}
