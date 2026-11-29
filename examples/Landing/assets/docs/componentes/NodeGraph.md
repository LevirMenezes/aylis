# NodeGraph

![NodeGraph](img/NodeGraph.png)

Editor de nós ligados por cabos: fluxos, roteamento de áudio, automações. Arrastar os nós, ligar as portas e aproximar.

**Paleta:** Additional · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Animação

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `glide_duration_ms` | Duração do deslizar (ms) | número | Quanto o nó leva para deslizar até o lugar (o ponto da grade, a área válida), em ms; 0 = pula direto. |
| `glide_easing` | Curva do deslizar | curva de suavização | A curva do deslizar (a velocidade ao longo do tempo). |

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `show_grid` | Mostra a grade | lógico | Pinta a grade de pontos no fundo. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `snap` | Passo com Shift | lógico | Encaixa o nó na grade enquanto ele é arrastado e ao soltar. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_node_click` | — | — |  |
| `on_node_moved` | — | — |  |
| `on_cable_click` | — | — |  |
| `on_cable_delete` | — | — |  |
| `on_connect` | — | — |  |
| `on_pane_click` | — | — |  |

## Em código

No form, o `NodeGraph1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "NodeGraph", "name": "NodeGraph1", "on_node_click": "node_graph1_node_click" }
```

E o handler, um método do form (`self.NodeGraph1` já é um `NodeGraph`):

```rust
impl FrmPrincipal {
    pub fn node_graph1_node_click(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.NodeGraph1.snap(ui);
        self.NodeGraph1.set_snap(ui, !atual);
    }
}
```
