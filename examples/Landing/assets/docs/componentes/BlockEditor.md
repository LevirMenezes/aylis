# BlockEditor

![BlockEditor](img/BlockEditor.png)

Texto com objetos entre os parágrafos (veja o módulo).

**Paleta:** Standard · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `placeholder` | Texto de exemplo | texto | O texto apagado no documento vazio. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `read_only` | Somente leitura | lógico | Só leitura: sem editar, apagar nem arrastar os cartões (copiar e selecionar valem). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |
| `on_object_remove` | — | — |  |

## Em código

No form, o `BlockEditor1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "BlockEditor", "name": "BlockEditor1", "on_change": "block_editor1_change" }
```

E o handler, um método do form (`self.BlockEditor1` já é um `BlockEditor`):

```rust
impl FrmPrincipal {
    pub fn block_editor1_change(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.BlockEditor1.placeholder(ui);
        self.BlockEditor1.set_placeholder(ui, format!("{atual}!"));
    }
}
```
