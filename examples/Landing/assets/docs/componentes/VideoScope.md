# VideoScope

![VideoScope](img/VideoScope.png)

Os escopos da correção de cor, como nos editores de vídeo: ligado a um `VideoPlayer` pelo `source`, mostra a forma de onda (`waveform`: o brilho de cada coluna do quadro), o `parade` (a forma de onda do vermelho, do verde e do azul, lado a lado), o vetorscópio (`vectorscope`: o matiz e a saturação no círculo) ou o histograma (`histogram`). Mede o quadro já corrigido (as propriedades `color_*` do player) e acompanha o vídeo, inclusive pausado; parado, não gasta nada.

**Paleta:** Media · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `kind` | Tipo | um de: `waveform`, `parade`, `vectorscope`, `histogram` | Qual escopo: `waveform`, `parade`, `vectorscope` ou `histogram`. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `source` | Origem | componente | O `VideoPlayer` medido. |

## Em código

No form, o `VideoScope1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "VideoScope", "name": "VideoScope1" }
```

E o handler, um método do form (`self.VideoScope1` já é um `VideoScope`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let _ = &self.VideoScope1;
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)
