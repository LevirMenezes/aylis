# Taskbar

Progresso, selo e botões no ícone do app na barra de tarefas.

**Paleta:** System · **componente não visual**

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `badge` | Selo | texto | Indicador sobre o ícone: vazio, `•` ou um número. |
| `badge_description` | Descrição do selo | texto | O que o leitor de tela diz do indicador (`3 mensagens novas`; vazio: o próprio `badge`). |
| `badge_color` | Cor do selo | cor | A cor do fundo do indicador. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `progress` | Progresso | um de: `none`, `normal`, `paused`, `error`, `indeterminate` | A barra de progresso no botão: `none` (sem barra), `normal` (verde), `paused` (amarela), `error` (vermelha) ou `indeterminate` (anda sozinha, sem valor). |
| `value` | Valor | número | 0 a 100. |
| `buttons` | Botões | lista de `ThumbButton` | Botões da miniatura (até 7), em JSON: `[{"icon": "play.png", "hint": "Tocar"}]`. O `icon` é um arquivo (dos assets ou do disco) ou um ícone do catálogo (`material:play_arrow`), desenhado no tamanho do sistema; `hidden` esconde o botão e `enabled: false` deixa cinza, sem clique. |
| `tasks` | Tarefas | lista de `JumpTask` | Tarefas do clique direito, em JSON: `[{"name": "Nova janela", "arguments": "--new"}]`. Abrem o próprio app com os argumentos (veja `std::env::args`). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_button` | — | — |  |

## Em código

No form, o `Taskbar1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Taskbar", "name": "Taskbar1", "on_button": "taskbar1_button" }
```

E o handler, um método do form (`self.Taskbar1` já é um `Taskbar`):

```rust
impl FrmPrincipal {
    pub fn taskbar1_button(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.Taskbar1.value(ui);
        self.Taskbar1.set_value(ui, atual + 10.0);
    }
}
```
