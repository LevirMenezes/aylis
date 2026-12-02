//! O `OfficeConverter`: o provedor de documentos do `DocViewer`. O LibreOffice roda como
//! processo com os argumentos separados (o arquivo com nome fixo numa pasta só da conversão) e
//! com prazo; sem o programa, o provedor não oferece conversão e o visualizador segue sozinho.

use aylis_core::providers::{DocumentConverterProvider, Provided};
use aylis_core::{Component, Ui};
use aylis_providers::OfficeConverter;
use aylis_providers::office::{OFFICE_EXTENSIONS, convert, soffice, soffice_args};

#[test]
fn the_converter_offers_the_office_formats_and_runs_soffice_without_a_shell() {
    let converter = OfficeConverter::default();
    assert_eq!(converter.timeout, 60);
    assert!(matches!(converter.provided(), Some(Provided::DocumentConverter(_))));
    for ext in ["docx", "doc", "pptx", "xlsx", "odt"] {
        assert!(converter.extensions().iter().any(|e| e == ext), "{ext}");
    }
    // Os argumentos: cada um separado, o perfil próprio como URL, a saída e o arquivo por último.
    let dir = std::path::Path::new(r"C:\Temp\aylis-office-1");
    let args: Vec<String> = soffice_args(&dir.join("documento.docx"), dir, &dir.join("profile")).iter().map(|a| a.to_string_lossy().into_owned()).collect();
    assert_eq!(args[0], "--headless");
    assert!(args.contains(&"-env:UserInstallation=file:///C:/Temp/aylis-office-1/profile".to_string()), "{args:?}");
    let convert_at = args.iter().position(|a| a == "--convert-to").unwrap();
    assert_eq!(args[convert_at + 1], "pdf");
    assert_eq!(args.last().unwrap(), &dir.join("documento.docx").display().to_string());
    assert!(!args.iter().any(|a| a.contains("cmd") || a.contains('|') || a.contains('&')));

    // Sem o LibreOffice, nada de conversão (o visualizador lê sozinho); com ele, a conversão.
    assert_eq!(converter.pdf_conversion().is_some(), soffice().is_some());
    // Uma extensão de fora da lista nem chega ao programa; um programa que não existe falha
    // com erro, sem pânico, e a pasta temporária sai.
    assert!(convert(std::path::Path::new("soffice-que-nao-existe"), b"x", "exe", std::time::Duration::from_secs(1)).is_err());
    let missing = convert(std::path::Path::new("soffice-que-nao-existe"), b"x", "docx", std::time::Duration::from_secs(1));
    assert!(missing.unwrap_err().contains("LibreOffice"));
    assert!(OFFICE_EXTENSIONS.iter().all(|e| e.chars().all(|c| c.is_ascii_alphanumeric())));
}

/// Com o LibreOffice instalado, o DOCX de teste vira um PDF de verdade.
#[test]
fn an_installed_libreoffice_turns_a_docx_into_a_pdf() {
    let Some(program) = soffice() else {
        eprintln!("sem o LibreOffice nesta máquina: pulado");
        return;
    };
    let docx = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../aylis-docview/tests/data/sample.docx")).unwrap();
    let pdf = convert(&program, &docx, "docx", std::time::Duration::from_secs(120)).unwrap();
    assert!(pdf.starts_with(b"%PDF"));
}

/// O provedor entra pelo nome (o `provider` do `DocViewer` aponta para ele no form).
#[test]
fn the_converter_is_created_by_name() {
    let mut ui = Ui::new();
    ui.register_class::<OfficeConverter>("Providers");
    let id = ui.create("OfficeConverter", None).unwrap();
    ui.set_prop(id, "timeout", 5).unwrap();
    assert_eq!(ui.get::<OfficeConverter>(id).unwrap().timeout, 5);
}
