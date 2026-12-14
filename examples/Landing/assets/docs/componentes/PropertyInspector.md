# PropertyInspector

![PropertyInspector](img/PropertyInspector.png)

As propriedades de um componente (`target`) numa lista com um editor para cada tipo, como o Object Inspector da IDE: lista de opções para o enum, o estilo e o tema; caixa de marcação para o lógico; número com a faixa da propriedade; seletor de cor; texto para o resto (Enter ou sair do campo grava, Esc desfaz). Agrupa pela categoria (`categories`) e mostra só as que têm o texto de `filter` no nome.

**Paleta:** Additional · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `categories` | Agrupar por categoria | lógico | Agrupa pelas categorias (Aparência, Layout, Dados...), com um título para cada. |
| `name_width` | Largura dos nomes | número | A largura da coluna dos nomes. |
| `row_height` | Altura da linha | número | A altura de cada linha. |
| `gutter` | Reservar a calha da barra | lógico | A calha da barra: `true` (o padrão) reserva o lugar dela sempre (o `scrollbar-gutter: stable`); `false`, a barra passa por cima do conteúdo, que usa a largura toda (L01 do Tabernáculo). |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `read_only` | Somente leitura | lógico | Mostra os valores sem deixar mudar. |
| `overscroll` | Fim da rolagem | um de: `auto`, `glow`, `stretch`, `bounce`, `none` | O efeito de fim da rolagem no toque (`auto`: o do sistema; veja `aylis_core::overscroll`). |
| `horizontal` | Horizontal | lógico | Rola para os lados em vez de para baixo (filhos com `align: left`, lado a lado). |
| `pull_to_refresh` | Puxar para atualizar | lógico | Puxar para baixo no topo atualiza (o `v-pull-to-refresh`): dispara `on_refresh` e mostra o indicador enquanto `refreshing` estiver ligado (quem atualiza desliga). |
| `refreshing` | Atualizando | lógico | Mostra o indicador de atualização no topo; quem atualiza desliga ao terminar. |
| `wheel_step` | Passo da roda | número | Pontos por dente da roda (0 = o do app, `Ui::scroll_options`(aylis_core::Ui::scroll_options)). |
| `smooth` | Rolagem suave | um de: `default`, `on`, `off` | Deslizar na roda: `default` (o do app), `on` ou `off`. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `target` | Alvo | componente | O componente inspecionado. |
| `filter` | Filtro | texto | Só as propriedades com este texto no nome (sem diferença de maiúsculas). |

### Teclado

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `allowed_chars` | Caracteres permitidos | texto | Os caracteres dos campos dentro da caixa (veja o `Form`). |
| `blocked_chars` | Caracteres bloqueados | texto | Os caracteres que os campos de dentro não aceitam (digitados ou colados); faixas como `a-z`. Vazio: nenhum. |
| `only_allowed` | Só os permitidos | lógico | Só os caracteres de `allowed_chars` entram nos campos de dentro. |
| `chars_override` | Força os caracteres | lógico | O filtro de caracteres da caixa manda nos campos de dentro (sem ele, o do campo decide primeiro). |
| `char_map` | Trocas de caracteres | texto | Trocas do que o teclado produz nos campos de dentro (`",."`: vírgula por ponto), com a mesma herança dos filtros. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |
| `on_error` | — | — |  |
| `on_end_reached` | — | — |  |
| `on_refresh` | — | — |  |
| `on_scroll` | — | — |  |

## Em código

No form, o `PropertyInspector1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "PropertyInspector", "name": "PropertyInspector1", "on_change": "property_inspector1_change" }
```

E o handler, um método do form (`self.PropertyInspector1` já é um `PropertyInspector`):

```rust
impl FrmPrincipal {
    pub fn property_inspector1_change(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.PropertyInspector1.filter(ui);
        self.PropertyInspector1.set_filter(ui, format!("{atual}!"));
    }
}
```
