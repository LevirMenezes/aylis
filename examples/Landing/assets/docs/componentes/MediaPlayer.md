# MediaPlayer

Toca áudio e vídeo sem tela (sons, música).

**Paleta:** Media · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `file` | Arquivo | texto | Arquivo do aplicativo (`assets/audio/aviso.mp3`) ou caminho no disco. |
| `volume` | Volume | número | O volume, de 0 (mudo) a 2 (o dobro): 1 é o volume do arquivo. |
| `looping` | Repetindo | lógico | Volta ao começo ao terminar, sem parar. |
| `autoplay` | Toca sozinho | lógico | Começa a tocar quando o aplicativo abre. |
| `output` | Saída | lista de `OutputSpec` | As saídas: vazio é a padrão; várias tocam o mesmo som sincronizado, cada uma com volume e atraso (a lista de `crate::OUTPUT_SPEC_RECORD`: `[{"name": "Alto-falantes"}, {"name": "Fone BT", "volume": 0.8, "delay_ms": 180}]`). Veja `crate::AudioOutput`. |
| `rate` | Velocidade | número | A velocidade, de 0,25 a 3 (1: a normal; 2: o dobro), com o tom preservado. A `position` fica no tempo do arquivo. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_ready` | — | — |  |
| `on_end` | — | — |  |
| `on_error` | — | — |  |

## Em código

No form, o `MediaPlayer1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "MediaPlayer", "name": "MediaPlayer1", "on_ready": "media_player1_ready" }
```

E o handler, um método do form (`self.MediaPlayer1` já é um `MediaPlayer`):

```rust
impl FrmPrincipal {
    pub fn media_player1_ready(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.MediaPlayer1.file(ui);
        self.MediaPlayer1.set_file(ui, format!("{atual}!"));
    }
}
```
