//! O PDF do `DocViewer` é lido e medido fora da thread da tela (`async_load`, ligado por padrão):
//! o `load` volta na hora, o `on_load` avisa o fim, e o `page_count` espera a contagem real (sem
//! travar para sempre quando o arquivo falha).

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use aylis_core::*;
use aylis_docview::DocViewer;

fn data(name: &str) -> String {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data").join(name).display().to_string()
}

fn viewer(ui: &mut Ui, file: String) -> (ComponentId, Rc<RefCell<Vec<String>>>) {
    let viewer = ui.add_root(DocViewer::new(file));
    let events = Rc::new(RefCell::new(Vec::new()));
    let seen = events.clone();
    ui.on(viewer, "on_load", move |_, _, _| seen.borrow_mut().push("on_load".into()));
    let seen = events.clone();
    ui.on(viewer, "on_error", move |_, _, args| seen.borrow_mut().push(format!("on_error: {}", args.text().unwrap_or_default())));
    (viewer, events)
}

/// Roda o que a thread postou até `done` valer (ou 10 s).
fn wait(ui: &mut Ui, done: impl Fn(&Ui) -> bool) {
    let start = Instant::now();
    while !done(ui) && start.elapsed() < Duration::from_secs(10) {
        ui.process_posted();
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn the_pdf_loads_off_the_ui_thread_and_tells_when_it_is_done() {
    let mut ui = Ui::new();
    let (id, events) = viewer(&mut ui, data("sample.pdf"));
    assert!(ui.get::<DocViewer>(id).unwrap().async_load, "assíncrono por padrão");
    DocViewer::load(&mut ui, id);
    // O `load` voltou sem o documento: ele está sendo lido em outra thread.
    assert!(ui.get::<DocViewer>(id).unwrap().loading(), "o PDF ainda carregando");
    assert!(events.borrow().is_empty(), "{:?}", events.borrow());
    // O `page_count` espera a contagem real, mesmo antes do fim chegar à tela.
    let expected = aylis_docview::pdf::page_sizes(&std::fs::read(data("sample.pdf")).unwrap()).unwrap().len();
    assert!(expected > 0);
    assert_eq!(ui.get::<DocViewer>(id).unwrap().page_count(), expected);
    wait(&mut ui, |_| !events.borrow().is_empty());
    assert_eq!(*events.borrow(), vec!["on_load".to_string()]);
    assert!(!ui.get::<DocViewer>(id).unwrap().loading());
    assert_eq!(ui.get::<DocViewer>(id).unwrap().page_count(), expected);
}

#[test]
fn a_broken_pdf_fails_through_on_error_and_page_count_does_not_hang() {
    let dir = std::env::temp_dir().join(format!("aylis_pdf_async_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let broken = dir.join("quebrado.pdf");
    std::fs::write(&broken, b"isto nao e um PDF").unwrap();
    let mut ui = Ui::new();
    let (id, events) = viewer(&mut ui, broken.display().to_string());
    DocViewer::load(&mut ui, id);
    // A falha também solta o `page_count`: 0, sem travar.
    assert_eq!(ui.get::<DocViewer>(id).unwrap().page_count(), 0);
    wait(&mut ui, |_| !events.borrow().is_empty());
    let got = events.borrow().clone();
    assert!(got.len() == 1 && got[0].starts_with("on_error: O arquivo está corrompido"), "{got:?}");
    assert!(ui.get::<DocViewer>(id).unwrap().error().is_some());
    assert_eq!(ui.get::<DocViewer>(id).unwrap().error_kind, aylis_docview::DocErrorKind::Corrupt);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn async_load_off_reads_the_pdf_on_the_spot() {
    let mut ui = Ui::new();
    let (id, events) = viewer(&mut ui, data("sample.pdf"));
    ui.set_prop(id, "async_load", false).unwrap();
    DocViewer::load(&mut ui, id);
    assert!(!ui.get::<DocViewer>(id).unwrap().loading());
    assert_eq!(*events.borrow(), vec!["on_load".to_string()], "o fim avisado na hora");
    assert!(ui.get::<DocViewer>(id).unwrap().page_count() > 0);
}
