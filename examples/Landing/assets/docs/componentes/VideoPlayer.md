# VideoPlayer

![VideoPlayer](img/VideoPlayer.png)

Mostra vídeo: **ele mesmo desenha cada quadro**, então dá para ter cantos arredondados, controles por cima e animação.

**Paleta:** Media · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `fit` | Ajuste | um de: `contain`, `cover`, `stretch`, `center`, `original` | Como o quadro ocupa o controle: `contain` (inteiro), `cover` (cobre, cortando as bordas), `stretch`, `center` ou `original`. |
| `radius` | Raio dos cantos | número | O raio dos cantos arredondados, em pontos (0: retos). |
| `mirror` | Espelhado | lógico | Espelha a imagem na horizontal (como no `CameraView`): o vídeo gravado com a câmera da tela, que parece "ao contrário" sem ele. |
| `show_video` | Mostrar o vídeo | lógico | Pinta o quadro no próprio lugar (o padrão). Desligado, o player só decodifica e segue o relógio: o app pinta o `current_frame`(VideoPlayer::current_frame) onde quiser, na ordem da cena (a letra por cima do vídeo), avisado por `on_frame`. O relatório do Tabernáculo, W12. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `file` | Arquivo | texto | Arquivo do aplicativo (`assets/video/abertura.mp4`) ou caminho no disco. |
| `autoplay` | Toca sozinho | lógico | Começa a tocar assim que o arquivo abre. |
| `looping` | Repetindo | lógico | Volta ao começo ao terminar, sem parar. |
| `volume` | Volume | número | O volume, de 0 (mudo) a 2 (o dobro): 1 é o volume do arquivo; no navegador, até 1. |
| `muted` | Mudo | lógico | Sem som, sem perder o `volume`. |
| `rate` | Velocidade | número | A velocidade: 1 é a normal, 2 o dobro, 0.5 a metade. De 0,25 a 3 o som acompanha com o tom preservado; fora disso fica mudo (volta no lugar certo). A posição fica no tempo do arquivo. No navegador, o `playbackRate` do `<video>` (com `preservesPitch`). |
| `output` | Saída | lista de `OutputSpec` | As saídas do som (como no `MediaPlayer`). No navegador, o `<video>` toca na saída padrão. |
| `frames_ahead` | Quadros à frente | inteiro | Quantos quadros o decodificador prepara à frente do relógio (0: o padrão, 6; W13). |
| `decoder` | Decodificador | um de: `auto`, `gpu`, `cpu` | Onde decodificar: `auto` (o padrão) na CPU até 480p e na placa os maiores, `gpu` ou `cpu`. Cada vídeo na placa é uma sessão do decodificador, que pesa (~16 MB no Windows): numa parede de câmeras pequenas, a CPU sai mais leve. Só o Windows escolhe; nas outras plataformas o sistema decide. Vale ao abrir o arquivo (o próximo `file`). |

### Color

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `color_lut` | LUT de cor (.cube) | texto | A correção de cor, uma etapa fixa do player (na placa no Windows; na CPU nas outras plataformas, com a mesma conta): o LUT 3D, um arquivo `.cube` do app (do Resolve, do Premiere); vazio, nenhum. |
| `color_lut_amount` | Intensidade do LUT | número | Quanto do LUT entra, de 0 (nada) a 1 (todo). |
| `color_lift` | Lift (sombras) | número | Clareia os escuros sem mexer no branco (0: nada; de -1 a 1). |
| `color_gamma` | Gamma (meios-tons) | número | Curva os meios-tons (1: nada; acima de 1 clareia, abaixo escurece). |
| `color_gain` | Ganho (luzes) | número | Escala o brilho todo (1: nada). |
| `color_saturation` | Saturação | número | A saturação (1: nada; 0: preto e branco; 2: o dobro). |
| `color_lift_red` | Lift (vermelho) | número | A roda de cor: o lift do vermelho, que soma ao `color_lift` só nesse canal (0: nada). |
| `color_lift_green` | Lift (verde) | número | A roda de cor: o lift do verde, que soma ao `color_lift` só nesse canal (0: nada). |
| `color_lift_blue` | Lift (azul) | número | A roda de cor: o lift do azul, que soma ao `color_lift` só nesse canal (0: nada). |
| `color_gamma_red` | Gamma (vermelho) | número | A roda de cor: o gamma do vermelho, que multiplica o `color_gamma` só nesse canal (1: nada). |
| `color_gamma_green` | Gamma (verde) | número | A roda de cor: o gamma do verde, que multiplica o `color_gamma` só nesse canal (1: nada). |
| `color_gamma_blue` | Gamma (azul) | número | A roda de cor: o gamma do azul, que multiplica o `color_gamma` só nesse canal (1: nada). |
| `color_gain_red` | Ganho (vermelho) | número | A roda de cor: o gain do vermelho, que multiplica o `color_gain` só nesse canal (1: nada). |
| `color_gain_green` | Ganho (verde) | número | A roda de cor: o gain do verde, que multiplica o `color_gain` só nesse canal (1: nada). |
| `color_gain_blue` | Ganho (azul) | número | A roda de cor: o gain do azul, que multiplica o `color_gain` só nesse canal (1: nada). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_ready` | — | — |  |
| `on_end` | — | — |  |
| `on_error` | — | — |  |
| `on_frame` | — | — |  |

## Em código

No form, o `VideoPlayer1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "VideoPlayer", "name": "VideoPlayer1", "on_ready": "video_player1_ready" }
```

E o handler, um método do form (`self.VideoPlayer1` já é um `VideoPlayer`):

```rust
impl FrmPrincipal {
    pub fn video_player1_ready(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.VideoPlayer1.file(ui);
        self.VideoPlayer1.set_file(ui, format!("{atual}!"));
    }
}
```
