# Gamepad

Um controle de jogo (Xbox, PlayStation, genérico): o `index` (0 = o primeiro conectado), os analógicos (`left_x`, `left_y`, `right_x`, `right_y`, de -1 a 1, y positivo para baixo) e os gatilhos (`left_trigger`, `right_trigger`, de 0 a 1), lidos a cada quadro com a `dead_zone` aplicada. `on_button_down`/`on_button_up` trazem o nome do botão (`a`, `b`, `x`, `y`, `lb`, `rb`, `lt`, `rt`, `back`, `start`, `l3`, `r3`, `up`, `down`, `left`, `right`, `guide`; no PlayStation, `a` = ✕); `on_change`, os analógicos mexeram; `on_connect`/`on_disconnect` (`device_name`, o nome do controle). Métodos: `pressed(nome)`, `rumble(força, ms)` e `axis(n)`.

**Paleta:** Device · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `index` | Índice | inteiro | Qual controle conectado ler (0 = o primeiro). |
| `active` | Ativo | lógico | Lê o controle a cada quadro e dispara os eventos; desligado, para. |
| `dead_zone` | Zona morta | número | A zona morta dos analógicos e gatilhos, de 0 a 1: abaixo dela é 0 (a folga do controle parado). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_button_down` | — | — |  |
| `on_button_up` | — | — |  |
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |
| `on_connect` | — | — |  |
| `on_disconnect` | — | — |  |

## Em código

No form, o `Gamepad1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Gamepad", "name": "Gamepad1", "on_button_down": "gamepad1_button_down" }
```

E o handler, um método do form (`self.Gamepad1` já é um `Gamepad`):

```rust
impl FrmPrincipal {
    pub fn gamepad1_button_down(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.Gamepad1.index(ui);
        self.Gamepad1.set_index(ui, atual + 1);
    }
}
```

## Mais sobre o Gamepad

### Conectar e desconectar

No `on_disconnect`, o `device_name` ainda é o do controle que saiu (na consulta seguinte fica
vazio). Sem controle conectado, o componente confere a cada meio segundo; com um, a cada quadro;
onde a plataforma não tem controles (iOS), não consulta.
