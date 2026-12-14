//! O ambiente do WebView (o relatório do Tabernáculo, W07): a cor de fundo, a pasta de dados e
//! os argumentos chegam à vista nativa, sem a depuração remota (abriria uma porta).

use aylis_controls::Form;
use aylis_core::{Align, Color, NativeView, Ui};
use aylis_webview::WebView;

#[test]
fn the_environment_reaches_the_native_view_without_remote_debugging() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("f", 400.0, 300.0));
    ui.show(form).unwrap();
    let web = ui.add(WebView::new("https://aylis.dev"), form);
    ui.control_mut(web).unwrap().set_align(Align::Client);
    ui.set_prop(web, "background_color", Color::rgb(0x12, 0x12, 0x12)).unwrap();
    ui.set_prop(web, "data_dir", "C:/dados/app").unwrap();
    ui.set_prop(web, "browser_args", "--autoplay-policy=no-user-gesture-required --remote-debugging-port=9222").unwrap();
    ui.layout();
    let slot = ui.native_views(form).into_iter().find(|s| s.id == web).unwrap();
    let NativeView::Web { background, data_dir, browser_args, .. } = slot.view;
    assert_eq!(background, Some(Color::rgb(0x12, 0x12, 0x12)));
    assert_eq!(data_dir, "C:/dados/app");
    assert_eq!(browser_args, "--autoplay-policy=no-user-gesture-required");
}

/// `scripts` desligado: a vista nativa nasce sem JavaScript (a plataforma recebe `scripts:
/// false`) e, no navegador, o `sandbox` do `<iframe>` perde o `allow-scripts` sem ficar vazio.
#[test]
fn turning_scripts_off_reaches_the_platform_and_the_iframe_sandbox() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    aylis_webview::register(&mut ui);
    let form = ui.add_root(Form::new("t", 400.0, 300.0));
    let web = ui.create("WebView", Some(form)).unwrap();
    ui.control_mut(web).unwrap().set_align(Align::Client);
    ui.set_prop(web, "html", "<p id=x>a</p><script>x.textContent='b'</script>").unwrap();
    ui.layout();
    let view = |ui: &Ui| ui.native_views(form).into_iter().find(|s| s.id == web).unwrap().view;
    let NativeView::Web { scripts, sandbox, generation: before, .. } = view(&ui);
    assert!(scripts && sandbox.is_empty(), "ligado por padrão");
    ui.set_prop(web, "sandbox", "allow-scripts allow-forms").unwrap();
    ui.set_prop(web, "scripts", false).unwrap();
    ui.layout();
    let NativeView::Web { scripts, sandbox, generation, .. } = view(&ui);
    assert!(!scripts);
    assert_eq!(sandbox, "allow-forms");
    assert!(generation > before, "a página carrega de novo");
    ui.set_prop(web, "sandbox", "").unwrap();
    ui.layout();
    let NativeView::Web { sandbox, .. } = view(&ui);
    assert_eq!(sandbox, "allow-same-origin", "nunca vazio (vazio tira o atributo)");
}
