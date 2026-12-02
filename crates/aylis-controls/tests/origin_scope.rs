//! O que flutua fora do lugar declarado (o Popover aberto na raiz do form, o `content`
//! emprestado a um item de menu) continua no escopo de onde veio: os handlers, o nome e a
//! instância do frame embutido valem, e o frame repetido abre o seu sem nome duplicado.

use aylis_controls::*;
use aylis_core::instances::form_handler;
use aylis_core::*;

struct FraLinha {
    clicks: u32,
    popover: ComponentId,
}

impl FraLinha {
    fn excluir_click(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        self.clicks += 1;
    }
}

/// O `fraLinha`: um botão que abre o Popover, o Popover com um botão de excluir e um menu cujo
/// item mostra um botão do frame.
struct Factory;

impl aylis_core::platform::FormFactory for Factory {
    fn create_form(&mut self, ui: &mut Ui, name: &str) -> std::result::Result<ComponentId, String> {
        let form = ui.add_root(Form::new(name, 300.0, 120.0));
        ui.set_name(form, name).map_err(|e| e.to_string())?;
        let more = ui.add(Button::new("…"), form);
        ui.set_name(more, "btnMais").map_err(|e| e.to_string())?;
        ui.control_mut(more).unwrap().set_rect(10.0, 10.0, 40.0, 30.0);
        let popover = ui.add(Popover::default(), form);
        ui.set_name(popover, "popAcoes").map_err(|e| e.to_string())?;
        let delete = ui.add(Button::new("Excluir"), popover);
        ui.set_name(delete, "btnExcluir").map_err(|e| e.to_string())?;
        ui.set_prop(delete, "on_click", "excluir_click").map_err(|e| e.to_string())?;
        let menu = ui.add(PopupMenu::default(), form);
        ui.set_name(menu, "mnuLinha").map_err(|e| e.to_string())?;
        let item = ui.add(MenuItem::new("Apagar"), menu);
        let erase = ui.add(Button::new("Apagar"), form);
        ui.set_name(erase, "btnApagar").map_err(|e| e.to_string())?;
        ui.control_mut(erase).unwrap().set_visible(false);
        ui.set_prop(erase, "on_click", "excluir_click").map_err(|e| e.to_string())?;
        ui.set_prop(item, "content", PropValue::Component(Some(erase))).map_err(|e| e.to_string())?;
        ui.bind_form(form)?;
        Ok(form)
    }

    fn form_names(&self) -> Vec<String> {
        vec!["fraLinha".into()]
    }
}

fn setup() -> (Ui, ComponentId, [ComponentId; 2]) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    ui.register_form_class("fraLinha", |ui, form| {
        let popover = ui.find_in(form, "popAcoes").ok_or("sem popAcoes")?;
        Ok(Box::new(FraLinha { clicks: 0, popover }))
    });
    ui.register_handler("fraLinha.excluir_click", form_handler(FraLinha::excluir_click));
    ui.services_mut().forms = Some(Box::new(Factory));
    let main = ui.add_root(Form::new("frmPrincipal", 600.0, 400.0));
    ui.set_name(main, "frmPrincipal").unwrap();
    // O frame embutido duas vezes: `fraLinha` e `fraLinha2`, com os handlers do `fraLinha`.
    let created = [0, 1].map(|_| ui.create_form_instance("fraLinha").unwrap());
    let frames = [0, 1].map(|i| {
        let frame = created[i];
        ui.set_parent(frame, Some(main)).unwrap();
        ui.control_mut(frame).unwrap().set_rect(0.0, 150.0 * i as f32, 300.0, 120.0);
        frame
    });
    ui.show(main).unwrap();
    ui.layout();
    (ui, main, frames)
}

fn clicks(ui: &Ui, frame: ComponentId) -> u32 {
    ui.form_instance::<FraLinha>(frame).unwrap().clicks
}

#[test]
fn the_popover_of_a_repeated_frame_keeps_the_frame_scope() {
    let (mut ui, main, frames) = setup();
    for &frame in &frames {
        let popover = ui.find_in(frame, "popAcoes").unwrap();
        let anchor = ui.find_in(frame, "btnMais").unwrap();
        Popover::popup(&mut ui, popover, anchor).expect("o segundo frame abre o seu sem nome duplicado");
        assert_eq!(ui.parent(popover), Some(main), "o desenho é na raiz do form");
    }
    for (i, &frame) in frames.iter().enumerate() {
        let popover = ui.form_instance::<FraLinha>(frame).unwrap().popover;
        assert_eq!(ui.find_in(frame, "popAcoes"), Some(popover), "o nome continua no frame");
        let delete = ui.find_in(frame, "btnExcluir").unwrap();
        assert_eq!(ui.form_of(delete), frame);
        assert_eq!(ui.path_of(delete), format!("frmPrincipal.{}.btnExcluir", ui.name(frame).unwrap()));
        ui.fire(delete, "on_click", &EventArgs::None);
        ui.process_events();
        assert_eq!(clicks(&ui, frame), 1, "o clique chega ao handler do frame {i}");
        // O acesso tipado do form acha a instância do frame a partir do botão que flutua.
        let found = std::rc::Rc::new(std::cell::Cell::new(None));
        let f = found.clone();
        assert!(ui.with_form::<FraLinha>(delete, move |me, _| f.set(Some(me.popover))));
        assert_eq!(found.get(), Some(popover));
    }
    assert!(ui.find_in(main, "popAcoes").is_none(), "o form de fora não ganha o nome");
}

#[test]
fn the_menu_item_content_of_a_frame_keeps_the_frame_scope() {
    let (mut ui, main, frames) = setup();
    for (i, &frame) in frames.iter().enumerate() {
        let menu = ui.find_in(frame, "mnuLinha").unwrap();
        let erase = ui.find_in(frame, "btnApagar").unwrap();
        PopupMenu::popup(&mut ui, menu, PointF::new(20.0, 20.0));
        assert_ne!(ui.parent(erase), Some(frame), "emprestado ao menu aberto");
        assert_eq!(ui.form_of(erase), frame);
        assert_eq!(ui.find_in(frame, "btnApagar"), Some(erase));
        ui.fire(erase, "on_click", &EventArgs::None);
        ui.process_events();
        assert_eq!(clicks(&ui, frame), 1, "o clique chega ao handler do frame {i}");
        ui.invoke(menu, "close", &[]).unwrap();
        ui.process_posted();
        assert_eq!(ui.parent(erase), Some(frame), "devolvido ao frame");
        assert_eq!(ui.origin_scope(erase), None, "a origem sai ao devolver");
    }
    assert!(ui.find_in(main, "btnApagar").is_none());
}
