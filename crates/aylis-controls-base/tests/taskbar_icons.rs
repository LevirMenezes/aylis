//! Os ícones dos botões da miniatura do `Taskbar` vêm dos assets do app (como os do
//! `TrayIcon`), e não só de um caminho no disco.

use aylis_controls_base::{Form, Taskbar};
use aylis_core::*;
use aylis_core::platform::ResourceService;

/// Os assets do app: só um ícone, que não existe no disco.
struct Assets;

impl ResourceService for Assets {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        (path == "assets/images/play.png").then(|| vec![1, 2, 3])
    }
}

#[test]
fn the_thumb_button_icon_comes_from_the_app_assets() {
    let mut ui = Ui::new();
    ui.services_mut().resources = Some(Box::new(Assets));
    let f = ui.add_root(Form::new("frmTeste", 300.0, 200.0));
    let taskbar = ui.add(Taskbar::default(), f);
    ui.set_prop(taskbar, "buttons", r#"[{"icon":"assets/images/play.png","hint":"Tocar"},{"icon":"","hint":"Sem ícone"}]"#).unwrap();
    let specs = ui.taskbars();
    let (_, _, spec) = specs.iter().find(|(id, _, _)| *id == taskbar).expect("o Taskbar");
    assert_eq!(spec.buttons.len(), 2);
    assert_eq!(spec.buttons[0].icon.as_deref(), Some(&vec![1, 2, 3]), "o ícone dos assets");
    assert_eq!(spec.buttons[0].tooltip, "Tocar");
    assert!(spec.buttons[1].icon.is_none());
}
