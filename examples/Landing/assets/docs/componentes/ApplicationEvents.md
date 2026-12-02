# ApplicationEvents

Os eventos da aplicação inteira, num componente não visual de qualquer form: `on_key_down` e `on_key_press` recebem as teclas antes de todos (antes do form com `key_preview` e do controle com foco; engolir ou trocar a tecla vale como lá), e `on_exception` recebe todo erro de handler e de componente (o `ExceptionEvent`): com ele ligado, a caixa de erro padrão não aparece. Com o `single_instance` do projeto, `on_second_instance` recebe a lista de argumentos de outra abertura do app (que sai logo depois) antes de a janela vir para a frente, e pode recusar (o erro do handler): o app trata a abertura sem mostrar nada. O form em que a tecla chegou está no `form` do `KeyEvent`. `on_notification` recebe o toque numa notificação quando o componente que a mostrou não está vivo, ou quando o app abriu pelo toque (sem janela ainda): recusar (ou responder `open_window = false`) faz o app não abrir a janela.

**Paleta:** System · **componente não visual**

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `theme_mode` | Modo do tema | um de: `project`, `light`, `dark`, `system` | O tema: o do projeto (o padrão), claro, escuro ou o do sistema. |
| `reduced_motion` | Menos animação | um de: `system`, `reduced`, `full` | O movimento das animações do Aylis: o do sistema (o padrão), reduzido ou completo. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `idle_threshold` | Limite de inatividade (s) | número | Depois de quantos segundos sem uso do computador o `on_idle` avisa (0: desligado). |

### Outros

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `tag` | Marca (número) | inteiro | Um número livre para o código (não muda nada). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_key_down` | uma tecla com o foco no componente | — | sim: `key` |
| `on_key_press` | — | — | sim: `key` |
| `on_exception` | — | — |  |
| `on_terminate` | — | — |  |
| `on_second_instance` | — | — |  |
| `on_notification` | — | — |  |
| `on_suspend` | — | — |  |
| `on_resume` | — | — |  |
| `on_idle` | — | — |  |
| `on_appearance_change` | — | — |  |
| `on_do_not_disturb_change` | — | — |  |
| `on_network_change` | — | — |  |
| `on_zoom_change` | — | — |  |

**Veja também:** [Interceptar eventos num lugar só](../guias/interceptador.md)

## Em código

No form, o `ApplicationEvents1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "ApplicationEvents", "name": "ApplicationEvents1", "on_key_down": "application_events1_key_down" }
```

E o handler, um método do form (`self.ApplicationEvents1` já é um `ApplicationEvents`):

```rust
impl FrmPrincipal {
    pub fn application_events1_key_down(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.ApplicationEvents1.tag(ui);
        self.ApplicationEvents1.set_tag(ui, atual + 1);
    }
}
```
