# Network

A rede: `connected`, `kind` (`wifi`, `cellular`, `ethernet`, `other` ou `none`) e `state` (`none`, `local`: sem internet, `internet`). Onde o sistema avisa as mudanças (no Windows), lê uma vez e depois só quando ele avisa, sem conferir de tempos em tempos; nos outros, confere a cada `interval`.

**Paleta:** Device · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `interval` | Intervalo | número | De quanto em quanto tempo confere a rede, em segundos (onde o sistema não avisa). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |

## Em código

No form, o `Network1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Network", "name": "Network1", "on_change": "network1_change" }
```

E o handler, um método do form (`self.Network1` já é um `Network`):

```rust
impl FrmPrincipal {
    pub fn network1_change(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.Network1.interval(ui);
        self.Network1.set_interval(ui, atual + 10.0);
    }
}
```
