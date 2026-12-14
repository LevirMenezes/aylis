# Testes que dependem de Mac ou de celular

O que já foi feito no Aylis e só pode ser conferido (ou terminado) com um Mac ou um celular
de verdade. O emulador do Android cobre muito, mas não tudo: o que está aqui ou não roda
nele ou foi conferido só nele. Ao testar um item, anote o resultado no
[histórico de decisões](historico-decisoes.md) e risque daqui.

## Mac (macOS e iOS)

Sem um Mac não dá para compilar o código Objective-C/Swift das dependências da Apple nem
rodar no simulador do iOS. Para o iOS, o `aylis-tool` monta o app: `publish --target ios` (o
simulador) ou `publish --target ios --device` (o iPhone: o `.app` e o `.ipa` assinados), e o
`run --target ios [--device]` instala e abre.

| O quê | Situação | Como conferir |
|---|---|---|
| Rodar no macOS (janela, renderizadores, teclado, mouse, touchpad) | rodou numa VM do macOS 15 Intel (Hyper-V, sem GPU): a IDE e os apps abrem e desenham, as linguagens rodam (22/11); falta um Mac de verdade (GPU, Apple Silicon, teclado, touchpad, Retina) | um exemplo qualquer, `cargo run --example components` |
| Vídeo e áudio do AVFoundation depois da revisão de 31/10 (decodificador aberto na thread de vídeo, trilha lida do arquivo aos poucos, `cpal` 0.18, conferência do tamanho da linha) | só revisado; o `avf.rs` não compila fora do Mac | exemplo `Player` com um MP4 e um MP3 |
| Os quadros do AVFoundation com os buffers reaproveitados (07/12: o `PixelPool` do decodificador) | o `avf.rs` não compila fora do Mac; a mesma mudança no Media Foundation foi medida e testada (`tests/decoder_pool.rs`) | exemplo `Player` com um MP4: a imagem certa, sem faixa de outro quadro, e a memória parada |
| O projeto de serviço no macOS (11/12): o `--install` grava o `.plist` em `/Library/LaunchDaemons` e chama o `launchctl bootstrap`; o `SIGTERM` do `launchctl bootout` roda o `on_stop` | escrito; nunca rodou num Mac (o `.plist` é conferido por teste) | um projeto Serviço publicado: `sudo ./Servico --install`, `launchctl print system/<nome>` rodando, `sudo ./Servico --uninstall` (o `on_stop` rodou) |
| Rodar no iOS (janela, toque, teclado na tela) | compila para iOS; nunca rodou | `aylis-tool run app.aylisproj --target ios` com o simulador aberto |
| Teclado do iOS reduzindo a área segura (`UIKeyboardWillChangeFrameNotification`) | compila | um form com campos embaixo; o campo com foco sobe acima do teclado |
| Ícone, nome e bundle id do app de iOS (o ícone do projeto compilado pelo `actool` para o `Assets.car`, desde 18/11) | escrito; o `actool` nunca rodou | publicar e olhar a tela inicial do simulador e do iPhone |
| O iPhone sem o Xcode no meio (18/11, `aylis_tools::ios_device`): `publish --target ios --device` compila para `aarch64-apple-ios`, acha o perfil de provisionamento nas pastas do Xcode (pelo bundle id, pelo aparelho e pela validade) e o certificado que ele aceita (pelo SHA-1), assina com os direitos tirados do perfil e grava o `.ipa`; `run --target ios --device` instala e abre pelo `xcrun devicectl` | a escolha do perfil e do certificado, os direitos, o `Info.plist` e o `.ipa` conferidos por teste no Windows; o `codesign`, o `actool` e o `devicectl` nunca rodaram | um Mac com o Xcode 15 ou mais novo e um iPhone com o Modo de Desenvolvedor: (1) com a conta gratuita, gerar o perfil por um projeto do Xcode com o mesmo bundle id; (2) `aylis-tool run app.aylisproj --target ios --device`; (3) conferir a mensagem de erro sem perfil, com o perfil vencido e com o iPhone fora do perfil; (4) instalar o `.ipa` pelo Apple Configurator |
| 3D sem cópia no macOS (IOSurface) e no iOS (Skia Metal); Metal no iOS | escrito | exemplo `model3d`; conferir o FPS e o uso de CPU |
| A janela do iOS no Skia Metal (PR #1, 07/12): rodou num iPhone com o código do PR; os ajustes do merge (o quadro sem `nextDrawable` pulado em vez de fechar o app, o Metal criado antes da janela) só compilaram no Windows sem o alvo iOS | o PR conferido no iPhone; os ajustes, não | o app com `render` do iOS em `Gpu`: abrir, rolar uma lista, mandar para o fundo e voltar (o app não fecha e repinta inteiro) |
| WebView no macOS e no iOS (wry) | escrito | exemplo `browser`: carregar, mensagem, `eval` |
| A vista nativa recortada pelos popups e pelos pais no macOS e no iOS (09/12, `native.rs`: o WKWebView dentro de um contêiner do tamanho do que aparece, e os buracos pela máscara da camada, um `CAShapeLayer`; no iOS a vista passa a ser posicionada pelo Aylis, o wry não posicionava) | a lógica (partes → contêiner e máscara, o eixo Y do macOS) por teste; o `cargo check` e o clippy para `aarch64-apple-darwin` e `aarch64-apple-ios` passam no Windows (com o `clang` do NDK sem o SDK da Apple, só para os crates em C); nunca rodou. Limitação: no macOS o clique no buraco vai para a página (o AppKit não deixa a vista do wry repassar só ali); no iOS, com um buraco, a página não recebe toque enquanto o popup está aberto (como no Android) | o `WebView` no lugar certo e do tamanho certo (no iPhone também, girando a tela); um `ComboBox` aberto por cima: a lista aparece por cima da página, inclusive no alto da vista (o eixo Y do macOS), e a escolha funciona no iOS; um menu de contexto e uma dica (`hint`) por cima; o `WebView` dentro de um `ScrollBox` rolado até a metade: some o que passa da caixa e o clique ali vai para o Aylis; rolado para fora, a vista some; numa tela Retina, a borda do buraco sem serrilhado |
| Vídeo pela AVFoundation (macOS e iOS) | compila para iOS | um `VideoPlayer` com um MP4 |
| Câmera no macOS e no iOS (AVCaptureSession) | **falta fazer** | `CameraView`: ao vivo, foto, trocar de câmera |
| Acessibilidade no macOS e no iOS (VoiceOver pelo AccessKit) | compila | ligar o VoiceOver e navegar pelos controles; o exemplo `automation` |
| Pinça e giro do touchpad no macOS viram `on_gesture` | escrito | `Model3D` ou `Graph`: pinçar e girar |
| Corretor e sugestão de texto nativos (09/12, `textassist_apple.rs`: `NSSpellChecker` no macOS, `UITextChecker` no iOS; o idioma `pt-BR` vira `pt_BR` e é procurado nos instalados) | escrito; o `cargo check` para `aarch64-apple-darwin` e `aarch64-apple-ios` passa no Windows (com um `clang` sem o SDK da Apple, só para os crates em C); nunca rodou | exemplo `spellcheck` num Mac e no simulador/iPhone: as palavras erradas sublinhadas (com acento e emoji antes delas, para conferir a conta em UTF-16), as correções no clique direito, o completar com Tab, "Adicionar ao dicionário" (a palavra deixa de ser marcada) e um `language` não instalado (nada marcado) |
| Ícone da bandeja e notificações no macOS | escrito para o desktop | exemplos `tray` e `notification` |
| O `guid` e o `tray_uid` do `TrayIcon` (25/11) no macOS e no Linux: sem efeito (o `tray-icon` ignora os dois); o ícone tem de aparecer igual com os dois preenchidos | escrito; não compilado no macOS | `desktop_checks tray_id` (com `--features tray`) num Mac |
| IDE em `.app` com ícones por tipo de arquivo (`aylis-tool ide-package --target macos`) | gerado e conferido por teste; nunca aberto no Finder | instalar o `.app` e ver o ícone de um `.aylisproj` e de um `.aylisform` |
| A barra de título própria no macOS (`border_style = custom`): a barra do sistema transparente, sem título nem botões, e o conteúdo por baixo, para manter os cantos arredondados e a sombra; com `window_corners = square`, sem moldura | escrito; compila no macOS (a IDE na VM Intel, 22/11); nunca visto na tela | exemplo `titlebar`: os cantos, arrastar pela barra própria, redimensionar, e que os botões do sistema não aparecem |
| O form transparente e com forma no macOS (`transparent`, `window_shape`; 18/11): a janela com `with_transparent` e o OpenGL com transparência; o vidro fosco pelo `blur` do `WindowSettings` (o `set_blur` do winit) | escrito; compila no macOS (a IDE na VM Intel, 22/11); nunca visto na tela | exemplo `shaped_forms` com `AYLIS_RENDERER=gpu`: o form redondo sem fundo fora do círculo e o vidro desfocando o que está atrás; a forma do desfoque (no Windows ele segue a forma; no macOS, ver se fica retangular) |
| Tempo de CPU e amostragem da pilha no profiler, no macOS | só Windows (e o tempo no Linux) | profiler da IDE num app em Rust |
| `AppLink`, sensores e `BackgroundService` no iOS | **falta fazer** | `TesteAparelho` no simulador |
| `UrlScheme` no macOS e no iOS (`CFBundleURLTypes` na publicação; o link com o app aberto) | **falta fazer** | um app com `UrlScheme` e o link no Safari |
| `Nfc` (Core NFC), `Bluetooth` (Core Bluetooth, só BLE) e `Gamepad` (GameController) no iOS | **falta fazer** (hoje os três ficam com `available` falso no iOS) | um iPhone com uma tag NTAG, uma pulseira BLE e um controle |
| As linguagens na VM do macOS (22/11): o Free Pascal pelo Homebrew e depurar o Pascal, o JDT LS (o editor do Java), o `total` do Java que veio `null` no depurador, o LLDB que não avalia expressão em Rust | vistos na VM Intel, sem resolver | na VM do macOS (ou num Mac), um projeto em Pascal, em Java e em Rust: editar, depurar e avaliar uma variável |
| O Executar da IDE no iPhone conectado (18/11) | **falta fazer** (a IDE só oferece o simulador); depende do `run --target ios --device` conferido | um Mac com um iPhone: escolher o aparelho no Executar |
| O toque do `WakeAppAction` (o `RingtoneService`, 07/12) no macOS e no Linux | o som repetindo foi conferido no Windows; decidido (08/12) ler os `.aiff` de `/System/Library/Sounds` no macOS (a feature `aiff` do Symphonia), com o sintetizado de reserva | um `WakeAppAction` com `ringtone`: toca até a resposta ou o prazo; no macOS, o som do sistema e não o sintetizado (o AIFF-C compactado pode não abrir) |
| O "Procurar…" de pasta da IDE pelo `OpenDialog` do Aylis (07/12) no macOS | conferido no Windows | Opções da IDE → uma pasta: o diálogo em modo pasta |
| `SystemBars` no iOS (14/11): os ícones e o esconder pelo estilo da barra do winit, a cor como faixa pintada pelo núcleo; o fim da rolagem com mola (`overscroll` `bounce`) | escrito; o `ios_system_bars` não foi compilado (precisa de Mac) | um form com `SystemBars` (cor, `icons` `light`, `status_bar_visible` falso) e uma lista rolada até o fim, no simulador |
| A orientação da tela no iOS (14/11): o `UISupportedInterfaceOrientations` (e `~ipad`, com `UIRequiresFullScreen`) do `Info.plist` com a do projeto e as dos forms; em execução, o `set_valid_orientations` do winit ao trocar de form e ao mudar a propriedade | o plist conferido por teste; o `sync_orientation` do iOS não foi compilado (precisa de Mac) | projeto `portrait` com um form `sensor_landscape`: o app em pé, o form deita ao abrir e volta ao fechar; no iPad, a tela inteira; e conferir se uma orientação pedida só pelo código (fora do plist) encerra o app ou só é ignorada |
| Os pacotes de macOS (14/11): `android-sdk` e `dotnet` de ARM (o `android-ndk` do macOS só sai em `.dmg` e ficou de fora) | os de Intel (`macos-x86_64`: rust, jdk, android-sdk, cargo-ndk, wasm-bindgen, node, dotnet, go) instalados na VM do macOS 15 pelo `setup` (22/11; o netcoredbg não existe para Intel: o C# roda sem depurar); os de Apple Silicon nunca instalados; o android-sdk nunca usado para publicar | Ferramentas → Pacotes de ferramentas num Mac com Apple Silicon: instalar e publicar um app para Android e um projeto em C# |
| Área de transferência no macOS (texto, HTML e imagem pelo `arboard`) e no iOS (o `UIPasteboard`) | macOS compilado (22/11), não conferido; iOS **falta fazer** (copia e cola só dentro do app) | o roteiro 119 no Paint e na IDE: imagem para o Preview, HTML para o Pages |
| `PushNotifications` no iOS e no macOS (APNs) | compila para iOS e para macOS (22/11); no macOS só liga dentro de um `.app` (fora dele derrubava o processo); nunca registrou no APNs. A dúvida maior: o toque que abre o app fechado (o delegado da central é posto quando o Aylis cria os serviços, talvez depois do fim da partida) | o app com a capacidade Push no App ID; mandar pelo APNs sandbox (ou arrastar um `.apns` no simulador) com o app aberto, em segundo plano e fechado |

| Janelas e sistema de 23/11 no macOS: `ui.cursor_position()` (o `NSEvent.mouseLocation`, convertido para pixels físicos com a origem no canto de cima), o Caps Lock (`modifierFlags`), o `device_path` (`cg:<CGDirectDisplayID>`), a instância única (`flock` e o socket na pasta do usuário), o `place` (posição e tamanho pelo winit), o menu da bandeja pelo `on_context`; a captura de monitor ainda não (pede a permissão de gravação da tela: `CGPreflightScreenCaptureAccess` e o `CGDisplayCreateImage`, a fazer) | escrito; não compilado (precisa de Mac) | exemplo `desktop_checks` (`cursor`, `keys`, `monitors`, `single`, `tray`) num Mac com dois monitores, um Retina |
| A saída de 10 bits no macOS (`color_output = deep`, 29/11): a configuração do OpenGL com 10 bits por cor (o `glutin`, `ColorBufferType::Rgb` de 10 e alfa de 2) e, se o sistema der, o Skia desenhando numa imagem de meia precisão e copiando para o framebuffer `RGB10_A2`; sem ela, a de 8 bits. Vale ao abrir a janela (trocar com ela aberta não refaz a configuração) | escrito; compila (o Skia na placa no Windows, com a configuração de 8); nunca rodou num Mac | o exemplo `deep_color` com `AYLIS_RENDERER=gpu` num Mac com tela de 10 bits (os MacBook Pro e o Studio Display): os degradês sem degraus; e o `--standard` com os degraus de perto. Conferir também se o `CGL` do macOS oferece a configuração de 10 bits (se não oferecer, o caminho é o `CAMetalLayer` com `pixelFormat` `bgr10a2Unorm`, pelo Skia Metal) |
| O EDR do macOS (`color_output = hdr`, 29/11): a configuração de ponto flutuante do OpenGL (`with_float_pixels`, 16 bits), a `NSView` com `wantsExtendedDynamicRangeOpenGLSurface`, o Skia com a imagem guardada e o alvo em meia precisão (`RGBA16F`), e o `hdr_headroom` pela `maximumExtendedDynamicRangeColorComponentValue` da `NSScreen`; o vídeo da AVFoundation continua em SDR | escrito; **nunca compilado** (o `cargo check --target x86_64-apple-darwin` para no `ring`, que precisa do compilador da Apple) | num Mac: compilar o `aylis-platform-winit` com `--features gpu`; o exemplo `deep_color -- --hdr` com `AYLIS_RENDERER=gpu` num MacBook Pro com tela XDR (os brancos acima do branco aparecem só com o EDR); se o CGL não der a configuração de ponto flutuante, o caminho é o `CAMetalLayer` pelo Skia Metal |
| Iniciar com o sistema no macOS (24/11): o agente de login `~/Library/LaunchAgents/<app>.plist` (`RunAtLoad`, o caminho do executável em `ProgramArguments`), e a instância única com o nome do projeto e a soltura (o `flock` e o socket) | escrito; não compilado (precisa de Mac) | `desktop_checks login on`, sair e entrar na conta: o app abre; `login off` tira o arquivo. `desktop_checks quiet`: a segunda abertura sai calada e, depois de 5 s, a próxima vira a primeira. Conferir também com o app dentro de um `.app` (o `launchd` pode pedir o `SMAppService` nas versões novas) |
| Os acordes juntos e a entrada antes do trabalho de outras threads (30/11): o `user_event` só marca, e os `post` rodam no `about_to_wait` (ou depois de um quadro, na enxurrada de entrada); no Windows conferido com 200 vídeos (`medicoes/muitos_videos.json`) | escrito; compila; conferido só no Windows | num Mac, o exemplo `many_videos` do `aylis-media` sem o `SendInput` (clicar à mão na faixa de cima): os vídeos andam, o clique e o arrasto respondem, e redimensionar a janela pela borda não congela os vídeos (o laço do macOS na redimensão ao vivo) |
| A tela puxando os quadros e as janelas fora do `about_to_wait` (01/12): o `FrameSink` e a `CameraView` só marcam o player (`Poster::frame_ready`) e a tela lê as marcas uma vez por quadro dela, em todas as plataformas; fora do Windows, o acorde dos quadros é o comum. O `sync_windows`, o mouse da moldura e os pedidos à janela rodam também depois de cada entrada e de cada acorde, e o `idle_work` (timers, bandeja, WebView) roda fora do `about_to_wait` se ele não vem há 100 ms. No Windows conferido com a thread da tela ocupada (`busy_windows`, `busy_ui_thread`, `medicoes/muitos_videos.json`) | escrito; compila (wasm e Android); conferido só no Windows | num Mac (e no Linux, nas VMs, e num Android), um app com dezenas de `VideoPlayer` ao vivo por `FrameSink` e um botão que abre um form de barra própria (`border_style = custom` com `TitleBar`): os vídeos andam no ritmo da tela, o form abre e fecha na hora, arrasta pela barra e maximiza pelo duplo clique nela; com o app parado, a CPU não sobe (o `many_videos`, o `busy_windows` e o `busy_ui_thread` são só do Windows) |
| A cópia da planilha do `DocViewer` com formatação (09/12): o texto com tabulações e a tabela HTML com o estilo de cada célula e as mescladas, pelo `arboard` (`set_html`) no macOS e no Linux | o conteúdo conferido por teste; no Windows vai pelo `HTML Format` (a colagem no Excel está no roteiro 325); fora dele, só compila | num Mac, o exemplo `documents` com um XLSX formatado: selecionar células com mescladas, Cmd+C e colar no Numbers, no Excel e no Pages (a tabela com o formato) e no TextEdit em texto simples (as tabulações); no Linux (X11 e Wayland), o mesmo no LibreOffice Calc e no Writer |

## Celular de verdade (Android e iOS)

Conferido no ASUS ZenFone 5 (Android 9, Snapdragon 660) em 01/11/2026, com o
`examples/TesteAparelho`: o teclado sem sugestões, a câmera traseira e a frontal (com a troca
e 20 aberturas seguidas), o microfone gravando, o vídeo pelo MediaCodec (10 aberturas), as
notificações (simples, com botões, com progresso, com a imagem de um form), o tema claro e
escuro nas barras do sistema, a área segura, a tela girada e a volta ao app depois de o
Android encerrar o processo em segundo plano. Corrigido no caminho: o app caía
ao abrir no Android 9 (acessibilidade), a câmera frontal saía girada e a troca congelava, o
vídeo saía com as cores erradas nos Snapdragon, `temp_dir` apontava para uma pasta proibida e
a barra de abas não rolava com o dedo.

Também conferido no ZenFone (01/11, retomada): o canal de desenvolvimento pelo cabo (`adb
reverse`; Inspetor do app, mudar propriedade na hora e hot reload pela IDE) e os gestos do
`Model3D` na aba 3D, injetados pelo adb (`input swipe` e `sendevent` com dois dedos em
`/dev/input/event1`): um dedo gira a câmera, pinça aproxima e afasta, dois dedos deslocam a
vista (o modelo acompanha o dedo e fica no lugar ao mudar o zoom) e o toque duplo centraliza.
Corrigido no caminho: o arrasto do dedo virava rolagem e chegava ao `Model3D` como zoom.

Também conferido no ZenFone (01/11, fim da fase 1), medindo pelo SurfaceFlinger
(`dumpsys SurfaceFlinger --latency`):
- **Limite de quadros.** `ui.set_max_fps(30.0)` dá 33,3 ms entre quadros (sem o limite, 55
  quadros/s).
- **Câmera.** Os quadros vêm reduzidos ao tamanho da tela (conversão em inteiros, em blocos e
  em várias threads); no `max` (12 MP) a tela foi de 6,5 para 18 quadros/s e no `medium` de 25
  para 32.
- **Foto.** Sai no tamanho cheio (3024x4032) em 0,7–1,1 s; antes, 20 s com a compressão
  padrão do PNG.
- **Depuração.** `aylis-tool debug-android app.aylisproj` (app compilado com `--debug` ou pelo
  Executar, que o marcam como depurável) anexou o `lldb` ao app aberto. O ponto de parada no
  handler do botão parou em `principal.rs:278` com a pilha até o `ui.rs`, e o app seguiu
  depois do `detach`. O `lldb` do NDK não mostra variáveis de Rust; o CodeLLDB
  ("aylis: anexar (Android)") mostra.

No Windows, a abertura da IDE com o lingote em `aylis_3d::ingot` sai certa. A câmera no navegador
foi conferida com a webcam de verdade (Edge sem janela, a permissão aceita sozinha): 640x480,
1280x960 e 1920x1080 em `low`, `medium` e `max`, com a imagem mudando. Falta a câmera no Linux
(a webcam no WSL pede o `usbipd-win`).

Conferido só no emulador (01/11), com o `examples/TesteAparelho`: o `AppLink` (abrir link,
abrir outro app, a folha de compartilhar, receber link e compartilhar com o app frio ou
aberto), os sensores (valores do emulador mudando ao vivo) e a vibração, o `BackgroundService`
(segue com a tela fechada, volta depois de `kill -9` e depois de reiniciar), o estado da
ligação (tocando e livre) e o loopback do áudio (as amostras chegam, mas em silêncio).

Ainda falta um aparelho para:

| O quê | Por que o aparelho | Como conferir |
|---|---|---|
| O vídeo pelo MediaCodec e a câmera com os buffers reaproveitados (07/12: o `PixelPool` do decodificador e da câmera) | compila (`cargo ndk`); a mesma mudança no Media Foundation foi medida e testada | `examples/TesteAparelho`: o vídeo e as duas câmeras, girando a tela; a imagem certa e a memória parada |
| A rolagem do `ScrollBox` com escala 2,625 (07/12: a rolagem em pixels inteiros do aparelho) | medida no Windows (`scroll_copy` com 2,625) | um Android com escala 2,625: rolar um `ScrollBox` comprido; só a faixa nova repinta |
| A gota do cursor no `Edit`/`Memo` e as alças do `RichEditor` no toque (07/12) | conferidas por teste com toque simulado; decidido (08/12) que o toque que dá o foco com `auto_select` mostra as alças da seleção | tocar num campo com foco: a gota, arrastar sem selecionar, sumir em 4 s; tocar num campo sem foco: tudo selecionado com as alças, e o segundo toque dá a gota; no `RichEditor`, as alças da seleção |
| A `MediaSession` no Android (07/12): os botões na notificação, com o `RECEIVER_NOT_EXPORTED` (SDK 33+) | compila (`cargo ndk`); a `AylisActivity.java` nunca rodou com ela | um Android 12 e um 13 ou mais novo: tocar, pausar e pular pela notificação e pela tela bloqueada |
| A vista nativa recortada pelos popups no Android (07/12) | compila | um combo por cima de um `WebView`; com um buraco no recorte, o painel não recebe toque enquanto o popup está aberto (limitação) |
| A orientação travada no navegador do celular (07/12: o `screen.orientation.lock` em tela cheia) | compila para wasm | o Chrome do Android: tela cheia e a orientação deitada |
| Os acordes juntos e a entrada antes do trabalho de outras threads (30/11) no celular: o teclado do Android (`apply_keyboard_edits`) e a área segura do iOS continuam no `user_event`; os `post` passam a rodar no `about_to_wait` | compila (`cargo ndk`); nunca rodou no aparelho | um app com uma `CameraView` e um campo de texto: digitar com a câmera ligada, girar a tela e voltar do segundo plano; nada fica parado até o próximo toque |
| Loopback do áudio (`loopback:Android` no `AudioInput`) | no emulador as amostras chegam zeradas | tocar música noutro app e gravar pela aba de áudio do `TesteAparelho` |
| `BackgroundService` com a otimização de bateria da ASUS | o emulador não tem as listas do fabricante | ligar o serviço, fechar o app e deixar a tela apagada por meia hora |
| Papel de telefone (`Phone` com `dialer`) e `LockScreen` | o emulador não toca chamada de verdade nem tem bloqueio com senha | aceitar o papel de telefone, ligar para o aparelho; abrir pela notificação de tela cheia com a tela bloqueada |
| `Nfc` no Android (ler e gravar NDEF) | o emulador não tem NFC | uma tag NTAG no ZenFone: ler uma gravada pelo celular, gravar `text:`/`uri:` e ler de novo; uma tag só de leitura dá `on_error` |
| `Bluetooth` no Android (procurar, conectar, ler, notify; o clássico) | o emulador não tem Bluetooth | uma pulseira ou sensor BLE (frequência cardíaca, `180D`/`2A37` com `subscribe`); uma impressora térmica pareada com `open`/`send` |
| `Nfc` no desktop (leitor USB PC/SC) e na web (Web NFC) | não há leitor nesta máquina; a Web NFC só existe no Chrome do Android | um ACR122U com uma NTAG; o Chrome do ZenFone num endereço `https` |
| `Bluetooth` no Windows (`btleplug`) e na web (Web Bluetooth) | nesta máquina o adaptador é achado, mas nenhum aparelho BLE anunciava por perto (o próprio exemplo do `btleplug` também não viu nenhum) | um aparelho BLE ligado perto do PC; o teste `scans_the_real_adapter` (`--ignored`, feature `bluetooth`) e um form com `Bluetooth` |
| `PushNotifications` no Android (FCM sem o SDK) | o Java compila e o manifesto é conferido por teste; nunca registrou: precisa de um projeto no Firebase (o `google-services.json`) e de um aparelho ou emulador com o Google Play | um form com o componente e os quatro campos do Firebase; o `token` no `on_token`; mandar pela API HTTP v1 com o app aberto, em segundo plano e fechado (o toque dá `on_opened`) |
| `PushTrigger` + `WakeAppAction` no Android (a "chamada" com o app fechado e a tela bloqueada) | o Java compila; nunca rodou. Dúvidas: o toque repetindo (`FLAG_INSISTENT` no canal de toque), o fim do tempo chegar pelo `deleteIntent` e o app abrindo por cima do bloqueio no Android 9 do ZenFone e num Android 14 | o form de chamada do guia (`docs/push.md`); bloquear o aparelho, matar o app e mandar `kind=call`; atender, recusar e deixar o tempo acabar |
| `PushNotifications` no navegador, no Windows e no Linux | compilam e o `sw.js` foi conferido no Node; nunca receberam | Web Push: a página publicada em https com um par VAPID; WNS: o app em MSIX; Linux: o ntfy como distribuidor do UnifiedPush |
| Compartilhar arquivo do `AppLink` para outro app | conferido só o texto | botão "Compartilhar" do `TesteAparelho` com uma foto, para o WhatsApp ou o Gmail |
| `LocalStorage` no Android e no iOS (06/12): o `storage.json` na pasta interna do app | conferido no Windows e na web | um app que grava um valor, fechar e abrir: o valor volta |
| A lista de aparelhos da IDE com dois Android ligados (01/11) | só um aparelho por vez nesta máquina | o ZenFone e outro celular pelo cabo: escolher um no Executar e no "Depurar no aparelho" |
| Depurar pelo Wi-Fi (`aylis-tool android-wifi`) | o emulador já é rede | com o cabo, `android-wifi`; tirar o cabo e `debug-android` |
| `Gamepad` no Android (botões, direcional, analógico esquerdo, vibração) | o emulador não tem um controle de verdade | um controle Bluetooth ou USB-OTG no ZenFone, um form com `Gamepad` e `Label`s nos eventos |
| Corretor e sugestão do Aylis no celular (`spellcheck`, `autocomplete`); no Android (09/12, `textassist_android.rs` e o `spellQuery` da `AylisActivity`), o corretor do sistema (`SpellCheckerSession`), esperado até 300 ms na thread do `android_main`; a resposta atrasada confere os campos de novo (`nativeSpellReady`); "Adicionar ao dicionário" vale no app (o `UserDictionary` do sistema recusa apps comuns desde o Android 6) | no emulador `aylis_pixel_36` (Android 16, Gboard) em 09/12: a sessão do corretor abre (com o idioma do sistema e com `language = en-US`), as respostas chegam e voltam a cada palavra, a primeira conferência passa do prazo (a thread principal ocupada na abertura) e a resposta atrasada faz os campos conferirem de novo pelo que ficou guardado. Nenhuma palavra foi sublinhada: o corretor do Gboard desse emulador respondeu "está no dicionário" para todas, até `speling` e `wrng` (o pacote `spell_checker` dele estava vazio). Não conferidos: o sublinhado, as correções, o completar e o "Adicionar ao dicionário" com um corretor que responde de verdade | um Edit e um Memo com `spellcheck` e `autocomplete` no ZenFone (Android 9, Gboard) e no `aylis_pixel`: sublinhado, correções no toque longo, completar, "Adicionar ao dicionário"; com o corretor desligado nas configurações (nada marcado, sem travar) |
| 3D (aquecimento, bateria) | no ASUS ZenFone 5 (Adreno 512, GLES 3.2) o 3D já sai certo; desempenho medido em 01/11 no `examples/Estresse3D` com o corte do brilho em 8 px: 57/57/55/39/26/22 quadros/s para 1/4/9/16/25/36 lingotes (CPU a 42–46 °C; com o corte em 16 px dava 57/56/58/45/31/27). Falta deixar alguns minutos para ver o aquecimento e a bateria | `examples/Estresse3D`, alguns minutos com 1 e com 36 lingotes (ou a aba 3D do `examples/TesteAparelho`) |
| Canal de desenvolvimento sem cabo (o IP da máquina) | pelo cabo, conferido no ZenFone (01/11); sem cabo, só no desktop e por teste | Executar no Android pelo Wi-Fi, com o Inspetor do app e o hot reload |
| O `SystemBars` com o `targetSdk` 36 (09/12): as faixas das barras pintadas pelo Aylis e, do Android 15 em diante, o conteúdo devolvido à área livre pelos insets | conferido por captura no emulador com Android 14 e 16, em pé e com a barra de gestos | um Android 15 ou 16 de verdade: deitado com os três botões (a faixa de navegação de lado, sem o véu do sistema), com o recorte da câmera, esconder e mostrar cada barra (`status_bar_visible`, `navigation_bar_visible`) e abrir o teclado num campo embaixo (o campo sobe acima dele); e um Android 9 a 14 com os três botões |
| Barras do sistema, tecla Voltar, gestos e fim da rolagem (14/11: `SystemBars`, `on_back`, `on_swipe`, a gaveta pela borda, `swipe` do `TabControl`, `zoomable`, `swipe_actions`, `overscroll`) | conferidos por teste sem janela; o Java da `setSystemBars` compilado com o `javac`; nunca rodou num aparelho | o roteiro 140 no emulador `aylis_pixel` (Android 14: esticar) e no ZenFone (Android 9: o brilho), com a gaveta aberta pela borda sem brigar com o gesto de voltar do sistema |
| A orientação da tela no Android (14/11): o `screenOrientation` do manifesto e o `setRequestedOrientation` ao trocar de form, ao mudar a propriedade e pelo `Screen.set_orientation`; o `debug.aylis.orientation` | o manifesto conferido por teste e a assinatura JNI pelo `javap` contra o `android.jar`; nunca rodou num aparelho | o roteiro 155 no emulador `aylis_pixel` e no ZenFone (girando o aparelho, com a trava de rotação ligada e desligada) |
| O menu de texto dos campos e as alças da seleção no toque (14/11: o toque longo no `Edit`/`Memo` seleciona a palavra e abre Recortar, Copiar, Colar, Selecionar tudo; as alças arrastáveis) | conferidos por teste sem janela (toque simulado e área de transferência falsa); nunca rodou num aparelho | o roteiro 156 no Motorola Edge 30 Neo (Android 14, onde foi relatado), no ZenFone (Android 9) e no `aylis_pixel`: colar a senha e o endereço copiados de outro app, arrastar as alças, o tamanho das alças para o dedo |
| Android de 32 bits (`armeabi-v7a`, 13/11: TV box, celular de entrada) | o APK com `lib/armeabi-v7a` sai (14/11, com o Skia compilado pelo Aylis, o pacote `skia-android-armv7`); o Aylis nunca rodou num aparelho de 32 bits | um TV box ou celular de entrada com Android de 32 bits, o app publicado com "Também 32 bits" |
| Publicação: AAB na Play Store (teste interno) e o APK assinado instalado à mão | o AAB foi validado, mas não subiu para a loja | criar o teste interno na Play Console |
| O iPhone sem Mac (18/11): o `.ipa` sem assinatura (`publish --target ios --device --no-sign`) e o workflow do GitHub (`aylis-tool ci-ios`) | o workflow conferido por teste (os passos, os segredos, o YAML válido); nunca rodou no GitHub; o `.ipa` sem assinatura nunca passou pelo Sideloadly. A tela da IDE (Opções do projeto → iPhone (GitHub)) conferida por imagem; o copiar do `.p12` e do perfil, nunca com arquivos de verdade | com a 0.8.0 ou mais nova: `aylis-tool ci-ios` num projeto num repositório do GitHub, Run workflow, baixar o `.ipa` dos Artifacts e instalar pelo Sideloadly no Windows num iPhone com a conta gratuita; depois, com `--signed` e os segredos de uma conta paga |
| iOS no iPhone (tudo da seção Mac que vale para o iOS) | precisa de Mac e de um iPhone | `aylis-tool run app.aylisproj --target ios --device` |
| A Landing publicada no celular (11/11): a rolagem acompanhando o dedo; o 3D da documentação pelo WebGL num navegador sem WebGPU | a rolagem medida no ZenFone (22/11, Edge 138: de 12 para 30 quadros/s; falta o autor conferir e a escala quebrada de 2,625); o WebGL, no Edge sem janela (SwiftShader) com o `navigator.gpu` escondido | o site republicado, no Safari de um iPhone antes do iOS 26 e no Chrome de um Android; a página do `Model3D` na documentação |

## PC com outro hardware ou periférico

Feito e testado por código, mas a máquina do autor não tem o hardware para conferir até o fim:

| O quê | Por que | Como conferir |
|---|---|---|
| O vídeo HDR numa tela comum (29/11): no Windows, o conversor de vídeo do Direct3D 11.1 levando o PQ ou o HLG ao sRGB (o mapeamento de tons do driver, se a placa disser que faz) | escrito; os vídeos SDR de sempre conferidos (os testes do `aylis-media`); nunca rodou com um vídeo HDR | um MP4 HDR10 e um HLG num `VideoPlayer` com o form em `standard` (o roteiro, item 227); numa Intel e numa NVIDIA também |
| O quadro vazio no X11 sem compositor (08/12: reapresentar a última imagem do renderizador em vez de sair sem desenhar) | a fazer; o caso foi deduzido lendo o código | uma VM com X11 sem compositor (o Mint com o Xfce e a composição desligada): um app com uma animação parada e outra janela passando por cima; a área descoberta volta desenhada, sem branco nem lixo |
| O `keep_awake = system` sem o portal pelo logind (decidido em 08/12) | a fazer | numa sessão sem `xdg-desktop-portal` (uma sessão X11 na VM do Mint), um form com `keep_awake = system`: o sistema não suspende e a tela apaga no tempo dela; com `display`, a tela fica acesa |
| O vídeo pelo GStreamer no Linux com os buffers reaproveitados (07/12: o `PixelPool` do decodificador) | compila no WSL; nunca rodou com o pool | um MP4 no `VideoPlayer` numa VM de teste (Fedora): a imagem certa e a memória parada |
| O vídeo HDR no Linux (29/11): o `colorimetry` do GStreamer (`bt2100-pq`, `bt2100-hlg` ou a curva 14 e 15) liga o mapeamento de tons do Aylis (`hdr_to_sdr`) nos pixels RGBA | compilado e testado no WSL (a leitura do `colorimetry` e a conta); nunca rodou com um vídeo HDR | na VM Fedora, um MP4 HDR10 no exemplo `Player`: as cores normais (sem o lavado); conferir se o `colorimetry` que chega ao `appsink` diz a curva (se o `videoconvert` não passar, o vídeo segue lavado) |
| O vídeo HDR no Android (29/11): o `color-transfer-request` (SDR) pedido ao MediaCodec (Android 12+) e, se o formato de saída ainda disser PQ ou HLG (`color-transfer` 6 ou 7), o mapeamento do Aylis | compila para Android; nunca rodou | um celular com Android 12+ e um MP4 HDR10: as cores normais; no logcat, o `color-format` e, se der, o `color-transfer` da saída |
| O vídeo HDR no Windows (`color_output = hdr`, 29/11): o vídeo PQ (HDR10) ou HLG sai pelo processador de vídeo do Direct3D 11.1 em scRGB, acima do branco dos controles | escrito e testado com uma textura sintética (o caminho de volta e a cópia); a janela HDR conferida no monitor HDR desta máquina (29/11, 16 bits, a folga lida); o vídeo de verdade nunca rodou: não há vídeo HDR aqui | um monitor HDR com o HDR ligado no Windows e um MP4 HDR10 (HEVC Main10, PQ) e um HLG: o `VideoPlayer` num form com `color_output = hdr` (o roteiro, item 220). Conferir também numa placa Intel e numa NVIDIA (o `CheckVideoProcessorFormatConversion` pode dizer não, e aí sai o SDR) |
| O `on_topmost_lost` com o shell no Windows 10 (25/11): o "^" da bandeja lá é o `NotifyIconOverflowWindow` e o Iniciar e a central são do `ShellExperienceHost.exe`/`StartMenuExperienceHost.exe` | as classes e os processos estão na lista do `system`; nunca rodado num Windows 10 | `desktop_checks topmost` num Windows 10: o "^", o Iniciar e a central por cima do form dão `system true` |
| O projeto de serviço como serviço do Windows (11/12): o pausar e continuar (`sc pause`/`sc continue` com `allow_pause`, o `services.msc`) e os instaladores NSIS e Inno instalados de verdade | conferido na VM do Windows 11 como administrador (11/12): o `.msi` registra (`LocalSystem`, automático, `--service`), inicia, roda o `on_start` e o `on_stop` no `sc start`/`sc stop`, e o `msiexec /x` tira o serviço e a pasta; o `--install`/`--uninstall` do executável também. Falta o pausar e os instaladores NSIS/Inno | um projeto Serviço com `allow_pause`: `sc.exe pause <nome>` e `sc.exe continue <nome>` (o `on_pause`/`on_continue`); publicar com o instalador `nsis` e o `inno`, instalar, conferir o serviço rodando e desinstalar (roteiro, itens 359 e 362) |
| Imprimir pela impressora do sistema (`Report::print`, diálogo do Windows e GDI) | testado só o PDF e a visualização; a impressão real não saiu no papel | exemplo `report`, botão Imprimir, escolher uma impressora |
| O form transparente e com forma no Linux (18/11): `with_transparent` e o OpenGL com transparência, com um compositor (X11 com picom, Wayland); o desfoque só no KDE | escrito; não conferido | exemplo `shaped_forms` com `AYLIS_RENDERER=gpu` num Linux com compositor: fora da forma, o que está atrás |
| Imprimir no Linux (PDF aberto pelo `xdg-open`) | só compilado | o mesmo exemplo no WSL ou num Linux |
| A área de transferência no Wayland sem o XWayland (24/11): o `arboard` com o `wayland-data-control` fala com o compositor direto (o `ext-data-control` ou o `wlr-data-control`, que só o KDE e o wlroots têm); sem o protocolo, cai no X11 como antes | no WSLg o compositor não tem o protocolo: o arboard avisou e caiu no X11, e o texto foi e voltou certo; num Ubuntu 26.04 com GNOME 50 (24/11, por um app), o mesmo: o Mutter não tem o data-control, o aviso saiu pelo logger do app e o X11 funcionou; o caminho Wayland nunca rodou | num Linux com KDE ou sway (Wayland), um app com `Edit` aberto com `env -u DISPLAY` (sem o XWayland): Ctrl+C no app e colar num editor do sistema, e o contrário |
| Janelas e sistema de 23/11 no Linux (X11 pela `libX11` carregada na hora): `ui.cursor_position()` (`XQueryPointer`), o Caps e o Num Lock (a máscara do ponteiro), a captura de monitor (`XGetImage`, só 32 bits por pixel), o `device_path` (o nome da saída), a instância única (`flock` e o socket no `XDG_RUNTIME_DIR`); no Wayland, `None` e erro (o portal de captura fica de fora) | compilado no WSL; não rodado | exemplo `desktop_checks` (`cursor`, `capture`, `keys`, `monitors`, `single`) na VM Fedora com X11 e com Wayland |
| O `on_monitor_change` no Wayland (26/11): sem posição da janela no cliente, vale a saída em que a superfície entrou (`current_monitor` do winit), e a troca chega pela varredura de 2 s | testado só pelo `Ui` (sem janela); esta máquina tem um monitor | exemplo `window_reports` na VM Fedora com Wayland e dois monitores: arrastar a janela de um para o outro escreve `on_monitor_change` com o índice novo, uma vez |
| O `KeyboardCapture`, o cursor de imagem e o Scroll Lock no Linux (24/11): o `XGrabKeyboard` na conexão do winit, o inibidor de atalhos do Wayland (`zwp_keyboard_shortcuts_inhibit_manager_v1`), o `CustomCursor` do winit e a luz do Scroll Lock (`XGetKeyboardControl`) | compilado no WSL; não rodado | `desktop_checks grab` na VM Fedora com GNOME no Wayland (o GNOME pergunta se deixa o app pegar os atalhos: aceite; Super e Alt+Tab chegam ao app) e com X11 (Mint, Cinnamon); a mira como cursor nos dois; `scroll true` com o Scroll Lock ligado no X11 |
| A janela de vídeo no Linux (24/11): a ativação pelo token (`xdg_activation_v1.activate` com o `XDG_ACTIVATION_TOKEN`, `bring_to_front`), a escala fracionária do Wayland e a troca entre monitores (`form_scale`, `on_scale_change`), o fim do redimensionamento ao soltar a borda (300 ms sem tamanho novo), o `form_at_screen`/`pointer_over` no X11 com um gerenciador que põe moldura | no WSLg (22.04): pelo X11, o form sob o mouse e o `pointer_over` certos e o `on_resize_end` da largura mudada pelo código; pelo Wayland, o mouse `None` e o `pointer_over` falso; o compositor do WSLg não tem o `xdg-activation` (o `bring_to_front` caiu no pedido de atenção, sem erro) nem escala fracionária | exemplo `window_reports` na VM Fedora (GNOME, Wayland): com a escala em 125%, a primeira linha diz 1.25; arrastar a borda dá um `on_resize_end`; aberto pelo terminal do GNOME (que passa o `XDG_ACTIVATION_TOKEN`), `-- auto` com outra janela clicada antes dos 3 s: a janela volta com o foco (sem o token, só pisca). Na Mint (Cinnamon, X11): passar o mouse sobre a janela e sobre outra por cima dela (`pointer_over` true/false) |
| O tamanho pelo código e o monitor no GNOME pelo Wayland (24/11): o `request_inner_size` que o winit aplica na hora (sem `Resized`) e o Aylis acompanha; o `form_monitor` pelo `wl_surface.enter`, conferido a cada volta enquanto falta; o aviso do `.desktop` que falta para o GNOME lembrar a permissão do `KeyboardCapture` | no WSLg pelo Wayland: a janela foi a 900 × 560 e 520 × 560 com o form, os `on_resize_end` e o `form_monitor` certo com 1 s; no X11, igual a antes. O defeito foi relatado num Ubuntu 26.04 (GNOME 50) | `window_reports -- size` no Fedora com GNOME no Wayland (`env -u DISPLAY`), também com `--features gpu`; um tamanho maior que a área livre do monitor (o form fica com o que coube); `desktop_checks grab` sem instalar (o aviso do `.desktop` no stderr, a pergunta do GNOME volta) e com um `~/.local/share/applications/desktop_checks.desktop` (aceite uma vez; na segunda abertura o GNOME não pergunta) |
| Iniciar com o sistema no Linux (24/11): o `<app>.desktop` em `~/.config/autostart` (o `Exec` com o caminho entre aspas), e a instância única com o nome do projeto e a soltura | compilado; não rodado | `desktop_checks login on` na VM Fedora (GNOME) e na Mint (Cinnamon), sair e entrar: o app abre; `login off` tira o arquivo. `desktop_checks quiet` como no Windows |
| A janela sem o branco da abertura no Linux e no macOS (19/11): nasce escondida e aparece com o primeiro quadro | escrito; conferido só no Windows | `cargo run -p aylis-platform-winit --example window_start --features gpu -- normal --stay`: a janela aparece já escura |
| A tela cheia num segundo monitor (`monitor` do form com `window_state = full_screen`), de nascença e pedida depois (19/11) | conferido só no monitor principal | o exemplo `window_start full` com `monitor = 1` no form: cobre o segundo monitor inteiro |
| Os pacotes de Linux (14/11): `android-sdk`, `android-ndk` e `dotnet` | o `dotnet` instalado e usado no Ubuntu 26.04 e no Fedora 45 (21/11); o `android-sdk` e o `android-ndk` nunca instalados num Linux | `aylis-tool packages install android-sdk android-ndk dotnet` num Linux; publicar um app para Android e compilar um projeto em C# |
| `UrlScheme` no Linux (o `.desktop` do usuário com o `xdg-mime`, o socket que repassa o link à cópia aberta, o prefixo no `.desktop` do `.deb`) | o módulo conferido com o `rustc` para Linux e o `.deb` por teste; nunca rodou | exemplo `url_scheme` num Linux com desktop: `xdg-open meuapp://teste` com o app fechado e aberto; instalar o `.deb` de um app com `UrlScheme` ligado |
| Vídeo pelo GStreamer depois da revisão de 31/10 (aberto na thread de vídeo, trilha lida aos poucos) e o `cpal` 0.18 (ALSA/PipeWire) | só revisado; não compilado para Linux nesta máquina | exemplo `Player` num Linux |
| A parede de vídeos numa placa integrada (25/11): o `Wait` só com a cerca pendente, a cópia parcial para o buffer de trás com o `Present1` (`FLIP_SEQUENTIAL`) e a `exclusion` sem copiar o fundo, no Direct2D | medido só na AMD RX 9070 XT, onde a cópia da janela e a do fundo já eram baratas (a pintura com `difference` de 21,4 para 9–13 ms; a `exclusion` igual à `difference`); o relato era numa Intel UHD 770 com 99% de 3D | numa máquina com a Intel UHD 770 (de preferência com o monitor ligado nela), `examples/MarcaDagua` com `gpu` = `Intel` no form, `--grid 16` e `--grid 64`, com `exclusion` (o padrão) e `--blend difference`: o 3D da Intel pelo contador `\GPU Engine(*)\Utilization Percentage` do processo e a pintura pelo `profile` (`blend_layers`); comparar com a 0.11.0 |
| Escolher a placa de vídeo com duas GPUs (`gpu` no projeto, `AYLIS_GPU`) | a máquina tem uma GPU só; conferido que a escolha pelo nome acha a placa certa | um notebook com GPU integrada e dedicada; a linha de bench mostra a placa usada |
| O vídeo pela textura (W15) com o canvas Direct2D numa placa e o decodificador do Media Foundation noutra (12/11) | a máquina tem uma GPU só | num notebook com duas placas: o vídeo cai na cópia pela CPU e o desenho sai igual |
| Windows ARM (`aarch64-pc-windows-msvc`, 29/11; o alvo `windows-arm64` do `aylis-tool` desde 07/12) | o código compila; o publicar e os instaladores de ARM64 conferidos por teste; falta um aparelho | um Snapdragon ou uma VM ARM: instalar o NSIS, o Inno e o msi de ARM64 e abrir; a IDE e um app publicado desenham; Executar com o `aylis-tool` nativo e com o x64 emulado |
| O amostrador do profiler no Windows ARM64 (09/12: `Pc`/`Sp`, o unwind pelas tabelas e a folha pelo `Lr`) | compila e passa no clippy para `aarch64-pc-windows-msvc` (o `sampler.rs` sozinho; o crate inteiro pede o C++ de ARM64 do Visual Studio por causa do `ring`); o x64 conferido pelo teste | um Snapdragon ou uma VM ARM: `cargo test -p aylis-platform-winit --test sampler` nativo e o Profiler da IDE num app em execução (a árvore de chamadas com nomes, sem travar o app) |
| O WebView2 fixo (120+) no Windows 10 (07/12: o `icacls` das contas de contêiner nos instaladores) | gerado e conferido por teste; o `.msi` compila no WiX real (08/12) | uma VM com Windows 10 limpo: instalar pelo NSIS, pelo Inno e pelo `.msi`; a pasta `WebView2` com leitura para "ALL APPLICATION PACKAGES" e "ALL RESTRICTED APPLICATION PACKAGES" (Propriedades → Segurança) e a página abrindo |
| Duas saídas de áudio reais tocando juntas (`AudioPlayer::open_on`/`set_outputs`, o `delay` de cada uma) e, no Linux, o monitor do PipeWire como entrada (06/11) | conferido por teste e com uma saída | o alto-falante e um fone Bluetooth com atrasos diferentes; no Linux, gravar o que toca pelo monitor |
| `request_attention`, `bottommost` e `confine_cursor = window` no Linux e no macOS (20/11) | vão pelo `winit`; conferidos só no Windows | `cargo run -p aylis-platform-winit --example window_features` nas VMs (Fedora, Mint) e num Mac |
| Seguir o monitor (`gpu` = `monitor` no projeto ou no form; [gpu-por-monitor.md](gpu-por-monitor.md)) | testado numa placa só, com o WARP no lugar da segunda (11/11); precisa de monitores ligados em placas diferentes | a máquina dos seis monitores: arrastar a janela da dedicada para a integrada, com e sem `AYLIS_PRESENT=composition`, com um `Model3D` e um `VideoPlayer` |
| Form em vários monitores (`span_monitors`, uma janela por monitor; [gpu-por-monitor.md](gpu-por-monitor.md)) | a máquina tem um monitor: conferido por teste (os pedaços, a pintura de cada pedaço igual ao recorte do form no Skia e no Direct2D, a entrada, a lista do ComboBox) e com `AYLIS_SPAN_SPLIT=2` (o monitor contado como dois: duas janelas de verdade, o clique em cada uma, desligar e religar), no Direct2D e no Skia GPU (14/11) | na máquina dos seis monitores, `cargo run -p aylis-platform-winit --example span_monitors --features d2d` (e com `-- --full`, o telão): 1) o form no meio de dois monitores de placas diferentes vira duas janelas sem moldura, uma só na barra de tarefas e no Alt+Tab; 2) `AYLIS_D2D_DEBUG=1`: cada janela na placa do seu monitor, sem travar; 3) passar o mouse de um monitor para o outro sobre o form: o realce não pisca nem some na divisa; apertar o botão da esquerda e soltar já no outro monitor (o botão solta o realce, sem clique); 4) clicar numa janela e depois na outra: o `on_deactivate` não aparece no terminal; 5) abrir o ComboBox perto da divisa de baixo: a lista fica no monitor dele; 6) o form num monitor a 100% e noutro a 150%: o form com a escala da principal nos dois, sem mudar de tamanho; 7) desligar um monitor com o app aberto: as janelas se refazem; 8) com `AYLIS_RENDERER=gpu` (o Skia), repetir 1 a 3 |
| O print sobre todos os monitores em pixels físicos (`physical_pixels` com `full_screen` e `span_monitors`, o pedido do NoOBS de 14/11; [gpu-por-monitor.md](gpu-por-monitor.md)) | a máquina tem um monitor a 150%: conferido por teste (a origem negativa, o pixel da tela no form, cada pedaço igual ao recorte do print pixel a pixel no Skia e no Direct2D) e com `AYLIS_SPAN_SPLIT=2` (o print aberto e liberado 20 vezes, o clique no pixel certo, ~75 ms para abrir) | num PC com dois monitores de escalas diferentes, um deles à esquerda do principal (origem negativa, como (-1920, 0, 5760, 2160)): `cargo run --release -p aylis-platform-winit --example print_overlay --features d2d -- --auto`: 1) o print cobre os dois de uma vez, sem atraso entre eles e sem aparecer antes num só; 2) `clique no pixel certo: sim` (o clique vai ao monitor da direita); 3) o quadriculado de 1 px no canto de cima à esquerda do monitor da esquerda nítido, sem borrão (a imagem bate pixel a pixel); 4) a mediana de abrir perto de 100 ms ou menos; 5) no NoOBS, o atalho com outro app à frente: a seleção feita no monitor a 100% e no a 150% recorta exatamente o que estava sob o mouse |
| Seguir o monitor no Linux (Wayland, `gpu_linux.rs`) | no WSL: a troca de contexto entre o D3D12 e o llvmpipe e o quadro depois dela; o compositor do WSLg não tem o `linux-dmabuf` v4 | um Linux com duas placas no GNOME ou no KDE (Wayland): `AYLIS_DEBUG_GL=1 cargo run -p aylis-platform-winit --example gpu_monitor` e arrastar a janela para um monitor da outra placa |
| Traçado de raios no Vulkan e no Metal | testado no DX12 (Windows) | exemplo `model3d` com "Traçado de raios" num Linux ou Mac com GPU que tenha ray query |
| FBX de verdade (Mixamo, Maya, Blender) | aguardando os arquivos do autor | exemplo `model3d` com o arquivo |
| Pacote da IDE no Linux (`ide-package --target linux`: `.desktop`, MIME, ícones) | instalado pelo `instalar.sh` no Fedora 45 e pelo `.deb` no Ubuntu 26.04 e no Mint 22.3 (20 a 22/11): o atalho e a IDE abrem; falta abrir um `.aylisproj` pelo gerenciador de arquivos | `instalar.sh` num Linux com desktop e abrir um `.aylisproj` pelo gerenciador de arquivos |
| Câmera no Linux | a webcam no WSL pede o `usbipd-win` | `CameraView` num Linux com webcam |
| `Gamepad` com um controle de verdade (Windows, Linux, navegador) | a máquina do autor não tem um controle ligado; o `gilrs` abre e lista vazio | ligar um controle de Xbox ou PlayStation, um form com `Gamepad`; `rumble` no Windows |
| Agente de depuração remota em outro PC (`debug-agent`, `agent-run`, `agent-dap`) | conferido com agente e cliente na mesma máquina | agente num servidor Windows ou Linux, pareado pelo código |

