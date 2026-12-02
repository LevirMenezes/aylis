# CodeEditor

![CodeEditor](img/CodeEditor.png)

Editor de código com realce de sintaxe, números de linha, minimapa e dobra de blocos, para mostrar ou editar código dentro do app.

**Paleta:** Standard · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `placeholder` | Texto de exemplo | texto | O texto apagado que aparece com o campo vazio. |
| `border` | Borda | lógico | A borda da caixa (desligada: só o texto, sem o contorno nem o traço do foco; dentro de um painel ou numa tabela). Ligada por padrão. |
| `plain` | Só o texto | lógico | Só o texto: sem o fundo do tema (um `fill` próprio ainda vale), sem a borda, sem o padding e sem as barras de rolagem. Com o `auto_size`, a anotação sobre uma imagem. |
| `scroll_gutter` | Reservar a faixa das barras | lógico | A faixa das barras de rolagem: `true` (o padrão) reserva o lugar delas quando aparecem, e o texto nunca fica embaixo de uma barra; `false`, as barras passam por cima da área do texto (no fim da rolagem, a última linha ainda sobe acima da horizontal). |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `highlight_line_budget_ms` | Prazo do realce por linha (ms) | número | O prazo, em ms, para colorir cada linha longa (mais de 1024 bytes); passou, a linha fica na cor do texto e não é tentada de novo até mudar bastante (como no VS Code). A máquina lenta para antes da rápida. 0: sem prazo (o mesmo resultado em qualquer máquina, como nos testes de imagem). |
| `overscroll` | Fim da rolagem | um de: `auto`, `glow`, `stretch`, `bounce`, `none` | O efeito de fim da rolagem no toque (`auto`: o do sistema; veja `aylis_core::overscroll`). |
| `read_only` | Somente leitura | lógico | Só leitura: dá para selecionar e copiar, mas não editar. |
| `sensitive` | Dado pessoal (LGPD: mascarado nas gravações) | lógico | Dado pessoal (LGPD): as gravações do `EventRecorder` mascaram o que é digitado aqui, a não ser com o `record_sensitive` dele ligado. Liga e desliga em tempo de execução. |
| `max_length` | Tamanho máximo | inteiro | Limite de caracteres; 0 = sem limite. |
| `want_tabs` | Aceita Tab | lógico | O Tab entra no texto (senão, passa o foco para o próximo controle). |
| `wheel_lines` | Linhas por rolagem | inteiro | Quantas linhas cada dente da roda do mouse rola (o touchpad acompanha o dedo). Com o Ctrl, cada dente rola uma página. |
| `spellcheck` | Corretor ortográfico | lógico | Sublinha as palavras erradas; o clique direito numa delas mostra as correções. |
| `autocomplete` | Completar sozinho | lógico | Completa a palavra enquanto digita (Tab ou seta para a direita aceita). |
| `language` | Idioma | texto | Idioma da correção e das sugestões; vazio: o do sistema. |
| `keyboard_suggestions` | Sugestões do teclado | lógico | Celular: a faixa de sugestões e a correção automática do teclado do sistema (desligue em códigos, logins, identificadores). |
| `text_menu` | Menu de texto | lógico | O menu de texto padrão (Recortar, Copiar, Colar, Selecionar tudo) no botão direito e no toque longo, que no toque seleciona a palavra (com as alças para ajustar). Só abre quando nem o campo nem um pai tem `popup_menu`. Ligado por padrão. |
| `suggest_triggers` | Gatilhos de sugestão | texto | Os caracteres que, no começo de uma palavra, pedem sugestões ao app (`@#`, por exemplo): o `on_suggest` leva o trecho do gatilho até o cursor, e o app responde com o `show_suggestions`. O `@` no meio de um e-mail não pede. Vazio (o padrão): nenhum. |

### Cursor

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `caret_color` | Cor do cursor | cor | Cor do cursor; vazio: a cor do texto. |
| `caret_width` | Largura do cursor | número | A largura do cursor, em pontos. |
| `caret_style` | Forma do cursor | um de: `line`, `block`, `underline` | O formato do cursor: barra, bloco ou sublinhado. |
| `caret_blink` | Piscar do cursor (ms) | duração (ms) | Intervalo de piscar (ms); 0: não pisca. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `text` | Texto | texto | O texto todo, com as linhas separadas por quebra de linha. Digitar custa o mesmo num texto de 1 KB ou de 2 GB (em Rust, o campo é um `TextBuffer`). |

