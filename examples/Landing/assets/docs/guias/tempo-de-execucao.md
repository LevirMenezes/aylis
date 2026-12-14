# Em tempo de execução: componentes, propriedades, eventos e dados

Tudo passa pelo `Ui`. Um componente é identificado por um `ComponentId` (um
"ponteiro seguro": depois de liberado, o id antigo não aponta para mais nada e as
consultas devolvem `None` ou erro).

## Achar componentes

Num projeto, use o acesso tipado gerado pela IDE (`self.edtNome`, `frmClientes.btnSalvar`):
um nome errado é erro de compilação. O `ui.find`/`find_in`/`find_path` abaixo é para código
fora de um projeto (testes, ferramentas, componentes criados em execução).

```rust
// Pelo nome, dentro de um form (os nomes são únicos por form).
let form = ui.find("frmClientes").unwrap();
let edt = ui.find_in(form, "edtNome").unwrap();

// Por caminho: form.componente
let btn = ui.find_path("frmClientes.btnSalvar").unwrap();

// Navegar na árvore
let pai = ui.parent(edt);
for &filho in ui.children(form) { /* ... */ }
let form_do_controle = ui.form_of(btn);
let classe = ui.class_name(btn);            // Some("Button")
```

Num handler do projeto, o `sender` chega já na classe de quem disparou
(`sender: crate::generated::Button`); numa closure (`ui.on`), é o `ComponentId`, e o form vem
de `ui.form_of(sender)`.

## Ler e trocar propriedades

Há dois jeitos, e os dois valem para qualquer componente.

### Pelo nome (como o Object Inspector, o JSON e o protocolo remoto)

```rust
ui.set_prop(edt, "text", "Maria")?;
ui.set_prop(btn, "enabled", false)?;
ui.set_prop(painel, "align", PropValue::Enum("left".into()))?;  // enum: pelo nome
ui.set_prop(lbl, "color", Color::rgb(220, 38, 38))?;
ui.set_prop(btn, "style", "danger")?;                            // subtipo (variante)
ui.set_prop(painel, "theme", "Aylis Dark")?;                       // tema do painel e dos filhos
ui.set_prop(btn, "hint", "Salva o cadastro")?;                    // dica

let texto = ui.get_prop(edt, "text")?;          // PropValue::String("Maria")
let lista = ui.prop_infos(edt);                 // nome, tipo e categoria de cada propriedade
```

`set_prop` valida o tipo (`Error::TypeMismatch`) e o nome (`Error::UnknownProperty`),
repinta e refaz o layout quando precisa, e avisa o componente (`property_changed`).
Números convertem entre si (`10`, `10.0`, `10i64`).

### Pelo tipo (Rust, com o compilador conferindo)

```rust
if let Some(e) = ui.get_mut::<Edit>(edt) {
    e.text = "Maria".into();
    e.placeholder = "Nome completo".into();
}
let nota = ui.get::<NumberBox>(nb).map(|n| n.value);

// Posição, tamanho, alinhamento, visibilidade... (o ControlBase de qualquer controle)
ui.control_mut(btn).unwrap().set_visible(false).set_width(120.0);   // já refaz o layout do form
```

O `get_mut` e o `control_mut` avisam o `Ui` sozinhos: o layout do form é refeito e o
controle repintado. Só o que a pintura lê de fora do `Ui` (um dado compartilhado, o que chega
de outra thread) precisa de um pedido de pintura, e o pedido vai para o menor pedaço que mudou:

| Pedido | Repinta | Quando |
|---|---|---|
| `ui.damage(id)` | só o controle | o dado de um controle mudou (o gráfico, o relógio de uma célula) |
| `ui.repaint_window(self.form.id)` | a janela do form, inteira | muda muita coisa da janela de uma vez |
| `ui.request_repaint()` | **todas** as janelas, inteiras | o que é de todas: o tema, o zoom, os ícones |

Um `request_repaint` num relógio de 100 ms repinta 10 vezes por segundo também as janelas
paradas. A verificação do projeto (`aylis-tool check`, o Executar da IDE) avisa quando o código
de um form chama o `request_repaint`.

## Criar e liberar em tempo de execução

