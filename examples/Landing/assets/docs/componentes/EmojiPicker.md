# EmojiPicker

![EmojiPicker](img/EmojiPicker.png)

Seletor de emoji. Tocar num emoji dispara `on_select` (o emoji em `EventArgs::Text`) e o põe nos recentes (`recent`, separados por espaço; o app pode guardar e devolver).

**Paleta:** Additional · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `group_icons` | Ícones dos grupos | lista de textos (separados por `;`) | O ícone de cada seção na barra, separados por `;`, na ordem de `EmojiGroups::NAMES`: o nome de um ícone do Aylis (`clock`, `material:pets`) ou um texto (um emoji). Vazio: o emoji de sempre. |
| `empty_text` | Texto sem registros | texto | O texto quando a busca não acha nada (vazio: "Nenhum resultado", traduzido). |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `max_recent` | Máximo de recentes | inteiro | Quantos recentes guardar. |
| `hidden_groups` | Grupos escondidos | vários de: `recent`, `smileys`, `people`, `animals`, `food`, `travel`, `activities`, `objects`, `symbols`, `flags` | As seções que não aparecem: somem da grade, da barra e da busca. |
| `max_results` | Máximo de resultados | inteiro | Quantos resultados a busca mostra (0: todos). |
| `hide_unsupported` | Esconder os sem suporte | lógico | Esconde o emoji que a fonte do sistema não desenha (o quadradinho, ou a sequência com ZWJ que sai em partes). Onde o renderizador não sabe dizer (o navegador), mostra. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `filter` | Filtro | texto | A busca (o campo de cima; também dá para mudar pelo código). |
| `recent` | Recentes | texto | Os usados por último, separados por espaço (o mais novo primeiro); o app pode guardar e devolver. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_select` | — | — |  |

## Em código

No form, o `EmojiPicker1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "EmojiPicker", "name": "EmojiPicker1", "on_select": "emoji_picker1_select" }
```

E o handler, um método do form (`self.EmojiPicker1` já é um `EmojiPicker`):

```rust
impl FrmPrincipal {
    pub fn emoji_picker1_select(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.EmojiPicker1.filter(ui);
        self.EmojiPicker1.set_filter(ui, format!("{atual}!"));
    }
}
```
