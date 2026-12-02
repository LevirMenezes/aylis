# Microphone

![Microphone](img/Microphone.png)

Microfone com medidor de nível (a barra acende com o som). `active` liga; `Microphone::record`/`stop_recording` gravam no `format` (WAV, M4A ou Opus) e nos `channels` pedidos, com `pause_recording`/`resume_recording` no meio.

**Paleta:** Media · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `device` | Dispositivo | texto | A entrada: o nome ou o `id` de uma da lista `devices` (vazio: a padrão do sistema). |
| `active` | Ativo | lógico | Liga o microfone (a barra mostra o nível do som); desligado, ele fecha. |
| `monitor` | Retorno | lista de `OutputSpec` | Manda a entrada para uma ou mais saídas (o formato do `output` dos players, com volume e atraso por saída); vazio: não manda. |
| `channels` | Canais | inteiro | Os canais da gravação: 0 os da entrada, 1 mono, 2 estéreo. |
| `format` | Formato | um de: `wav`, `m4a`, `opus` | O formato da gravação: `wav` (sem perda), `m4a` (AAC do sistema; no Windows) ou `opus` (o menor; a feature `opus` do aylis-media). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_error` | — | — |  |

## Em código

No form, o `Microphone1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Microphone", "name": "Microphone1", "on_error": "microphone1_error" }
```

E o handler, um método do form (`self.Microphone1` já é um `Microphone`):

```rust
impl FrmPrincipal {
    pub fn microphone1_error(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.Microphone1.device(ui);
        self.Microphone1.set_device(ui, format!("{atual}!"));
    }
}
```
