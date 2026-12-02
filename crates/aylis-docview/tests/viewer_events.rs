//! O `DocViewer` avisa a página e o zoom (`on_page_change`, `on_zoom_change`) pela roda e pelos
//! métodos, mostra o indicador de página só com o `page_indicator`, dá o tipo do erro
//! (`error_kind`) com a mensagem sem o caminho, e mostra o PDF de um provedor de documentos.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use aylis_core::pages::{Op, RecordingCanvas};
use aylis_core::providers::{DocumentConverterProvider, PdfConversion, Provided};
use aylis_core::*;
use aylis_docview::{DocErrorKind, DocViewer};

fn data(name: &str) -> String {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data").join(name).display().to_string()
}

/// O visualizador com o arquivo, lido na hora, e o registro dos eventos.
fn viewer(ui: &mut Ui, file: &str) -> (ComponentId, Rc<RefCell<Vec<String>>>) {
    let viewer = ui.add_root(DocViewer::new(file));
    ui.control_mut(viewer).unwrap().set_rect(0.0, 0.0, 400.0, 300.0);
    ui.set_prop(viewer, "async_load", false).unwrap();
    let events = Rc::new(RefCell::new(Vec::new()));
    for name in ["on_load", "on_error", "on_page_change", "on_zoom_change"] {
        let seen = events.clone();
        ui.on(viewer, name, move |_, _, args| {
            let value = match args {
                EventArgs::None => String::new(),
                EventArgs::Text(t) => t.clone(),
                other => format!("{other:?}"),
            };
            seen.borrow_mut().push(format!("{name}: {value}"));
        });
    }
    ui.layout();
    (viewer, events)
}

/// Um dente da roda no meio do visualizador.
fn wheel(ui: &mut Ui, id: ComponentId, dy: f32, ctrl: bool) {
    let modifiers = Modifiers { ctrl, ..Default::default() };
    ui.wheel(id, WheelEvent { position: PointF::new(200.0, 150.0), delta: PointF::new(0.0, dy), modifiers, touch: false, lines: true });
}

#[test]
fn the_page_and_the_zoom_are_told_by_the_wheel_and_the_methods() {
    let mut ui = Ui::new();
    let (id, events) = viewer(&mut ui, &data("sample.pdf"));
    DocViewer::load(&mut ui, id);
    assert_eq!(*events.borrow(), ["on_load: "]);
    assert!(ui.get::<DocViewer>(id).unwrap().page_indicator, "ligado por padrão");
    events.borrow_mut().clear();

    // O método vai à segunda página.
    ui.invoke(id, "go_to_page", &[PropValue::Int(1)]).unwrap();
    assert_eq!(ui.invoke(id, "current_page", &[]).unwrap(), PropValue::Int(1));
    assert_eq!(events.borrow().iter().filter(|e| e.starts_with("on_page_change")).count(), 1, "{:?}", events.borrow());
    // De volta pela roda (a página muda de novo, avisada).
    events.borrow_mut().clear();
    for _ in 0..40 {
        wheel(&mut ui, id, 120.0, false);
    }
    assert_eq!(ui.invoke(id, "current_page", &[]).unwrap(), PropValue::Int(0));
    assert_eq!(events.borrow().iter().filter(|e| e.starts_with("on_page_change")).count(), 1, "{:?}", events.borrow());
    // O zoom pela roda com Ctrl e pelo método.
    events.borrow_mut().clear();
    wheel(&mut ui, id, 120.0, true);
    ui.invoke(id, "zoom_out", &[]).unwrap();
    let zooms: Vec<String> = events.borrow().iter().filter(|e| e.starts_with("on_zoom_change")).cloned().collect();
    assert_eq!(zooms.len(), 2, "{:?}", events.borrow());
    assert_eq!(ui.invoke(id, "page_count", &[]).unwrap(), PropValue::Int(2));
}