```rust
let b = ui.add(Button::new("Novo"), painel);                 // pelo tipo
let c = ui.create("Button.icon", Some(painel))?;             // pelo nome (com subtipo)
ui.control_mut(b).unwrap().set_align(Align::Left).set_width(100.0);
ui.set_name(b, "btnNovo")?;
ui.set_parent(b, Some(outro_painel))?;                       // mudar de pai
ui.free(b);                                                  // libera ele e os filhos
```

## Eventos

```rust
// Clique
ui.on_click(btn, |ui, sender| {
    let form = ui.form_of(sender);
    let nome = ui.find_in(form, "edtNome").and_then(|e| ui.get::<Edit>(e)).map(|e| e.text.clone());
    toast(ui, &format!("Salvo: {}", nome.unwrap_or_default()));
});

// Qualquer evento, com os argumentos
ui.on(edt, "on_change", |ui, sender, args| {
    if let EventArgs::Value(PropValue::String(texto)) = args {
        let _ = ui.set_prop(sender, "hint", texto.as_str());
    }
});

// Pelo nome do handler: o form diz "on_click": "btn_salvar_click" e o código registra.
ui.register_handler("btn_salvar_click", |ui, sender, _args| { /* ... */ });

// Disparar à mão, como se o usuário tivesse clicado
ui.click(btn);
```

Os handlers do projeto ficam em `rust/src/forms/<form>.rs`, como métodos da struct do form.
A IDE acrescenta o esqueleto de um handler novo no fim do `impl`; o registro e o acesso
tipado ficam em `rust/generated/` (somente leitura, refeito a cada "Gerar código").

## Forms

```rust
let f = FrmClientes::create(ui)?;          // cria a partir do form (o mesmo que ui.create_form("frmClientes"))
ui.show(f)?;
ui.show_modal(f, |ui, result| {             // modal com retorno (como ShowModal)
    if result == ModalResult::Ok { /* ... */ }
})?;
ui.close(f);
ui.show_modal_in(f, self.pnlPagina.id, |ui, result| { /* ... */ })?; // modal só na página
```

- **Modal de uma parte da tela:** `ui.show_modal_in(form, contêiner, |ui, r| ...)` põe o form por
  cima do contêiner (a página de uma aba), centrado e com o fundo escurecido (o estilo
  `ModalVeil` do tema), e só ele fica bloqueado: as outras abas e janelas continuam respondendo.
  O teclado fica no form (o Tab dá a volta nele), o Esc cancela, e o retorno é o mesmo do
  `show_modal`. Vai junto com a página quando a aba é arrancada para outra janela e fecha como
  `Cancel` quando o form de fora fecha. No protocolo, o `show_modal` com `container`.

- **A janela:** o `on_show` vem antes de a janela existir; o `on_window_created` vem quando ela já
  existe (no Windows, com o HWND em `aylis::platform::win::hwnd`).
- **Dona e principal:** `ui.show_owned(f, None)` mostra sem dona (a janela não fica presa nem
  minimiza junto com outra). O principal é o `main_form` do projeto, mesmo que outro form apareça
  antes.
- **Fechar:** `close_action = free` libera o form depois de fechar (o padrão, `hide`, só esconde).
  De dentro de um handler do próprio componente, use `ui.free_later(id)`.
- **Aparecer:** `activate_on_show = false` mostra sem tirar o foco de quem tem. A `position` aceita
  os cantos da área útil (`top_left`, `top_right`, `bottom_left`, `bottom_right`), e a tela cheia
  (`window_state = full_screen`) vai para o monitor da propriedade `monitor`.
- **Minimizar:** o `on_minimize` e o `on_restore` avisam; `ui.is_minimized(f)` responde.
- **Quadros:** `frame_rate` limita a janela (0 = a taxa do monitor dela); cada janela segue o
  monitor em que está.
  O `max_paint_rate` limita só o que muda sem a entrada do usuário (vídeo, timers, animações),
  juntando as mudanças numa pintura; a entrada continua pintando na hora.
- **Teclas:** o Button com `default_button` recebe o Enter que nenhum controle usou; com
  `cancel_button`, o Esc. `aylis_core::shortcut_text("ctrl+s")` escreve `Ctrl+S` para mostrar.
