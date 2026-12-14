# ServiceEvents

O ciclo de um projeto de serviço (o `kind: service`), num componente não visual do DataModule principal: `on_start` quando o serviço começa (o sistema, ou o Executar da IDE, que roda como console), `on_stop` quando o sistema manda parar (ou Ctrl+C no console; depois dele o programa termina), `on_pause` e `on_continue` quando o sistema pausa e retoma (só com `allow_pause`; o systemd e o launchd não pausam). Recusar no `on_start` (o erro do handler) encerra o serviço com erro. Quem chama é o `aylis::service::run`; num app de janela, nada dispara.

**Paleta:** System · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `allow_pause` | Aceita pausar | lógico | O serviço aceita pausar e continuar (no Windows; o systemd e o launchd não pausam). |

### Outros

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `tag` | Marca (número) | inteiro | Um número livre para o código (não muda nada). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_start` | — | — |  |
| `on_stop` | — | — |  |
| `on_pause` | — | — |  |
| `on_continue` | — | — |  |

## Em código

No form, o `ServiceEvents1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "ServiceEvents", "name": "ServiceEvents1", "on_start": "service_events1_start" }
```

E o handler, um método do form (`self.ServiceEvents1` já é um `ServiceEvents`):

```rust
impl FrmPrincipal {
    pub fn service_events1_start(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.ServiceEvents1.tag(ui);
        self.ServiceEvents1.set_tag(ui, atual + 1);
    }
}
```