### Teclado

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `allowed_chars` | Caracteres permitidos | texto | Os caracteres liberados (vencem um bloqueio do form ou de um painel), os bloqueados e se só os liberados valem (`allowed_chars = "0-9"` com `only_allowed`: só números). Faixas como `a-z`; `-` é o hífen. Vale para o digitado e o colado. |
| `blocked_chars` | Caracteres bloqueados | texto | Os caracteres que não entram (faixas como em `allowed_chars`). |
| `only_allowed` | Só os permitidos | lógico | Só entram os caracteres de `allowed_chars`. |
| `char_map` | Trocas de caracteres | texto | Trocas do que o teclado produz: pares "digitado, entregue" (`",."` troca a vírgula por ponto), ao digitar e ao colar; vale também o de um contêiner (veja o `Form`). |
| `char_case` | Maiúsculas e minúsculas | um de: `normal`, `upper`, `lower` | Maiúsculas ou minúsculas no valor: ao digitar, ao colar e quando o código grava o `text`. Ligado a um campo, manda o `char_case` do campo. |

### Texto

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `h_align` | Alinhamento horizontal | um de: `leading`, `center`, `trailing`, `justify` | O alinhamento do texto na linha (esquerda, centro, direita). |
| `wrap` | Quebra de linha | lógico | Quebra automática de linha. |
| `trimming` | Reticências | um de: `none`, `character`, `word` | Reticências nas linhas que não cabem (sem `wrap`, fora da edição). |
| `syntax` | Linguagem do realce | texto | Linguagem do realce (vazio = texto comum). |
| `keyword_color` | Cor das palavras-chave | cor | A cor de cada tipo de trecho do realce trocada só neste controle, sem criar tema (vazio: a do `color_theme` ou do tema do app). |
| `type_color` | Cor dos tipos | cor | A cor dos tipos no realce, só neste controle (vazio: a do tema). |
| `string_color` | Cor dos textos | cor | A cor dos textos entre aspas no realce, só neste controle (vazio: a do tema). |
| `number_color` | Cor dos números | cor | A cor dos números no realce, só neste controle (vazio: a do tema). |
| `comment_color` | Cor dos comentários | cor | A cor dos comentários no realce, só neste controle (vazio: a do tema). |
| `function_color` | Cor das funções | cor | A cor das funções no realce, só neste controle (vazio: a do tema). |
| `syntax_tokens` | Tokens do realce | lista de `SyntaxToken` | Tokens somados à linguagem do realce, sem gramática: o nome, as palavras (ou um prefixo, como `@`) e a cor de cada um (a lista de `syntax::SyntaxToken`, em JSON). |
| `line_numbers` | Números das linhas | lógico | Mostra o número de cada linha à esquerda. |
| `highlight_words` | Palavras destacadas | lista de textos (separados por `;`) | As palavras destacadas onde aparecem inteiras (sem diferença de maiúsculas), separadas por `;`, no estilo `Memo.highlight` do tema, como o `set_highlights`. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_word_click` | — | — |  |
| `on_complete_request` | — | — |  |
| `on_signature_request` | — | — |  |
| `on_hover_index` | — | — |  |
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |
| `on_caret_move` | — | — |  |
| `on_gutter_click` | — | — |  |
| `on_bookmarks_change` | — | — |  |
| `on_paste` | — | — | sim (recusar com a exceção) |
| `on_suggest` | — | — |  |
| `on_suggestion_pick` | — | — |  |

## Em código

No form, o `CodeEditor1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "CodeEditor", "name": "CodeEditor1", "on_word_click": "code_editor1_word_click" }
```

E o handler, um método do form (`self.CodeEditor1` já é um `CodeEditor`):

```rust
impl FrmPrincipal {
    pub fn code_editor1_word_click(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.CodeEditor1.highlight_line_budget_ms(ui);
        self.CodeEditor1.set_highlight_line_budget_ms(ui, atual + 10.0);
    }
}
```
