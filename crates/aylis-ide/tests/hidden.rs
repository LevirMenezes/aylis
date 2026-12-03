//! No designer, os componentes escondidos (`visible = false`) aparecem translúcidos, selecionados
//! ou não (o padrão). Com Exibir → Mostrar componentes escondidos desligado, não aparecem nem
//! ocupam lugar, a não ser selecionados.

use aylis_ide::document::Document;
use serde_json::json;

#[test]
fn hidden_components_appear_only_when_selected_with_the_option_off() {
    let layout = json!({ "aylis": 1, "root": { "class": "Form", "name": "frmTeste", "width": 400, "height": 300, "padding": 0, "children": [
        { "class": "Panel", "name": "pnlLado", "align": "right", "width": 100, "visible": false,
          "children": [ { "class": "Button", "name": "btnDentro", "align": "top" } ] },
        { "class": "Panel", "name": "pnlCorpo", "align": "client" }
    ] } });
    let mut doc = Document::from_json(&layout.to_string()).unwrap();
    doc.show_hidden = false;
    doc.sync_reveal();
    let lado = doc.ui.find_in(doc.root, "pnlLado").unwrap();
    let dentro = doc.ui.find_in(doc.root, "btnDentro").unwrap();
    let corpo = doc.ui.find_in(doc.root, "pnlCorpo").unwrap();
    let shown = |doc: &Document, id| doc.ui.control(id).unwrap().visible();
    // Escondido: não aparece e o corpo ocupa a largura toda, como no app.
    assert!(!shown(&doc, lado));
    assert_eq!(doc.ui.bounds(corpo).unwrap().width, 400.0);
    // Selecionado (ou algo dentro dele): aparece para editar.
    doc.select(Some(dentro));
    assert!(shown(&doc, lado));
    assert_eq!(doc.ui.bounds(corpo).unwrap().width, 300.0);
    doc.select(Some(corpo));
    assert!(!shown(&doc, lado));
    // Mostrar todos.
    doc.show_hidden = true;
    doc.sync_reveal();
    assert!(shown(&doc, lado));
    doc.show_hidden = false;
    doc.sync_reveal();
    // O arquivo continua com o painel escondido.
    let saved = aylis_json::save_value(&doc.ui, doc.root).unwrap();
    assert_eq!(saved["root"]["children"][0]["visible"], json!(false));
    // Ligar pelo Object Inspector mostra na hora.
    doc.set_prop(lado, "visible", &json!(true)).unwrap();
    assert!(shown(&doc, lado));
}

/// O padrão: o escondido continua no designer (translúcido) depois de perder a seleção, como
/// quando estava selecionado, e o form gravado continua com ele escondido.
#[test]
fn hidden_components_stay_visible_after_losing_the_selection() {
    let layout = json!({ "aylis": 1, "root": { "class": "Form", "name": "frmTeste", "width": 400, "height": 300, "padding": 0, "children": [
        { "class": "Panel", "name": "pnlLado", "align": "right", "width": 100, "visible": false },
        { "class": "Panel", "name": "pnlCorpo", "align": "client" }
    ] } });
    let mut doc = Document::from_json(&layout.to_string()).unwrap();
    let lado = doc.ui.find_in(doc.root, "pnlLado").unwrap();
    let corpo = doc.ui.find_in(doc.root, "pnlCorpo").unwrap();
    let shown = |doc: &Document, id| doc.ui.control(id).unwrap().visible();
    assert!(doc.show_hidden, "o padrão mostra os escondidos");
    assert!(shown(&doc, lado), "aparece sem estar selecionado");
    doc.select(Some(lado));
    assert!(shown(&doc, lado));
    doc.select(Some(corpo));
    assert!(shown(&doc, lado), "continua depois de perder a seleção");
    assert_eq!(doc.ui.bounds(corpo).unwrap().width, 300.0, "e ocupa o lugar dele, como quando selecionado");
    let saved = aylis_json::save_value(&doc.ui, doc.root).unwrap();
    assert_eq!(saved["root"]["children"][0]["visible"], json!(false), "o arquivo continua com ele escondido");
}
