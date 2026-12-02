//! O "Importar SVG" com um ícone só de traço (estilo Lucide: `fill="none"`, `stroke` e
//! `stroke-width`): a linha do pacote do app ganha a coluna da espessura, na grade de 24.

use aylis_project::*;

#[test]
fn a_stroke_only_svg_becomes_a_stroke_icon_with_its_width_on_the_24_grid() {
    let base = std::env::temp_dir().join(format!("aylis_stroke_svg_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let project = create(&base, "Loja", Language::Rust).unwrap();
    // Num `viewBox` de 48, o traço de 3 vira 1,5 na grade de 24.
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round"><path d="M10 24h28"/><circle cx="24" cy="24" r="16"/></svg>"#;
    assert_eq!(assets::import_svg(&project, "Seta Fina", svg).unwrap(), "app:seta-fina");
    let text = std::fs::read_to_string(project.dir().join("assets/icons/app.txt")).unwrap();
    let line = text.lines().find(|l| l.starts_with("seta-fina\t")).expect("a linha do ícone");
    let columns: Vec<&str> = line.split('\t').collect();
    assert_eq!(columns.len(), 3, "{line}");
    assert_eq!(columns[2], "1.5");
    assert!(columns[1].starts_with("M5 12L19 12"), "{line}");

    let pack = aylis_core::icons::parse_pack(&text).unwrap();
    let icon = pack.icon("seta-fina").unwrap();
    assert!(icon.fill.is_empty() && !icon.stroke.is_empty());
    assert_eq!((icon.size, icon.stroke_width), (24.0, 1.5));

    // Traços de espessuras diferentes: a mais comum; o `transform` escala a espessura.
    let mixed = r#"<svg viewBox="0 0 24 24" fill="none" stroke="black"><g transform="scale(0.5)"><path d="M0 0L48 48" stroke-width="4"/><path d="M48 0L0 48" stroke-width="4"/></g><path d="M0 12h24" stroke-width="1"/></svg>"#;
    assert_eq!(assets::import_svg(&project, "x", mixed).unwrap(), "app:x");
    let text = std::fs::read_to_string(project.dir().join("assets/icons/app.txt")).unwrap();
    assert!(text.lines().any(|l| l.starts_with("x\t") && l.ends_with("\t2")), "{text}");

    // Um SVG preenchido continua sem a coluna (o ícone de antes).
    let filled = r#"<svg viewBox="0 0 24 24"><path d="M4 4h16v16H4Z"/></svg>"#;
    assets::import_svg(&project, "cheio", filled).unwrap();
    let text = std::fs::read_to_string(project.dir().join("assets/icons/app.txt")).unwrap();
    let line = text.lines().find(|l| l.starts_with("cheio\t")).unwrap();
    assert_eq!(line.split('\t').count(), 2, "{line}");
    let _ = std::fs::remove_dir_all(&base);
}
