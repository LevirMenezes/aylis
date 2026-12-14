# DocViewer

![DocViewer](img/DocViewer.png)

Visualizador de documentos: PDF, planilhas (XLSX, XLS, ODS, CSV) e textos (DOCX, ODT). Quem lê cada formato é um provedor (`paged_provider`, `sheet_provider`, `text_provider`); sem ele ligado, os padrões do Aylis (o `HayroPdf`, o `CalamineSheets` e o `OfficeText` do `aylis-providers`). Roda/dedo rolam; Ctrl+roda e a pinça dão zoom. O arquivo é lido fora da thread da tela (com o `async_load`, ligado por padrão): o `on_load` avisa quando ele abriu, e o `on_error` traz a falha.

**Paleta:** Additional · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `zoom` | Zoom | número | 1 = a página na largura do controle (PDF) ou o tamanho normal (planilha, texto). |
| `page_indicator` | Indicador de página | lógico | O número da página e o total no canto (PDF), ligado por padrão. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `file` | Arquivo | texto | Arquivo do aplicativo (`assets/docs/manual.pdf`) ou caminho no disco. |
| `sheet` | Planilha | inteiro | A planilha mostrada (das abas de baixo). |
| `max_document_size` | Tamanho máximo do documento (MB) | inteiro | O maior conteúdo descompactado aceito, em MB (0: o padrão, 64 para textos e 256 para planilhas). Arquivos de fora podem ser bombas de ZIP. |
| `max_pixels` | Máximo de megapixels por página | inteiro | A maior página de PDF rasterizada, em megapixels; acima disso a página sai menos nítida. |
| `async_load` | Carregar em segundo plano | lógico | Lê e mede o documento numa thread (ligado): a tela não para num arquivo grande, e o fim chega no `on_load` (ou no `on_error`). Desligado, o `load` lê na hora, na thread da tela. Na web, sem threads, lê na thread da tela de qualquer jeito. |
| `provider` | Provedor | componente | Quem converte para PDF o que o visualizador não lê sozinho (um provedor de documentos, como o `OfficeConverter`: o Office ou o LibreOffice instalado). Sem ele, ou sem o programa, os textos e as planilhas são lidos pelos provedores deles. |
| `paged_provider` | Provedor de PDF | componente | Quem abre os documentos paginados (o PDF); sem ele, o padrão (o `HayroPdf`). |
| `sheet_provider` | Provedor de planilhas | componente | Quem lê as planilhas; sem ele, o padrão (o `CalamineSheets`). |
| `text_provider` | Provedor de textos | componente | Quem lê os textos (DOCX, ODT); sem ele, o padrão (o `OfficeText`). |
| `error_kind` | Tipo do erro | um de: `none`, `not_found`, `permission`, `unsupported`, `corrupt`, `password` | Por que o último arquivo não abriu (`none` quando abriu): o `on_error` lê daqui. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_load` | — | — |  |
| `on_error` | — | — |  |
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |
| `on_page_change` | — | — |  |
| `on_zoom_change` | — | — |  |

## Em código

No form, o `DocViewer1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "DocViewer", "name": "DocViewer1", "on_load": "doc_viewer1_load" }
```

E o handler, um método do form (`self.DocViewer1` já é um `DocViewer`):

```rust
impl FrmPrincipal {
    pub fn doc_viewer1_load(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.DocViewer1.file(ui);
        self.DocViewer1.set_file(ui, format!("{atual}!"));
    }
}
```

## Mais sobre o DocViewer

### Quem lê os arquivos

O `DocViewer` só mostra: as páginas, a grade da planilha, o texto, a seleção, o zoom, a busca e
a cópia. Quem lê cada formato é um provedor, e cada tipo de documento tem o seu:

| Propriedade | Lê | Padrão |
|---|---|---|
| `paged_provider` | PDF (páginas desenhadas e o texto de cada letra) | `HayroPdf` |
| `sheet_provider` | XLSX, XLSM, XLSB, XLS, ODS, CSV, TSV | `CalamineSheets` |
| `text_provider` | DOCX, ODT | `OfficeText` |
| `provider` | o que for convertido para PDF (DOC, PPT, RTF...) | nenhum |

Sem provedor ligado, o visualizador usa o padrão: não é preciso pôr nada no form para abrir um
PDF, uma planilha ou um DOCX. Para trocar de biblioteca, ponha no form o componente de outro
provedor e aponte a propriedade para ele; o `DocViewer` e o código do app não mudam.

```json
{ "class": "CalamineSheets", "name": "planilhas" },
{ "class": "DocViewer", "name": "visualizador", "align": "client", "sheet_provider": "planilhas", "file": "assets/docs/vendas.xlsx" }
```

### A formatação das planilhas

Do XLSX (e do XLSM) vêm a fonte (negrito, itálico, sublinhado, tachado, cor e tamanho), o fundo, as bordas,
o alinhamento, a quebra de linha, as células mescladas e a largura das colunas. Célula sem cor
própria usa as cores do tema (claro ou escuro). XLS, ODS e CSV aparecem só com os valores (as
mescladas do XLS também).

### Copiar

O Ctrl+C (ou o "Copiar" do menu) numa seleção da planilha grava duas formas na área de
transferência: o texto com tabulações e uma tabela HTML com o estilo de cada célula e as
mescladas. O Excel, o LibreOffice e os editores de texto colam a tabela já formatada; quem só
entende texto recebe as tabulações.

### Fechar e contar as páginas

Esvaziar o `file` fecha o documento: o visualizador volta ao vazio, sem evento. Um PDF sem
nenhuma página (cortado no meio) dá `on_error` com `corrupt`. Enquanto o documento é lido em
outra thread, o `page_count` dá 0 sem travar a tela (o fim chega no `on_load`). No Rust, quem
precisa esperar usa o `wait_page_count`.