## Leitor de tela e entrada de idiomas (IME)

O Aylis expõe a árvore de acessibilidade pelo AccessKit (no Windows, conferido pelo UI
Automation) e a entrada por IME pelo winit, mas o uso de verdade, com um leitor de tela e um
teclado de outro idioma, ainda não foi conferido em nenhuma plataforma. Software para
governo costuma exigir acessibilidade. Use a `Galeria` e o `IBGE` (grade, mestre-detalhe,
campos).

| O quê | Leitor ou IME | Como conferir |
|---|---|---|
| Ler um form: título, rótulos, botões, o valor de cada campo | Narrador e NVDA (Windows), TalkBack (Android), VoiceOver (Mac e iPhone) | abrir o form e navegar com as teclas do leitor; cada controle diz o nome (o `label` ou o texto ao lado) e o papel |
| Navegar com Tab e Shift+Tab, e o Enter como Tab (`tab_keys`) | os mesmos | a ordem do `tab_order`; o leitor anuncia o controle que ganha o foco |
| Preencher um Edit, um NumberBox e um DateEdit | os mesmos | o leitor repete o que foi digitado; a máscara e o `char_map` não confundem o que é lido |
| A grade (`DataGrid`/`DBGrid`): linha, coluna, cabeçalho e o valor da célula | os mesmos | andar com as setas; o leitor diz "linha 3, Nome, Maria" |
| Botões só com ícone | os mesmos | o leitor diz o `hint` (o ícone sozinho não tem nome) |
| Caixas de mensagem e modais | os mesmos | o foco vai para a caixa e volta ao fechar; o texto é lido |
| Japonês e chinês pelo IME: a palavra em composição aparece no campo, e a escolha do candidato entra | IME do Windows, do macOS e o teclado do celular | digitar num Edit e num Memo; a janela de candidatos fica perto do cursor |
| Coreano (a sílaba montada letra a letra) e o árabe (da direita para a esquerda) | IME do sistema | o mesmo, com o form espelhado no árabe |
| Botão com `accessible_name` (o relatório do Tabernáculo, C29) | Narrador e NVDA, TalkBack, VoiceOver | o leitor diz o `accessible_name`, e não o texto ou o ícone do botão |