#[test]
fn the_page_indicator_can_be_turned_off() {
    let pill = |indicator: bool| {
        let mut ui = Ui::new();
        let (id, _) = viewer(&mut ui, &data("sample.pdf"));
        DocViewer::load(&mut ui, id);
        ui.set_prop(id, "page_indicator", indicator).unwrap();
        let mut canvas = RecordingCanvas::new(None);
        ui.paint(id, &mut canvas);
        canvas.ops.iter().any(|op| matches!(op, Op::Text { text, .. } if text == "1 / 2"))
    };
    assert!(pill(true), "o indicador com a página e o total");
    assert!(!pill(false), "o indicador some sem o page_indicator");
}

#[test]
fn the_error_kind_comes_with_a_message_without_the_path() {
    let mut ui = Ui::new();
    let missing = std::env::temp_dir().join("aylis_pasta_secreta").join("contrato.pdf").display().to_string();
    let (id, events) = viewer(&mut ui, &missing);
    DocViewer::load(&mut ui, id);
    assert_eq!(ui.get::<DocViewer>(id).unwrap().error_kind, DocErrorKind::NotFound);
    let got = events.borrow().clone();
    assert_eq!(got, ["on_error: O arquivo não foi encontrado."]);
    assert!(!got[0].contains("aylis_pasta_secreta"), "sem o caminho");
    // A extensão que ninguém lê.
    ui.set_prop(id, "file", "manual.pptx").unwrap();
    DocViewer::load(&mut ui, id);
    assert_eq!(ui.get::<DocViewer>(id).unwrap().error_kind, DocErrorKind::Unsupported);
    // O arquivo estragado.
    let broken = std::env::temp_dir().join(format!("aylis_viewer_events_{}.xlsx", std::process::id()));
    std::fs::write(&broken, b"PK isto nao e uma planilha").unwrap();
    ui.set_prop(id, "file", broken.display().to_string()).unwrap();
    DocViewer::load(&mut ui, id);
    assert_eq!(ui.get::<DocViewer>(id).unwrap().error_kind, DocErrorKind::Corrupt);
    // Abriu: volta a `none`.
    ui.set_prop(id, "file", data("sample.xlsx")).unwrap();
    DocViewer::load(&mut ui, id);
    assert_eq!(ui.get::<DocViewer>(id).unwrap().error_kind, DocErrorKind::None);
    let _ = std::fs::remove_file(&broken);
}

/// Um provedor de teste que "converte" qualquer `.pptx` no PDF de exemplo.
struct FakeConverter;

impl Component for FakeConverter {
    fn class_name(&self) -> &'static str {
        "FakeConverter"
    }

    fn provided(&self) -> Option<Provided<'_>> {
        Some(Provided::DocumentConverter(self))
    }
}

impl DocumentConverterProvider for FakeConverter {
    fn extensions(&self) -> Vec<String> {
        vec!["pptx".into()]
    }

    fn pdf_conversion(&self) -> Option<PdfConversion> {
        let pdf = std::fs::read(data("sample.pdf")).unwrap();
        Some(Arc::new(move |_bytes: &[u8], ext: &str| if ext == "pptx" { Ok(pdf.clone()) } else { Err("não".into()) }))
    }
}

#[test]
fn a_document_provider_turns_what_it_converts_into_a_pdf() {
    let dir = std::env::temp_dir().join(format!("aylis_viewer_provider_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let slides = dir.join("aula.pptx");
    std::fs::write(&slides, b"slides").unwrap();
    let mut ui = Ui::new();
    let (id, events) = viewer(&mut ui, &slides.display().to_string());
    let converter = ui.add_root(FakeConverter);
    ui.set_prop(id, "provider", PropValue::Component(Some(converter))).unwrap();
    DocViewer::load(&mut ui, id);
    assert_eq!(*events.borrow(), ["on_load: "]);
    assert_eq!(ui.get::<DocViewer>(id).unwrap().page_count(), 2, "o PDF convertido");
    let _ = std::fs::remove_dir_all(&dir);
}