- **DPI:** no Windows, o winit liga o DPI por monitor (`PER_MONITOR_AWARE_V2`, ou o V1 nos
  Windows 10 antigos) ao criar o laço; o Aylis desenha na escala de cada monitor e refaz o
  layout quando a janela passa para outro. O app não precisa de manifesto nem de chamada própria;
  um manifesto com outro modo vale mais que o do winit.
- **Encerrar:** o `on_terminate` do `ApplicationEvents` vem quando o laço acaba. Com um `TrayIcon`
  visível, o app continua rodando sem nenhum form aberto (o "Fechar" da bandeja chama
  `ui.request_close()`).

## Tema

```rust
ui.set_theme(Theme::dark());                       // troca tudo
ui.set_prop(barra, "theme", "Aylis Dark")?;         // só a barra e os filhos
ui.theme_mut().mix("Button", "Marca");             // todos os botões com o tema "Marca"
ui.register_theme(meu_tema);                       // acrescenta à biblioteca
let cor = ui.theme_of(btn).color("primary");       // com qual tema o controle é pintado
```

## Dados

Os dados ficam num `ClientDataSet` (em memória). Os controles DB* se ligam a ele por um
`DataSource`. Para ler e alterar, pegue um `DataSet`, que é um "cursor" sobre os registros:

```rust
use aylis::prelude::*;

let cds = ui.find("cdsClientes").unwrap();
let mut ds = data_set(&mut ui, cds);

// Carregar (do backend: banco, API, arquivo)
ds.load_rows(vec![
    vec![1.into(), "Maria".into(), true.into()],
    vec![2.into(), "João".into(), false.into()],
])?;
// ou uma lista de objetos JSON: ds.load_json(&serde_json::from_str(&texto)?)?

// Navegar e ler
ds.first()?;
while !ds.eof() {
    let nome = ds.text("nome")?;           // formatado (máscara, display_format)
    let ativo = ds.value("ativo")?;        // Value::Bool(true)
    ds.next()?;
}
ds.locate("id", 2)?;                       // posiciona

// Alterar (os controles ligados da tela acompanham)
ds.edit()?;
ds.set_text("nome", "Maria da Silva")?;    // como se o usuário digitasse (valida)
ds.set_value("ativo", false)?;
ds.post()?;

ds.append()?;
ds.set_value("nome", "Ana")?;
ds.post()?;

// Filtro e ordem
ds.set_filter("ativo and nome like 'M%'")?;
ds.set_index("nome")?;

// Mandar as alterações ao backend (delta) e aplicar a resposta
let alteracoes = ds.delta()?;              // inclusões, alterações e exclusões
ds.on_apply(|changes| {
    // gravar no banco e responder registro a registro
    changes.iter().map(|c| ApplyResult::ok(c.reference)).collect()
});
ds.apply_updates()?;
```

Para só ler, sem precisar de `&mut Ui`, use `view(&ui, cds)`.

Eventos do conjunto de dados, como `before_post`, `after_scroll` e `on_new_record`:

```rust
data_set(&mut ui, cds)
    .on_before_post(|ui, cds| {
        let nome = view(ui, cds).text("nome").unwrap_or_default();
        if nome.trim().is_empty() { Err("Informe o nome".into()) } else { Ok(()) }
    })
    .on_after_scroll(|_ui, _cds| Ok(()));
```

Os campos (`Field`) são componentes filhos do `ClientDataSet`, com propriedades como
`label`, `required`, `display_format`, `edit_mask`, `read_only`, `lookup` e `calculated`.
Eles também são lidos e trocados com `ui.set_prop(campo, "label", "Nome")`.

## Python e outras linguagens

O mesmo modelo funciona por protocolo: o processo da tela (`aylis-host`) mostra os forms e
o seu código em Python (ou qualquer linguagem que fale JSON por pipe ou WebSocket) comanda
(`clients/python/aylis_client.py`):

```python
# python/src/forms/clientes.py: o handler ligado no form ("on_click": "btn_salvar_click")
def btn_salvar_click(aylis, sender: "Button"):
    frmClientes.lblStatus.text = f"Salvo: {frmClientes.edtNome.text}"
```

O projeto em outra linguagem tem o mesmo acesso tipado (`frmClientes.edtNome.text`), gerado
pela IDE; o `aylis.call`/`aylis.send` do `aylis_client.py` fica para quem fala o protocolo
direto.
