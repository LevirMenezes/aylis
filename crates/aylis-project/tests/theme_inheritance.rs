//! O tema do projeto que parte de outro tema do projeto (`"base": "marca"`): o `resolve_theme`
//! segue a cadeia, o texto para o app vai resolvido, e o hot reload refaz o tema quando muda um
//! tema de que ele depende (não só o próprio arquivo).

use std::path::PathBuf;
use std::time::{Duration, Instant};

use aylis_core::{Color, Ui};
use aylis_project::*;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aylis_theme_inheritance_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Um projeto com `themes/marca.json` (parte do Aylis Dark) e `themes/app.json` (parte da
/// marca), usando o `app.json`.
fn project(name: &str) -> (PathBuf, Project) {
    let base = temp(name);
    let mut project = create(&base, "Temas", Language::Rust).unwrap();
    std::fs::create_dir_all(project.file("themes")).unwrap();
    brand(&project, "#FF0000");
    std::fs::write(project.file("themes/app.json"), r##"{ "name": "App", "base": "marca", "colors": { "accent": "#00FF00" } }"##).unwrap();
    project.theme = "themes/app.json".into();
    project.save().unwrap();
    (base, project)
}

fn brand(project: &Project, primary: &str) {
    let text = format!(r##"{{ "name": "Marca", "base": "Aylis Dark", "colors": {{ "primary": "{primary}" }} }}"##);
    std::fs::write(project.file("themes/marca.json"), text).unwrap();
}

#[test]
fn resolve_theme_follows_project_bases() {
    let (base, project) = project("resolve");
    let files = Files::Dir(project.dir());
    let theme = resolve_theme(&project, &files).unwrap();
    assert_eq!(theme.color("primary"), Color::from_hex("#FF0000").unwrap());
    assert_eq!(theme.color("accent"), Color::from_hex("#00FF00").unwrap());
    assert!(theme.dark);
    let chain: Vec<String> = theme_inheritance(&files, "themes/app.json").unwrap().iter().map(|b| b.label().to_string()).collect();
    assert_eq!(chain, ["marca", "Aylis Dark"]);

    // O texto para o app aberto vai sem `base` e dá o mesmo tema.
    let flat = theme_for_app(&files, "themes/app.json").unwrap();
    assert!(!flat.contains("\"base\""), "{flat}");
    let again = aylis_json::load_theme(&flat).unwrap();
    assert_eq!(again.color("primary"), theme.color("primary"));
    assert_eq!(again.dark, theme.dark);
    // Sem base no projeto, o próprio arquivo.
    assert_eq!(theme_for_app(&files, "themes/marca.json").unwrap(), std::fs::read_to_string(project.file("themes/marca.json")).unwrap());

    // Um ciclo vira erro com a cadeia.
    std::fs::write(project.file("themes/marca.json"), r#"{ "base": "app" }"#).unwrap();
    let e = resolve_theme(&project, &files).unwrap_err();
    assert!(e.contains("themes/app.json → themes/marca.json → themes/app.json"), "{e}");
    std::fs::remove_dir_all(&base).unwrap();
}

#[test]
fn hot_reload_rebuilds_theme_when_its_base_changes() {
    let (base, project) = project("hot_reload");
    let mut ui = Ui::new();
    ui.set_theme(resolve_theme(&project, &Files::Dir(project.dir())).unwrap());
    hot_reload(&mut ui, &project);
    // Só a base muda: o tema do projeto (que parte dela) é refeito.
    std::thread::sleep(Duration::from_millis(50));
    brand(&project, "#0000FF");
    let blue = Color::from_hex("#0000FF").unwrap();
    let start = Instant::now();
    while ui.theme().color("primary") != blue && start.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(50));
        ui.process_posted();
    }
    assert_eq!(ui.theme().color("primary"), blue, "o tema não foi refeito com a base nova");
    assert_eq!(ui.theme().color("accent"), Color::from_hex("#00FF00").unwrap(), "o próprio arquivo continua valendo");
    std::fs::remove_dir_all(&base).unwrap();
}
