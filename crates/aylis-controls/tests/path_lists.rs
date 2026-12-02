//! Os caminhos de vários arquivos escolhidos no `OpenDialog` chegam como lista no `on_select`
//! (um `;` no nome não parte o caminho).

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls::*;
use aylis_core::platform::{FileDialogOptions, FileDialogService};
use aylis_core::*;

struct Picks(Vec<String>);

impl FileDialogService for Picks {
    fn show(&mut self, _options: FileDialogOptions, done: Box<dyn FnOnce(Vec<String>) + Send>) {
        done(self.0.clone());
    }
}

#[test]
fn the_open_dialog_sends_the_chosen_paths_as_a_list() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let paths = vec![r"C:\fotos\praia;verão.jpg".to_string(), r"C:\fotos\b.png".to_string()];
    ui.services_mut().file_dialogs = Some(Box::new(Picks(paths.clone())));
    let form = ui.add_root(Form::new("frmFotos", 400.0, 300.0));
    let dialog = ui.add(OpenDialog::default(), form);
    ui.set_prop(dialog, "multiple", true).unwrap();
    let got = Rc::new(RefCell::new(None));
    let seen = got.clone();
    ui.on(dialog, "on_select", move |_, _, args| *seen.borrow_mut() = Some(args.clone()));
    OpenDialog::execute(&mut ui, dialog);
    ui.process_posted();
    ui.process_events();
    let args = got.borrow().clone().expect("on_select");
    assert_eq!(args, EventArgs::List(paths.clone()), "a lista, sem juntar com `;`");
    let typed: Vec<String> = EventValue::from_args(&args).unwrap();
    assert_eq!(typed, paths);
    assert_eq!(ui.get_prop(dialog, "file_name").unwrap(), PropValue::String(paths[0].clone()), "o primeiro no `file_name`");
}

/// A `FileDropZone` avisa os arquivos que passam por cima e os recusados pelo filtro como
/// lista (um `;` no nome não parte o caminho).
#[test]
fn the_drop_zone_sends_the_hovering_and_the_rejected_paths_as_lists() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("frmSoltar", 400.0, 300.0));
    let zone = ui.add(FileDropZone::default(), form);
    ui.control_mut(zone).unwrap().set_rect(0.0, 0.0, 200.0, 200.0);
    ui.set_prop(zone, "filter", "Imagens|*.png").unwrap();
    let got = Rc::new(RefCell::new(Vec::new()));
    for event in ["on_file_enter", "on_reject"] {
        let g = got.clone();
        ui.on(zone, event, move |_, _, args| g.borrow_mut().push((event, args.clone())));
    }
    ui.show(form).unwrap();
    ui.layout();
    let paths = vec!["/f/a;b.png".to_string(), "/f/c.pdf".to_string()];
    ui.files_hover(form, PointF::new(50.0, 50.0), Some(paths.clone()));
    ui.drop_files(form, PointF::new(50.0, 50.0), paths);
    ui.process_events();
    let got = got.borrow();
    assert!(got.contains(&("on_file_enter", EventArgs::List(vec!["/f/a;b.png".into()]))), "{got:?}");
    assert!(got.contains(&("on_reject", EventArgs::List(vec!["/f/c.pdf".into()]))), "{got:?}");
}