**Roteiro do Narrador (Windows), para ouvir**

O que a UI Automation entrega já é conferido sem ouvir: o teste `ui_automation` (janela real,
`cargo test -p aylis-platform-winit --features cpu --test ui_automation`) lê o tipo, o nome, o
valor e o AutomationId de um rótulo, um campo, uma caixa, um deslizante e um botão, e escreve,
marca, desliza, clica e muda o foco pelos padrões; o `keyboard_only` (`aylis-controls`) faz o
caminho só pelo teclado. Falta ouvir, com o Narrador (Ctrl+Win+Enter liga e desliga):

1. Abrir a `Galeria` (ou o `IBGE`). O Narrador diz o título da janela.
2. Tab por todos os controles. Cada um diz o nome e o papel ("Salvar, botão"; "Aceito os
   termos, caixa de seleção, desmarcada"); o campo vazio diz a dica (`placeholder`).
3. Num `Edit`, digitar: o Narrador repete as letras; Caps+setas leem o texto.
4. Espaço numa `CheckBox`: diz "marcada"/"desmarcada". Setas num grupo de `RadioButton`: passa
   ao próximo, marca e diz o nome.
5. Setas num `TrackBar`: diz o valor novo. Setas num `ListBox` e num `ComboBox`: diz o item.
6. Caps+Espaço (modo de verificação) e as setas: o Narrador anda pelos controles sem o Tab,
   inclusive pelos rótulos.
7. Abrir uma caixa do `message_dlg`: o texto é lido e o foco volta ao fechar.
8. O mesmo com o NVDA (Insert como tecla do leitor), se der.

Anotar o que o leitor disse de diferente do esperado, com o controle e a tecla.

**Do relatório do Tabernáculo (12/11), fora do Windows**

- O vídeo por endereço (`file` com `https://`), W11: no Linux pelo `uridecodebin` do GStreamer, no
  macOS pelo `NSURL` do AVFoundation. No Windows foi conferido pelo Media Foundation.
  O mesmo para o som sozinho por endereço (`HttpSource`, feature `http`, leitura por `Range`) no
  `MediaPlayer`, no `VideoPlayer` só de som e no `open_audio_location` (12/11).
- A foto do `snapshot` com o WebView (W10) é só do Windows (o `PrintWindow`); no Linux e no macOS a
  foto continua sem o que o navegador pinta.
- O `auto_size` do form (L07) pede o tamanho à janela: conferir que no macOS e no Linux a janela
  acompanha.

- **Arrastar para uma janela do app por cima de outra (macOS e Linux):** no Windows, o destino é
  a janela à vista no ponto (17/11). Nos outros sistemas, o Aylis só procura outra janela quando
  o mouse sai da janela de origem; conferir se uma janela pequena por cima de uma grande recebe
  o soltar e, se não, achar a ordem das janelas em cada sistema.
- **`MediaSession` (21/11):** no Windows, com um app tocando, o quadro do volume (as teclas de
  volume ou de mídia) mostra o título, o artista e a capa, e play, pausa, próxima e anterior
  controlam o app (o SMTC compila, mas não foi visto na tela). No Linux (a VM com o Fedora), o
  painel do GNOME e o `playerctl metadata` mostram o mesmo (o MPRIS passou no D-Bus do WSL, sem
  painel). No navegador, o controle de mídia do Chrome. No macOS, no iOS e no Android ainda não
  há implementação.

**Os testes extremos de 26/11 (histórico, seção 23)**

- **A latência até o monitor:** o `input_latency` mede da mensagem postada ao quadro
  apresentado; falta o caminho do mouse até a fila (o driver, o USB) e o compositor e o
  monitor depois da apresentação. Com uma câmera de 240 quadros por segundo (o câmera lenta de
  um celular) filmando o mouse e a tela, ou um fotodiodo no canto do quadrado, contar os
  quadros entre o mouse andar e o quadrado andar, no Direct2D e no Skia, a 60 Hz e a 144 Hz.
- **O leitor de tela em escala:** com o NVDA e o Narrador, abrir a `giant_screen` (18 mil
  controles) e um DBGrid de 10 milhões de linhas, e conferir que a tela não fica lenta com o
  leitor ligado, que o leitor diz "linha 5 de 10.000.000" no grid (o `row_count` da tabela) e
  que andar pelas linhas com as setas acompanha.

**Os recursos de 01/12 (histórico, seção 30)**

- **Gravar vídeo da câmera:** no Android (o MediaCodec/MediaMuxer) e no macOS/iOS (o
  AVAssetWriter) a gravação ainda não existe: o `on_error` avisa. Conferir a do navegador
  (o `MediaRecorder`) num Chrome de verdade.
- **O `rate` com o tom preservado e o Opus:** no Android e no iOS, tocar um áudio em 1,5× e um
  `.webm`/`.ogg` com Opus.
- **As listas de áudio:** no Linux e no macOS, conferir os nomes, o padrão e o `id` (o
  `is_communications` sai sempre falso fora do Windows).
- **O tema do sistema e o `reduced_motion`:** trocar claro/escuro e "reduzir movimento" no
  macOS, no Linux (o portal do GNOME/KDE), no Android e no iOS, com o app aberto.
- **A janela encoberta:** no macOS e no X11, cobrir a janela inteira com outra e conferir o
  `on_visibility_change` e a animação parada.
- **O IME:** no Linux (o IBus/Fcitx) e no macOS, a composição sublinhada e os candidatos no cursor.
- **Arrastar para fora e os arquivos na área de transferência:** no macOS e no Linux,
  arrastar um arquivo do app para o Finder/Nautilus e colar arquivos copiados neles.
- **Iniciar com o sistema com argumentos:** no macOS (o LaunchAgent) e numa VM Linux de
  verdade (o `.desktop` do autostart), conferir que o app abre com os argumentos.
- **O id do toast:** no Android, tocar em duas notificações diferentes e conferir o id de cada.
