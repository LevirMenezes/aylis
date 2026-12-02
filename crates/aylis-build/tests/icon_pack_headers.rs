//! O pacote que o `build.rs` monta com os ícones citados só no código (`add_icons`) mantém os
//! cabeçalhos `# stroke:` e `# fill-rule:` e a coluna da espessura.

#[test]
fn icons_added_from_the_full_pack_keep_the_headers_and_the_width_column() {
    let full = "# aylis-icons 1\n# title: Traço\n# license: MIT\n# view: 0 0 24 24\n# stroke: 1.5\n# fill-rule: evenodd\n#| a licença\nseta\tM5 12h14\nfina\tM4 4L20 20\t0.5\nfora\tM1 1L2 2\n";
    let (text, absent) = aylis_build::add_icons(None, full, &["seta", "fina", "nenhum"]);
    assert_eq!(absent, ["nenhum"]);
    assert!(text.contains("# stroke: 1.5\n") && text.contains("# fill-rule: evenodd\n"), "{text}");
    assert!(text.contains("seta\tM5 12h14\n") && text.contains("fina\tM4 4L20 20\t0.5\n") && !text.contains("fora"), "{text}");

    // Sobre o subconjunto que o app já leva: os cabeçalhos dele ficam, e o ícone novo entra com
    // a coluna.
    let subset = "# aylis-icons 1\n# view: 0 0 24 24\n# stroke: 1.5\n# fill-rule: evenodd\nseta\tM5 12h14\n";
    let (text, absent) = aylis_build::add_icons(Some(subset), full, &["fina"]);
    assert!(absent.is_empty());
    assert!(text.starts_with(subset), "{text}");
    assert!(text.ends_with("fina\tM4 4L20 20\t0.5\n"), "{text}");
}
