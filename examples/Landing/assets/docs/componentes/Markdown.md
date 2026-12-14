# Markdown

![Markdown](img/Markdown.png)

Mostra texto em Markdown com as cores e fontes do tema: títulos, listas, tabelas, código realçado, imagens e links, com seleção e cópia.

**Paleta:** Additional · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Exemplo: Mostrar a prévia enquanto se escreve

O texto do `Memo` vai para o `text` do `Markdown` a cada mudança: títulos, listas e código aparecem formatados ao lado.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmMarkdownPreview",
    "caption": "Anotações",
    "height": 360,
    "padding": 16,
    "children": [
      {
        "class": "Memo",
        "name": "mmoFonte",
        "on_change": "mmo_fonte_change",
        "width": 300,
        "align": "left"
      },
      {
        "class": "Markdown",
        "name": "mdPrevia",
        "align": "client",
        "margins": [8, 0, 0, 0]
      }
    ]
  }
}
```

E o código dele:

```rust
use aylis::prelude::*;

use crate::generated::FrmMarkdownPreview;

impl FrmMarkdownPreview {
    pub fn mmo_fonte_change(&mut self, ui: &mut Ui, _sender: crate::generated::Memo, texto: String) {
        self.mdPrevia.set_text(ui, texto);
    }
}
```

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `editor_look` | Código como no editor | lógico | Os blocos de código com a cara do editor (liga o `EditorCode` com as duas de baixo). |
| `code_theme` | Tema do código | texto | O tema de cores dos blocos com a cara do editor (vazio: o do app). |
| `code_language` | Linguagem do código | texto | A linguagem dos blocos sem linguagem na cerca (`rust`, `python`...). |
| `code_header` | Faixa do código | lógico | A faixa em cima de cada bloco de código, com a linguagem (ou "code") e o "Copiar", que vira "Copiado!" por 2 s (o estilo `Markdown.code_header` do tema). |
| `code_max_height` | Altura máxima do código | número | Acima desta altura (> 0), o código fica recolhido, com um degradê e a faixa "Expandir código" (aberto: "Recolher código"). 0: inteiro, como sempre. |
| `code_previews` | Prévias do código | lógico | O bloco `md` formatado e o `csv`/`tsv` como tabela, com o botão para ver o código e o "Copiar" do original. |
| `code_scroll` | Rolar o código de lado | lógico | A linha longa do código rola de lado (a roda com Shift, ou a de lado), em vez de terminar em "…". |
| `code_renderer_header` | Faixa nos blocos do app | lógico | Os blocos que o app desenha ganham a faixa com a linguagem, o "Copiar" e o "Código"/"Visualizar" para ver o original (o padrão). Desligado: só a área do componente. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `highlight_mode` | Modo de destaque | um de: `phrase`, `words` | Como o `highlight` acha o texto: a frase inteira ou cada termo. |
| `selectable` | Selecionável | lógico | O texto pode ser selecionado e copiado (o padrão). Desligado: sem seleção e sem foco. |
| `spans` | Trechos com estilo | lista de textos (separados por `;`) | Os esquemas de link que viram trecho com estilo (`mention` em `[Ana](mention:42)`): o estilo `Markdown.mention` do tema, e o clique dispara `on_span_click`. |
| `code_renderers` | Desenhistas de bloco | lista de textos (separados por `;`) | As linguagens que o app desenha (`mermaid; plantuml`): o bloco vira a área de um componente filho do `Markdown` (o primeiro filho no primeiro desses blocos, e assim por diante), na altura do componente. |
| `csv_separator` | Separador do CSV | um de: `auto`, `comma`, `semicolon`, `tab` | O separador das colunas na prévia dos blocos `csv` (`auto`: achado pelo texto). |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `text` | Texto | texto | O texto em Markdown; vale quando `source` está vazio. |
| `source` | Origem | texto | Um arquivo do projeto com o Markdown (`assets/docs/ajuda.md`); vence o `text`. Vazio: mostra o `text`. |
| `anchor` | Âncora | texto | O título para onde rolar: o identificador (`gravar-no-banco`, com ou sem `#`) ou o texto dele (o "Nesta página" de uma documentação, um link `pagina.md#secao`). |
| `highlight` | Destacar | texto | O texto a destacar na página (sem diferença de maiúsculas), como o achado de uma busca: cada ocorrência ganha um fundo, e a página rola até a primeira. |
| `code_open` | Blocos abertos | lista de números (separados por `;`) | Os números dos blocos de código abertos (na ordem do texto, a partir de 0), separados por `;`: o app guarda (pelo `on_code_toggle`) e devolve no `on_bind` de uma lista. |
| `code_raw` | Blocos como código | lista de números (separados por `;`) | Os números dos blocos com prévia que mostram o código (como o `code_open`). |
| `visited_links` | Links visitados | lista de textos (separados por `;`) | Os links já abertos, separados por `;`: o controle acrescenta o que a pessoa clica, e o app pode pôr os de antes (ou limpar). Pintados com o estilo `Markdown.link_visited`. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_link` | — | — |  |
| `on_link_hover` | — | — |  |
| `on_span_click` | — | — |  |
| `on_code_toggle` | — | — |  |
| `on_code_block` | — | — |  |

## Em código

No form, o `Markdown1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Markdown", "name": "Markdown1", "on_link": "markdown1_link" }
```

E o handler, um método do form (`self.Markdown1` já é um `Markdown`):

```rust
impl FrmPrincipal {
    pub fn markdown1_link(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.Markdown1.text(ui);
        self.Markdown1.set_text(ui, format!("{atual}!"));
    }
}
```
