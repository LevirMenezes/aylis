# Roteiro de conferência

O que está feito e só espera a confirmação do autor (desde 07/12, os
[ajustes pendentes](ajustes-pendentes.md) têm só o que falta fazer: o feito sai de lá e entra
aqui). O que precisa de hardware ou de outra máquina ficou para depois (decidido em 05/11). Cada
item diz onde ir, o que fazer e o que deve acontecer. Responda pelo número (ok, ou o que deu
diferente); o que for confirmado sai deste roteiro. Onde um item diz "detalhes nos pendentes", é
o `ajustes-pendentes.md` de antes de 07/12/2026: `git show d033a451:docs/ajustes-pendentes.md`.

Antes de começar, a IDE do repositório recompilada: `cargo run --release -p aylis-ide`.

As Sessões 1 (a IDE com o NoOBS) e 2 (a IDE com o ERP) foram conferidas e confirmadas pelo autor
em 07/11, e as Sessões 3 a 7 em 08/11 (com o Claude pelo MCP da IDE): o que passou saiu dos pendentes
(está no commit). Na noite de 08/11, depois dos ajustes, voltaram e
foram aprovados os itens 38, 41, 48, 59 e 67. Os números dos itens continuam os mesmos.

## Para conferir de novo

95. **Duas sessões no mesmo projeto** (item 71). Numa conversa do Claude, abra um projeto pelo
    Aylis; noutra conversa (o Claude Desktop, ou outro Claude Code), peça o mesmo projeto.
    *Esperado:* as duas ficam na mesma IDE, com os dois títulos na barra da janela, e a mudança de
    uma aparece para a outra; fechando uma conversa, o título dela sai e a outra continua. Peça
    outro projeto na segunda: ele abre noutra IDE, e o primeiro continua aberto na primeira.
    Em 08/11 à noite: a mesma IDE, certo, mas o registro da IDE só tinha a sessão do Claude Code.
    **Próximo passo:** na conversa do Claude Desktop, chamar o `session_title` com "Teste Desktop" e
    dizer o que a barra da IDE mostra (os dois títulos, só o novo, ou só o do Claude Code).
92. **A sessão do Claude abre a IDE** (item 68). Com a IDE fechada, numa conversa no Claude
    Desktop (ou numa sessão do Claude Code), peça para usar o Aylis. *Esperado:* a IDE abre
    sozinha, a resposta diz "Abri a IDE do Aylis para esta conversa", com o título da conversa na
    barra da janela; as chamadas vão para ela, com todas as ferramentas da IDE desde a primeira;
    outra conversa abre outra IDE. (No Claude Code, a abertura e o aviso passaram em 08/11 à noite.)

97. **O compilador separado da IDE** (pedido de 09/11). Antes, recompile também o `aylis-tools`
    (`cargo build -p aylis-tools`, com as conversas do Claude fechadas: a ponte do MCP prende o
    `aylis-tool.exe`). Abra o Paint (Rust) e dê Ctrl+F9; depois F9; depois Parar (Ctrl+F2)
    no meio de um "Compilar em release". *Esperado:* nas MENSAGENS, "Gerando o código", "Verificando
    o projeto" e a compilação, com os erros clicáveis como antes; o Gerenciador de Tarefas mostra um
    `aylis-tool.exe` enquanto compila; o Parar encerra o `aylis-tool` e o `cargo` juntos. Num
    terminal, `aylis-tool build examples/Paint/Paint.aylisproj` faz o mesmo, e a Calculadora (Free Pascal)
    só gera e verifica.
98. **O Design no código de um form sem aba** (relatado em 10/11). Abra um projeto com dois
    forms, só com o principal aberto; abra o fonte do outro (pelo Pesquisar no projeto ou pela
    lista de arquivos) e clique em Design (ou F12). *Esperado:* abre o form desse fonte numa aba
    nova, e não o último design mostrado. (O mínimo do Rust no "Verificar ambiente" também passou
    a 1.92 desde a 0.5.0, o `rust-version` dos crates: um Rust mais velho aparece como
    desatualizado.)
99. **O aviso de versão nova** (pedido de 10/11, como no NoOBS). Na IDE, Ajuda → Verificar
    atualizações. *Esperado:* "O Aylis está atualizado (versão <a da IDE, hoje 0.9.2>)." Ajuda → "Avisar de novas
    versões" vem marcado e desmarca/marca. Com uma release mais nova no GitHub, a IDE instalada
    (não a do `target/`, que só consulta pelo menu) mostra, uma vez por dia depois das 6 h, a faixa
    "Nova versão do Aylis disponível" abaixo da barra, com "Abrir página" e o ✕.
100. **Duas conversas, dois projetos** (relatado em 10/11). Antes, feche o Claude Desktop e
    recompile o `aylis-tools` (as pontes antigas prendem o `aylis-tool.exe`). Numa conversa do
    Claude Desktop, peça para trabalhar no NoOBS; noutra, no RTSPlayer, com as duas IDEs abertas.
    *Esperado:* cada conversa passa o `project` nas chamadas e mexe só na IDE do seu projeto; o
    título de cada uma aparece só na janela da IDE dela; uma chamada sem `project` volta recusada,
    com a lista das IDEs abertas; pedir para abrir outro projeto abre noutra IDE, sem trocar o
    projeto da IDE da outra conversa.
101. **O relatório do MCP do RTSPlayer** (10/11, os 16 itens; detalhes nos pendentes). Com a IDE
    e o `aylis-tools` recompilados e o RTSPlayer aberto:
    - os bindings e os cliques nas linhas: `bindings` no `DataRepeater` (o texto aparece nas linhas);
      um botão de linha chama o handler do form;
    - pelo Claude: `class_info` de um Label (os valores de `trimming`); um `set_layout` com dois
      erros devolve os dois; `patch_layout` de um painel; `app_command` `snapshot` mostra a tela;
    - `run_without_debug` com um erro no código responde com o erro; a primeira compilação
      responde "ainda compilando" e o `build_wait` traz o fim;
    - Projeto → Novo fonte… cria e abre o arquivo;
    - o RTSPlayer sem o `[workspace]` à mão no `Cargo.toml` compila depois do "Gerar código", e com
      `"features": ["media"]` no `.aylisproj` mantém a feature sem componente de mídia.
102. **O relatório do InsightDB e o compilador com o app aberto** (11/11; detalhes nos pendentes).
    - Com o NoOBS instalado aberto, compile o NoOBS do repositório: compila. Com o NoOBS do
      repositório aberto: recusa dizendo o caminho (ou encerra só ele, com "Encerrar o app aberto").
    - Feche e reabra a IDE com o app aberto e clique em Parar: o app fecha.
    - Rótulos ancorados à direita e embaixo acompanham a janela em tela cheia e a célula do
      GridLayout.
    - Pelo Claude: `move_form`, `new_form` com `file`, `designer_snapshot`, `compare_image` com a
      tela antiga, `search_icons`, um `app_command` por um nome repetido (recusa com os caminhos).
    - Chart: `value_format: full`, `label_angle: 45`, `legend_position: bottom`, rosca com
      `slice_labels: outside` e `colors`; barra deitada com `stacked`; DataGrid com `indicator` e
      `highlight_current` desligados.
    - Um botão de aba com `radius: [8, 8, -8, -8]`: cantos de cima redondos e os de baixo abrindo
      para fora.
    - Um form numa subpasta (`move_form` para `forms/painel/x.json`): o código vai para
      `rust/src/forms/painel/x.rs` e o projeto compila.
    - Tirar o evento de um botão cujo handler ninguém mexeu: na geração, o handler sai; com
      código, fica, e o Compilar avisa "não é chamado por nenhum evento".

103. **Renomear no MediaCard** (pedido de 11/11). Num MediaCard com `editable_title` e o
    `on_rename` ligado: o clique no nome abre o campo com o nome selecionado; Enter grava e o
    handler recebe o nome novo; Esc volta o nome; o clique fora (no fundo ou na miniatura) grava,
    e esse clique na miniatura não abre o item. A miniatura, depois, abre normalmente.

104. **A placa de vídeo de cada janela** (11/11; detalhes em `docs/gpu-por-monitor.md`). Com
    `set AYLIS_GPU_SWITCH=warp`, rode `cargo run -p aylis-platform-winit --example gpu_monitor
    --features d2d` e arraste a janela com o mouse de um monitor para o outro: a janela troca de
    placa (o texto mostra "Microsoft Basic Render Driver" ou a Radeon) só ao soltar, e o desenho
    continua igual. Sem a variável, não troca. Nas Opções do projeto, Placa de vídeo tem
    "Seguir o monitor".
    No Windows também: `cargo run -p aylis-platform-winit --example gpu_monitor --features d2d
    -- --toggle 4` troca a `gpu` do form entre a Radeon e o WARP (4 trocas impressas).

105. **R01 e R02 do relatório do Tabernáculo** (11/11). Copie `reproducoes/` do relatório para a
    raiz do Aylis e rode o `rodar.ps1` (as variáveis agora são `AYLIS_*`): nenhum caso cai nem
    fecha com erro, o form secundário fica em tela cheia no monitor dele (com o segundo monitor
    ligado, o `segunda-outro-monitor` vai para ele), e nenhum caso fica `PARADO` depois do
    `request_close`. Num app de verdade: uma projeção sem borda, por cima e sem dona, em tela
    cheia ao nascer, abre direto, sem o Timer que esperava o HWND.

106. **G01 e G08 do relatório do Tabernáculo** (11/11). Num projeto em Rust: ponha no
    `Cargo.toml`, acima do bloco do renderizador, um comentário `# aylis:render: lembrete` e
    uma dependência sua, e mude o renderizador nas Opções do projeto: a dependência fica. Rode
    `cargo fmt` no projeto (o `impl FrmX {}` vazio fica numa linha), ligue um evento novo no
    designer e salve: o handler aparece dentro do `impl` e o projeto compila.

107. **Relatório do Tabernáculo, lotes 1 e 2** (11 e 12/11; detalhes nos pendentes). Arraste um
    arquivo do Explorer sobre uma `FileDropZone` com filtro: o recusado chama `on_reject` e o
    `on_change` traz só os novos. Feche a IDE com um form alterado: avisa uma vez. Num form, um
    Button com `default_button` e outro com `cancel_button`: Enter e Esc clicam neles. Um Timer
    com `one_shot` dispara uma vez. Um form com `close_action` free some ao fechar.

108. **Relatório do Tabernáculo, lote 3: controles e tema** (12/11). Na galeria: o Popover abre
    ao lado do botão e fecha com o clique fora e com Esc; o DateTimeEdit troca o dia com ↑/↓ na
    data e os minutos na hora; o ComboBox com `groups` mostra as cabeças e pula a opção de
    `disabled_items`; o markup do Label com `<i>`, `<small>` e `<color=text_muted>`; três Buttons
    `checkable` com o mesmo `group_index` se comportam como abas. Num tema, `"border_sides":
    [0, 0, 0, 3]` num estilo de Label sublinha; `"border_style": "dashed"` traceja.

109. **Relatório do Tabernáculo, lote 4: layout e texto** (12/11). Um Layout com `gap` 8 e três
    filhos em cima; um FlowLayout com `v_align` center e um Layout com `grow` 1 no meio (empurra o
    resto para a direita); uma GridLayout com um filho em `grid_row` 1, `grid_column` 2; um
    ScrollBox com `gutter` desligado (o conteúdo usa a largura toda). Um Label com `line_height`
    1.6 e `wrap`, e outro com `text_shadow`.

110. **Relatório do Tabernáculo, lotes 5 e 6: mídia, WebView e projeto** (12/11). Um VideoPlayer
    com `file` `https://...mp4` toca no Windows; no fim, a barra fica no fim. Um WebView com
    `background_color` escuro não pisca branco. Crie um projeto novo: o `Cargo.toml` usa o Aylis
    do crates.io (`version = "..."`), e trocar "Aylis do projeto" nas Opções para uma pasta troca
    as dependências. Num form, `"class": "ImageView"`: o Gerar código avisa e sugere `Image`.

111. **Relatório do Tabernáculo, lote 7: IDE e MCP** (12/11). Pelo MCP: `set_property` com um
    argumento errado (`propery`) é recusado com a lista; `set_properties` e `move_component`
    funcionam e o Ctrl+Z desfaz. Na IDE, a árvore do projeto abre fechada, e as pastas que você
    abrir continuam abertas ao reabrir o projeto. Um fonte sem form no editor deixa o Design
    desligado.

112. **Lote 7, o resto: o build e o MCP** (12/11). Compile o Tabernáculo pela IDE e rode `git
    status`: só muda o que a linha "ℹ A compilação mudou…" das Mensagens explicar. Pelo Claude
    Code: `menu` com um texto repetido é recusado com os caminhos, e pelo caminho funciona; no
    "Verificar ambiente", o `dialog_state` mostra cada "Corrigir…" com um rótulo diferente; um
    `build` longo responde "em andamento" e o `task_status` traz o fim; o `output` com `source`
    `program` só traz o app; com dois apps abertos, `app_command` com `app` escolhe um, e o
    `snapshot` aparece como imagem.

113. **Lote 7: form em pasta, frame, tema e testes pelo MCP** (12/11). Na IDE, "Novo form" com a
    pasta `biblia` cria `forms/biblia/...json`. Pelo MCP: `new_frame` com `host` põe o Frame no
    outro form; `set_theme` muda um token e os forms abertos acompanham; `check`, `test` e
    `screenshot` (a foto aparece como imagem) num projeto confiado.

114. **Modo sem plataforma** (12/11). No Tabernáculo, troque o `ForaDaTela` e o Timer de 500 ms
    do `mostruario` por `aylis::headless::Headless` (`open`, `click`, `type_text`, `save_png`): a
    foto sai igual à da janela.

115. **Vídeo por textura e som por endereço** (12/11). Rode `cargo run --release -p aylis-media
    --example video --features d2d -- <um 4K> --stats`: o rodapé diz "textura" e a CPU fica baixa;
    com `--cpu-frames`, "pixels". No Tabernáculo, as projeções pintando por `current_video_frame`
    e `Frame::draw`. Um MediaPlayer com `file` `https://.../musica.mp3` toca, e arrastar a
    posição funciona.

116. **Abas laterais, gap do tema e rodapé do modal** (12/11). Um TabControl com `tab_position`
    `left`: as abas em coluna, Cima/Baixo trocam. Um tema com `"ButtonGroup": {"gap": 0}` cola os
    botões. Um `MessageDialog.footer` com `padding` menor encurta o rodapé. Mudar `width` do form
    com o app rodando muda a janela; `client_width` define a área sem a borda. Redimensionar a
    janela de uma grade: nenhum quadro com a largura de antes. O ícone da bandeja a 150% nítido.

117. **Opacidade de grupo no navegador e o create_in** (12/11). Publique um app para a web com um
    painel em `opacity` 0.5 e dois filhos sobrepostos: o de baixo não aparece através do de cima.
    No Tabernáculo, os 66 livros e as 150 teclas por `create_in` na máquina da igreja (antes, ~6,8
    ms). Editar à mão um handler e rodar `cargo fmt`: o "Sincronizar código" não mostra pendência.

118. **Cantos da janela com a barra própria** (12/11). `cargo run -p aylis-platform-winit --example
    titlebar --features d2d`: no Windows 11 a janela sai com os cantos arredondados, a borda fina
    e a sombra do sistema; maximizada, os cantos ficam retos. Num form com `border_style` custom,
    `window_corners` `small` (raio pequeno) e `square` (retos), também mudando com o app rodando.
    Pare o mouse no botão maximizar da barra própria: o Windows 11 mostra o menu de layouts, e
    escolher um posiciona a janela; o clique no botão maximiza e restaura, com o realce da barra.

119. **Área de transferência central** (12/11; detalhes nos pendentes). No Paint (qualquer
    linguagem), selecione um pedaço, Ctrl+C e cole no Paint do Windows ou no Word; copie uma
    imagem no navegador e cole no Paint do Aylis. Na IDE, copie um Panel com filhos, cole noutra
    aba de form e noutra IDE aberta; cole no Bloco de Notas (sai o JSON), mude um `text` lá,
    copie e cole de volta no designer. Num form com um `Clipboard`, `copy_html` e cole no Word
    (sai formatado) e no Bloco de Notas (sai o texto). Os campos de texto copiam e colam como
    antes.

120. **Verificação de ambiente rápida** (12/11; detalhes nos pendentes). Abra Ferramentas →
    Verificar ambiente duas vezes: a segunda abre na hora. Com o WSL desligado e um projeto sem
    Linux, não pode demorar; as plataformas fora do projeto mostram "guardado há…" e "Conferir".
    Rode `rustup target remove wasm32-unknown-unknown` e Executar no navegador: o F9 percebe.

121. **Pacotes de ferramentas na IDE** (12/11). Monte uma pasta com `aylis-tool packages pack
    --out <pasta> node jdk`, ponha-a nas Opções → Pacotes e clique em "Testar as origens". Em
    Ferramentas → Pacotes de ferramentas, instale o Node e o JDK (o andamento, o Cancelar) e
    remova; o Corrigir do JDK ou do NDK numa máquina sem eles: sem pasta nem espelho, baixa do
    fabricante; com `package_official = off` no `tools.json` e sem origem, o erro traz o passo a
    passo (o endereço, o SHA-256, o comando que confere e a pasta). Suba a pasta no Google Drive, monte o `pacotes.json` com os ids
    (`"drive"`) e use-o como espelho.

122. **Instalador com os pacotes** (12/11). Gere o kit com `aylis-tool installer-ide
    --with-packages node,codelldb` e, numa máquina de teste sem internet, rode o setup ao lado da
    pasta `pacotes`: o Rust e o CodeLLDB vêm do kit; depois, na primeira abertura, o "Configurar
    linguagens" instala o Node do kit. Desinstale e confira que os pacotes, o cache e as compilações saíram rápido.

123. **Automação OLE (`OleObject`)** (12/11; detalhes nos pendentes). Num form, ponha um
    `OleObject` (paleta System), um `ClientDataSet` com alguns registros e o `DataSource`. Num
    botão: `open()`, `set_value("Visible", "true")`, `call("Workbooks.Add")`, `put_data(
    "ActiveSheet.Range(\"A1\")", dataSource)` e `get_value("ActiveSheet.Range(\"A2\").Value")`. O
    Excel abre com os títulos e os registros (datas e valores como número, não texto); a tela
    espera a resposta (a primeira abertura do Excel leva alguns segundos). Com
    `prog_id = WScript.Shell`, o `open` recusa com a mensagem.
    Feche o form sem o `call("Quit")`: o Excel aberto continua com você (largado, não fechado).

124. **Transição de aba sem repintar as páginas** (12/11; detalhes nos pendentes, "Compositor
    em outra thread"). Num form, um `TabControl` cheio (duas ou três abas com muitos controles)
    com `transition` em `slide_left` e depois em `fade`; execute e troque de aba várias vezes,
    também com a janela maximizada num monitor 4K. As páginas andam e esmaecem lisas, sem
    tremer meio pixel nem deixar resto, e no fim ficam iguais a antes (o que passa da borda da
    página pode sumir durante os 250 ms). Com o Profiler aberto, o "quadro · N% repintado"
    durante a troca não pinta os controles das páginas.
    A memória: no painel de memória do app em depuração (ou no Profiler da IDE), a linha
    "· camadas guardadas" sobe durante a troca e volta a zero quando ela acaba, mesmo depois de
    muitas trocas. Em Projeto → Opções do projeto → Memória, desmarque "Camadas automáticas nas
    transições e animações": a troca continua lisa, mas a linha fica em zero (as páginas são
    repintadas). Com a caixa marcada, ponha o `layer_cache` do form em `off` (Object Inspector,
    "Camadas automáticas"): só esse form deixa de guardar. "Camadas guardadas" em 0 MB desliga
    também o `cache_layer` dos controles.

125. **Prefixo de URL próprio (`UrlScheme`)** (12/11; detalhes nos pendentes). Num terminal fora
    do Claude: `cargo run -p aylis-platform-winit --example url_scheme --features cpu`. Com ele
    aberto, digite `aylisexemplo://pedido/42` no Executar (Win+R) e num link do navegador: o
    endereço aparece na janela, ela vem para a frente e não abre outra. Feche, chame o link de
    novo: o app abre com o endereço. Num app publicado com instalador e um `UrlScheme` ligado, o
    link funciona logo depois de instalar, e desinstalar tira a chave
    (`HKCU\Software\Classes\<prefixo>`). Apague a chave do exemplo no fim.

126. **WMI (`WmiQuery`)** (12/11; detalhes nos pendentes). Num form, ponha um `WmiQuery` (paleta
    System), um `ClientDataSet` sem campos ligado no `data_set`, um `DataSource` e um `DBGrid`.
    Com a `query` `SELECT Name, Size, FreeSpace FROM Win32_LogicalDisk`, um botão chama
    `execute()`: a grade mostra os discos, com tamanho e espaço livre como números. Troque para
    `SELECT * FROM Win32_Process` e use `execute_async()` com o `on_done`: a tela não para, e
    todas as colunas aparecem. Em outro `WmiQuery`, `watch` ligado e a `query`
    `SELECT * FROM __InstanceCreationEvent WITHIN 2 WHERE TargetInstance ISA 'Win32_Process'`,
    com o `on_event` mostrando o texto: abra o Bloco de Notas e o evento chega com o
    `TargetInstance.Name` `notepad.exe`. Com `namespace` `\\outro\root\cimv2`, o `execute`
    recusa com a mensagem.

127. **Escala de um componente (`scale`)** (13/11; detalhes nos pendentes). Num form, um `Panel`
    com botões, um `Edit` e um `ComboBox` dentro; ponha `scale` 1.5 no painel (categoria Layout):
    no designer e no app rodando, o painel ocupa o mesmo lugar e tudo dentro sai 1,5 vez maior.
    Clique nos botões perto das bordas (o clique acerta o certo), digite no `Edit` (o cursor fica
    no lugar do texto), abra o `ComboBox` (a lista aparece logo abaixo dele) e passe o mouse para
    ver a dica. No designer, selecione um botão de dentro: as alças ficam em volta dele. Com
    `scale` 0.5 no form inteiro, a tela toda sai pela metade, como um zoom.

128. **A documentação da Landing no celular** (13/11; detalhes nos pendentes). Publique a Landing
    e abra no celular: no topo da página principal aparece "Documentação"; toque. A página ocupa
    a tela toda, com o texto e as tabelas legíveis. O botão ☰ do topo abre o índice na tela
    inteira; tocar numa seção abre a seção, tocar numa página fecha o menu e mostra a página.
    Digite na busca: o menu abre com os achados, e um toque leva à página. "Anterior" e
    "Próxima" ficam um embaixo do outro. Gire para paisagem ou abra no PC: o índice volta à
    esquerda, sem o ☰.

129. **O instalador da IDE e a escolha na primeira abertura** (13 e 16/11; detalhes nos
    pendentes). Rode o `aylis-ide-<versão>-setup.exe`: uma página de componentes só, com "Aylis
    IDE e Rust (obrigatório)" cinza e marcado e o atalho, sem linguagens nem plataformas. Nos
    detalhes, "Configurando Rust…", com os acentos certos. Abra a IDE: o "Configurar
    linguagens" abre sozinho, com as linguagens e as "Plataformas de destino" (Android,
    Navegador). Marque Python e Android e instale: o andamento mostra os dois, e no fim Rust e
    Python aparecem prontos e o Android também. Feche e abra a IDE de novo: o assistente não
    abre mais (fica em Ferramentas → Configurar linguagens). Com uma conversa do Claude ligada
    ao MCP e a IDE aberta, rode o instalador de novo por cima: a IDE fecha sozinha, a instalação
    termina sem perguntar se quer reiniciar e não sobra `*.antigo*` na pasta instalada; na
    conversa, a próxima chamada do MCP já fala com a ponte nova (se o Claude não religar, o MCP
    dessa conversa fica desligado até religar). Em Ferramentas → Opções da IDE → Pacotes,
    sem espelho (a origem oficial ligada); com `/ESPELHO=<url>` no setup, o espelho aparece lá. Na pasta instalada
    (`%LOCALAPPDATA%\Programs\aylis\aylis`), não há `examples`, e um projeto novo em Rust
    compila. Pelo MCP, `component_docs` do Button responde.

130. **ComboBox: linhas da lista e a barra** (13/11; detalhes nos pendentes). Num form, um
    `ComboBox` com 30 opções e, no Object Inspector, "Linhas da lista aberta"
    (`drop_down_count`) em 5. Rode: a lista abre com 5 linhas e uma barra fina à direita.
    Role com a roda e arraste a barra até o fim: aparece a última opção, e soltar a barra não
    escolhe nem fecha. Ponha o ComboBox perto do pé do form, com 20 linhas: a lista abre para
    cima ou encolhe para caber, sem sair da janela. Com 5 opções e 10 linhas, não há barra.

131. **`app_command`: arrastar e Ctrl/Shift** (13/11; detalhes nos pendentes). Num app rodando
    pela IDE, com uma `ListBox` de seleção múltipla (`lstNomes`) e dois painéis, um
    `draggable` com `drag_data` e outro `accepts_drops` com um `on_drag_drop` que mostra o
    texto: peça ao agente, pelo MCP, `{"cmd":"click","target":"lstNomes","y":14}` e depois
    `{"cmd":"click","target":"lstNomes","y":70,"modifiers":"Ctrl"}`: a lista fica com o 1º e o
    3º marcados na tela. `{"cmd":"drag","from":"pnlA","to":"pnlB"}`: o `on_drag_drop` mostra o
    texto. `{"cmd":"click","target":"btnX","button":"right"}` abre o menu de contexto do botão.

132. **Marca d'água em negativo (`blend_mode`)** (13/11; detalhes nos pendentes). Num form com
    um `VideoPlayer` tocando um vídeo, ponha por cima um `Label` grande branco (ou um `Svg` de
    logo branco) e, no Object Inspector, "Modo de mistura" em `difference`: onde o vídeo é
    claro a marca fica escura, onde é escuro fica clara, e acompanha o vídeo quadro a quadro,
    sem piscar. Teste também `exclusion` e `multiply`, com `opacity` 0,5. Confira com o
    renderizador Direct2D e com o Skia (Projeto → Opções) e, publicado para a web, no
    navegador.
133. **Recortar, Copiar e Colar no editor de código** (13/11). Com um fonte aberto na IDE,
    clique com o botão direito: no topo do menu vêm Recortar, Copiar, Colar e Selecionar tudo,
    antes de Arquivo, Editar... Selecione um trecho, recorte e cole em outro lugar (o Ctrl+Z
    desfaz cada um); com vários cursores, o colar põe uma linha em cada. Na janela própria
    (Arquivo → Abrir em outra janela), os mesmos itens ficam no menu Editar.
134. **Painel deslizando por cima de uma página** (13/11; detalhes nos pendentes, "Compositor em
    outra thread"). Rode `cargo run --release -p aylis-platform-winit --example transitions
    --features d2d` (com `AYLIS_RENDERER=d2d`; no monitor 4K a 150%, acrescente `1920 1080
    0.6667`): a janela troca de aba deslizando e esmaecendo e passa um painel cheio por cima
    da página, sozinha, e fecha mostrando a tabela no terminal. Olhe se tudo anda liso e se,
    durante e depois de cada movimento, nada fica com resto, borrado ou meio pixel fora (os
    textos e as bordas da página de trás iguais a quando está parada). Repita com
    `AYLIS_RENDERER=gpu` e `cpu`.
135. **O hífen no nome do pacote e a árvore sem "(fechado)"** (13/11; detalhes nos pendentes).
    Na IDE, Projeto › Forms mostra só os nomes, sem o "(fechado)" dos forms não abertos. No
    RTSPlayer, volte o pacote de `client/rust/Cargo.toml` para `rtsplayer-app` e publique para
    Android (e para a web): o APK sai e o app abre no aparelho; o executável do Windows continua
    `rtsplayer-app`.
136. **O motivo exato quando um pacote não vem** (13/11; detalhes nos pendentes). Gere o
    instalador e rode-o (o Rust e o CodeLLDB) em três situações: sem internet e sem a
    pasta `pacotes` ao lado; com a pasta `pacotes`, mas com um arquivo trocado por outro de mesmo
    nome; sem internet e com a pasta `pacotes` sem um dos arquivos. *Esperado:* no fim, a caixa
    diz em cada linguagem a causa ("sem internet", "os arquivos não estão ao lado do instalador",
    "um arquivo não confere com o SHA-256 do Aylis"), e a lista de detalhes começa pela mesma
    frase, com o caminho da pasta e o nome do arquivo. Na IDE, Ferramentas → Configurar
    linguagens, sem internet: a linha do ⚠ diz "Sem internet" antes da lista das origens.
138. **O relatório do RTSPlayer de 13/11** (detalhes nos pendentes). No RTSPlayer, tire o
    contorno do `on_resize` (o `set_height` da lista) e ponha o modelo da linha com `align: top`:
    numa janela alta, a lista mostra todos os registros que cabem e rola até o último, com as
    alturas de `sizes`. Num app com um botão que troca `topmost`, a janela vai para a frente das
    outras e sai. Com `publish.android.abis` = `["arm64-v8a"]` (pelo MCP, `set_project_setting`),
    publique para Android: o APK traz só `lib/arm64-v8a`. Feche a IDE e, num Claude Desktop com o MCP da ponte compilada, peça
    `open_project`: abre a IDE instalada (ou o erro lista onde procurou). Um `build` com
    `max_wait` 200 responde em até ~50 s ("ainda compilando").
139. **Android de 32 bits** (14/11; detalhes nos pendentes, relatório do RTSPlayer, item 5). Em
    Opções do projeto → Android, marque "Também 32 bits" e publique: o publicar instala o pacote
    "Skia para Android de 32 bits" (Ferramentas → Pacotes mostra) e o APK traz `lib/armeabi-v7a`,
    `lib/arm64-v8a` e `lib/x86_64`. Desmarque e publique de novo: o APK volta às duas. Se tiver um
    TV box ou celular de 32 bits, instale e abra o app.
140. **Barras do sistema, tecla Voltar, gestos e fim da rolagem no celular** (14/11; detalhes nos
    pendentes, "Pedidos de 14/11"). Num app de teste no emulador `aylis_pixel` ou no ZenFone:
    - um `SystemBars` com `status_bar_color` vermelho e `icons` `light`: a barra fica vermelha com
      ícones claros; `status_bar_visible` falso: a tela fica cheia;
    - um `on_back` no form que troca de frame e responde `handled`: a tecla Voltar volta ao frame
      anterior em vez de tirar o app da frente; sem tratar, o de antes;
    - um `NavigationDrawer` fechado: deslizar da borda esquerda abre, deslizar para a esquerda fecha;
      um `TabControl` com `swipe`: o dedo troca de página; um `Image` com `zoomable`: a pinça
      aproxima e o dedo arrasta; uma `VirtualList` com `swipe_actions` "Excluir": deslizar o item
      mostra o botão, e o toque chega no `on_swipe_action`;
    - uma lista rolada até o fim: no Android 12 ou mais o conteúdo estica e volta; num Android 11, o
      brilho na cor do tema; `overscroll` `none` desliga.
141. **Testes do projeto em Java, C++ e Pascal** (14/11). Na Calculadora, troque a linguagem para
    Java, C++ e Pascal e rode a ferramenta `test` do MCP da IDE (não há item de menu nem
    subcomando do `aylis-tool` para isso): os testes de `tests/` rodam e o
    resultado aparece por teste; quebre um de propósito e ele aparece como falha, com a linha.
142. **Novo DataModule com pasta e o tema chegando ao app** (14/11). Projeto → Novo DataModule…:
    o diálogo pede o nome e a pasta, e o arquivo vai para ela. Com o app aberto pelo F9, troque o tema
    pelo MCP (`set_theme`): o app muda sem reiniciar.
143. **Clique com Ctrl, arrastar e teclas no `McpServer` do app** (14/11). Num app com `McpServer`, peça
    a um agente: Ctrl+clique em dois itens de uma lista de seleção múltipla (`ui_click` com
    `modifiers`), arrastar um item (`ui_drag`) e Ctrl+A (`ui_key`).
144. **Compartilhar no Windows** (14/11). Um `AppLink` com `share` de um texto e de um arquivo: abre a
    folha "Compartilhar" do Windows sobre a janela, e o e-mail ou outro app recebe o texto e o
    arquivo. Um arquivo que não existe dá a mensagem em vez de abrir a folha.
145. **Um form em vários monitores** (14/11; detalhes em `docs/gpu-por-monitor.md`). Na máquina dos
    seis monitores: `cargo run -p aylis-platform-winit --example span_monitors --features d2d` com o
    form entre dois monitores de placas diferentes: duas janelas sem moldura, uma só na barra de
    tarefas; o mouse passando de um para o outro sem piscar; o ComboBox perto da divisa abrindo no
    monitor dele; `-- --full` cobrindo todos; desligar um monitor com o app aberto refaz as janelas.
146. **CI com agente, lint, cobertura e IDE sem janela** (14/11; detalhes nos pendentes, item 38).
    - `aylis-tool lint` não lista nada; um `Color::rgb(1, 2, 3)` num `paint` aparece com a linha.
    - Novo projeto: a caixa "Guia para agentes de IA" vem marcada e o projeto ganha `AGENTS.md`,
      `CLAUDE.md` e `.mcp.json`; o Claude Code aberto na pasta vê o `aylis` no `/mcp`.
    - F9, clique num botão e Projeto → Cobertura de handlers…: o clicado em RODARAM; o clique num
      handler abre o código; Limpar zera. Repita em Python ou Pascal.
    - Profiler: Salvar rastro… como `.json` abre no ui.perfetto.dev; `.aylisprof` reabre.
    - Pelo MCP: `profile` start/stop com o app aberto, `recording` `source: ide` e `coverage`.
    - `aylis-tool recording-to-test <gravação>` e `aylis-tool ide-script roteiro.json --headless`.
    - No GitHub: o segredo `ANTHROPIC_API_KEY` e um pull request de teste (vem a revisão; um teste
      quebrado traz a triagem); na primeira CI, gravar as bases com `aylis-tool coverage-check
      ... --update`.
    - Um app com `Analytics` e `performance` ligado: o `analytics.json` traz os tempos.
147. **Pacotes do Free Pascal e do WiX** (14/11). Ferramentas → Pacotes de ferramentas: instale `fpc`
    e `wix` (o `wix` do fabricante; o `fpc`, montado pelo Aylis, da pasta de pacotes ou do
    espelho do Aylis). Um projeto em Pascal compila sem
    o Lazarus; o publicar com instalador `.msi` usa o WiX do pacote.
148. **O editor com um fonte enorme** (14/11; detalhes nos pendentes, item 26). `cargo run --release
    -p aylis-controls --example large_text 1000000`: digitar, apagar, Ctrl+Z e colar sem travar; a
    cor da sintaxe acompanhando ao rolar.
149. **A documentação do site sem comparações com outros frameworks** (14/11). Na Landing publicada,
    as páginas dos componentes trazem o "O que faz" de toda propriedade, e nenhuma compara o Aylis com
    outro framework.
150. **Dados de versão e assinatura no Windows** (14/11; detalhes nos pendentes e em
    `docs/publicar-windows.md`). Publique um app (Executar → Publicar → Windows, com instalador) e
    abra Propriedades → Detalhes do `.exe` em `dist/desktop`. *Esperado:* empresa, produto, versão
    e nome original do projeto. Sem certificado: a publicação avisa uma vez "sai sem assinatura" e
    termina. Com o certificado (Ferramentas → Opções → Assinatura, a impressão digital do
    `certmgr.msc`): as mensagens mostram o `signtool` (com `*` no lugar de uma senha de `.pfx`), e
    Propriedades → Assinaturas Digitais do `.exe` e do instalador mostram a empresa e o carimbo de
    tempo; `signtool verify /pa /v <arquivo>` passa. Ferramentas → Verificar ambiente: o item
    "Assinatura de código". Depois, o Cortex XDR e o SmartScreen com o app assinado.
151. **O ponteiro no `on_click`** (14/11; detalhes nos pendentes). Num `on_click` de um Button, leia
    `ui.click_pointer()`: clicando com o botão esquerdo e com Ctrl, vêm a posição, o botão e o
    Ctrl; pelo Enter, `None`. No celular, `kind` é toque. Pelo `aylis-host`, um backend em Python
    recebe `event["pointer"]` no clique do mouse e não no Enter.
152. **Muitas câmeras no Direct2D** (14/11). No RTSPlayer com a grade de câmeras (ou
    `cargo run --release -p aylis-d2d --example camera_frames 600 1920 1080 36`): o uso de CPU e a
    fluidez com 16 ou mais câmeras, e a memória da placa estável com o tempo.
153. **Configurações de pintura em execução e por form** (14/11; detalhes nos pendentes e em
    `docs/video-e-pintura.md`). Num app com câmeras no Direct2D, ponha um `RenderSettings` (paleta
    System) e, num botão, troque `frame_reuse_kb` para `0` e de volta para `1024`: o uso de CPU
    muda na hora, sem reabrir. Num segundo form, `frame_reuse_kb = 0` no Object Inspector: só ele
    deixa de reaproveitar. Troque `auto_layers` para falso e veja uma transição de abas sem a
    camada; `layers_mb = 0` e as camadas somem no próximo quadro. No designer, trocar o
    `RenderSettings` não muda nada na IDE, e as propriedades não aparecem no Object Inspector nem
    no JSON do form.
154. **A tela Sobre** (14/11). Ajuda → Sobre o Aylis: o logo da IDE à esquerda, ao lado "Aylis IDE" e
    "Versão 0.9.2" (a da IDE) em destaque, e a descrição embaixo; em English (Exibir → Idioma), o texto
    traduzido.
155. **A orientação da tela no celular** (14/11; detalhes nos pendentes e em
    `docs/funcionamento.md`, "Orientação da tela"). Na IDE, Opções do projeto → Geral →
    *Orientação da tela*: "Em pé" grava `"orientation": "portrait"` no `.aylisproj`, e Opções do
    projeto → Android mostra que a orientação está em Geral; "Ver o manifesto final" traz
    `android:screenOrientation="portrait"`. Execute no Android (emulador `aylis_pixel` ou celular):
    girando o aparelho, o app fica em pé. Num segundo form com `orientation = sensor_landscape`
    (Object Inspector, categoria Layout), aberto por um botão: a tela deita ao abrir e volta em pé
    ao fechar (e com o Voltar). Num botão, `frmX.orientation = landscape` e depois `project`: gira
    na hora e volta. `Screen.set_orientation("any")`: o app passa a girar com o aparelho. No app de
    desenvolvimento, `adb shell setprop debug.aylis.orientation landscape` e reabrir: deitado,
    mesmo com o projeto em pé; publicado em release, a propriedade não muda nada. No iPhone e no
    iPad: veja `docs/testes-em-dispositivos.md`.
156. **O menu de texto dos campos e as alças no celular** (14/11; detalhes nos pendentes). Num
    form com um `Edit`, um `Edit` com `password`, um com `read_only` e um `Memo`, no Windows:
    o botão direito no texto abre Recortar, Copiar, Colar e Selecionar tudo (Recortar e Copiar
    apagados sem seleção; no `read_only`, só Copiar e Selecionar tudo; na senha, sem Copiar e
    Recortar). Colar texto copiado de outro app; Ctrl+Z desfaz a colagem. Com um `popup_menu` no
    form, abre o do app. No Android (emulador `aylis_pixel` e celular): segurar o dedo numa
    palavra seleciona a palavra, aparecem as duas alças na cor de destaque e o menu embaixo; soltar
    o dedo não fecha o menu; Colar traz a senha copiada de outro app (o gerenciador de senhas, o
    navegador); arrastar as alças aumenta e diminui a seleção sem rolar a tela; tocar fora fecha o
    menu e a seleção fica com as alças.
157. **A anotação de texto sobre um print (Memo só texto que cresce)** (14/11; detalhes nos
    pendentes, pedido do NoOBS, itens 2 e 3). `cargo run -p aylis-platform-winit --example
    annotation --features cpu`: o "Clique no print para anotar" aparece só com as letras, sem
    fundo, borda nem barra. Clique no print (na metade escura e na clara) e digite: a caixa nasce no
    clique e cresce para a direita; Shift+Enter desce uma linha e ela cresce para baixo; Backspace
    na linha mais larga encolhe. Selecione com o mouse: o destaque é translúcido (o print aparece
    por baixo); o cursor aparece nos dois lados (o contorno claro no escuro). Repita no Direct2D:
    `--features cpu,d2d` com `AYLIS_RENDERER=d2d`. Na IDE, num form, um `Memo` e um `Edit` com `auto_size` e
    `plain` (rótulo "Só o texto" no Object Inspector): crescem enquanto se digita no app rodando.
    As imagens de referência estão em `crates/aylis-controls/tests/visual/plain_memo-*.png`.
158. **O recorte em RGBA, o arrasto a 4K e o form que vem para a frente** (14/11; detalhes nos
    pendentes, pedido do NoOBS, itens 4, 5 e 6).
    - Item 6: `cargo run -p aylis-platform-winit --example foreground --features cpu`; clique
      noutro app (o navegador) e continue clicando nele: em 5 s o "Print" abre na frente, com o
      cursor no campo (digite e o Esc fecha) e a linha `na frente: sim`. Repita com
      `AYLIS_FORCE_FOREGROUND=0`: o form fica atrás, piscando na barra (se o Windows deixar ir
      para a frente mesmo assim, foi porque a máquina estava parada). No NoOBS, com
      `force_foreground: true` no form do print, abra pelo atalho global com outro app à frente:
      o Esc fecha o print, e não o app de trás.
    - Item 5: `cargo run --release -p aylis-platform-winit --example drag_4k --features d2d`:
      as linhas `_parte` e `paintcanvas` abaixo de 5 ms nos dois renderizadores, e `pixels
      diferentes da pintura inteira: 0`. No Paint da galeria (ou no NoOBS), com uma imagem
      grande, o lápis e a seleção arrastada sem engasgar no Skia (`AYLIS_RENDERER=cpu`).
    - Item 4: no NoOBS, copiar o recorte pelo `ui.render_rgba(form, rect, 1.0)`: a imagem colada
      igual ao que estava na tela (as anotações e o Memo), sem a moldura nem um pixel deslocado.
159. **O print sobre todos os monitores, em pixels físicos e aberto na hora** (14/11; detalhes nos
    pendentes, pedido do NoOBS, item 1).
    - `set AYLIS_SPAN_SPLIT=2` e `cargo run --release -p aylis-platform-winit --example
      print_overlay --features d2d -- --auto`: o print cobre a tela inteira (as duas metades) 20
      vezes seguidas, sem moldura, sem botão na barra de tarefas e sem aparecer antes num pedaço
      só; no fim, `clique no pixel certo: sim`, as mesmas janelas antes e depois e a mediana de
      abrir perto de 75 ms. Sem o `AYLIS_SPAN_SPLIT` (uma janela), o mesmo.
    - `AYLIS_SPAN_SPLIT=2 cargo run -p aylis-platform-winit --example span_monitors --features d2d
      -- --auto`: no fim, `em pixels físicos: form 1500 × 780` (a 150%) e de volta a 1000 × 520.
    - Na IDE, num form, `physical_pixels` (rótulo "Pixels físicos", em Layout) no Object
      Inspector; rodando, o form com 1 unidade = 1 pixel (um Label com `font_size` 12 sai menor
      num monitor a 150%).
    - No NoOBS, o form do print com a receita dos pendentes: abre pelo atalho em menos de ~100 ms,
      a seleção bate com o print pixel a pixel; o caso de dois monitores de escalas diferentes está
      em [testes em dispositivos](testes-em-dispositivos.md).
163. **A janela sem o branco da abertura e a tela cheia** (19/11; detalhes nos pendentes). Num
    tema escuro, abra a IDE e um app de exemplo: a janela aparece já pintada, sem um quadro
    branco antes. `cargo run -p aylis-platform-winit --example window_start --features d2d --
    full --stay`: nasce em tela cheia cobrindo a barra de tarefas; `full_later`: abre comum e
    vai para a tela cheia; `back`: nasce em tela cheia e volta ao tamanho de antes.
162. **O acesso tipado e os handlers tipados** (19/11; detalhes nos pendentes). Num projeto novo,
    um Button, um DateEdit e um TrackBar com dois cliques em cada: os handlers nascem com quem
    disparou na classe (`sender: Button`) e o valor no tipo (a data, o número); no código,
    `self.form.set_window_state(ui, WindowState::FullScreen)`, a cor como `Color` e as margens
    como `Bounds` (nada de texto). Um handler do jeito de antes (`args: &EventArgs`) continua
    funcionando. Troque a linguagem nas Opções do projeto e confira o mesmo nas outras.
    Os nomes do projeto: crie um tema em `themes/` com uma variante `Button.perigo` e um
    segundo form; no código, `self.btnOk.set_style(ui, ButtonStyle::Perigo)`,
    `set_theme(ui, ThemeName::...)` e, num Frame, `set_form(ui, FormName::FrmOutro)` (o
    autocompletar mostra os do projeto). Acrescente outra variante ao tema e gere o código: ela
    aparece no `ButtonStyle`. No Object Inspector, o `item_form` de um VirtualList ganha a lista
    dos forms, como o `form` do Frame.
    As listas em estrutura: num ListView, num TreeView e num Chart, o `items`/`series` no form é
    JSON (`[{"title": "Ana", "detail": "Vendas"}]`, nós com `children`, séries com `values` e
    `kind`); no código, `ListViewItem`, `TreeNode` e `ChartSeries` com os campos tipados. No
    DataGrid, `columns` é `[{"field": "sigla", "width": 44}]` e o arraste da coluna no designer
    regrava o JSON. Abra o IBGE e o Relatórios: as grades e o mestre-detalhe funcionam como
    antes. No Object Inspector, o "…" do `items` de um TreeView abre o editor de coleção:
    acrescente um nó, troque o texto, marque `expanded` e, em "Editar… (0)", acrescente um
    filho; ao confirmar, a árvore no designer mostra o nó com o filho.
161. **Reveal Highlight** (18/11; detalhes nos pendentes). `cargo run -p aylis-platform-winit
    --example reveal --features d2d`: passe o mouse pela grade de botões; o fundo do botão sob
    ele acende com uma luz que segue o mouse, e as bordas dos vizinhos acendem do lado mais
    perto; o painel em volta acende a borda quando o mouse chega perto dela. Tire o mouse da
    janela: a luz some. Na IDE, num Button, `style` = `reveal`; num tema do projeto,
    `"Button": { "reveal": "both" }` em `styles` liga em todos os botões.
160. **Form transparente, redondo e com vidro fosco** (18/11; detalhes nos pendentes).
    `cargo run -p aylis-platform-winit --example shaped_forms --features d2d`, com
    `AYLIS_RENDERER=d2d`: o "Vidro fosco" com os cantos arredondados, o fundo branco translúcido
    e o que está atrás desfocado (arraste-o por cima de um texto); o form redondo azul, sem
    moldura, arrastado pelo fundo. As bordas sem serrilhado. Clique fora do círculo, dentro do
    quadrado dele: o clique vai para a janela de trás. `--no-blur`: sem o desfoque, o fundo
    só translúcido. Na IDE, num Form, `window_shape` = `ellipse` (rótulo "Forma da janela"): o
    designer mostra o form redondo; `transparent` e `shape_radius` no Object Inspector. No
    exemplo, a estrela (`window_shape = path`) translúcida com o desfoque e as pontas suaves, e
    o vidro com o canto de baixo à esquerda quase reto (`shape_radii` = `32,32,32,4`). Na IDE,
    `shape_path` com `M 5 0 L 10 5 L 5 10 L 0 5 Z`: o form vira um losango no designer.

164. **A Landing no celular** (11/11; detalhes nos pendentes, item 72). Publique de novo a página e
    os demos (`aylis-tool publish ... --target web`, `ide-web`, `demos`) e abra no celular: a
    rolagem acompanha o dedo sem engasgar (de novo em 22/11: o `ScrollBox` rola por cópia; no
    ZenFone a inércia foi de 12 para 30 quadros/s, veja "Ajustes de 22/11" nos pendentes; antes,
    republique a página, porque o service worker guarda o `pkg/` pelo nome); o 3D do topo não aparece no celular (escondido pela
    vista) e as ferramentas do navegador não mostram o `demos/3d` baixado; no PC o lingote aparece.
    Na documentação, a página do `Model3D` num navegador sem WebGPU (no Chrome, `chrome://flags`
    → WebGPU desligado, ou um iPhone antes do iOS 26) mostra o modelo girando.
    Na documentação, a página de um componente leve (Button, Valve, KpiCard...) mostra o
    componente ao vivo sem baixar nada além da página (aba Rede do navegador); a de um
    componente pesado (Gauge, DataGrid, Model3D) baixa o wasm da família dele (o Additional
    ~3,1 MB comprimido, antes ~4,5 MB). A página inicial baixa ~2,6 MB comprimido (antes ~3,2 MB).
165. **Uma pasta de compilação para todo o Rust** (11/11; detalhes nos pendentes). Abra a IDE
    recompilada e veja `%USERPROFILE%\.cargo\config.toml`: `[build] target-dir` com a pasta das
    Opções e `[profile.dev.package."*"] debug = false`, cada um com o comentário "Gravado pelo
    Aylis". Num projeto Rust qualquer, fora do Aylis, `cargo build` no terminal compila nessa
    pasta, e não num `target/` do projeto. Num projeto do Aylis já compilado pela IDE, `cargo
    build` no terminal termina em segundos, sem recompilar as dependências. Em Ferramentas →
    Opções → Rust e Python, desmarque "Usar esta pasta em todo o Rust desta máquina" e dê OK: as
    duas chaves saem (o arquivo some, se só tinha elas); marque de novo e elas voltam.
166. **O gerador e o projeto** (23/11). Num projeto Rust novo (a IDE recompilada):
    - um form `fraMenu` com um botão, e o principal com um `Frame` de `form: "fraMenu"` numa
      `TabStrip`; num handler, `ui.create_form_instance("frmPrincipal")` e `ui.show` dela, e
      depois arraste uma aba para fora. *Esperado:* a segunda janela vem com o menu dela (o
      botão responde nela), e a aba arrancada abre o form, não uma janela genérica (a aba
      arrancada da segunda janela depende também da busca do form pela classe, no núcleo);
    - um DataModule com "Criar no início" e um `on_create` que escreve no log. *Esperado:* a
      linha sai ao executar, antes da janela;
    - pelo acesso tipado, uma coluna `ColumnSpec { field, title, ..Default::default() }` posta
      num `DataGrid` com `set_columns`, e `set_items` de um `ComboBox` com `["", "A", "B"]`.
      *Esperado:* o texto da coluna aparece com a cor do tema; o `items()` volta os três, e
      `item_index` 1 é o "A";
    - `self.lblX.set_font_weight(ui, Some(FontWeight::SemiBold))` com `use aylis::prelude::*`
      compila; `cargo clippy -- -D warnings` no crate do projeto não reclama do `generated/`;
    - num botão, `set_icon(ui, "material:info")` com um ícone que nenhum form usa, e compile no
      terminal com `cargo build` (sem a IDE). *Esperado:* o ícone aparece; um nome que não existe
      (`"material:nao_existe"`) dá um aviso do cargo na compilação e, em debug, uma linha no
      stderr ao pintar.
167. **Dados, gráficos e desenho** (23/11). Num app de
    exemplo com um `DataGrid` de muitas linhas e um `Chart` (a IDE recompilada):
    - um dente da roda sobre a grade. *Esperado:* 3 linhas, com o passo padrão e com outro
      `wheel_step` no app; no touchpad, a grade acompanha os dedos sem saltar;
    - num botão, `display_width` de um campo para 320 e `display_label` para outro texto.
      *Esperado:* a coluna muda na hora, e o registro atual continua o mesmo;
    - no `Chart` de linhas, `border_color: transparent`. *Esperado:* some a moldura, e a grade
      fica; com uma cor, só a moldura muda. Um `Chart` `stacked_bar`: os pedaços de cada coluna
      encostam, sem o fundo entre as cores;
    - um `Label` com `⚠ Atenção ℹ 😀` no Direct2D (o padrão no Windows), no Skia e no navegador.
      *Esperado:* `⚠` e `ℹ` na cor do texto nos três, e o `😀` colorido; `⚠️` (com U+FE0F)
      colorido. No navegador, a conferir no Chrome e no Firefox.
168. **O núcleo e os controles** (23/11). Num app de exemplo (a IDE recompilada):
    - um form com uma grade de 64 frames e um `Timer` de 1 s que põe, em cada um, o mesmo
      `visible` num rótulo e lê `ui.bounds` do frame; o Profiler da IDE aberto. *Esperado:* o
      handler do timer em menos de 1 ms, sem "layout de form" a cada volta; mudando de fato o
      `visible` de um rótulo, só aquele frame é refeito;
    - num frame desenhado em 640×360, um `Label` ancorado à direita e embaixo com `visible`
      desligado; embuta o frame numa área grande e só então mostre o rótulo. *Esperado:* ele
      aparece no canto da área, e não perto de (640, 360);
    - uma `TreeView` com um `on_dbl_click` que escreve no log, e `leaf_layout: icon_in_arrow`
      sem ícones; dê um duplo clique num nó e ponha um ícone numa folha pelo código.
      *Esperado:* uma linha no log por duplo clique (com o caminho do nó); o ícone aparece no
      lugar da seta e nenhum texto anda;
    - um tema com o estilo `PopupMenu` escuro e um `TrayIcon` com `popup_menu`; clique direito
      no ícone da bandeja. *Esperado:* o menu da bandeja com o fundo, o texto e o destaque do
      estilo, como o menu dentro do app. Com `menu_theme: dark` e sem o estilo, o menu escuro do
      tema escuro do Aylis (o tom muda um pouco em relação ao de antes: diga se incomoda);
    - duas janelas do form principal (`create_form_instance`) com uma `TabStrip` de páginas com
      um `Edit`; arranque uma aba da segunda janela. *Esperado:* abre outra instância do form
      (com a faixa e os handlers), não a janela genérica, e dá para digitar no `Edit` sem
      clicar; com as duas janelas, clique na que não foi aberta por último e abra um modal por
      um atalho: ele fica preso a ela;
    - uma `VirtualList` que chama `refresh` no `on_item_click`, rolada até o meio; dê um duplo
      clique num item. *Esperado:* o `on_item_dbl_click` chega;
    - um `Edit` de altura fixa (32) com `error` preenchido. *Esperado:* a caixa continua com 32
      e o erro aparece embaixo dela; com `auto_size`, como antes;
    - um `Label` com `wrap`, `line_height: 1.35` e `highlight` de uma palavra do texto.
      *Esperado:* a palavra com o fundo marcado;
    - um projeto com a fonte "Roboto" que troca entre claro e escuro por `ui.set_theme` de um
      tema embutido. *Esperado:* a fonte continua a Roboto (depende da linha do `install_with`
      que a sessão do gerador põe; até lá, `ui.set_project_font("Roboto")` no início do app);
    - no app que relatou, o `Timer` de um frame posto por `create_in` num modal e o
      `minimap: false` do `CodeEditor` no layout: os testes passam pelo `set_prop`, então diga
      o que o app faz de diferente se ainda falharem.
169. **As janelas e a entrada no Windows** (23/11). O exemplo `window_checks` tem um cenário por item (`cargo run -p
    aylis-platform-winit --example window_checks -- <cenário>`, a lista no começo do arquivo), e o
    `multi_monitor` serve para o arrasto. O que não deu para conferir aqui:
    - com os dois monitores ligados, o `multi_monitor` (o do segundo monitor em tela cheia):
      arraste um item da tela cheia para uma célula da janela comum do principal, e o contrário.
      *Esperado:* o soltar chega nos dois sentidos, e o rótulo do arrasto (o texto junto do mouse)
      acompanha de um monitor para o outro, por cima da tela cheia;
    - um app publicado com o form principal `window_state: maximized`, aberto por um clique
      duplo no Explorer. *Esperado:* a janela fica ativa, e o teclado (um atalho) vale sem clicar
      nela;
    - `window_checks topmost` e o Gerenciador de Tarefas com "Sempre visível" por cima dela.
      *Esperado:* em até 2 s ela volta para cima do Gerenciador, sem tirar o foco de onde ele
      está;
    - `window_checks blur`, posto para abrir no logon (um atalho na pasta `shell:startup`), e a
      máquina reiniciada (nos primeiros 8 s ele desliga e religa o vidro, de 2 em 2 s; confira
      no começo e depois). *Esperado:* o vidro, e não o preto. Com ele aberto, desligue e ligue os
      "Efeitos de transparência" (Configurações → Personalização → Cores). *Esperado:* o vidro
      volta sozinho, sem desligar o `blur` nem reabrir;
    - `window_checks text`, e no `Edit` o teclado virtual do Windows (Win+Ctrl+O), o painel de
      emoji (Win+.) e o preenchimento do gerenciador de senha que você usa. *Esperado:* o texto
      chega inteiro, os emojis também;
    - `window_checks grab`. *Esperado:* a mão aberta sobre o form e a fechada com o botão
      apertado; diga se o desenho precisa de ajuste.
170. **Projeto, publicação e acesso tipado** (23/11). Num projeto Rust
    novo, numa pasta com git (a IDE recompilada):
    - em Projeto → Publicar, preencha "Descrição" e "Direitos autorais", marque "Versão da tag
      do git" e publique para Windows sem nenhuma tag. *Esperado:* a publicação para com a
      mensagem "o repositório não tem tag" e o que fazer. Crie a tag (`git tag v1.4.0`) e publique
      de novo. *Esperado:* em Propriedades → Detalhes do `.exe`, a descrição, os direitos e a
      versão 1.4.0; o instalador (NSIS ou Inno) com os mesmos direitos; num label, o
      `aylis::app_version()` mostra 1.4.0 no app publicado e no executado pela IDE;
    - desmarque a opção. *Esperado:* volta a versão do campo; com a descrição e os direitos
      vazios, o nome do app e "© fabricante", como antes;
    - publique para Android e Linux (`.deb`) com a opção marcada. *Esperado:* o `versionName` do
      APK e a versão do `.deb` são os da tag;
    - num handler de um botão do próprio form, chame `FrmX::get(ui)`. *Esperado:* `None` e, no
      Console da IDE (debug), uma linha que manda usar o `self` ou o `FrmX::components(ui)`, uma
      vez só;
    - com `use aylis::prelude::*;` e `use crate::generated::*;` no mesmo arquivo, um
      `ColumnSpec { field: "nome".into(), ..Default::default() }`. *Esperado:* compila (o tipado);
      o mesmo com um `TreeNode`, um `MapMarker` e um `ListViewItem` do acesso tipado num form
      com `TreeView`, `MapView` e `ListView`: compila sem o caminho. Num app que montava a
      `TreeView` pela struct do controle com `use aylis::prelude::*`, o `TreeNode` pede o caminho
      `aylis::controls::TreeNode` (diga se algum outro nome que o app usava sumiu do `prelude`);
    - um form com um `TabControl` (com `TabItem`) e um `TabStrip`, e "Gerar código" em Rust e
      em C#. *Esperado:* compila nas duas; as abas do `TabStrip` pelo acesso tipado são
      `TabStripItem { title: "Início".into(), ..Default::default() }`;
    - com `aylis = { ..., features = ["serde", "chrono"] }` no `Cargo.toml`, uma struct com
      `#[derive(serde::Deserialize)]` e um campo `Date`, lida de `{"criada": "2026-11-23"}`, e
      `let d: Date = chrono::NaiveDate::from_ymd_opt(2026, 11, 23).unwrap().into();`.
      *Esperado:* compila e dá 23/11/2026 nos dois.
171. **O `DataGrid`, os dados e os gráficos** (23/11). Num app de exemplo (a IDE recompilada):
    - abra a IDE e um form com um `DataGrid` e um `Chart`, sem tema próprio. *Esperado:* a grade
      e o gráfico iguais aos de antes (a zebra, a seleção, o cabeçalho, a moldura da célula, o
      espaço de dentro do gráfico);
    - num tema do projeto, `"DataGrid.row": { "focused": { "fill": "#DBEAFE", "text": "#1E3A8A" } }`,
      `"DataGrid.stripe": { "fill": "transparent" }`, `"DataGrid.header": { "fill": "surface" }`
      e `"DataGrid.cursor": { "border_width": 1 }`; e a grade com `frame: false` dentro de um
      `Panel` com borda. *Esperado:* a linha atual azul com o texto escuro, sem zebra, o cabeçalho
      na cor do fundo, a moldura da célula fina, e uma moldura só (a do `Panel`); diga se falta
      alguma parte que as telas web tinham;
    - `"ScrollBar": { "width": 6, "thumb": "primary" }` no tema. *Esperado:* as duas barras da
      grade finas e na cor de destaque, e a grade usa o espaço que sobrou;
    - uma grade `read_only`: Enter numa célula e selecione um pedaço do texto com o mouse,
      Ctrl+C. *Esperado:* o pedaço copiado, e o dataset continua em Browse; digitar uma letra na
      grade não abre nada;
    - uma `Column` com `"title": null` e `hint`, a grade com `empty_text` e `sortable: false` e um
      `on_title_click`, sem registros. *Esperado:* o cabeçalho da coluna vazio, a dica ao parar o
      mouse no título, o texto pedido no lugar de "Sem registros", e o evento no clique do título
      sem ordenar;
    - no `on_pointer_move` da grade, `grade.row_at(ui, e.position.y)` e `value_at` posto na dica
      da grade. *Esperado:* o valor da linha sob o mouse, sem o registro atual mudar (também pelo
      Python, `invoke`);
    - um `ClientDataSet` sem `Field`, ligado a uma grade, com `load_json` de uma lista de objetos
      (números, datas `2026-11-23`, `true`/`false`, texto) e depois outra consulta com outras
      colunas. *Esperado:* as colunas com o tipo certo (números à direita, a caixa de marcar
      nos lógicos), e trocadas na segunda carga;
    - dois `Chart` de linha com rótulos de horário (um com um horário a mais), `sync` apontando
      para um `ChartSync`, um com `select_range` e o outro com `zoom`. Passe o mouse num.
      *Esperado:* a linha tracejada e a dica no mesmo horário nos dois; arraste uma faixa no
      primeiro (e a roda no segundo). *Esperado:* os dois mostram a mesma janela; duplo clique
      volta ao todo; o `on_sync` chega com o tipo, os valores e o nome do gráfico. Um terceiro
      com `time_axis` no mesmo `ChartSync`: ignora o que veio dos outros (no Console, uma linha
      em debug);
    - a linha de filtro (`filter_row`) de uma grade com cidades acentuadas: digite `sao`.
      *Esperado:* aparece "São Paulo";
    - `highlight_index: 2` num `Chart` pelo código, e `border_width: 0` com `padding: 0`.
      *Esperado:* a coluna 2 destacada com a dica; sem moldura, e o gráfico até a borda.
172. **Os campos, o texto e o desenho** (23/11). Na
    IDE recompilada e num app de exemplo (o `giant_screen` em release já passou com a máquina
    parada; os números nos pendentes):
    - abra forms com `Edit`, `ComboBox`, `Memo`, `ListBox`, `VirtualList` e `ScrollBox`, sem
      tema próprio.
      *Esperado:* tudo igual ao de antes (a moldura, o rótulo, o ícone e as barras);
    - um `ComboBox` com `label: "Tabela"`, `style: outlined` e `clear_button`, ao lado de um
      `Edit` com o mesmo `label` e `style`. *Esperado:* sem opção, o rótulo dentro do campo; ao
      escolher (ou com foco), ele sobe para a borda como no `Edit`, e o "×" antes da seta limpa a
      escolha sem abrir a lista (o `on_change` chega vazio);
    - no tema do projeto, `"Edit": { "icon_size": 20, "icon_color": "primary", "icon_gap": 10,
      "focused": { "icon_color": "danger" } }` e um `Edit` com `icon: search`. *Esperado:* o ícone
      maior, na cor de destaque e mais longe do texto; com o foco, na cor de perigo;
    - um `CodeEditor` com `syntax: sql` e um `SELECT ... FROM ... WHERE` com comentário `--`.
      *Esperado:* palavras-chave, textos, números e comentários coloridos, em maiúsculas ou não.
      Depois `keyword_color: #C00000` e `syntax_tokens: [{"name": "variavel", "prefix": "@",
      "color": "warning"}]` com um `@total` no texto. *Esperado:* as palavras-chave em vermelho
      escuro e o `@total` na cor de aviso, menos dentro de um texto `'...'`;
    - um `Rectangle` com `stroke_width: 2` e `stroke_dash: "6;4"`. *Esperado:* a borda
      tracejada, igual no Direct2D e no Skia (Opções → renderizador) e no navegador;
    - um `Label` com `markup`, `wrap` e `<tag=warning/20,warning>um termo</tag>` no meio de um
      texto longo, estreitando o rótulo. *Esperado:* o termo numa caixinha com fundo claro e
      borda, que desce inteira para a linha de baixo quando não cabe (nunca partida);
    - no tema, `"ScrollBar": { "width": 4, "thumb": "primary", "hover": { "thumb": "danger" } }`.
      *Esperado:* as barras do `ScrollBox`, do `Memo`, do `ListBox`, do `TreeView`, do
      `VirtualList` (com `scroll_bar: always`), da lista aberta do `ComboBox` (e da grade) finas
      e na cor de destaque, vermelhas com o mouse em cima; a calha do `ScrollBox` mais estreita,
      e as linhas do `VirtualList` mais largas (ocupam o que a barra deixou). Depois `"ScrollBox.fina": { "scroll_bar":
      { "width": 2 } }` e um `ScrollBox` com `style: fina`. *Esperado:* só ele com a barra de 2;
    - um `PaintCanvas` com `tool: arrow` (o exemplo Paint ainda não tem os botões dessas duas):
      arraste. *Esperado:* a prévia e a
      seta com a ponta cheia, na espessura do pincel; Ctrl+Z desfaz. Ferramenta `text`: clique,
      escreva "Câmera 3" (Shift+Enter quebra a linha) e Enter. *Esperado:* o texto na fonte do
      controle e na cor 1, que vira pixel (gravar o PNG leva o texto; não se edita depois); Esc
      desiste. No navegador (a IDE lite), o mesmo (conferido no item 176).

173. **Os diálogos, as abas, a paleta e os avisos** (23/11). Num
    app de exemplo (o `Abas` serve para as abas) e na galeria da IDE:
    - `prompt(ui, "Novo perfil", "Nome do perfil:", "Padrão", |ui, nome| ...)` num botão.
      *Esperado:* a caixa do `message_dlg` com o campo embaixo do rótulo, o texto "Padrão"
      selecionável e o cursor nele; Enter confirma (chega `Some("...")`), Esc e Cancelar dão
      `None`. Com `set_prompt_required(ui, caixa, true)` e o campo vazio (ou só espaços), o OK
      fica desligado e o Enter não fecha;
    - `let c = confirm(...); set_dialog_icon(ui, c, "delete", Some(ColorRef::Token("danger".into())))`
      e `set_dialog_icon(ui, show_message(ui, "Pronto."), "", Some(Color::rgb(0x6A, 0x1B, 0x9A).into()))`.
      *Esperado:* o círculo vermelho com a lixeira na cor sobre o perigo; no segundo, o "i" de
      sempre num círculo roxo, legível. Sem a chamada, tudo como antes. O mesmo pelo Object
      Inspector, num `MessageDialog` com `icon`, `icon_color`, `input` e `required`;
    - num form com duas abas (`TabStrip` com páginas), `ui.show_modal_in(frm_pergunta,
      página_da_aba_1, |ui, r| ...)`. *Esperado:* o form centrado sobre a página, com o fundo
      escurecido só nela; clicar na página atrás não faz nada, o Tab fica no form e o Esc fecha
      como `cancel`. Enquanto isso, a aba 2, a barra do form e as outras janelas respondem.
      Arranque a aba 1 para outra janela com a pergunta aberta: *Esperado:* ela vai junto; feche
      essa janela: *Esperado:* a função recebe `cancel`;
    - uma `CommandPalette` com `items` com `id`, `category` e `description` e `Ctrl+K` chamando
      `CommandPalette::open`. *Esperado:* abre por cima com a busca limpa e o foco; os comandos
      agrupados pela categoria, a descrição embaixo do nome; "configuracoes" acha "Configurações";
      Enter escolhe (o `on_select` com o `id` e o nome), a paleta some, e ao abrir de novo o
      escolhido está em "Recentes", em cima. Com um `on_query_change` que escreve no console,
      digitar rápido "clientes" dá um aviso só, ~200 ms depois de parar;
    - num form com `TitleBar` (`window_settings`/barra própria), `notify(ui, "Salvo", "...",
      ToastKind::Success, 4000)`. *Esperado:* o aviso abaixo da barra, sem cobrir os botões
      dela. Depois um `ToastStack` posto pelo designer no canto de baixo: *Esperado:* os avisos
      nele. Na galeria, o `ToastStack` aparece com dois avisos;
    - no tema do projeto, `"TabStrip.tab": { "fill": "surface_2", "text": "text_muted",
      "hover": { "fill": "surface" }, "checked": { "fill": "primary/20", "text": "primary" } }`
      e uma `TabStrip` com `fill` próprio. *Esperado:* a aba ativa com o fundo e o texto do
      `checked` (não some mais no `fill` da faixa), as outras com os seus; sem o estilo, como
      antes. Igual no Direct2D e no Skia (Opções → renderizador) e no navegador;
    - `hover_preview: true` numa `TabStrip` com páginas: passe por todas as abas e pare o mouse
      sobre uma que não é a ativa. *Esperado:* depois de meio segundo, o título e a miniatura da
      página embaixo da aba (a de quando ela foi vista por último); some ao sair da aba ou
      clicar. Uma aba ainda não mostrada não tem prévia;
    - `hit_tabs_only: true` numa `TabStrip` por cima de uma `TitleBar` (o `Abas`). *Esperado:*
      arrastar pela parte vazia da faixa move a janela; as abas continuam clicáveis e
      arrastáveis. Com `drop_types: "aylis-tab"` na barra e o `on_drop` dela chamando
      `TabStrip::receive_drag(ui, faixa, &dados, None)`, a aba de outra janela solta na parte vazia
      entra no fim;
    - um `EmptyState` novo pelo designer. *Esperado:* sem o botão "Limpar filtros".

174. **Janelas e sistema** (23/11). O exemplo novo `desktop_checks` tem um cenário por item (`cargo run
    -p aylis-platform-winit --example desktop_checks -- <cenário>`, a lista no começo do
    arquivo). O que não deu para conferir aqui (a máquina estava em uso):
    - `desktop_checks keys`: aperte uma letra na janela de cima, Caps Lock, outra letra, e clique
      na de baixo e aperte outra. *Esperado:* `caps true` depois do Caps Lock, `num` conforme o
      Num Lock, e o `form` e o `ativo` da janela em que a tecla chegou;
    - `desktop_checks tray` (com `--features tray`): clique direito no ícone duas vezes, e espere
      os 3 s. *Esperado:* o primeiro clique escreve `on_context` e não abre o menu; o segundo
      abre; aos 3 s o menu abre sozinho junto do mouse;
    - `desktop_checks transparency`, e desligue e ligue os "Efeitos de transparência"
      (Configurações → Personalização → Cores). *Esperado:* `on_transparency_change` com
      `false` e depois `true` (em até 1 s);
    - `desktop_checks single`, e com ele aberto, `desktop_checks single a b` noutro terminal.
      *Esperado:* a segunda escreve que sai, e a primeira vem para a frente e escreve
      `on_second_instance` com `a` e `b`;
    - com os dois monitores ligados, `desktop_checks monitors`, troque o cabo de um monitor de
      porta e rode de novo. *Esperado:* o `device` (`\\.\DISPLAYn`) pode mudar; o `device_path`
      de cada aparelho não muda;
    - `desktop_checks border` e `desktop_checks border none full custom` (no monitor com a cor
      de destaque nas bordas ligada, em Configurações → Personalização → Cores). *Esperado:*
      nenhuma linha colorida em volta da tela cheia;
    - `desktop_checks topmost`, e o Gerenciador de Tarefas com "Sempre visível" por cima dela.
      *Esperado:* `on_topmost_lost`, e 1 s depois ela volta para cima, sem tirar o foco do
      Gerenciador.
175. **A rede e o `McpServer`** (23/11; os guias
    [rede.md](rede.md) e [mcp.md](mcp.md)). Os testes com servidores locais passam; falta o que
    só dá para ver com um cliente de verdade:
    - `cargo run -p aylis-providers --features http,websocket --example network`. *Esperado:* o
      `GET` de `https://example.com/` com 200 e o eco do WebSocket (`wss://ws.postman-echo.com/raw`)
      devolvendo "olá" (conferido aqui em 23/11). Com outro endereço:
      `-- https://httpbin.org/status/404 wss://...`: o 404 chega como resposta, não como erro;
    - o mesmo `HttpClient` num app publicado para a web (`aylis-tool publish ... --target web`):
      o pedido sai pelo `fetch` do navegador (a aba Rede do navegador mostra), e um `http://` de
      outro site é recusado antes de sair;
    - `cargo run -p aylis-remote --example mcp_app`, e no Claude Desktop a entrada que ele
      escreve (`claude_desktop_config.json`, o `mcp_app.exe --mcp-stdio estoque-exemplo`),
      reiniciando o Claude Desktop. *Esperado:* o servidor aparece com a versão 1.2.0; no chat,
      "qual o saldo do produto A3?" chama a ferramenta "Saldo de um produto" (sem pedir
      confirmação: só leitura), o terminal do exemplo escreve a chamada e o tempo; o recurso
      "Leia-me" e o prompt "Relatório de um produto" aparecem no menu de anexos e de prompts. Com
      o exemplo fechado, o Claude Desktop diz que o app não está aberto. Também confere que o
      Claude Desktop (um pacote MSIX) enxerga o arquivo da porta e do token em
      `%LOCALAPPDATA%\aylis\mcp-apps` gravado pelo app aberto fora dele;
    - a mesma linha do `claude mcp add` no Claude Code: `/mcp` mostra as ferramentas, os
      recursos e os prompts; desligar uma ferramenta em execução (`enabled`) atualiza a lista
      sem reconectar.
176. **O desenho: SVG, texto e camadas** (23/11). Num app de exemplo, no Direct2D (o padrão no Windows), no Skia (Opções →
    renderizador) e no navegador (publicado para a web), no Chrome e no Firefox:
    - um `Svg` com um SVG que tenha `<clipPath>` (um círculo recortando uma foto em vetor),
      `<mask>` (um degradê do branco ao preto apagando uma forma aos poucos) e `<pattern>` (um
      fundo de listras ou de pontos). *Esperado:* os três efeitos iguais nos três
      renderizadores e no Firefox/Chrome abertos lado a lado com o arquivo; redimensionar a
      janela redesenha nítido;
    - numa tela com uns 300 ícones SVG com máscara (um `Svg` repetido), role e passe o mouse.
      *Esperado:* sem travar; parado, sem gastar (a pintura vem da imagem guardada);
    - no projeto, Projeto → Fontes → Noto Emoji. Num `on_paint` próprio,
      `TextStyle { color_glyphs: false, .. }` com `⚠ ✅ 😀 ❤️ 👍🏽`. *Esperado:* todos na cor do
      texto, do mesmo tamanho e no mesmo lugar nos três; com `color_glyphs: true`, coloridos (o
      `⚠` sem U+FE0F continua na cor do texto). Sem a Noto Emoji no projeto: o Direct2D tira a
      cor, o navegador continua colorido (o esperado, documentado);
    - no mesmo `on_paint`, um título com `letter_spacing: 3` alinhado à esquerda, no meio e à
      direita, e um texto longo medido com `canvas.measure_text_wrapped(texto, &estilo, 200.0)`
      e desenhado com `wrap` num retângulo desse tamanho. *Esperado:* as letras afastadas, sem
      espaço sobrando depois da última (o centrado fica no meio de verdade); o texto quebrado
      cabe exato no retângulo, sem "…" e sem linha cortada, igual nos três;
    - a marca d'água: num `on_paint`, a imagem de uma câmera, `save_layer(0.9)`, dentro
      `save_layer_blend(1.0, BlendMode::Difference, ...)` com um texto branco, e os dois
      `restore`. *Esperado:* igual no Direct2D, no Skia e no navegador (a marca isolada na
      camada); com `save_layer_blend(0.9, Difference, ...)` sem a camada de fora, o texto
      inverte o vídeo por baixo nos três. Com uma grade de câmeras e a marca d'água em cada
      célula, o quadro no Direct2D mais leve que antes;
    - na IDE lite (no navegador), um `PaintCanvas` com `tool: text`: clique, escreva e Enter.
      *Esperado:* o texto vira pixel na imagem, como no desktop (Ctrl+Z desfaz); o `draw_text`
      pelo código devolve `true`.
177. **A instância única, a captura de monitor e a tecla nas outras linguagens** (23/11). Na IDE recompilada:
    - Projeto → Opções do projeto: "Instância única" com Quantas abrirem, Uma por usuário e Uma
      na máquina, e a caixa "Permitir capturar a imagem de um monitor (capture_monitor)".
      Escolha "Uma por usuário", marque a caixa e dê OK. *Esperado:* o `.aylisproj` com
      `"single_instance": "user"` e `"allow_screen_capture": true`; reabrindo a tela, as duas
      como ficaram; voltando a "Quantas abrirem" e desmarcando, as duas chaves somem do arquivo.
      Com a IDE em inglês, os rótulos em inglês;
    - num projeto em Python (ou outra linguagem que não Rust), "Gerar código" e um
      `on_key_down` que escreve `form`, `form_id`, `caps_lock` e `num_lock` do evento.
      *Esperado:* o `KeyEvent` gerado tem os campos, e a tecla mostra o nome do form em que
      chegou e o estado do Caps Lock.
178. **O Reveal com o raio do controle** (24/11). Num form, um `Rectangle` com `radius: 12`,
    `fill` e `style: reveal`, e no tema do projeto `"Rectangle.reveal": { "reveal": "border",
    "border_width": 2 }` (sem `radius`). Rode com Direct2D, depois com Skia (Opções do projeto →
    Aparência) e no navegador (publicar para web). Passe o mouse perto do cartão. *Esperado:* a
    borda acesa acompanha os cantos arredondados nos três (sem quina reta por cima); com
    `radius: [12, 12, 0, 0]`, os de baixo ficam retos também na luz. Um controle dentro do
    cartão continua aparecendo inteiro (o raio não recorta os filhos).
179. **As medidas do menu da bandeja pelo tema** (24/11). Um app com `TrayIcon` e
    `menu_items` (exemplo `tray`). Sem nada no tema, o menu igual ao de antes (220 de largura,
    itens de 32). Depois, no tema, `"PopupMenu": { "item_height": 26, "separator_height": 7,
    "width": 260, "font": "small" }`. *Esperado:* o menu da bandeja com 260 de largura, itens
    mais baixos e a fonte menor, e os cliques no item certo; o `PopupMenu` do form também com
    os itens de 26 e a divisória de 7. Tirando o `width` e pondo um item de texto bem longo, o
    menu da bandeja alarga até o texto caber.
180. **O painel sem ativar volta sem tirar o teclado** (24/11). Abra o Bloco de Notas e
    deixe-o com o cursor; num terminal, `cargo run -p aylis-platform-winit --example
    window_checks -- hide_show` e volte a clicar no Bloco de Notas antes de 1,5 s. Continue
    digitando por uns 8 s. *Esperado:* o form `topmost` com `no_activate` some (`Hide`), volta
    (`Show`), some de novo e volta noutro lugar (`Place` sem ativar), sempre por cima e sem
    nunca tirar o teclado do Bloco de Notas (nada do que se digita se perde, e o console não
    escreve `ativado`). O mesmo vale para um form só com `activate_on_show` desligado.
181. **O teclado volta ao form quando o `WebView` some** (24/11). `cargo run -p
    aylis-platform-winit --features webview --example webview_focus`; assim que a janela
    abrir, clique dentro do campo grande da página. *Esperado:* no console, `foco antes: uma
    janela filha (a vista)`; o WebView some, `foco depois: a janela do form`, e o que se digita
    em seguida aparece no `Edit` de cima (`texto: ...`), sem precisar de Alt+Tab. Com
    `-- --free` (o WebView liberado em vez de escondido), o mesmo.
182. **O texto em cinza simétrico e o ClearType do projeto** (24/11). Na IDE recompilada, um
    projeto com rótulos de letra pequena (11 a 13 px, com "w", "v", "x" e "/"), o modo de
    texto `native` e o fundo do form sólido:
    - rode com Direct2D. *Esperado:* em cinza, as diagonais suaves, sem degraus (compare com a
      0.10.0); a largura dos rótulos com `auto_size` não muda;
    - Projeto → Opções do projeto, marque "Texto em ClearType (Direct2D e Skia, sobre fundo
      opaco)" e dê OK. *Esperado:* o `.aylisproj` com `"text_antialias": "cleartype"`
      (desmarcando, a chave some). Rode de novo com Direct2D e com Skia: com a lupa do Windows,
      a borda das letras com franjas coloridas; um rótulo dentro de um painel com cantos
      arredondados também em ClearType; um controle com `opacity` abaixo de 1 em cinza;
    - publique para web. *Esperado:* no navegador, em cinza (a diferença aceita);
    - a própria IDE continua em cinza.
183. **A IDE aberta por um agente: só leitura e o F12 sem perder linha** (24/11). Numa conversa
    do Claude, peça para abrir um projeto pelo Aylis (a IDE abre pela ponte do MCP):
    - abra o código de um form (F12). *Esperado:* em cima do editor, a faixa "Aberto por um
      agente (MCP): só leitura..." com o botão **Liberar edição**; o que se digita não entra; o
      Ctrl+Z não desfaz nada;
    - peça ao agente uma troca no mesmo fonte (`edit_code`). *Esperado:* a troca aparece no
      editor, que continua travado para você;
    - clique em **Liberar edição**. *Esperado:* a faixa some e dá para digitar; o Ctrl+Z desfaz
      só o que você digitou, nunca a troca do agente; outro fonte aberto pelo agente continua
      travado (o botão libera a aba à vista);
    - peça ao agente que grave uma linha no fonte por fora (a ferramenta Edit dele, não o
      `edit_code`) e, logo em seguida, sem trocar de janela, aperte F12 no designer e depois
      Ctrl+S no código. *Esperado:* a linha do agente continua no editor e no disco;
    - com alteração sua não salva no fonte, peça ao agente outra linha por fora e aperte Ctrl+S.
      *Esperado:* não grava por cima: a IDE pergunta se recarrega a versão do disco;
    - Opções da IDE → MCP, desmarque "Abrir os fontes só leitura quando aberta por um agente" e
      abra outro fonte. *Esperado:* ele abre livre, sem a faixa. Com a IDE aberta por você (sem
      a conversa), nenhum fonte abre travado.
184. **A versão pela série de tags e o `-dev`** (24/11). Num projeto num repositório git, crie
    as tags `Client-v1.0.0.28` e, num commit depois, `Server-v3.1.0`. Em Projeto → Publicar,
    marque "Versão da tag do git", ponha "Client-v" em "Prefixo das tags", marque "-dev fora da
    tag" e escreva um "Produto" diferente do nome do aplicativo; publique para Windows.
    *Esperado:* Propriedades → Detalhes do `.exe` com a versão `1.0.0.29-dev` (há um commit
    depois da tag do cliente), o produto escrito e o nome do arquivo pelo nome do aplicativo.
    Crie a tag `Client-v1.0.0.29` no commit atual, sem alteração pendente, e publique de novo:
    `1.0.0.29`, sem o `-dev`. Com o prefixo `Beta-v` (sem nenhuma tag assim), a publicação para
    dizendo que o repositório não tem tags `Beta-v*`.
185. **O runtime do Visual C++ dentro do `.exe`** (24/11). Num projeto com Direct2D no Windows
    e um `WebView`, Projeto → Opções → Windows, marque "Runtime do Visual C++ dentro do
    executável" e publique para Windows. *Esperado:* a pasta publicada só com o `.exe` (sem
    `vcruntime140.dll`, `vcruntime140_1.dll` nem `msvcp140.dll`), o
    `<projeto>/rust/.cargo/config.toml` com o `+crt-static`, e o `.exe` abrindo numa VM com o
    Windows limpo (sem o Visual Studio nem o redistribuível). Com o Skia no Windows e sem o
    LLVM instalado, a publicação para antes de compilar e explica por quê.
186. **O WebView2 de versão fixa** (24/11; falta o pacote, veja os pendentes). Extraia o `.cab`
    da versão fixa (x64) com `expand <arquivo.cab> -F:* <pasta>` e copie a pasta de dentro
    para `WebView2`, ao lado do `.exe` publicado de um app com `WebView`. *Esperado:* o app abre
    a página, e o Gerenciador de Tarefas mostra o `msedgewebview2.exe` rodando dessa pasta (não
    do `Program Files (x86)\Microsoft\EdgeWebView`). Sem a pasta, o do Windows.
187. **O `WebView` só com `html`** (24/11). Num form, um `WebView` com a propriedade `html`
    (`<h1>Olá</h1>`) e o `url` apagado no Inspetor (ou nunca preenchido). Execute.
    *Esperado:* a página aparece; antes ficava vazia, e o console dizia `WebView2 error ...
    0x80070057`.
187. **A instância única configurável** (24/11). Na IDE recompilada, Projeto → Opções do projeto
    → Geral: *Esperado:* abaixo de "Instância única", "Segunda abertura" (entregar os argumentos
    ou sair calada) e "Nome da trava". Num projeto Rust com `user`, "Sair calada" e o nome
    `Global\MeuTeste`, abra o app publicado duas vezes: a segunda some sem trazer a primeira e
    sem `on_second_instance`. Com um handler que chama `ui.release_single_instance()` (num botão)
    e depois abre o próprio exe: o novo abre como primeiro. O mesmo num projeto Python (o
    `release_single_instance` do `ApplicationEvents`). No terminal, `cargo run -p
    aylis-platform-winit --example desktop_checks -- quiet` e, antes de 5 s, de novo: a segunda
    escreve "sai calada"; depois de 5 s, a próxima fica aberta como primeira.
188. **A sessão do Windows bloqueada e conectada** (24/11). `cargo run -p aylis-platform-winit
    --example desktop_checks -- session`; bloqueie com Win+L e volte. *Esperado:*
    `on_session_change: bloqueada true, conectada true` ao bloquear e `bloqueada false` ao
    voltar. Por RDP (ou na VM do Windows 11): feche a janela do RDP sem sair e reconecte; o
    console mostra `conectada false` e depois `true`.
189. **Iniciar com o sistema** (24/11). `cargo run -p aylis-platform-winit --example
    desktop_checks -- login on`. *Esperado:* `start_with_login: true`, e o Gerenciador de
    Tarefas → Aplicativos de inicialização mostra o `desktop_checks`; saia da conta e entre: o
    exemplo abre sozinho. `-- login off`: some da lista e não abre mais. Num app com um
    `CheckBox` "Abrir com o Windows" ligado ao `set_start_with_login`, o mesmo.
190. **O Markdown formatado no Design** (pedido de 24/11). Na IDE, abra um `.md` do projeto (o
    `AGENTS.md`, um README: no painel do projeto, grupo "Documentos", nas pastas deles) e clique em Design, ou F12. *Esperado:* o
    texto formatado (títulos, listas, tabelas, código colorido, as imagens com caminho relativo
    à pasta do arquivo) no lugar do editor, com o Design em destaque; Código (ou F12) volta ao
    texto. Digite algo sem salvar e volte ao Design: já aparece. Um link para outro `.md` abre ele
    numa aba, formatado (com `#título`, rola até ele); um `https://` abre no navegador. Cada
    arquivo lembra a visão escolhida ao trocar de aba.
191. **A tecla física no `KeyEvent`** (pedido de 24/11). `cargo run -p aylis-platform-winit
    --example desktop_checks -- keys`, com o teclado ABNT2. Aperte `/` (a tecla ao lado do Shift
    direito), `ç`, `´`, `~` e `\` (a tecla ao lado do Shift esquerdo). *Esperado:* `física IntlRo`
    (scancode `0x73`), `Semicolon` (`0x27`), `BracketLeft` (`0x1A`), `Quote` (`0x28`) e
    `IntlBackslash` (`0x56`), com o caractere certo no `Char`. O Ctrl direito mostra
    `ControlRight` (`0xE01D`); o `1` da fila de cima, `Digit1`, e o do teclado numérico, `Numpad1`.
    Troque o layout do Windows para US: a física e o scancode não mudam, só o `Char`.
192. **O `on_key_down` tipado** (pedido de 24/11). Na IDE recompilada, num projeto em Rust, ligue
    o `on_key_down` do form a um handler novo e gere o código. *Esperado:* o esqueleto é
    `fn h(&mut self, ui: &mut Ui, sender: Form, value: KeyEvent) -> Result<(), String>`; com
    `ui.suppress_key()` dentro, a tecla não chega ao `Edit` em foco (com `key_preview` ligado).
    Faça o mesmo num projeto em Python: `def h(aylis, sender: "Form", value: "KeyEvent")`, e
    `aylis.reply("key", "")` engole a tecla. Rode a Calculadora (Rust e outra linguagem) e use o
    teclado: os números e as operações apertam os botões. Pelo MCP, `set_property` de um
    evento com `"\"btn_click\""` liga o handler `btn_click` (antes, nome inválido).
194. **A escala, o fim do redimensionamento, o trazer para a frente e o mouse sobre a janela**
    (pedido de 24/11). `cargo run -p aylis-platform-winit --example window_reports`. *Esperado:*
    a escala do monitor na primeira linha (1,5 com 150%); arraste a borda por um tempo e solte:
    um `on_resize_end` só, ao soltar; maximize pelo botão: outro, logo depois; leve a janela a
    um monitor de outra escala: `on_scale_change` com a escala nova. A cada segundo, o mouse:
    sobre a janela, `form sob ele "frmReports"` e `pointer_over true`; fora, ou com outra
    janela por cima dela, `None` e `false`. Com `-- auto`: a largura muda e sai o
    `on_resize_end` 300 ms depois; a janela minimiza e volta pelo `bring_to_front` (com o foco,
    mesmo com outro programa clicado no meio). Num app com `FrameView` e escala 125% ou 150%,
    um quadro do tamanho da tela em pixels sai nítido, sem borrão nas letras.
193. **O teclado preso, o cursor de imagem e o Scroll Lock** (pedido de 24/11). `cargo run -p
    aylis-platform-winit --example desktop_checks -- grab`. *Esperado:* `available: Ok(Bool(true))`
    e, com a janela em foco, `on_capture_change: Value(Bool(true))`. Aperte a tecla Windows: o
    menu Iniciar não abre, e o console mostra `on_key_down Meta (física MetaLeft)` e o
    `on_key_up`. Alt+Tab, Ctrl+Esc, Alt+Espaço e PrintScreen: nada do sistema acontece, e as
    teclas aparecem no console; Alt+F4 não fecha (aparece `F4` com `alt true`). Clique noutra
    janela: `on_capture_change: Value(Bool(false))`, e a tecla Windows volta a abrir o Iniciar.
    O mouse sobre a janela vira a mira branca com contorno, com o clique no meio. Ligue o
    Scroll Lock: a próxima tecla mostra `scroll true`, e a linha `lock_keys` seguinte também
    (sem apertar nada). Ctrl+Alt+Del continua do sistema.
195. **Vídeos com marca d'água e o compositor da mistura** (pedidos de 24/11). `cargo run -p
    marca_dagua`. *Esperado:* o vídeo de exemplo tocando com "CÂMERA 01" repetido, inclinado,
    cada letra na cor oposta à do vídeo por baixo (amarelo → azul, preto → branco). Escolha 16,
    64 e 100 na barra: cada célula com o próprio número e o próprio vídeo; "Vídeo" desmarcado
    troca por uma imagem fixa, "Mover" faz a marca deslizar cobrindo a célula inteira, "Inverter"
    desmarcado deixa a marca branca. Abra outro vídeo: vai para todas. Depois, com
    `"blend_compositor": "direct3d"` no `examples/MarcaDagua/MarcaDagua.aylisproj` (ou a
    propriedade `blend_compositor` do form em `direct3d`), o mesmo desenho, sem diferença visível;
    para medir os dois: `AYLIS_BLEND_COMPOSITOR=direct2d` ou `direct3d` com `AYLIS_BENCH=100` e
    `--grid 256 --still --move`.
196. **O tamanho pelo código e o monitor no Wayland** (pedido de 24/11). No Windows, `cargo run
    -p aylis-platform-winit --example window_reports -- size`. *Esperado:* aos 1 s a janela
    cresce para 900 × 560 (a linha "1 s depois" com o form e a janela iguais) e aos 2,5 s
    estreita para 520, com um `on_resize_end` a cada mudança; o `form_monitor` com número desde
    a primeira linha. No Linux, o mesmo no GNOME pelo Wayland (veja testes-em-dispositivos). Num
    app com `KeyboardCapture` rodado sem instalar, no Linux pelo Wayland, o stderr avisa uma vez
    que falta o `<app>.desktop`.
197. **A parede de vídeos no Direct2D: o `Wait`, a cópia parcial e a `exclusion`** (pedido de
    25/11). `cargo run --release -p marca_dagua -- --grid 16`. *Esperado:* os 16 vídeos tocando
    com a marca em negativo, agora pela `exclusion` (o mesmo pixel da `difference`), sem lixo nem
    pedaço velho em nenhuma célula, também ao redimensionar, maximizar, minimizar e voltar, e com
    a janela meio coberta por outra; o menu e os cliques respondem. Compare com `--blend
    difference` (a mesma imagem) e `--blend normal`. Depois, com `"present": "composition"` e
    `"present": "composed"` no form (ou `AYLIS_PRESENT`), o mesmo. Uma janela que rola (o
    `examples/GradeGigante`, a rolagem da grade): nenhum rastro ao rolar rápido. Na máquina com a
    Intel integrada (testes-em-dispositivos), `gpu` do form em `Intel`: o 3D da Intel e a pintura
    pelo `profile` da IDE (o resumo traz `blend_layers`).
198. **O ritmo das pinturas (`max_paint_rate` do form)** (decisão D1 de 25/11). `cargo run
    --release -p marca_dagua -- --grid 16 --paint-rate 15`. *Esperado:* os vídeos andam, mais
    "travados" (15 pinturas por segundo), e o contador de FPS da barra perto de 15; passar o mouse
    nos botões, clicar em "Pausar" e digitar no texto da marca respondem na hora, sem esperar a
    vez. Com `--paint-rate 0` (ou sem a opção), como antes. No Object Inspector da IDE, o `Form`
    mostra "Pinturas por segundo (sem entrada)" em Comportamento.
199. **A bandeja e o sempre por cima com o shell** (pedidos de 25/11). No Windows:
    - `cargo run -p aylis-platform-winit --example desktop_checks --features tray,cpu --
      tray_id 1`. *Esperado:* dois ícones no "^"; aos 2 s as dicas terminam em "trocado" e os
      indicadores aparecem; aos 4 s sai o do GUID e aos 6 s o do número. Arraste o do número
      para a barra, feche e abra de novo: ele volta na barra (o lugar lembrado pelo `uID` 1);
    - `... desktop_checks topmost`, arraste o form para perto da bandeja e abra o "^", o Iniciar,
      a central de notificações (Win+N), a pesquisa e o Alt+Tab por cima dele. *Esperado:* cada
      um escreve `on_topmost_lost` com `system true` e o form fica por baixo (não volta ao topo);
      com o `desktop_checks cover` (ou o Gerenciador de Tarefas com "Sempre visível"), `system
      false`, o nome do exe, e o form volta ao topo 1 s depois.
200. **O `on_monitor_change` do form** (decisão de 26/11). Com dois monitores, `cargo run -p
    aylis-platform-winit --example window_reports --features cpu`. *Esperado:* ao abrir, nenhum
    `on_monitor_change`; arraste a janela para o outro monitor: `on_monitor_change Value(Int(1))`
    (ou o índice dele) uma vez, quando a maior parte passar; de volta, o índice do primeiro. Com
    Win+Shift+seta, o mesmo. No Linux com Wayland, o evento chega até 2 s depois.
201. **A grade de 1000 células sem o salto de tempo** (decisão de 26/11). `cargo run --release -p
    marca_dagua` em `examples/MarcaDagua`, "Vídeo" desmarcado, 1000. *Esperado:* a grade
    responde (o medidor perto de 10 fps com a marca invertida, não 1 quadro a cada 2 s), e a
    memória do processo perto de 220 MB; com 256, igual a antes.
202. **O `decoder` do VideoPlayer** (decisão de 26/11). `cargo run --release -p marca_dagua` em
    `examples/MarcaDagua`, com vídeo, 64 e depois 256. *Esperado:* a grade toca lisa, o
    Gerenciador de Tarefas mostra o processo perto de 0,9 GB com 64 e de 3 GB com 256 (antes, 1,6
    e 5,7 GB), e o "Decodificação de vídeo" da placa quase parado (os vídeos de 320 × 240 vão
    para a CPU). Um vídeo 1080p num `VideoPlayer` comum continua na placa (o "Decodificação de
    vídeo" sobe).
202. **A janela fantasma do NoOBS** (correção de 26/11). Com o NoOBS atual (o Aylis da pasta; o
    form do print, `forms/print.json`, já tem o `wsShot` com `animation: false`), deixe o NoOBS
    na bandeja, tire um print e volte à área de trabalho. *Esperado:* o print abre
    sem a animação do Windows, e nenhuma imagem branca da janela principal fica na tela.
203. **A enxurrada de eventos remotos** (pedido de 26/11). `cargo test -p aylis-remote --release
     --test flood -- --ignored --nocapture`. *Esperado:* em `medicoes/enxurrada.json`, o
     "depois" com uns 50 quadros por segundo, o `pico_da_fila` em 4096 e o pior intervalo
     abaixo de 100 ms. Com um backend seu que mande `set` sem parar (Python, num laço), a janela
     continua pintando e respondendo ao mouse.
204. **O gráfico com milhões de pontos** (pedido de 26/11). `cargo test -p aylis-controls-charts
     --release --test huge_series -- --ignored --nocapture`. *Esperado:* 10 milhões de pontos
     em dezenas de ms por quadro. Num form, um `Chart` de linha com uma série de 1 milhão de
     valores: o desenho igual ao de antes (os picos aparecem), o zoom e a dica funcionando.
205. **A latência da entrada** (pedido de 26/11). `cargo run --release -p aylis-platform-winit
     --example input_latency --features d2d -- parado` (e `rajada`, `animando`). *Esperado:* a
     janela abre, o quadrado anda sozinho e ela fecha. A última linha, `AYLIS_INPUT_LATENCY`,
     fica perto de `medicoes/latencia.json`, e o mouse de verdade não é mexido.
206. **A acessibilidade em escala** (pedido de 26/11). Com o NVDA ou o Narrador ligado, um form
     com animação continua fluido. Num DBGrid grande, o leitor diz o total de linhas.
207. **O texto patológico** (pedido de 26/11). `cargo run --release -p aylis-dbcontrols --example
     pathological_text -- log 200`, `-- grade` e `-- linha 5`. *Esperado:* rolar e digitar em
     poucas dezenas de ms nos três (a linha de 5 MB abre em ~2 s). Na IDE, abra um JSON
     minificado grande: rolar de lado e digitar no fim acompanham, e uma linha acima de 20 mil
     bytes fica sem cor, como no VS Code.
208. **A análise dos apps fora do alcance** (pedido de 26/11). Leia
     [apps-fora-do-alcance.md](apps-fora-do-alcance.md) e responda as perguntas de cada caso
     (a saída de 10 bits, a cor do vídeo na placa, o HDR).
209. **O limite de cor por tempo** (decisão de 29/11). Na IDE recompilada, abra um JSON minificado
     grande (alguns MB numa linha) e um arquivo de código comum. *Esperado:* o comum colorido
     como sempre; a linha enorme sem cor, sem travar ao rolar nem ao digitar. No Inspetor de um
     `CodeEditor`, a propriedade "Prazo do realce por linha (ms)" em Comportamento: com 0, a linha
     enorme é colorida (e digitar nela fica lento); de volta a 10, ela fica sem cor de novo.
210. **A medida em blocos no Direct2D e no navegador** (decisão de 29/11). Na IDE recompilada (o
     Direct2D, o padrão no Windows), abra um JSON minificado de alguns MB numa linha, vá ao fim
     (Ctrl+End) e ande com as setas. *Esperado:* o cursor acompanha sem travar, e a memória não
     sobe a cada passo (o Gerenciador de Tarefas). No navegador, o mesmo na IDE lite (cole o
     texto num arquivo novo).
211. **O gráfico com datas e dispersão** (decisão de 29/11). `cargo test -p aylis-controls-charts
     --release --test huge_series dated_and_scatter_cost -- --ignored --nocapture`, com
     `AYLIS_CHART_PNG=pasta` para as imagens. *Esperado:* 1 milhão de pontos em poucos ms (as
     datas) e em ~0,2 s (a dispersão); nas imagens, a linha com os picos e a nuvem de pontos
     inteira. Num form, um `Chart` com `time_axis` e muitos pontos: o zoom e a dica funcionam.
212. **A grade do NodeGraph** (pedido de 29/11, via audioroute). No audioroute recompilado, com
     muitos nós e o enquadrar (o zoom afastado). *Esperado:* os fps quase iguais com e sem grade;
     afastando o zoom, os pontos ficam mais espaçados (o passo dobra) em vez de se amontoarem, e
     abaixo do zoom 0,33 a grade continua aparecendo; com zoom 1, a mesma grade de antes.
213. **O nó encaixa na grade ao arrastar** (pedido de 29/11, via audioroute). No audioroute
     recompilado, arraste um dispositivo devagar. *Esperado:* ele anda de ponto em ponto da grade
     enquanto é arrastado (não pula ao soltar) e acompanha movimentos pequenos, sem grudar.
214. **O nó desliza até o lugar, e as áreas** (pedidos de 29/11). No audioroute recompilado,
     arraste um dispositivo. *Esperado:* ele desliza de ponto em ponto da grade, sem pulo, com os
     cabos junto; parado, a CPU fica em repouso. Num form com um `NodeGraph`, no Object
     Inspector: `glide_duration_ms` (0 pula direto; 400 bem devagar) e `glide_easing` (a curva,
     com os pontos de controle). Com áreas (`add_zone` e `.zone("id")` no nó, pelo código):
     soltar o nó fora da área dele faz ele voltar deslizando para dentro, e a área dele fica
     em destaque enquanto ele é arrastado.
215. **O Snackbar inativo deixa o clique passar** (relatado em 29/11). Num form com um
     `Snackbar` inativo por cima de um botão, clique no botão na área do snackbar. *Esperado:*
     o botão responde; com o snackbar ativo, o clique é do snackbar. No designer, o snackbar
     continua selecionável.
216. **O NodeGraph não pula ao abrir um painel** (pedido de 29/11, via audioroute). No
     audioroute recompilado, clique num nó (abre o painel à direita) e feche o painel.
     *Esperado:* os nós ficam onde estavam; o que passa da borda é só cortado. O botão de
     enquadrar continua recentralizando.
213. **A seta de redimensionar nas bordas** (relatado em 29/11). Num app com `border_style =
     custom` (a barra própria, `TitleBar`), passe o mouse nas quatro bordas e nos cantos.
     *Esperado:* a seta de redimensionar aparece (desde 24/11 o cursor do controle a cobria logo
     em seguida); saindo da borda, volta o cursor do controle (inclusive um cursor de imagem).
     Nas janelas com a borda do sistema nada muda (o Windows sempre cuidou delas).
217. **O grid de 1 milhão de linhas** (decisão de 29/11). `cargo run --release -p aylis-dbcontrols
     --example pathological_text -- grade`. *Esperado:* carregar em ~2,5 s e ~330 MB a mais
     (antes, 7 a 15 s e 823 MB), e rolar em poucos ms. Num app com um `DBGrid` e muitos
     registros de texto: os textos aparecem certos, e ordenar e filtrar por uma coluna de texto
     funcionam como antes.
218. **A *piece table* no `Memo`** (decisão de 29/11). `cargo run --release -p aylis-dbcontrols
     --example pathological_text -- log 2048`. *Esperado:* cada tecla em menos de 1 ms (antes,
     269 ms, e o pior 1,2 s), e menos da metade da memória (antes, 5,5 GB a mais). Na IDE
     recompilada, o editor de código no dia a dia: digitar, apagar, desfazer e refazer, colar,
     localizar e substituir (inclusive "Substituir todos"), comentar linhas, subir e descer linhas
     com Alt+Seta, dobrar blocos, os marcadores e o "Ir para a linha". *Esperado:* tudo como antes.
219. **A saída de 10 bits** (decisão de 29/11). `cargo run -p aylis-platform-winit --example
     deep_color --features d2d`, com `AYLIS_RENDERER=d2d` e `AYLIS_D2D_DEBUG=1`: o terminal diz
     "swap chain de 10 bits"; com `-- --standard`, "de 8 bits". Num monitor de 10 bits (e o
     Windows com 10 bits nas configurações avançadas de vídeo), olhe os quatro degradês de
     perto: com `deep`, sem os degraus; com `--standard`, os degraus aparecem. Num monitor de 8
     bits os dois ficam iguais (o Windows reduz). Num form, a propriedade "Profundidade da cor na
     tela" (`color_output`) no Object Inspector, em Aparência: trocar com o app aberto recria a
     janela sem piscar além de um quadro.
220. **O HDR** (decisão de 29/11). Ligue o HDR do monitor nas configurações de vídeo do Windows.
     `cargo run -p aylis-platform-winit --example deep_color --features d2d -- --hdr`, com
     `AYLIS_RENDERER=d2d` e `AYLIS_D2D_DEBUG=1`: o terminal diz "swap chain de 16 bits".
     *Esperado:* os degradês e o branco no mesmo brilho de uma janela comum ao lado (mude o
     "Brilho do conteúdo SDR" e veja os dois acompanharem). Com o HDR desligado, a janela fica
     igual à de 10 bits. Num app com `color_output = hdr` e um `VideoPlayer` tocando um vídeo
     HDR10 (PQ) ou HLG: o brilho do vídeo passa do branco dos controles (os reflexos e o céu bem
     mais claros que o fundo branco do form); com `color_output = standard`, o vídeo fica
     apagado como num player sem HDR.
221. **A correção de cor do vídeo** (decisão de 29/11). Na IDE recompilada, um form com um
     `VideoPlayer` tocando um MP4: no Object Inspector, a categoria Color. *Esperado:* a
     `color_saturation` em 0 deixa o vídeo em preto e branco; o `color_lift` clareia os escuros;
     o `color_gain` abaixo de 1 escurece tudo; um `.cube` qualquer (os do Resolve servem) no
     `color_lut` muda o visual, e o `color_lut_amount` em 0,5 fica no meio do caminho. Tudo com
     o vídeo tocando, sem engasgar. Com `decoder = cpu` (a reserva), a mesma imagem.
222. **O Enter num código enorme** (29/11). `cargo run --release -p aylis-dbcontrols --example
     pathological_text -- codigo 1000`. *Esperado:* o Enter em ~0,1 ms no evento (antes, 4 ms).
     Na IDE, um fonte grande colorido: o Enter, o desfazer e o colar de várias linhas continuam
     colorindo certo.
223. **As dobras** (29/11). Na IDE, um fonte com blocos: dobrar e desdobrar pela calha, Ctrl+Shift+[
     e ], dobrar tudo e por nível, o Ctrl+Alt+↓ (um cursor a mais) pulando um bloco dobrado.
     *Esperado:* tudo como antes, depois de editar no meio do arquivo também.
224. **As rodas de cor e a correção pausada** (29/11). Um `VideoPlayer` tocando, pausado: mude o
     `color_gain_red` para 1,3. *Esperado:* o quadro parado fica avermelhado logo depois (a
     correção nova aparece sem tocar); tocando, mudar a saturação não deixa 200 ms do jeito antigo.
225. **Os escopos** (29/11). Um form com um `VideoPlayer` e quatro `VideoScope` (`waveform`,
     `parade`, `vectorscope`, `histogram`) com o `source` nele. *Esperado:* os quatro
     acompanham o vídeo; pausado, param (sem gastar); mudando a saturação para 0, o
     vetorscópio vira um ponto no centro e o parade fica com os três canais iguais.
226. **As imagens de 16 bits** (29/11). Um `Image` com um PNG de 16 bits (uma imagem médica, um
     degradê de 16 bits) num form com `color_output = deep`, num monitor de 10 bits. *Esperado:*
     o degradê sem os degraus de 8 bits; com `standard`, os degraus de perto.
227. **O vídeo HDR numa tela comum** (29/11). Um MP4 HDR10 (PQ) num `VideoPlayer` com o form em
     `standard`. *Esperado:* as cores e o brilho parecidos com os de um player de SDR (antes,
     lavado e apagado). O mesmo no Linux (a VM com o GStreamer) e num Android 12 ou mais novo.
228. **O brilho do SDR na janela HDR** (29/11). Com o HDR ligado e um form com `color_output = hdr`
     aberto, mude o "Brilho do conteúdo SDR" nas configurações. *Esperado:* a janela acompanha
     na hora, como as outras (sem precisar mexer nela). Conferido por medição no monitor HDR
     desta máquina (29/11); falta só o olho.
229. **Os atalhos de dobrar do VS Code** (29/11). Na IDE, um fonte com blocos aninhados:
     Ctrl+K Ctrl+0 (dobrar tudo), Ctrl+K Ctrl+J (desdobrar tudo), Ctrl+K Ctrl+L (alternar o
     bloco do cursor), Ctrl+K Ctrl+[ e Ctrl+K Ctrl+] (o bloco e os de dentro), Ctrl+K Ctrl+1 a
     7 (o nível), além do Ctrl+Shift+[ e ]. O menu Exibir mostra esses atalhos. *Esperado:* como
     no VS Code; o Ctrl+0 sozinho continua indo ao marcador 0, e o Ctrl+L sozinho seleciona a
     linha.
230. **O MCP do Aylis depois de mudar a pasta de compilação** (30/11). Nas Opções da IDE, aba
     Rust e Python, mude a pasta de compilação, compile a IDE de novo e abra a IDE nova uma vez;
     depois reinicie o Claude Desktop. *Esperado:* o servidor `aylis` do Claude Desktop sobe sem
     o erro "spawn ... ENOENT" (a IDE passou a entrada para o `aylis-tool` da pasta nova).
231. **O Popover fechado continua fechado** (30/11). Num form com um botão que abre um `Popover`
     por `Popover::popup` (e o form com algo que refaça o layout: redimensionar a janela basta),
     abra e feche de três jeitos: pelo `close()`, clicando fora e com o `Esc`; depois de cada um,
     redimensione a janela. *Esperado:* o popover não volta. Com o botão dentro de um
     `ScrollBox`, abra o popover e role: ele anda junto, some quando o botão sai da vista e volta
     quando o botão volta. A lista de um `ComboBox` e o calendário de um campo de data, abertos
     dentro do `ScrollBox`, fazem o mesmo de antes (somem e voltam com a rolagem).
232. **O editor de código rolando sem linhas cortadas** (30/11). Na aba Código de um form com
     um fonte comprido, gire a roda para baixo e para cima, devagar e rápido, de olho nas linhas
     durante o deslize. *Esperado:* nenhuma linha aparece só com a metade de baixo, nem por um
     instante (antes, a linha que entrava cortada embaixo não era pintada e a cópia da rolagem a
     levava para cima vazia).
233. **A entrada com muitos vídeos ao vivo** (30/11). Rode `cargo run --release -p aylis-media
     --example many_videos -- 200 30 5` (sem tocar no mouse: ele clica sozinho na faixa de cima e
     devolve o cursor no fim). *Esperado:* a última linha `AYLIS_MANY_VIDEOS` com `"perdidos":0` e
     o `soltar_max_ms` na casa de poucos milissegundos (antes, nenhum clique chegava). Depois, num
     app com dezenas de câmeras ao vivo, arraste um controle e solte: ele solta na hora, e os
     vídeos continuam andando durante o arrasto. Com `-- 81 15 0` a janela fica aberta para
     clicar à mão (o quadrado laranja segue o mouse até soltar): arraste a janela pela barra de
     título, mexendo e parando o mouse, e redimensione pela borda; os vídeos não param. Por fim,
     `$env:AYLIS_RENDERER="d2d"; many_videos.exe 81 15 0 15`: a última linha
     `AYLIS_FRAME_BITMAPS` mostra poucas dezenas de bitmaps por segundo (antes, ~1.190: um por
     quadro); com `$env:AYLIS_FRAME_REUSE_KB="0"`, volta a ~1.190 (o reaproveitamento
     desligado). Com `$env:AYLIS_RENDERER="gpu"` (o Skia), os vídeos aparecem iguais e nenhuma
     linha `AYLIS_FRAME_COPIES` sai (o Skia lê os quadros sem cópia); com
     `$env:AYLIS_FRAME_REUSE_KB="0"`, ela sai com ~1.180 cópias por segundo.
234. **A IDE abre com o servidor MCP ligado** (30/11). Apague a chave `"mcp"` de
     `%APPDATA%\aylis-ide\config.json` e abra a IDE pelo exe (sem o agente). *Esperado:* a barra
     de situação diz "Servidor MCP em ...", e o `ide_list` de um agente mostra essa IDE sem
     "(MCP desligado...)". Desligue em Ferramentas → Servidor MCP, feche e abra de novo: ela vem
     desligada (a escolha é lembrada). O `--png` não liga o servidor.
235. **A barra horizontal do Memo não cobre a última linha** (30/11). Num `Memo` com `wrap`
     desligado, `trimming` em `none` (ou com o foco), dezenas de linhas e uma mais larga que a
     caixa, role até o fim com a roda. *Esperado:* a última linha inteira acima da barra
     horizontal, e o texto nunca embaixo das barras: com a vertical, as linhas terminam antes
     dela. Com o `trimming` padrão e o Memo rolado até o fim sem o foco (sem a barra
     horizontal), clique nele. *Esperado:* a barra aparece e a última linha continua inteira
     acima dela. Desligue `scroll_gutter` no Object Inspector. *Esperado:* as barras voltam por cima
     do texto, mas no fim da rolagem a última linha ainda fica acima da horizontal. Para barras
     largas, ponha `"Memo": { "scroll_bar": { "width": 16 } }` no tema: as duas barras ficam
     com 16 px, e a faixa reservada acompanha.
236. **O menu de texto abre no clique** (30/11). Num form com um painel à esquerda, clique com
     o botão direito no meio de um `Memo` e de um `Edit`, e de novo com eles num form embutido
     por um `Frame`. *Esperado:* o menu (Copiar, Selecionar tudo...) abre no ponto do clique
     nos quatro casos. Antes, abria perto do canto de cima à esquerda do form.
237. **Renomear o projeto** (30/11). Crie um projeto Rust "Vendas", compile, e use Projeto →
     Renomear projeto… com "Loja Nova". *Esperado:* a IDE abre `Loja Nova.aylisproj`, sem o
     `Vendas.aylisproj` na pasta; o `rust/Cargo.toml` com `loja_nova` no `[package]` e no
     `[[bin]]`; o `main.rs` chamando `loja_nova::app()`; compila e executa. Em Opções do projeto,
     o identificador continua `dev.aylis.vendas`. Repita marcando "Trocar também o
     identificador": ele vira o do nome novo. Pela linha de comando, `aylis-tool
     rename-project` com o projeto aberto na IDE recusa e manda renomear pela IDE.
238. **A variante do botão mantém a cor no hover** (30/11). No tema padrão claro e no escuro,
     três botões com `style` `accent`, `success` e `positive`: passe o mouse e aperte cada um.
     *Esperado:* a mesma cor do normal (roxo, verde), um pouco mais clara ou mais escura, e não
     azul. Um botão `secondary` com o foco (Tab) mostra o anel de foco. Um `danger` fica no
     vermelho mais forte no hover, como antes.
239. **O clique e as janelas com a tela ocupada** (01/12). Rode `cargo test --release -p
     aylis-media --test busy_windows` e `cargo test --release -p aylis-media --features
     real-input --test busy_ui_thread` sem tocar no mouse (81 vídeos de até 1920×1080, a pintura
     da grade gastando 18 ms; o cursor volta ao lugar no fim). *Esperado:* os dois passam: a
     segunda janela aparece e some em dezenas de milissegundos, o `Maximize` vale, o timer vence,
     os cliques chegam em dezenas de milissegundos e "andou: true" (antes, nenhum clique em 10 s e
     a janela não aparecia). Depois, `$env:AYLIS_WAKE_TRACE="1"; cargo run --release -p aylis-media
     --example many_videos -- 81 15 0`: nenhum "waker (bomba)" e o "pintado" perto da taxa do
     monitor (antes, ~930 acordes por segundo). Clique na faixa de cima e arraste o quadrado
     laranja, arraste a janela pela barra do sistema e redimensione pela borda: os vídeos não param.
     Num app com dezenas de câmeras ao vivo: abrir e fechar um form, arrastar e maximizar uma janela
     de barra própria (`TitleBar`) respondem na hora, e os vídeos continuam andando.
240. **O `edit_code` num fonte com CRLF** (01/12). Num projeto aberto pelo MCP, grave um fonte
     com CRLF (no Bloco de Notas) com duas linhas, `/// Primeira linha.` e `pub mod a;`. Peça ao
     agente um `read_code` dele e um `edit_code` que troque as duas linhas juntas, acrescentando
     uma linha nova. *Esperado:* o `read_code` diz `"eol": "crlf"` e o texto vem com `\n`; o
     `edit_code` troca (`replaced: 1`); salvo, o `git diff` mostra só a linha mudada e a nova, e o
     arquivo continua todo CRLF (nenhuma linha sem o `\r`).
241. **Os 36 defeitos de 01/12** (layout, texto, temas, foco e Windows). Na galeria e num form
     de teste:
     - um `Markdown` com `auto_size` numa `VirtualList` tem a altura do texto;
     - selecione num `Markdown` e clique noutro: a seleção do primeiro some;
     - um `Label` com `markup` e `h_align: center` sai centrado;
     - "❤️" num `Label` sai vermelho no Direct2D e no Skia;
     - o `Button.link` sem caixa e o `Switch` travado apagado no tema Windows 11;
     - abra um menu de contexto num `Edit` e feche com Esc: o foco volta ao `Edit`;
     - com um segundo form animando, minimize-o: a CPU do processo cai a quase zero no
       Gerenciador de Tarefas;
     - um `Notification` com `priority: low` aparece sem som;
     - os botões da miniatura do `Taskbar` somem quando a lista fica vazia.
     *Esperado:* tudo como descrito; nada mais muda de aparência nos forms existentes.
242. **Os recursos de 01/12** (chat, campos de texto, sistema, mídia e publicação). Num app de
     teste no Windows:
     - **Chat.** Uma `VirtualList` com `anchor: end` e `measure_items` abre no fim. Rolar ao topo
       carrega as anteriores sem pular. O `scroll_to_item` com `center` e `animated` desliza até o item.
     - **Markdown.** Um bloco de código com `code_header` e `code_max_height` mostra a faixa, o
       "Copiar" e o "Expandir código". Uma menção `[Ana](mention:1)` com `spans: mention` sai com o
       estilo do tema.
     - **Campos de texto.**
       - Digitar `@a` num `Memo` com `suggest_triggers: "@"` abre a lista, e a escolha chega no
         `on_suggestion_pick`.
       - Num `BlockEditor`, inserir dois cartões entre parágrafos, apagar com Backspace e desfazer.
     - **Popover.** Um `Popover` num frame, aberto pelo `hover_card` de um botão: abre sem tirar o
       foco do campo, e o clique num botão dele chega ao handler do frame.
     - **Teclado.** A tecla Menu e o Shift+F10 num `Edit` abrem o menu de contexto embaixo do cursor.
     - **Arquivos.**
       - Arrastar um arquivo do app (`begin_drag_files`) para a área de trabalho copia o arquivo.
       - Copiar três arquivos no Explorer e colar num `Memo` dá o `on_paste` com `files`.
     - **Toast.**
       - Um toast com ação `background`, tocado com o app fechado, abre o app sem janela e dispara
         o `on_action`.
       - O campo de texto do toast chega no `on_action`.
     - **Barra de tarefas.** Os botões da miniatura com `material:mic` aparecem, e com `hidden`
       somem. O Narrador lê o `badge_description`.
     - **Sistema.**
       - Trocar claro/escuro nas Configurações do Windows dispara o `on_appearance_change`.
       - Desligar "Efeitos de animação" para o `Lottie`.
       - Desligar o microfone na privacidade do Windows: o `Permissions` diz negada.
     - **IME.** Com o IME japonês, a composição aparece sublinhada no `Edit` e os candidatos ficam
       no cursor. O Win+. abre o painel de emoji.
     - **Câmera e voz.** Segurar para gravar no `CameraView` gera um MP4 com som. A gravação de voz
       pausada e retomada sai em M4A, sem o trecho pausado.
     - **Velocidade.** Um áudio em 1,5× no `MediaPlayer` toca com o tom normal.
     - **Atualização.** O `Updater` com um manifesto de teste baixa, confere a assinatura e troca o `.exe`.
     - **Instalador.** O atalho criado pelo instalador NSIS tem o AppUserModelID, e desinstalar
       apaga as chaves do `uninstall_registry`.

     *Esperado:* tudo como descrito, sem mudar a aparência dos forms que não usam os recursos novos.

243. **A IDE de 02/12** (o agente e as abas). Na IDE:
     - um botão com `visible: false` continua translúcido depois de clicar noutro componente;
       desligando Exibir → "Mostrar componentes escondidos", some até ser selecionado;
     - na lista do projeto, um clique num fonte só seleciona; Enter ou duplo clique abrem;
     - com vários forms abertos, a seta na ponta das abas lista todos e troca de aba; o botão
       direito numa aba fecha as outras, as da direita ou as da esquerda (pergunta antes de
       perder o que não foi salvo);
     - nas Opções → MCP, desligue "Mostrar ao vivo": um agente mexendo noutro form não troca a
       sua aba nem a seleção, e a mudança aparece quando você abre o form dele;
     - ligue "Abrir uma IDE sem janela para cada agente" e comece uma sessão nova do agente: ele
       trabalha sem abrir janela, a IDE dele aparece no `ide_list` como "sem janela" e some do
       Gerenciador de Tarefas quando a sessão termina.
     *Esperado:* tudo como descrito.

244. **O form transparente e os ícones no designer** (04/12). Na IDE:
     - abra um frame com `fill: transparent`: o fundo é um xadrez claro, e os textos escuros se leem;
     - em Ferramentas → Opções da IDE → Geral, troque para Branco e para Preto: o fundo muda, e a
       escolha continua depois de reabrir a IDE;
     - num form com botões de ícone (`fluent:...`), mude uma propriedade e desfaça (Ctrl+Z): os
       ícones continuam.
     *Esperado:* tudo como descrito, e os forms opacos iguais a antes.

245. **Os projetos na Landing** (04/12). Abra a `Landing` e role até o fim: a seção "Feitos com o
     Aylis" tem NoOBS, Myopsee, Lerdo, Reflex, audioroute e a IDE, e "Ver no GitHub" abre o
     repositório de cada um.
     *Esperado:* os seis cartões em três colunas (uma no celular), cada botão no projeto certo.

246. **A tradução aperfeiçoada** (06/12). Num projeto com um `locales/ru.json` (ou pelo MCP,
     `set_translations`):
     - no código, `ui.tr_plural(n, "{0} arquivo", "{0} arquivos")`; em Projeto → Traduções →
       Atualizar textos, o russo mostra quatro linhas para esse texto (`one`, `few`, `many`,
       `other`); traduzidas, o app mostra 1 файл, 3 файла, 5 файлов, 21 файл;
     - no designer, corrija um texto já traduzido: na aba, ele aparece com ⚠ e a dica diz o
       texto de antes; aplicar uma tradução tira a marca;
     - em `locales/en-US.json`, `"@frmPrincipal.btnSalvar.text": "Store"` muda só esse botão;
     - com o idioma em alemão, um `DateEdit` mostra `dd.mm.yyyy` e a semana na segunda, e um
       `MessageDialog` com Sim/Não/Cancelar mostra Ja/Nein/Abbrechen; em hindi, um valor
       grande sai `12,34,567`.
     *Esperado:* tudo como descrito, e os projetos em português, inglês e espanhol iguais a
     antes.

247. **A barra da compilação pelas unidades** (06/12). Na IDE, num projeto em Rust, mude algo
     que recompile o Aylis (ou apague a pasta do projeto no `target`) e Executar.
     *Esperado:* a barra de status diz "Executando… 1 min 10 s · 120 de 300 unidades (40%)", e a
     barra sobe conforme o cargo termina as unidades (as que já estavam prontas não contam). Sem
     unidades a compilar, nenhuma barra; nas outras linguagens, a barra pelo tempo da última vez,
     como antes.

248. **A limpeza com pouco disco** (06/12). Em Ferramentas → Opções da IDE → Rust e Python, o
     campo "Espaço livre mínimo no disco (GB)" (padrão 10). Ponha um valor maior que o livre no
     disco da pasta de compilação (no F:, por exemplo, o livre + 2) e Executar um projeto.
     *Esperado:* nas Mensagens, "limpeza do target por falta de espaço: N unidades, M MB (livres
     agora: X GB)", com o espaço solto saindo do que foi usado há mais tempo (o projeto aberto
     não recompila tudo); de volta ao valor normal, a limpeza volta a ser de hora em hora. Com 0,
     nunca limpa por espaço.

249. **A Landing nos 12 idiomas** (06/12). Publique a Landing (`aylis-tool publish
     examples/Landing/Landing.aylisproj --target web --out <página>`, depois `ide-web` e `demos`)
     e abra com o navegador em inglês (ou outro dos 12).
     *Esperado:* a página abre em inglês; o seletor no topo troca o idioma (a página toda, na
     hora; o árabe espelhado). Na Documentação, o índice, a trilha, "Anterior"/"Próxima" e as
     páginas no idioma escolhido, com as imagens; a busca acha pelo texto traduzido; o seletor da
     documentação troca e o da página principal acompanha. Nas ferramentas do navegador, o
     `assets/docs-i18n/<língua>.json` só é baixado ao abrir a documentação nesse idioma, e o
     português não baixa nada. A publicação diz "assets/docs-i18n: 11 arquivo(s) ao lado da
     página". No celular, o seletor fica só na página principal.

250. **A aba escondida** (06/12). Num form com um `TabControl` de três abas, ponha
     `tab_visible` desligado na do meio e execute.
     *Esperado:* a barra mostra duas abas; Ctrl+Tab e as setas pulam a escondida; escolher a
     escondida pelo `tab_index` mostra a seguinte; desligar o `tab_visible` da aba à vista
     passa a página para a próxima. No designer, a aba escondida continua na barra (para editar o conteúdo dela).

251. **O `LocalStorage` e o idioma guardado da Landing** (06/12). Publique a Landing para a web,
     abra, escolha English no seletor e recarregue a página.
     *Esperado:* a página volta em inglês, e não no idioma do navegador; no console,
     `localStorage` tem `aylis.app:landing.idioma` = `en`. Num app de desktop com um
     `LocalStorage`, o `write` grava `storage.json` em `%LOCALAPPDATA%\<app>`, e o `read`
     devolve o valor depois de fechar e abrir o app.

252. **O link para um título na documentação traduzida** (06/12). Na documentação em English,
     abra o guia "How Aylis works" e clique, no fim, no link para "At run time".
     *Esperado:* abre a página rolada até o título "Data" (o link aponta para `#dados`, o
     título em português).

253. **A lista por cima da vista nativa** (06/12). Na Landing publicada para a web, numa janela
     estreita (o seletor de idioma sobre o lingote 3D), abra a lista de idiomas. Depois, num app
     de Windows com um `WebView` e um `ComboBox` logo acima, abra a lista sobre a página, e
     também um menu de contexto por cima dela.
     *Esperado:* a lista e o menu aparecem inteiros por cima da página; fechados, a página volta
     inteira. Num `WebView` dentro de uma `ScrollBox` rolada no Windows, a página não passa da
     borda da caixa.

254. **O japonês e o chinês quebram a linha como deveriam** (06/12). Na documentação da Landing
     em 日本語 e em 中文, leia uma página longa (um guia) com a janela estreita, e um `Label` com
     `word_wrap` e um texto em japonês sem espaços.
     *Esperado:* as linhas enchem até a margem, sem buracos no fim; nenhuma linha começa com
     `、`, `。`, `」` ou um kana pequeno (`ょ`, `っ`), e nenhuma termina com `「`.

255. **O VideoPlayer abre ao receber o `file`** (06/12). Num form com um `VideoPlayer` com
     `file` e sem `autoplay`, execute; depois, pelo código, troque o `file` e chame
     `seek(5.0)` logo em seguida.
     *Esperado:* o player mostra o primeiro quadro parado, o `on_ready` chega e a `duration` já
     tem valor; depois da troca, aparece o quadro dos 5 s, parado. Um `seek` com o player
     parado mostra o quadro da nova posição.

256. **Os emoji novos coloridos no Windows** (06/12). Num app de Windows (Direct2D) com um `Edit`
     e um `Memo` na fonte "Segoe UI", digite pelo Win+. 🫩 (U+1FAE9, rosto com olheiras) e o
     U+1FAEA (Unicode 17), além de 😳, 🫨 e 🥲, e um `⚠` sem U+FE0F. Repita com o Skia.
     *Esperado:* todos os emoji saem coloridos, nenhum quadradinho; o `⚠` continua na cor do texto.

257. **O menu do topo da Landing numa linha só** (07/12). Na Landing publicada para a web, estreite a
     janela de 1200 até 360 px passando por 700, 650 e 600, e troque o idioma para English e
     Español no caminho.
     *Esperado:* o idioma, a Documentação e o Experimentar (este some abaixo de 600) ficam sempre
     na mesma linha, dentro da faixa do topo; nada fica debaixo do lingote 3D, e o texto do botão
     da documentação não é cortado em nenhum idioma.
258. **O DocViewer seleciona e copia** (07/12). Abra um PDF, uma planilha e um DOCX no `DocViewer`;
     em cada um, arraste para selecionar, use Shift+setas, Ctrl+A, Ctrl+C e o Copiar do menu de
     contexto, e cole num editor.
     *Esperado:* o texto (ou as células, separadas por tabulação) chega igual ao selecionado.
259. **A VirtualList não pula ao medir** (07/12). Numa lista de chat com `measure_items` e linhas de
     alturas diferentes, abra no fim, vá a uma mensagem citada e carregue as anteriores no topo.
     *Esperado:* a linha pedida fica no lugar e a tela não dá pulo quando as medidas chegam; numa
     tela larga, com `max_width` no modelo, as linhas ficam centradas e a barra na borda.
260. **A janela sem barra não trava** (07/12). Num app com `border_style: custom`, clique e solte
     rápido na área de arrastar várias vezes enquanto o app está ocupado, depois arraste e
     redimensione.
     *Esperado:* a janela continua arrastando e redimensionando.
261. **O Markdown com blocos do app** (07/12). Num `Markdown` com `code_renderers` (um bloco
     `mermaid`, por exemplo) e um bloco `csv` com `;`.
     *Esperado:* o bloco do app tem a faixa e o "Código"/"Visualizar"; o csv sai em colunas; com
     `code_renderer_header` desligado, o bloco do app volta a ocupar a área inteira.
262. **A atualização pelo instalador** (07/12). Publique um app com `Updater` e o instalador NSIS
     (depois, com o MSI), suba a versão nova com o `update.json` e atualize pelo app.
     *Esperado:* o instalador roda sem janelas e o app reabre na versão nova; com o MSI, o UAC
     pede o administrador e, recusado, o app segue na versão antiga.
263. **Os buffers dos quadros reaproveitados** (07/12). Rode `AYLIS_SINK_POOL=0` e depois sem a
     variável: `cargo run --release -p aylis-media --example many_videos -- 81 30 5`. Num app seu
     com câmeras ou stream, troque o `Vec` novo por quadro pelo `sink.buffer(w, h)` e o
     `push_frame(Frame::bgra(...))` pelo `sink.push_bgra(...)`. Depois, um vídeo 4K com o
     `decoder: cpu` no `VideoPlayer` e a câmera no `CameraView` (no Windows; Linux, macOS e
     Android em `testes-em-dispositivos.md`).
     *Esperado:* a linha `AYLIS_SINK_POOL` mostra as alocações grandes caindo de ~2.400 para ~40
     por segundo; no app, no vídeo e na câmera, as imagens aparecem iguais (sem quadro velho
     piscando, sem faixa de outra cor) e a memória fica parada.
264. **A limpeza com as pastas `target-*` e a aba Rust rolável** (07/12). Abra Ferramentas → Opções
     da IDE → Rust e Python e role até o fim. Depois, com uma pasta `F:\aylis\target-x` sem uso
     há mais de 7 dias, rode `aylis-tool clean`; e, com o disco abaixo do "Espaço livre mínimo",
     abra a IDE (ou espere 10 minutos com ela aberta) com outra compilação rodando.
     *Esperado:* as abas numa coluna à esquerda, todas à vista (a Pacotes por último); o "Limpar
     agora" aparece ao rolar; o `clean` apaga a `target-x` inteira; com
     o disco cheio, saem primeiro as `target-*` usadas há mais tempo (a usada na última hora
     fica), mesmo com o cargo de outra sessão rodando.

265. **Os outros pedidos da 0.18.1** (07/12). Num form: um `RadioButton` e um `Switch` com
     `auto_size`; um texto com U+00A0 entre duas palavras num `Label` estreito; um `Label` com
     `markup`, `line_height` e `max_lines`; um `Edit` com `insert_text` pelo código; um botão com
     `drop_outline`; um `ScrollBox` com `scroll_bar: always` sem conteúdo para rolar; um
     `MessageDialog` com `danger`; feche o form principal pelo `Close` com `on_close_query`.
     *Esperado:* o rádio e o switch com a altura do texto; as duas palavras não se separam; o rótulo
     respeita o espaçamento e as linhas; o `on_change` dispara uma vez; a barra aparece sem ter o
     que rolar; o `on_close_query` é perguntado antes de fechar.
266. **O `play` depois do fim** (06/12). Num form com um `VideoPlayer` curto, deixe tocar até o fim
     e chame `play`; no fim de novo, `seek(1.0)` e depois `play`.
     *Esperado:* o vídeo toca de novo do começo (no segundo caso, de 1 s), e não termina na hora.
267. **As peças do player de música** (21 e 22/11). Num app com `MediaPlayer`, `Playlist`,
     `MediaInfo`, `AudioSpectrum`, `MediaSession` e uma `VirtualList` de faixas: abra uma pasta pelo
     `OpenDialog` com `kind: folder`, toque, pule com `next`/`previous`, ligue `shuffle` e `repeat`.
     *Esperado:* a troca de faixa sem silêncio; o título e a capa na tela e no quadro de volume do
     Windows (as teclas de mídia controlam o app); o `AudioSpectrum` anda e para com o som; a faixa
     tocando selecionada na lista, que rola sem a linha trocar de item.
268. **Depurar um app Rust pela IDE no Windows** (20 e 22/11). Num projeto Rust, ponha um ponto de
     parada num `on_click` e use Executar → Depurar (F5).
     *Esperado:* o app abre e para na linha com a pilha e as variáveis; o passo leva ~1 s; "Avaliar"
     de um nome que não existe ali diz "não existe neste ponto" sem derrubar o app; Parar encerra o
     app e a compilação seguinte não fica presa.
269. **Os recursos de janela e o form que vira aba** (20/11). `cargo run -p aylis-platform-winit
     --example window_features` e `--example docking`.
     *Esperado:* `request_attention` pisca o botão na barra de tarefas; `keep_awake = display`
     segura a tela (`powercfg /requests`); `bottommost` fica atrás mesmo ativada; `confine_cursor =
     monitor` prende o mouse no monitor da janela; `window_opacity` 50% igual no Direct2D e no Skia.
     No `docking`, a aba puxada para fora vira janela e a janela arrastada pela barra até a faixa
     volta como aba; um form em tela cheia fechado com `remember_placement` reabre em tela cheia no
     mesmo monitor.
270. **O iPhone pelo GitHub nas Opções do projeto** (18/11). Num projeto num repositório do GitHub,
     Projeto → Opções do projeto → iPhone (GitHub): "Criar o workflow" sem assinatura e "Abrir no
     GitHub"; rode o workflow lá.
     *Esperado:* o repositório lido do `.git/config`; o `.github/workflows/ios-<app>.yml` gravado; o
     `.ipa` nos Artifacts; com assinatura, "Copiar de um .p12…" e "Copiar de um .mobileprovision…"
     copiam o base64 (o perfil de outro bundle id é recusado).
271. **Soltar numa janela do app que está por cima** (17/11). Num app com uma janela pequena por
     cima de uma grande, arraste um item da grande até a de cima.
     *Esperado:* a de cima acende ao passar e recebe o soltar; a de baixo não recebe o movimento.
272. **Fechar uma janela sem piscar** (17/11). No NoOBS, tire do `close()` do editor de print o
     contorno de esconder e fechar 50 ms depois, e feche o editor várias vezes.
     *Esperado:* nenhum quadro preto ou branco ao fechar, também com o form em vários monitores.
273. **O item pai clicável e o conteúdo no item de menu** (17/11). Num `PopupMenu`, um item com
     submenu e `on_click`, e outro com `content` apontando para um Layout invisível com dois botões.
     *Esperado:* clicar no item pai dispara o `on_click` e o submenu fica aberto; o Layout aparece
     no item (a linha cresce até a altura dele), clicar num botão não fecha o menu e, fechado o
     menu, o Layout volta ao lugar, invisível.
274. **O publicar em Free Pascal com dois executáveis** (17/11). Pela IDE, publique um projeto em
     Pascal para Windows.
     *Esperado:* na pasta, `<App>.exe` e `backend\app.exe`, sem `aylis-host.exe`, forms,
     `.aylisproj`, `.cmd` nem `.o`/`.ppu`; o app abre, responde, e fechar a janela encerra o
     backend.
275. **A versão beta ao publicar** (17/11). No NoOBS, ponha a versão `1.2.0-beta.1` nas Opções do
     projeto e publique para Windows com `.msi`; depois publique a `1.2.0`.
     *Esperado:* a tela aceita a versão; o arquivo leva `1.2.0-beta.1` e os detalhes do `.exe`
     mostram `1.2.0`; a final instala por cima da beta.
276. **O Abrir fonte pelo nome do form** (17/11). Na IDE com o NoOBS, Ctrl+F12 e digite
     `fraGeneral`.
     *Esperado:* aparece `settings/general.rs — fraGeneral`; ↑/↓ e PageUp/PageDown andam sem sair do
     filtro, e Enter abre.
277. **A roda no DataGrid dentro de uma ScrollBox** (16/11). Num `ScrollBox` alto com um `DataGrid`
     no meio, role a roda sobre a grade.
     *Esperado:* a grade rola até a última linha e depois a página continua; Shift+roda rola as
     colunas e, na última, segue para fora; `horizontal_wheel = always` rola as colunas com a roda
     comum; `captures_wheel` prende a roda na grade.
278. **As propriedades do `WindowSettings`** (16/11). Num form com um `WindowSettings`, troque com o
     app aberto: `capture_excluded`, `click_through`, `backdrop` Mica e Acrylic,
     `title_color`/`border_color`, `no_activate` e `alt_tab` desligado.
     *Esperado:* cada uma vale na hora (a janela some do print do Windows; o clique passa para trás;
     clicar não tira o foco do Bloco de Notas; some do Alt+Tab); com `scope = app` num DataModule,
     vale para os forms sem um próprio.
279. **O maximizar das janelas com a barra do Windows** (16/11). Num app com um form de barra
     própria (`border_style = custom`) e outro com a barra do Windows, clique no maximizar do
     segundo.
     *Esperado:* ele maximiza e restaura; o de barra própria continua igual.
280. **O cursor sobre o print em tela cheia** (15/11). No NoOBS, ponha `"present": "composed"` no
     form do print e abra o print na placa AMD com o MPO ligado.
     *Esperado:* o cursor anda sem congelar; trocar o `present` com a janela aberta vale sem
     reabrir.
281. **O ícone da janela sem achatar** (15/11). Num app com um ícone PNG de 1024 × 768 com margem
     transparente, olhe a barra de título, a barra de tarefas e a bandeja.
     *Esperado:* o ícone quadrado, nítido e do tamanho certo, como no `.ico` publicado.
282. **O PDF do relatório com as fontes** (15/11). Num relatório com a fonte do projeto, acentos, €,
     chinês e árabe, exporte o PDF e abra no Edge e no Acrobat.
     *Esperado:* o texto na fonte do relatório, nada em quadradinhos, o justificado e as reticências
     como na visualização; o texto selecionável e copiável.
283. **A pinça presa no controle (`captures_gesture`)** (15/11). No RTSPlayer, no celular ou no
     emulador, ponha `captures_gesture` no `pnlRegua` e faça a pinça na linha do tempo.
     *Esperado:* só a régua amplia; o `pnlPalco` não recebe a pinça nem o deslizar.
284. **"Abrir como administrador" no instalador** (14/11). Num projeto com o instalador `nsis`
     (depois `inno`), em Projeto → Opções do projeto → Windows, ponha "Abrir como administrador" em
     `on` e publique com `--installer`; instale, desmarque a caixa e instale de novo por cima.
     *Esperado:* o instalador mostra a caixa sem pedir administrador e grava
     `HKCU\Software\<app>\RunAsAdmin` (1 ou 0); na atualização, a caixa vem como ficou; com o campo
     vazio, a caixa não aparece.
285. **A pintura por parte do componente do app** (13/11). Num teste de um projeto em Rust, monte um
     componente próprio com `aylis::headless::Headless` e chame `check_partial_paint` mudando um
     dado de fora sem `ctx.repaint()`.
     *Esperado:* o relatório aponta o desenho que mudou sem aviso; com o `ctx.repaint()`, passa. O
     guia `docs/criar-componente.md` explica o que avisa sozinho e o que não.
286. **A explicação das propriedades** (11/11). Pelo Claude, `component_docs` com `class` Panel e
     `property` radius; na Landing, a página do Panel e a do `Image`.
     *Esperado:* a resposta traz só a linha do `radius` (o negativo curva o canto para fora) e a
     seção escrita à mão; as páginas têm a coluna "O que faz" preenchida.
287. **Abas que saem e entram em janelas** (06/11). `examples/Abas` e, na IDE, as abas do designer e
     do código: arraste uma aba dentro da faixa, feche outras pelo ×, puxe uma aba para fora e solte
     longe, depois de volta noutra janela.
     *Esperado:* a aba segue o mouse e as vizinhas deslizam; fechando, a largura fica até o mouse
     sair; o "+" acompanha a última; solta fora vira janela com o conteúdo, e solta noutra faixa
     entra no lugar marcado (a janela vazia fecha).
288. **O recuo do Object Inspector e o menu Telas** (06 e 09/11). Na IDE, selecione um componente e
     olhe a aba Propriedades; depois abra o seletor de vistas do designer.
     *Esperado:* o nome de cada grupo na borda, alinhado com a busca, e as propriedades 16 px à
     frente; o menu "Telas…" com PC, Tablet e Smartphone › Android / iOS, o "Editar vistas…" e o
     aparelho em uso no combo.
289. **As vistas por largura no designer** (06/11). Num form com um `GridLayout` de 3 colunas e um
     `Panel`, escolha Celular no seletor e mude o `font_size` de um Label, o `padding` do form e o
     `column_span` de um filho da grade para 2; arraste um botão para dentro do Panel. Em "Editar
     vistas…", crie uma vista "Paisagem" (orientação paisagem, `font_scale` 1,2).
     *Esperado:* no base, nada disso aparece; na vista, tudo volta e o filho ocupa duas colunas;
     "Voltar ao base" devolve o botão; Ctrl+Z desfaz o editor de vistas; no app, a vista certa vale
     ao redimensionar a janela.
290. **O assistente de novo projeto** (03/11). Arquivo → Novo projeto: percorra os 5 passos (só
     Windows e Android nas plataformas; ícone e a permissão de câmera no quarto), voltando um passo
     no meio.
     *Esperado:* Avançar só habilita com o passo válido (id inválido recusado); o projeto tem
     `platforms` com os dois, o ícone em `assets/images` e um `Permissions` no form principal; com o
     compilador faltando, o passo 1 oferece "Instalar…".
291. **O backend ocupado e o `BusyWatcher`** (02/11). No `examples/ProcessamentoAssincrono`
     (Pascal), faça o fechamento rodar no próprio handler (sem thread) e clique em Fechar; depois,
     com um `BusyWatcher` (`action: form`, um `busy_form`).
     *Esperado:* o clique seguinte é recusado e as teclas esperam; em 1 s, o cursor de espera; em
     uns 3 s, "Aguardando o programa…"; o segundo X pergunta se encerra o programa. Com o
     `BusyWatcher`, o form de espera aparece por cima no lugar do aviso e some no fim.
292. **A entrada de texto** (02/11). Num Edit, abra o editor "Entrada de texto" (categoria Teclado):
     `char_map` `,` → `.`, `char_case` `upper` e `allowed_chars` só dígitos, ponto e letras.
     *Esperado:* digitar "a,b" dá "A.B"; colar faz o mesmo; gravar o `text` pelo código também sai
     em maiúsculas; num Panel com o `char_map`, os Edits de dentro herdam.
293. **Rolar um Memo comprido sem resto na tela** (05/11). Um Memo com 2.000 linhas: role pela roda
     e arrastando a barra no Direct2D, no Skia CPU, no Skia GPU e publicado para a web.
     *Esperado:* nenhuma linha duplicada, cortada ou de resto; ao parar, igual a um quadro inteiro
     (minimizar e restaurar não muda nada).
294. **O `Joystick` na tela** (01/11). Num form, um `Joystick` com `spring` ligado e um `Label` com
     `x` e `y` no evento de mudança; arraste a alavanca até a borda e solte.
     *Esperado:* os valores vão de -1 a 1, ficam em 0 dentro da `dead_zone` e, com `spring`, a
     alavanca volta ao meio.
295. **Os exemplos do clone noutra máquina** (29/11). Na VM Windows 11 limpa, instale a IDE pelo
     instalador novo, clone o repositório e abra `examples/Calculadora`; gere o código e compile.
     *Esperado:* o `Cargo.toml` aponta para o clone (`../../..`), não para a `.aylis/sdk`; compila
     contra o clone e o `git status` não mostra o `Cargo.toml` mudado; um projeto fora do clone
     continua usando a junção.
296. **Só a janela que anima repinta, e o mouse no fundo não pede quadro** (07/12). Num app com
     duas janelas, uma com uma animação contínua, ligue o Profiler. *Esperado:* a outra janela não
     pinta a cada quadro. No TestePintura, mova o mouse no fundo de um form por 15 s. *Esperado:*
     quase nenhum quadro (antes, ~900); o quadro sem área marcada sai vazio
     (`FrameDamage::is_empty`, `Ui::frame_skipped`). Rode o TestePintura com
     `$env:AYLIS_WAKE_TRACE="1"` e mova o mouse no fundo. *Esperado:* as linhas por segundo não
     mostram quadro pintado pelo mouse; se mostrarem, o motivo da linha volta como pendente.
297. **A rolagem por cópia com escala quebrada** (07/12). `cargo run --release -p aylis-controls
     --example scroll_copy 60 1,1.5,2.625`. *Esperado:* com 2,625 a rolagem cai em pixels inteiros
     do aparelho (`Ui::snap_scroll`) e copia, em vez de repintar a caixa (as linhas
     `AYLIS_SCROLL_COPY`; "sem cópia" é o antes). Medido: a área pintada cai de ~96% para ~5%
     em todas as escalas (`medicoes/pendentes_07_12.json`).
298. **Os métodos do `Memo` e do `CodeEditor` pelo nome** (07/12). Pelo `invoke` (ou num cliente de
     outra linguagem): `undo`, `redo`, `can_undo`, `can_redo`, `clear_undo`, `select_all`,
     `select`, `add_line`, `line_count`, `line_text`, `find`, `replace_all`. *Esperado:* fazem o
     mesmo que a API Rust.
299. **A gota do cursor no toque** (07/12). Num celular (ou com o toque do Windows), toque num
     `Edit`/`Memo` com foco. *Esperado:* uma gota sob o cursor; arrastar move o cursor sem
     selecionar; some em 4 s.
300. **A linha enorme e a busca no `Memo`** (07/12). `cargo run --release -p aylis-dbcontrols
     --example pathological_text -- linha 50` e `cargo run --release -p aylis-controls --example
     memo_search`. *Esperado:* o primeiro quadro da linha de 50 MB não mede a linha inteira (com
     `AYLIS_MEMO_MEASURE_ALL=1`, o antes); o localizar, o corretor e o autocompletar leem só os
     pedaços da *piece table*. Medido: o primeiro quadro de 13,1 s para 1,0 s e o Enter de 12,6 s
     para 0,4 s (`medicoes/texto_patologico.json`). O `memo_search` (5 MB) contra a 0.18.1,
     medido em 08/12: carregar com o corretor de 21,9 s para 0,22 s, a tecla no meio de 27,9 s
     para 0,34 ms, o "localizar o próximo" de 50 ms para 0,42 ms, todas as ocorrências de 51 ms
     para 35 ms; a expressão regular fica igual (~134 ms) (`medicoes/memo_search.json`).
301. **O `NodeGraph` pelo registro** (07/12). Num form com um `NodeGraph`, edite `nodes`, `cables` e
     `zones` (Nós, Cabos, Áreas) no Object Inspector, salve e reabra. *Esperado:* o grafo volta
     igual; os métodos do `invoke` (acrescentar nó, cabo, área...) valem nos clientes.
302. **Os eventos com registro** (07/12). Um `Chart` com `on_click`: *Esperado:* o handler recebe
     um `ChartClick` (série, índice, nome da série, rótulo, valor; fora de um ponto, -1). O Paint
     de exemplo: o rodapé mostra o pixel e o tamanho (`PaintCursor`), e o conta-gotas com o botão
     esquerdo e o direito (`ColorPick`) troca a cor 1 e a cor 2; soltar a alça da borda fora do
     controle apaga a posição do rodapé.
303. **Os gráficos empilhados com milhões de pontos** (07/12). `cargo test -p
     aylis-controls-charts --release --test huge_series -- --ignored --nocapture --exact
     stacked_and_mixed_cost`. *Esperado:* o empilhado e o misto com dispersão reduzem por pixel,
     como a linha com datas (`medicoes/grafico_milhoes.json`). Contra a 0.18.1 (08/12), com 1
     milhão de pontos por série, o quadro: a área empilhada de 13,6 s para 38 ms, as barras
     empilhadas de 2,7 s para 7,8 ms (3 milhões de operações para 14 mil) e o misto com dispersão
     de 4,7 s para 5,9 ms.
304. **O menu de texto do `RichEditor` e o foco no menu** (07/12). Clique direito num
     `RichEditor`. *Esperado:* Recortar, Copiar, Colar, Selecionar tudo (`text_menu` desliga).
     Num `PopupMenu` com um item que tem um botão no `content`: *Esperado:* as setas andam e o Esc
     fecha o menu, mesmo com o foco no botão.
305. **O `WakeAppAction` toca no desktop** (07/12). Dispare um `WakeAppAction` com `ringtone` no
     Windows. *Esperado:* o som repete até a resposta (ou o prazo) e para no `stop`.
306. **A IDE (07/12):**
     - Opções do projeto → Geral → Mistura: Direct2D ou Direct3D 11, gravado como
       `blend_compositor`.
     - Ligue o MCP pelo menu (sem a ponte) e peça a um agente que edite um fonte. *Esperado:* o
       fonte fica travado; substituir na pesquisa do projeto num fonte travado avisa.
     - Um "Procurar…" de pasta abre o `OpenDialog` do Aylis em modo pasta.
     - Um projeto com `"theme": "dark"`. *Esperado:* o form sai escuro no designer.
     - Num projeto C#, edite enquanto o csharp-ls carrega. *Esperado:* os diagnósticos aparecem
       quando ele termina, sem esperar a próxima edição.
     - Um form com `orientation` deitada. *Esperado:* o aparelho do designer vem deitado.
     - Opções → Pacotes: a caixa "Baixar do site oficial do fabricante…" (`package_official`);
       `aylis-tool packages sources` mostra a mesma escolha.
307. **O Linux (07/12), numa VM:**
     - Com `single_instance`, abra o app duas vezes no Wayland. *Esperado:* a primeira vem para a
       frente.
     - `keep_awake`. *Esperado:* `gnome-session-inhibit --list` mostra o pedido.
     - `window_opacity` 0,5 e `full_screen_mode = exclusive` com 1280 × 720.
     - No X11 (Mint), arraste um form `dockable` pela barra até uma faixa com `accept_forms`.
     - O compartilhar do `AppLink`. *Esperado:* a janela do portal.
308. **A vista nativa sob os popups no Linux e no Android, e a orientação no navegador** (07/12).
     Abra um combo por cima de um `WebView`. *Esperado:* a lista aparece por cima da página. No
     Android, a `MediaSession` mostra os botões na notificação. No navegador do celular, com
     tela cheia, a orientação deitada trava.
309. **As ferramentas (07/12):**
     - `aylis-tool test-all` duas vezes. *Esperado:* a segunda compila em segundos e só os
       `always` rodam (`AYLIS_KEEP_PACKAGE_ENV=1` é o antes).
     - Um projeto em Go ou Python → Executar com "Linux (WSL)". *Esperado:* abre pelo WSLg, e o
       `.aylis/build` do Windows fica intacto (o do Linux vai para `.aylis/build-wsl`).
     - Publicar um projeto em Python com instalador (msi, NSIS e Inno). *Esperado:* instala com o
       `backend/` e desinstala tudo.
     - Com o WebView2 fixo, instalar. *Esperado:* a pasta `WebView2` tem leitura para "ALL
       APPLICATION PACKAGES" e "ALL RESTRICTED APPLICATION PACKAGES".
     - Verificar ambiente → Windows ARM64; `aylis-tool publish app.aylisproj --target
       windows-arm64 --installer`. *Esperado:* o `.exe` de ARM64 e o instalador; o Executar numa
       máquina x64 recusa explicando.
310. **A pintura no navegador e o texto no Skia** (07/12). Um painel com `rotation` e `scale` no
     navegador. *Esperado:* igual ao Skia e ao Direct2D, com a sombra girando junto. A pintura por
     parte no navegador sai igual à inteira. `cargo test --release -p aylis-controls --test
     text_grid -- --ignored --nocapture`: a grade de 1000 textos custa por célula menos de 2 vezes
     a de 256 (`AYLIS_TEXT_WIDTH_CACHE=0` é o antes). Medido no Skia: 1000 células de 329,6 ms
     para 20,5 ms por quadro.
311. **O estudo de CI: tempo do backend, cobertura e gravações** (07/12). Num projeto em Python, com
     o Profiler ligado, clique num botão. *Esperado:* o handler aparece com o tempo do backend.
     Executar → Executar com cobertura, use o app e feche pela janela. *Esperado:* linhas verdes e
     vermelhas na margem e o resumo na saída; "Limpar as marcas de execução no editor" tira tudo.
     Numa gravação, clique num evento. *Esperado:* "Abrir … no código" leva ao handler, e o editor
     mostra "N×" (e o tempo, vindo do Profiler) ao lado do handler.
312. **A linha enorme e o localizar do `Memo`** (08/12). Um `Memo` sem foco com um JSON de 50 MB
     numa linha só. *Esperado:* abre na hora, com "…" no fim. Shift+End seleciona a linha toda sem
     travar; com o corretor ligado, o que está à vista sublinha logo e o resto aos poucos (`cargo
     run --release -p aylis-controls --example large_text linha 20`). Localize "ſ" ou "K" (Kelvin)
     sem diferenciar maiúsculas, com e sem "expressão regular". *Esperado:* as mesmas ocorrências.
     Em "aaaa", cursor na posição 1, F3 com "aa". *Esperado:* vai para 2..4, a segunda marcada.
     Medido (linha de 20 MB, contra a 0.19.0): o primeiro quadro sem foco de 4,7 s para 78 ms; o
     corretor, de mais de 10 min (interrompido) para 69 ms na primeira leitura e o resto em 2,5 s,
     aos poucos (`medicoes/achados_08_12.json`).
313. **O toque com `auto_select`** (08/12). Toque num `Edit` sem foco (toque simulado ou celular).
     *Esperado:* tudo selecionado, com as duas alças e sem o menu; o segundo toque põe o cursor e a
     gota.
314. **Os quadros de cada janela e o texto em cache** (08/12). Com dois forms abertos, dê um
     peteleco numa lista de um deles com `$env:AYLIS_WAKE_TRACE="1"`. *Esperado:* só a janela que
     rola recebe quadros. `cargo test --release -p aylis-controls --test text_grid -- --ignored
     --nocapture`. *Esperado:* a grade de 10 mil textos custa por célula menos de 2 vezes a de 256
     (`AYLIS_WRAP_CACHE=single` é o antes). `cargo run --release -p aylis-controls --example
     scroll_copy 60 1,1.5,2.625`. *Esperado:* no Skia, a cópia mais rápida que repintar nas três
     escalas (`AYLIS_SCROLL_COPY=image` é o antes). Medido no Skia, com cópia: de 0,41/1,34/4,00 ms
     para 0,14/0,55/1,26 ms por quadro (sem cópia: 0,62/0,79/2,25). O `WrapCache` não muda a grade
     (0,013 ms por célula antes e depois, com 10 mil textos).
315. **O gráfico misto com a linha em laço** (08/12). Um `Chart` misto com uma série de linha de 1
     milhão de pontos em laço (uma curva de Lissajous) e uma de dispersão. *Esperado:* a curva igual
     à de antes, sem riscos ligando voltas diferentes, e o zoom e a dica fluidos
     (`AYLIS_CHART_LOOP_POINTS=1` é o antes; o caso `misto_laco` do `huge_series`). Medido com 1
     milhão de pontos: o quadro de 372,7 ms para 6,2 ms.
316. **O `WakeAppAction` no desktop** (08/12). Execute com o form aberto e clique num botão da
     notificação. *Esperado:* o toque para na hora, chega o `on_button` e não vem o `on_timeout`.
     Sem saída de som (desative o dispositivo). *Esperado:* o `on_error` com "Não há saída de som: a
     ação segue sem tocar", e a notificação aparece.
317. **O MCP e as marcas da cobertura** (08/12). Ligue o MCP nas Opções, reabra a IDE e abra um
     fonte. *Esperado:* abre editável; depois de um agente chamar uma ferramenta, o próximo fonte
     abre travado, e uns 5 minutos sem pedidos depois, livre de novo. "Executar com cobertura" e
     insira linhas acima das marcadas. *Esperado:* as marcas descem junto; digitar numa linha
     marcada tira a marca dela. No Profiler, "Abrir rastro…" com um `.aylisprof`. *Esperado:* as
     notas "N× · x ms" aparecem ao lado dos handlers.
318. **As ferramentas** (08/12). `aylis-tool test-all -p aylis-web`. *Esperado:* nenhuma janela, e o
     alvo `aylis-web/browser:web_canvas` sai `ok` pelo Edge ou o Chrome instalado (sem
     `msedgedriver`). `aylis-tool translations --unused`. *Esperado:* uma lista curta para revisar.
     `aylis-tool clean`. *Esperado:* uma linha com o tamanho da `aylis-coverage`. `aylis-tool
     translations` acusa também as mensagens do núcleo que faltam.
319. **O `Layout` sem `fill`** (08/12). Na IDE, ponha um `Layout` num form. *Esperado:* o Inspetor
     não mostra o `fill` (o `border_color` e as fontes continuam, para os filhos); para fundo, o
     `Panel`. Abra o exemplo MarcaDagua e a Landing. *Esperado:* a célula da grade de vídeos e o
     rodapé da Landing com o fundo escuro (eram `Layout` com um `fill` que não pintava; agora são
     `Panel` sem borda nem cantos).
320. **O Shift de um form em vários monitores** (08/12). Um form com `span_monitors` em dois
     monitores ou mais, com um `on_key_up` que anota o Shift. Segure o Shift e clique no pedaço de
     outro monitor. *Esperado:* nenhum `on_key_up` do Shift, e o clique chega com
     `modifiers.shift = true` (antes: a soltura sintética do pedaço que perdia o foco passava, e o
     clique chegava sem o Shift). Com o Shift ainda apertado, troque para outro app (Alt+Tab).
     *Esperado:* o `on_key_up` do Shift chega, como num form comum.
321. **O painel de emoji junto do campo** (09/12, Windows). Clique num `Edit` ou num `Memo` e
     aperte Win + . *Esperado:* o painel "Emoji e mais" abre junto do cursor de texto, não no canto
     da tela (um caret do sistema invisível acompanha o cursor do campo: `win32::system_caret`). A
     Lupa do Windows também segue o cursor.
322. **O submenu com um item só de `content`** (09/12). Um `PopupMenu` com um item que tem submenu,
     e no submenu um item sem texto com um `content` de 220 px. Passe o mouse no item pai, saia dos
     dois painéis e volte, algumas vezes. *Esperado:* o submenu fica com a mesma largura (antes,
     crescia 26 px a cada volta; o teste `a_submenu_with_a_content_only_item_keeps_its_width`).
323. **O zoom num form com a barra própria** (09/12, Windows). Um form com `border_style: custom` e
     o botão de maximizar; Ctrl+= duas vezes. *Esperado:* o clique e o realce do maximizar caem no
     botão. Com Ctrl+= e Ctrl+− numa lista com imagens. *Esperado:* nenhum pedaço do quadro na
     escala antiga (o form é pintado inteiro quando o zoom muda).
324. **A `VirtualList` com outra largura e um modelo novo** (09/12). Uma lista com linhas medidas e o
     modelo com `max_width` menor que ela; maximize e volte a janela. *Esperado:* as linhas não se
     sobrepõem. Depois de a lista mostrar as linhas, acrescente outro modelo (um filho dela com
     nome) e um `set_kind` que devolve esse nome. *Esperado:* as linhas daquele tipo são cópias do
     modelo novo (os testes `a_new_width_within_the_template_max_width_keeps_the_rows_apart` e
     `a_template_added_after_the_first_rows_becomes_a_template`, que falham sem a correção).
325. **O `DocViewer` em provedores e a planilha com formatação** (09/12; o pedido 122).
     `cargo run -p aylis-platform-winit --example documents --features cpu`, e com um XLSX seu
     formatado (`-- planilha.xlsx`). *Esperado:* PDF, planilha e DOCX como antes; na planilha, a
     fonte (negrito, itálico, sublinhado, tachado, cor, tamanho), o fundo, as bordas, o
     alinhamento, as mescladas e a largura das colunas do arquivo, e a célula sem cor própria com
     as cores do tema (troque para o tema escuro). Selecione um trecho com mescladas, Ctrl+C e cole
     no Excel ou no LibreOffice Calc e no Word. *Esperado:* a tabela colada com o formato e as
     mescladas; no Bloco de Notas, o texto com tabulações. Na IDE, a categoria Providers da paleta
     com `HayroPdf`, `CalamineSheets` e `OfficeText`, e o `DocViewer` com `paged_provider`,
     `sheet_provider` e `text_provider` (sem nada ligado, os padrões leem). Mudou: a planilha
     começa na posição do arquivo (uma aba cujos dados começam em C5 mostra as linhas e colunas
     vazias antes, como o Excel; antes, o dado ia para A1). Medição
     (`cargo run --release -p aylis-providers --example sheets_bench`, `medicoes/docview_planilha.json`):
     200 mil linhas lidas em 800 ms (antes 807) e abertas e pintadas em 804 ms (antes 813), agora
     com estilos, mescladas e larguras.
326. **O `WakeAppAction` sozinho toca no desktop** (09/12). Um projeto com só um `WakeAppAction`
     (`ringtone: alarm`) no form, publicado para Windows e disparado. *Esperado:* o toque repete até
     a resposta, como num form que também tem um `Sound`. Antes, o app publicado não ligava o
     `aylis-media` (a classe não pedia a feature) e, mesmo ligado, o registro por classe não instalava
     o toque: a notificação aparecia muda (teste `the_wake_app_action_alone_brings_the_ringtone`).
327. **A pesquisa e o texto livre no `ComboBox`, e o `AutoComplete` dentro dele** (09/12). Conferir
     também contra o exemplo que o autor mandou (o comportamento fino da lista ainda pode mudar).
     Na IDE, um `ComboBox` com 31 opções no formato "código-APELIDO — NOME": o Inspetor mostra
     `search` (`auto`, `always`, `never`), `search_threshold` (10), `search_placeholder` e
     `free_text`, com rótulos traduzidos. Execute. *Esperado:* com o foco, uma letra ou número
     abre a lista já pesquisando, com a linha da pesquisa em cima (lupa, o digitado, o cursor;
     vazia, "Digite para pesquisar" no idioma do app). A pesquisa casa palavras em qualquer
     ordem, sem acento nem maiúscula, as que começam com o digitado primeiro; o trecho em negrito;
     a altura da lista não muda enquanto filtra; sem nada, "Nada encontrado". O foco fica no
     combo. Fechada: Espaço, Enter, F4 e Alt+↓ abrem; ↑↓ trocam a opção. Aberta: ↑↓ andam,
     PgUp/PgDn andam uma página, Backspace apaga a última letra, Espaço separa palavras, Enter
     escolhe a marcada e fecha, Esc fecha sem escolher, Tab fecha e sai. Ao abrir, a escolhida
     fica marcada (ou a primeira); ao filtrar, a primeira que casa. Mouse: passar marca, clicar
     escolhe, a roda rola, clicar fora fecha. Com `groups` e `disabled_items`: a cabeça do grupo
     só aparece se ele tem opção que casa, a desligada aparece fraca e não se escolhe, e o
     `item_index` é sempre o da lista inteira (o `on_change` só se mudou). Com até 10 opções
     (`auto`) ou `never`, o combo é como era. **`search: auto` é o padrão**: muda a aparência dos
     forms existentes com mais de 10 opções (a troca é uma linha, `combo::DEFAULT_SEARCH`).
     `free_text`: o combo vira um campo de texto (cursor, seleção, Ctrl+V, Ctrl+Z, IME) com as
     sugestões pela mesma regra, nenhuma marcada; Enter ou sair aceita o digitado (`value` é o
     texto, `item_index` -1; o nome de uma opção, mesmo sem acento, vira a opção). E o gancho
     `Application::open_with`/`bundled_with(embedded, |ui| ...)`: registra classes e serviços do
     app antes dos forms "criar no início". Testes: `cargo test -p aylis-controls-base --lib
     combo`, `cargo test -p aylis --test combo_search --test application_hook` (31 e 3 opções, a
     pintura por parte abrindo, filtrando e rolando). A galeria (`--example gallery`) troca o
     cartão do `AutoComplete` por "ComboBox (digitar)", com `free_text`.
     Notas da próxima versão: **Muda o form: o `AutoComplete` saiu; troque por `ComboBox` com
     `free_text` (ou com a pesquisa, `search`, no lugar do `strict`). Os `ComboBox` com mais de 10
     opções ganham a pesquisa na lista (`search: never` volta ao de antes).** Nenhum form do
     repositório usava o `AutoComplete` (só a documentação, refeita).
328. **A subpasta do form no código de TypeScript, C#, Java, C++ e Pascal** (09/12; a L-19). Na
     IDE, um projeto em cada uma dessas linguagens com um form novo criado na pasta `painel`
     (`forms/painel/inicio.json`, `frmInicio`), com um handler, e Gerar código. *Esperado:* o
     fonte em `typescript/src/forms/painel/inicio.ts`, `csharp/src/Forms/Painel/FrmInicio.cs`
     (`namespace App.Forms.Painel`), `java/src/forms/painel/FrmInicio.java` (`package
     forms.painel`), `cpp/src/forms/painel/inicio.cpp` e `pascal/src/forms/painel/painel_inicio.pas`
     (a unit `painel_inicio`); F12 no handler abre esse arquivo; F9 compila e roda. O Go fica
     em `go/src/forms/painel_inicio.go`, como antes (no Go cada pasta é um pacote; a limitação
     está no guia "Funcionamento", em "Forms em subpastas"). Mova o form para `vendas` ("Salvar
     como…" ou o `move_form` do MCP). *Esperado:* o fonte vai junto, com os `import`/`#include`,
     o namespace, o pacote e o nome da unit refeitos, o código escrito fica, e compila. Um projeto
     de antes com form em subpasta (o fonte direto em `src/forms` com o nome único, como
     `painel_inicio.ts`): ao abrir e gerar, o fonte vai uma vez para a subpasta, com o código. No
     Python, o form de subpasta passa a importar o acesso tipado do pacote de cima (`from
     ..components`; antes, o `from .components` não achava o módulo). Testes: `cargo test -p
     aylis-project --test project subfolder`, `cargo test -p aylis-project --lib hostlang` e
     `cargo test -p aylis-host --test language_projects subfolder` (compila e roda as 5, com dois
     forms `principal` em pastas diferentes). Sobe o `GENERATOR_VERSION` (40): os projetos
     regeneram ao abrir.

329. **O `aylis-tray-icon` na 0.28.0** (09/12). A cópia em `third_party/tray_icon` subiu da 0.25.1
     para a 0.28.0 do `tray-icon`, com as duas mudanças nossas reaplicadas (a dica com o GUID e o
     `with_uid`); o `muda` foi junto da 0.20 para a 0.22 (só a bandeja o usa). Rode `cargo run -p
     aylis-platform-winit --example tray --features cpu,tray`. *Esperado:* o ícone com o indicador
     "3" perto do relógio, a dica "aylis — 3 mensagens" ao passar o mouse, e o clique direito abre o
     menu escuro (Abrir, Não perturbe, Sair); "Sair" fecha. Num app com `guid` no `TrayIcon`, mudar
     o `hint` com o app aberto muda a dica (conferido aqui: a 0.28.0 original ainda devolve erro do
     `Shell_NotifyIconW` nesse caso, a cópia não; e um ícone com `with_uid(1)` registra e acha o
     retângulo pelo uID 1). Testes: `cargo test -p aylis-controls --test tray`; `aylis-tool audit`
     limpo. `third_party/tray_icon/UPSTREAM.md` tem o patch contra a 0.28.0, sem PR (decisão de
     09/12). O macOS da cópia não foi compilado aqui (falta o `cc` de Mac).
330. **O amostrador do profiler no Windows ARM64** (09/12).
     `aylis_platform_winit::sampler` lê os registradores pelo módulo `regs` de cada arquitetura: no
     ARM64, `Pc`/`Sp` com `CONTEXT_CONTROL_ARM64 | CONTEXT_INTEGER_ARM64`, os mesmos
     `RtlLookupFunctionEntry`/`RtlVirtualUnwind`, e a função folha sem tabela de unwind volta pelo
     `Lr` (uma vez só; sem tabela de novo mais acima, a amostra para). O `aylis` (`dev.rs`, o
     comando `profile`) e os testes ligam o amostrador também no ARM64. *Esperado:* no x64, nada
     muda (`cargo test -p aylis-platform-winit --test sampler` passa: a função ocupada e quem a
     chamou aparecem). O código do ARM64 compila e passa no clippy para `aarch64-pc-windows-msvc`
     (conferido num crate só com o `sampler.rs` e o mesmo `windows` 0.62.2: o crate inteiro para
     ARM64 pede o C++ de ARM64 do Visual Studio por causa do `ring`, que esta máquina não tem).
     Rodar num Windows ARM está em [testes-em-dispositivos.md](testes-em-dispositivos.md).
331. **O pacote `webview2-fixed`** (09/12). O runtime de versão fixa do WebView2 158.0.4370.61 (x64)
     está no `resources/packages.lock.json` (o `.cab` de 438.710.732 bytes da Microsoft, SHA-256
     `46f5d06f…0514567`, `strip: 1`: dentro do `.cab` tudo fica sob a pasta
     `Microsoft.WebView2.FixedVersionRuntime.158.0.4370.61.x64`). Com o `aylis-tool` recompilado,
     num projeto com um `WebView` e Projeto → Windows → WebView2 "de versão fixa"
     (`publish.windows.webview2: fixed`), publique para Windows. *Esperado:* na primeira vez, o
     pacote baixa (~420 MB) e instala em `%USERPROFILE%\.aylis\tools\webview2-fixed`; a pasta
     publicada tem `WebView2\msedgewebview2.exe` (versão 158.0.4370.61) e, ao abrir o app, os
     processos `msedgewebview2.exe` filhos dele vêm dessa pasta (no Gerenciador de Tarefas, a coluna
     "Linha de comando" ou o caminho). Conferido aqui assim, com um app de teste: sete processos,
     todos da pasta publicada. Só o x64: o Windows ARM64 continua recusando o de versão fixa (fica
     para quando pedirem). O guia "Publicar para Windows" diz a versão nova.
332. **O `WebView` recortado pelos popups e pelos pais no macOS e no iOS** (09/12). Como no Windows,
     na web, no Linux e no Android, o recorte sai do `NativeViewSlot::visible_parts`
     (`aylis-platform-winit/src/native.rs`, `apple_clip` e o módulo `apple`): o WKWebView fica dentro
     de um contêiner do tamanho do retângulo que envolve as partes que aparecem (o recorte dos pais:
     a pintura e o clique fora dele não chegam à página), e os buracos dos popups do Aylis saem pela
     máscara da camada do contêiner (um `CAShapeLayer` com a união dos retângulos, na escala da
     camada, refeito só quando as partes mudam); sem parte que apareça, o contêiner some. No macOS o
     eixo Y vira dentro do contêiner (que não é flipped). No iOS, com um buraco, a página não recebe
     toque enquanto o popup está aberto (como no Android), e a vista passa a ser posicionada pelo
     Aylis (o wry a deixava do tamanho da tela). *Esperado:* `cargo test -p aylis-platform-winit
     --features webview --lib native::` passa (as partes viram contêiner e máscara; o eixo Y do
     macOS); o `cargo check` e o clippy para `aarch64-apple-darwin` e `aarch64-apple-ios` passam
     (conferido aqui com o `clang` do NDK no lugar do da Apple, só para os crates em C: `DOCS_RS=1`
     para o `objc2-exception-helper` e um `TargetConditionals.h` de rascunho para o `ring`). Num Mac
     e num iPhone: [testes-em-dispositivos.md](testes-em-dispositivos.md).
333. **O corretor ortográfico por provedor** (09/12). O `Edit` e o `Memo` (e os que herdam deles)
     ganharam o `spell_provider`: o provedor do corretor (`aylis_core::providers::SpellProvider`; a
     cadeia sai do `Ui::text_assist`). Sem provedor, o de `Services::text_assist`, como antes.
     Provedores novos no `aylis-providers` (paleta Providers): `SystemSpellChecker` (o do sistema,
     explícito), `WordListSpellChecker` (`words`, `file` dos assets, `fallback`, `use_system`: a
     palavra é marcada só se todos da cadeia a desconhecem) e `HunspellSpellChecker` (feature
     `hunspell`, o `spellbook` 0.4, MPL-2.0: `language` e `dictionary`, a pasta
     `assets/dictionaries` com `pt_BR.aff`/`.dic`; no navegador é o padrão). "Adicionar ao
     dicionário" dispara `on_add_word` no provedor. Nativos novos: `NSSpellChecker`/`UITextChecker`
     (`textassist_apple.rs`) e o do Android (`textassist_android.rs` e o `spellQuery` da
     `AylisActivity`). *Esperado:* num form, um `WordListSpellChecker` com `words = Aylis;ERP` ligado
     ao `spell_provider` de um `Memo` com `spellcheck`: "Aylis" deixa de ser sublinhado e o resto
     continua com o corretor do Windows; com `use_system` desligado, só a lista vale; um
     `HunspellSpellChecker` com um dicionário nos assets marca e sugere igual no Windows e no
     navegador. `cargo test -p aylis-providers --test spell` passa (5 testes, com um dicionário mínimo
     em `tests/dictionaries`). Medido (release, máquina carregada por outras compilações): o `Memo`
     de uma linha de 20 MB (`large_text linha`), antes 148,9 ms na primeira leitura e 42,1 ms por
     quadro, depois 61–101 ms e 28–39 ms (sem regressão); `spell_bench` com 50 mil linhas e o
     `en_US` de verdade (546 KB): primeira leitura com o dicionário 83 ms, 0,6 ms por tecla. O
     `spellbook` acrescenta ~400 KB ao executável e ~340 KB ao wasm (só no app que usa a classe ou
     tem dicionário nos assets). macOS e iOS só compilados; no Android o caminho rodou no emulador,
     mas o Gboard dele não marcou nenhuma palavra (veja
     [testes-em-dispositivos.md](testes-em-dispositivos.md)).
334. **Exemplos de uso na página dos componentes** (09/12). O projeto `examples/DocsUsage` tem 54
     casos curtos, como num app de verdade, cada um num form (`forms/<caso>.json`) e no código dele
     (`rust/src/forms/<caso>.rs`): handlers com o acesso tipado (`self.cmbCidade`,
     `DmDados::components(ui)`), `Result` com a recusa por erro e as mensagens pelo
     `MessageDialog`. O cabeçalho do código (`//! # Classe, Classe: título` e um texto curto) diz em
     que páginas o caso aparece, e o `aylis-tool docs` (`aylis_ide::reference`) põe cada um na
     página da classe, logo abaixo da demonstração, como "Exemplo: <título>", o texto, o form e o
     código; os trechos novos estão traduzidos nos 11 idiomas (`docs/i18n`). Os 59 componentes com
     exemplo: Button, Label, NumberBox, Edit (2), ListBox, Memo, CheckBox, ComboBox (2, um com
     `ClientDataSet` e outro com `search`/`free_text`), RadioGroup, RadioButton, Panel, Switch,
     GroupBox, TrackBar, Timer (2), ProgressBar, SegmentedControl, ChipGroup, Rating, RangeSlider,
     Form, ClientDataSet, Field, DataSource, DataGrid, Column, DataNavigator, DBChart, Chart,
     DateEdit, TimeEdit, TreeView, ListView, Calendar, PageControl, Pagination, Markdown,
     ColorPicker, OtpInput, Stepper, TabControl, TabItem, TabStrip, ToolBar, StatusBar, Expander,
     MainMenu, MenuItem, PopupMenu, MessageDialog, OpenDialog, Image, SaveDialog, Clipboard,
     LocalStorage, VirtualList, ToastStack, Snackbar e DataModule (2). Os outros continuam só com o
     trecho gerado ("Em código"). *Esperado:* `cargo test -p docs_usage` passa (53 testes: cada um
     abre o form sem janela, dispara os eventos como o usuário e confere o resultado; uma página
     que mentir quebra ali), e `cargo test -p aylis-ide --lib reference::` e `--test docs_fresh`
     passam. No site: `aylis-tool publish examples/Landing/Landing.aylisproj --target web --out
     <página>`, `aylis-tool ide-web --out <página>/ide`, `aylis-tool demos --out <página>/demos` e
     `aylis-tool serve <página>`; abra Documentação → Componentes → ComboBox (dois exemplos abaixo
     da demonstração), DataModule, ClientDataSet e um sem exemplo (Gauge, só com "Em código"), e
     troque o idioma para English (os títulos viram "Example: ..."). Na IDE, o projeto
     `examples/DocsUsage` abre e cada caso é um form dele (o `frmPrincipal` só explica isso).
335. **O `targetSdk` 36 no Android e o `SystemBars` pintado pelo Aylis** (09/12). O `targetSdk` sem
     escolha no projeto subiu de 34 para 36 (`aylis_tools::publish::ANDROID_TARGET_SDK`; a Play Store
     exige 36 para app novo e atualização desde 31/08/2026); quem pôs um valor em Projeto → Android
     (`publish.android.target_sdk`) continua com ele, e o `minSdk` segue no 26 (o app roda nos
     Androids antigos do mesmo jeito). **O que muda para quem publica:** a verificação de ambiente
     pede a plataforma `android-36` e as build tools 36 (o botão instala pelo `sdkmanager`; o pacote
     `android-sdk` do `aylis-tool packages` foi para a `platform-36_r02` e as `build-tools_r36`, com
     os SHA-256); quem tem só a 34 ainda compila, mas o aviso aparece; e do Android 15 em diante o
     sistema põe o app atrás das barras (edge-to-edge): a `AylisActivity` devolve o conteúdo à área
     livre (o recuo do `content` pelos insets das barras, do recorte da câmera e do teclado), então
     o form fica igual. Achado no caminho: as cores do `SystemBars` nunca apareciam em Android
     nenhum (a `NativeActivity` toma a superfície da janela e a `DecorView` não desenha o fundo das
     barras; só parecia certo quando a cor era a do fundo do form). Agora o núcleo pinta as faixas
     com a cor pedida em todo Android (`Ui::set_navigation_strip`, `bar_strips`; a de navegação
     onde o sistema diz, de lado deitado com os três botões; sem cor de navegação, a de status; cor
     com alfa 0 não pinta), por baixo das barras; os ícones claros/escuros e o esconder seguem pelo
     `WindowInsetsController`. O aparelho simulado no desktop (`AYLIS_DEVICE`) pinta as faixas como
     o aparelho. Também: o `d8` recebe as classes da `AylisActivity` num `.jar` (uma por argumento
     passava do limite de linha do `cmd` com uma pasta de compilação comprida). *Esperado:* `cargo
     test -p aylis-controls --test system_bars` (as faixas com insets simulados, em pé e deitado) e
     `cargo test -p aylis-tools --lib android_manifest` passam. No emulador, um app com um
     `SystemBars` (`status_bar_color` vermelho, `navigation_bar_color` azul) e painéis alinhados em
     cima e embaixo: `aylis-tool run app.aylisproj --target android` com o `aylis-tool` recompilado.
     Conferido aqui por captura (`adb exec-out screencap -p`) no Android 14 e no 16 (AVD novo
     `aylis_pixel_36`, imagem `android-36;google_apis;x86_64`): a faixa vermelha atrás da barra de
     status com ícones claros, o painel de cima logo abaixo dela, o de baixo logo acima da faixa azul
     da barra de gestos. Não conferido: deitado com os três botões, esconder as barras no 15+ e o
     teclado no 15+ (em [testes-em-dispositivos.md](testes-em-dispositivos.md)).

## Os ajustes de 08/11 que faltam conferir

O que mudou em cada um está nos pendentes de antes de 07/12 ("Conferência de 08/11/2026" e "Achados
e feitos na conferência de 08/11 à noite", em `git show d033a451:docs/ajustes-pendentes.md`). Conferir na IDE recompilada, por grupo:

- **IDE:** F12 volta onde estava; Ctrl+Z depois do `edit_code`; marcadores numerados (um por linha);
  a dica do código como no VS Code e a dica do rodapé do servidor de linguagem; as dicas nos botões da
  barra; as abas dos forms com muitas abertas (o × só onde aparece, o nome inteiro, a roda rola);
  ESTRUTURA recolhendo pela seta e por ←/→; a busca do Object Inspector com os grupos abertos; o
  designer pelo teclado (Shift+seta, Ctrl+seta, Alt+↑/↓); o clique nos resultados do "Pesquisar no
  projeto"; Traduções (a lista dos idiomas) e Fontes (só a falta); a IDE em English (o roteiro 84 e o
  idioma marcado no menu); o Profiler (a roda e o "quadro · N% repintado"); MENSAGENS com vermelho só
  para erro; "Aylis" com maiúscula; a categoria "Dados" da paleta; os diálogos com a IDE minimizada; a
  IDE no Direct2D; o aviso quando a IDE nasce presa ao cliente do MCP.
- **Execução e projeto:** encerrar o app aberto antes de executar e o aviso antes de compilar; os
  comandos antes e depois da compilação (e o "Confiar" mostrando cada um); o `.aylisproj` sem mudar a
  cada salvar de form; a cópia da Landing compilando fora do repositório; o `allow(non_snake_case)`;
  o `on_change` disparado pelo código; o modelo Web e o Desktop (o Smartphone passou).
- **Componentes:** o Enter que repete o clique e o Espaço que clica ao soltar; o anel de foco com folga;
  o Memo no fim do texto; o QR com o nível de correção; o MapView só pelo provedor; os métodos tipados
  com nome e `Result`; o `write_pdf` com a memória plana; a GradeGigante (a memória, o "Montando…" e o
  Parar).
- **MCP:** `dialog_state` com as listas e os botões, `dialog_select`, `ide_menus` sem repetidos; o `set`
  do `app_command` nas duas formas; o Esc fechando a Galeria; o guarda recusando o que não é JSON; o
  caminho do `claude` nas Opções da IDE.
- **Web e documentação:** a Landing (o título "Aylis", o favicon, o "Aylis" e o "Baixar a IDE" maiores); o
  cache sem servidor (F5 várias vezes); a prévia da IDE lite; a busca com destaque e os títulos sem
  crases; as páginas novas (a coluna "Quando", o `on_server_query`, o `Barcode` no relatório, Sankey e
  Waffle na galeria, o `on_close_query` no ProcessamentoAssincrono).

O que precisa de Mac, celular ou outro hardware está em
[testes-em-dispositivos.md](testes-em-dispositivos.md).
336. **O gerador e o `code-sync` acertados na validação da 0.21.0** (09/12). Três defeitos achados
     ao juntar o trabalho das sessões:
     - o esqueleto do handler de um evento que leva `ChartClick`, `BluetoothDevice`, `MapPoint` ou
       `MapMarkerMove` usava `aylis::prelude::X`, que não existe (eles ficam fora do prelude): agora
       vai por `aylis::controls::X`, e o teste `every_event_record_resolves_in_rust` confere todo
       registro de evento do catálogo contra o prelude;
     - o handler da raiz de um `DataModule` (o `on_create`) recebia `sender: crate::generated::DataModule`,
       que não era gerado: a classe da raiz de cada form entra no acesso tipado;
     - no `code-sync.json`, o handler de C# ou TypeScript escrito numa expressão só (`=> Marcar(aylis);`)
       ficava com o corpo do handler seguinte, e mudar o seguinte o dava como alterado (o
       `desenho_change` do Paint): o corpo agora vai até o `;` (teste
       `an_expression_bodied_handler_has_its_own_body`). Na primeira geração depois de atualizar, um
       handler assim pode aparecer uma vez como alterado; confira e marque como portado.
     *Esperado:* `cargo test -p aylis-project` e `cargo test -p aylis-tools --test apps` passam; num
     projeto com um `Chart` e um `on_click`, "Gerar código" cria o handler com `value:
     aylis::controls::ChartClick` e compila.
337. **As Opções da IDE maiores** (09/12). A tela passou de 1080 × 600 para 1120 × 740: a aba
     Rust e Python cabe inteira, com o "Limpar agora" à vista sem rolar (a rolagem da aba, da
     0.19.0, fica para telas menores e traduções longas; a IDE de 29/11 ainda tinha as abas em cima e
     o botão cortado). *Esperado:* com a IDE recompilada, Ferramentas → Opções da IDE → Rust e
     Python mostra o "Limpar agora" embaixo do texto do espaço livre, e o OK e o Cancelar no rodapé.
338. **O `ColorEdit` e o `ColorPicker` usáveis** (09/12). Quatro defeitos relatados por quem não
     conseguiu usar o seletor de cor:
     - o seletor abria sempre embaixo do campo, fora da janela perto da borda: agora segue a regra
       do `ComboBox` (`combo::popup_rect`, ao lado do `drop_place`): embaixo, em cima, ou do lado
       com mais lugar deslizado para dentro; na horizontal, dentro da janela;
     - não fechava ao clicar fora: o seletor aberto pelo campo é uma camada (`Popup`) que fecha com
       o clique fora e some com o campo;
     - nada pelo teclado: no `ColorEdit`, Enter, Espaço, F4 e Alt+↓ abrem, Esc fecha e volta à cor
       de antes; o `ColorPicker` sozinho recebe o foco pelo Tab, com ←/→ na matiz, ↑/↓ no brilho,
       PageUp/PageDown na saturação e Ctrl+←/→ na transparência (Shift: passos de 10);
     - o `#hex` era só desenho: o campo agora é um `Edit` composto (como o do `ComboBox` com
       `free_text`; o `Edit` ganhou o `left_inset` para a amostra) e aceita `#RRGGBB`, `#RGB` e, com
       `alpha`, `#RRGGBBAA`, no Enter ou ao sair; o inválido volta ao valor de antes.
     Testes: `color_edit_picker_stays_inside_the_window`, `color_edit_picker_closes_on_outside_click`,
     `color_edit_and_picker_work_from_the_keyboard` e `color_edit_takes_a_typed_hex` (em
     `aylis-controls/tests/vuetify.rs`) e a pintura por parte em `crates/aylis/tests/color_edit.rs`.
     *Esperado:* num form de 400 × 300 com um `ColorEdit` perto do pé, o seletor abre inteiro dentro
     da janela; clicar no fundo fecha; Tab até o campo, Enter abre, Esc fecha; digitar `#f00` e
     Enter deixa vermelho; um `ColorPicker` sozinho anda pelas setas.
339. **A senha nunca sai da tela e o token do `McpServer` fora do form (N3 da auditoria)**
     (09/12). Os achados de segurança da auditoria de usabilidade, todos reproduzidos com as
     sondas antes da correção:
     - **no núcleo, `aylis_core::secret`:** um controle que se declara senha (`password` ligado,
       de qualquer classe: hoje o `Edit` e o `OtpInput`) nunca expõe o valor para fora; quem leva
       a tela para fora usa `secret::outside`, que troca o `text`/`sel_text` por `•`, um por letra.
       O app (o backend do protocolo, a API C) continua lendo a senha;
     - **acessibilidade (texto B2):** o papel é `PasswordInput` e o valor só `•`; o `OtpInput` não
       põe mais o código no nome; na web, caixa de texto com os `•`;
     - **o agente do `McpServer` (sistema B1):** o `ui_get` (uma propriedade ou todas) devolve `•`;
       o mesmo no canal de desenvolvimento (o Inspetor e o `app_command` do MCP da IDE:
       `aylis_remote::execute_outside`, com o `get`, o `props`, o `save` e o `batch`);
     - **a gravação (sistema B6):** com o foco num campo de senha, toda tecla vira `*` (o Espaço e
       o AltGr entravam como eram), e o `Analytics` não conta os atalhos digitados nele;
     - **o `NotifyAction` (dispositivos B4):** um caminho com `{chave}` vindo dos dados do push só
       vale como asset do projeto (sem absoluto, `C:` nem `..`); o arquivo do disco só quando o app
       escreve o caminho na propriedade; e só uma imagem (PNG, JPEG, GIF, WebP, BMP) vai para a
       notificação;
     - **o token do `McpServer` (D4, D6 e B17):** `token` virou só de execução e não vai mais para o
       form gravado; o novo `token_env` nomeia a variável de ambiente que traz o token (ausente ou
       vazia: não liga, com o `on_error`); sem os dois, o servidor gera um token forte (64 dígitos
       hexadecimais); `Authorization: bearer` (qualquer caixa) vale.
     Testes: `the_password_of_every_class_never_leaves_the_screen` (`crates/aylis/tests/
     password_never_leaves.rs`: toda classe com `password`, o protocolo de fora, o MCP por HTTP e a
     gravação), `the_password_never_reaches_the_tree` (`aylis-platform-winit`, `access.rs`, toda
     classe), `the_token_is_never_saved_and_comes_from_the_environment` e
     `the_agent_never_reads_a_password` (`aylis-remote/tests/mcp.rs`) e
     `notify_action_image_never_reads_a_file_chosen_by_the_data` (`aylis-controls/tests/push.rs`).
     *Esperado:* com o Narrador (ou o Inspect da UI Automation) num `Edit` com `password`, o campo
     é lido como senha e o valor são pontos; no Inspetor do app pela IDE, o `text` do campo de
     senha aparece como `••••`; um form com `McpServer` salvo pela IDE não tem a chave `token`, e
     com `token_env` = `MEU_TOKEN` definido no ambiente o `client_command` traz esse token. Quem
     tinha `token` gravado no form: o valor ainda carrega, mas some no próximo salvar (passe para o
     `token_env`).
340. **Valores fora da faixa, NaN e infinitos (N7 da auditoria)** (09/12). Os pânicos da auditoria
     de usabilidade, reproduzidos antes da correção com as sondas ou com um teste próprio:
     - **faixa declarada no `properties!`:** `campo: tipo [min(a), max(b)]` corta o que passa,
       `[reject]` recusa com erro, `[index(metodo_que_conta)]` lê de -1 (nenhum) até o último
       item e `[between(min, max)]` lê entre dois campos. O `Ui::set_prop` (o
       caminho do JSON, do protocolo e das animações) recusa NaN e ±∞ em todo número e corta pela
       faixa fixa; as faixas que dependem de outra propriedade valem na leitura, e o valor pedido
       fica guardado (decisão D4: `TrackBar`, `ProgressBar`, `RangeSlider`, `UpDown`, `Knob` dão o
       mesmo resultado com `value` antes ou depois de `max`). Faixas declaradas no `ControlBase`
       (posição, tamanho, `opacity`, `scale`, `font_size`...) e em ~90 propriedades das classes;
     - **os pânicos:** `RangeSlider` com `min` > `max`, `SegmentedControl` sem itens, `ListBox`
       com Shift+clique depois de a lista encolher, `UpDown` com `min` > `max`, o `Chart` em escala
       log sem valor positivo (pedia 34 GB), `Polygon`/`Star` sem limite de pontas (agora até 1000
       e 500), o `Slicer` clicado num item que o código tirou, a borda do `CropBox` perto da beira,
       `/` e Enter num menu vazio, a data com ano enorme, o `Pie` com ângulo enorme (15 GB), a aba
       com `tab_index` enorme, o `ChatBubble` estreito, a `TickerTape`, o `SelectorSwitch`, o
       `RadioGroup`, a `BottomNavigation`, a `Pagination`, o `Stepper`, o `PageControl`;
     - **SVG aninhado (D12):** até 100 níveis desenhados (a pilha de 1 MB das threads de teste em
       debug estoura perto de 180, por isso não os 256 da decisão), e o texto com mais de 512
       níveis de elementos é recusado antes de montar a árvore.
     Testes: `crates/aylis/tests/prop_limits.rs` (a varredura
     `every_property_takes_extreme_values_without_panic` grava 0, -1, NaN, ±∞, `i64::MAX` e
     `f64::MAX` em cada número e um texto enorme em cada texto de todas as classes registradas,
     pinta, faz o layout, aperta teclas e clica, e confere que nada entra em pânico e que o valor
     lido fica na faixa; mais um teste por achado), `crates/aylis-core/tests/prop_limits.rs` e
     `crates/aylis-vector/tests/svg_nesting.rs`. Fica de fora o `ComboBox.item_index` enorme
     (`combo.rs` estava com outra frente; listado na varredura como conhecido).
     *Esperado:* no Inspetor da IDE, `opacity` = 5 vira 1 e `width` = -10 vira 0; num `TrackBar`
     com `max` = 10, `value` = 50 mostra o polegar no fim e, ao subir o `max` para 100, vai para
     50; um `Polygon` com `sides` = 1000000 desenha 1000 lados na hora; um SVG com 5000 `<g>`
     aninhados não derruba o app (mostra vazio).
341. **Foco, teclado e desligado no núcleo (N2 da auditoria)** (09/12). Corrigido uma vez no
     `aylis-core`, para todos os componentes:
     - desligar ou esconder o controle com o foco (ele ou um pai) leva o foco ao próximo da ordem do
       Tab, dando a volta; sem nenhum, o foco sai (`Ui::pass_focus_on`, chamado pelo `set_prop` de
       `enabled` e `visible`). Desligado direto no `ControlBase`, a primeira tecla, o texto ou a
       tecla solta que chegam acham o desligado, levam o foco adiante e são engolidos. Antes, o
       `Edit` desligado continuava recebendo texto, e o Espaço e o Enter clicavam o "Salvar"
       desligado (texto B1, botões B1, quasar B12, visuais B21);
     - o `set_focus` e o Tab rolam as caixas em volta do campo (as de dentro e as de fora, nos dois
       eixos) até ele aparecer. O app pede o mesmo pelo `Ui::scroll_into_view(id)` e pelo comando
       `scroll_into_view` do protocolo (layouts B1, F1);
     - o `pointer_cancel` avisa o dono da captura pelo gancho novo `Component::pointer_cancel`. O
       CropBox, o SeekBar, o Waveform, o Knob e o SlideItem terminam o arraste sem a ação de soltar
       (mídia B3, quasar B4 e B9);
     - o controle desligado sem estilo `disabled` no tema sai atenuado pela opacidade do tema, o
       token novo `disabled_opacity` (0,5; no Material 3, 0,38; no JSON do tema,
       `"disabled_opacity"`). Quem já pinta o próprio desligado declara `paints_disabled` (o
       `RecordButton`). Dentro de um pai desligado que já aparece atenuado, a opacidade de desligado
       do filho não soma: antes, o botão de um painel desligado saía com 0,25; agora sai com 0,5 (o
       teste `disabled_parent_disables_children_and_applies_theme_opacity` mudou de acordo). A
       aparência só muda nos controles desligados (quasar B13, botões B8, B14, B16 e B19).
     Testes: `aylis-controls/tests/focus_and_disabled.rs` (16; os 15 que não dependem da API nova
     falham no `HEAD` com os números da auditoria) e `crates/aylis/tests/focus_every_class.rs`, que
     passa por todas as classes registradas: o foco sai, as teclas não agem (pelo `set_prop` e
     direto no `ControlBase`) e a pintura desligada difere da ligada. Os que tratam tecla sem
     receber o foco (Popover e RecordButton) e os 25 interativos sem teclado nem foco estão em
     `F:\aylis\auditoria\nucleo-foco-lista.md`, para as sessões por lote.
     `giant_screen` (release, antes e depois alternados três vezes na mesma carga; a máquina estava
     carregada, e até o antes passava dos limites da base): área e controles iguais; pintura
     inteira 1723/1763/1911 ms antes e 1843/1735/1836 ms depois; rolar 29,5/30,9/31,7 ms antes e
     31,0/29,7/32,5 ms depois; digitar, relógio, barras, mouse e deslizar dentro do ruído.
     *Esperado:* num form com dois `Edit`, foco no primeiro e `enabled = false` por um botão: o
     cursor passa ao segundo, e digitar não muda o primeiro. Um `ScrollBox` baixo com dez campos: o
     Tab desce a caixa até o campo. Um `Chip` ou um `Rating` desligado aparece esmaecido. Arrastar o
     `Knob` e dar Alt+Tab no meio: ao voltar, passar o mouse não gira.

342. **Os componentes de sistema (lote sistema da auditoria)** (09/12). O `Timer` para com o form
     fechado e volta ao abrir (`run_hidden` roda escondido; o form que nunca abriu, como o
     DataModule, conta como sempre). O `MessageDialog` aceita `,` e `;` nos botões, tira os
     repetidos, e o Tab anda da esquerda para a direita. O menu da bandeja anda pelas setas,
     escolhe com Enter, fecha com Esc, aparece na acessibilidade e abre no monitor do clique. O
     aviso sem serviço (toast) usa as cores do tema, quebra o texto e empilha. `LocalStorage`: o
     prefixo `app` grava `app.chave` (as chaves já gravadas com um prefixo sem ponto deixam de ser
     lidas) e recusa a chave com `;`. Lista em JSON quebrada (`headers` do `HttpClient` e toda
     `RecordList`) é recusada. `Updater`: `v1.3.0` na versão atual, versão inválida no manifesto,
     nomes reservados do Windows e o `check` sem a versão atual. `Permissions`: nome desconhecido
     é erro e `supported()` diz se o sistema pede permissões. O `AppLink` parado não acorda o app.
     `Clipboard.copy_files` aceita a lista em JSON e recusa caminho relativo. `OleObject`: o
     booleano é 1 e `1.234,56` é lido. `McpServer`: argumentos conferidos antes do `on_execute`,
     ferramenta com `params` errado ou nome repetido no `on_error`. O selo da `Taskbar` e do
     `TrayIcon` vem do tema (`danger`) quando `badge_color` está vazio. O balão da bandeja usa a
     mesma identidade de app do `Notification`. Teste: `crates/aylis/tests/system_components.rs`.
     *Esperado:* num form secundário com um `Timer` mostrando a hora, fechar o form e reabrir: o
     relógio para enquanto fechado. Um `MessageDialog` com `yes;no;cancel`: três botões, Tab de
     Sim para Não. Clique direito no ícone da bandeja num segundo monitor à esquerda: o menu abre
     ali; setas e Enter escolhem, Esc fecha, e o Narrador lê os itens. Dois `toast` seguidos: um
     acima do outro, nas cores do tema escuro.

343. **Os controles do Quasar e os industriais (lote quasar-industrial da auditoria)** (10/12).
     A `PushButtons` aperta o botão do clique (antes nenhum), só ao soltar em cima dele e só com
     o botão principal; as setas escolhem e Espaço/Enter aperta. A `SelectorSwitch` vai à
     posição clicada (a manopla passa à próxima), anda pelas setas e só dispara `on_change` se
     mudou. A `EmergencyStop` só trava (o duplo clique não destrava; destravar é pelo código). Os
     industriais clicáveis recebem o foco, com anel e teclado. Os mostradores seguem o separador
     decimal do idioma (`decimal_point` força o ponto) e mostram `--` sem número. A `SignalLight`
     acende o azul e o branco; parados (velocidade 0, tanque cheio, torre apagada piscando), não
     pedem quadros. O `Knob`: a roda sobe como no TrackBar, só com foco e sem o dedo que rola a
     página; arrastando pelo topo, para no fim; o passo fracionário mostra as casas. O
     `SlideItem` desliza com o dedo e o deslize não é clique. O `Uploader` obedece o `filter` e o
     `enabled` ao soltar, rola a lista, não lê o disco a cada quadro, não envia o que o código
     grava, recebe o foco (Enter escolhe, Ctrl+Enter envia) e tem os textos traduzidos. O
     `OptionGroup` parte da opção escolhida nas setas, não dispara no rádio já escolhido e mede
     a quebra no `inline`. O `ChatBubble` cresce com o texto (`auto_size`), e o `Parallax` é
     repintado quando o `ScrollBox` em volta rola. Núcleo: `Ui::click_pointer` também vale dentro
     do `Component::click`, e `Component::paints_by_position`. Papéis de acessibilidade pelo
     nome (Slider, RadioGroup, Meter, Button). Testes: `crates/aylis-controls/tests/
     quasar_controls.rs` e `industrial_controls.rs`.
     *Esperado:* num form com uma `PushButtons`, apertar "Liga", arrastar para fora e soltar:
     nada; Tab e seta para a direita, Espaço: "Desliga". Com o app em português, o `Manometer`
     mostra "4,2 bar". Duplo clique na emergência: fica travada. Um `Uploader` dentro de um
     `ScrollBox` com 30 arquivos: a roda rola a lista até o último e o X o tira. Num celular, a
     linha de um `SlideItem` desliza com o dedo e dispara a ação, sem abrir o item.

344. **Os controles de dados e o relatório (lote dados-relatorios da auditoria)** (10/12). A
     `DataGrid` e o `DataNavigator` perguntam antes de excluir (`confirm_delete`, ligado por
     padrão); o navegador não aperta o botão quando se solta noutro, nasce com os botões certos
     mesmo criado depois dos dados, tem as legendas traduzidas, papéis de acessibilidade e, com
     `can_focus` ligado, teclado (como o `TDBNavigator`, o clique não tira o foco do campo). Um
     `DataSource` desligado ou sem dataset esvazia os controles ligados (aviso `SourceChanged`).
     Na grade, o Tab no fim da linha passa à seguinte e arrastar a borda da coluna dispara
     `on_column_resized`. O `DataRepeater` mostra os campos como a tela (`text_at`) e o clique ou
     as setas mudam o registro atual (`move_cursor`); o `DBChart` não recarrega a cada movimento
     do cursor. Datas: `mmmm`/`mmm`/`ddd`, texto entre aspas e o `edit_format` lido de volta. A
     ordem por texto é a alfabética (Álvaro, Ana, bruno); o filtro inválido pela propriedade avisa
     uma vez. O relatório: o rodapé de página soma só a página, as contas e o `[DATE]` seguem o
     idioma, a visualização rola a página com zoom e a barra tem os textos traduzidos. A
     exportação escreve o texto da tela (`display_text`), o timestamp no horário local e não
     falha com data antiga, texto longo ou nome de aba com `/`; os erros do código de barras são
     traduzidos. Testes: `crates/aylis-dbcontrols/tests/` (`grid.rs`, `dbcontrols.rs`,
     `virtual_list.rs`, `chart.rs`, `report.rs`, `languages.rs`), `crates/aylis-data/tests/
     data.rs` e `crates/aylis-providers/tests/providers.rs`.
     *Esperado:* numa `DataGrid`, Ctrl+Delete pergunta "Excluir o registro atual?"; Cancelar não
     apaga. No navegador, apertar Próximo, arrastar até Anterior e soltar: nada. Um campo de data
     com `display_format` `dd 'de' mmmm 'de' yyyy` mostra "05 de março de 2024". Exportar para
     XLSX uma tabela com uma data de 1850: a planilha abre, com a data como texto.

345. **Um serviço de popup só, no núcleo (N1 da auditoria)** (10/12). As camadas que cada
     controle montava à mão passam por `aylis_core::popup`: `Ui::open_popup` põe a camada ao
     lado da âncora (o lado pedido; sem lugar, o oposto; sem lugar em nenhum, o de mais espaço,
     encolhendo ou estreitando até um mínimo em vez de cobrir o dono), dentro da área do form;
     o clique fora e o Esc fecham e devolvem o foco a quem o tinha; liberar, esconder ou
     desabilitar o dono fecha; as teclas do dono podem ir antes para a camada; a camada que se
     mostra sozinha (Popover, CommandPalette, as folhas) entra com `Ui::show_popup`. O trait
     `Popup` continua (o `dismissed` diz se a camada se esconde ou é liberada). Migrados:
     - **DateEdit, TimeEdit e DateTimeEdit** num código só (`Dropdown`): a camada cabe num form
       baixo ou estreito (antes saía do form), o clique fora fecha, as setas mudam o dia com o
       foco no campo (Enter/Espaço escolhem e fecham) e liberar o campo fecha;
     - **ComboBox** (a lista vira para cima perto do pé e encolhe num form pequeno), **ColorEdit**,
       **SplitButton** (o menu embaixo ou em cima, sem cobrir o botão; some com o botão; pelo
       teclado, Espaço e Enter clicam a parte principal, como o `ui.click` e o leitor de tela,
       e Alt+↓ e F4 abrem o menu; no Material 3, o anel de foco e o hover, este na cor do
       texto do tema em vez de branco fixo),
       **SpeedDial** (as ações viram uma camada: abrem para baixo perto do topo, o clique fora
       fecha e a área vazia do controle não pega mais o clique), **CommandPalette** (o clique
       fora e o Esc fecham, o foco volta), **Popover** (vira de lado perto da borda; o Esc e o
       clique fora devolvem o foco à âncora; fecha quando o foco sai, menos no `popup_hover`),
       a prévia das abas do **TabStrip**;
     - **menus:** o painel mais alto que o form rola (roda, setas, barra fina; a linha fora da
       vista não informa lugar na acessibilidade), o menu sem item à vista não abre (antes ficava uma camada vazia com o foco e as setas davam pânico);
     - **NavigationDrawer, BottomSheet e SideSheet:** propriedade nova `light_dismiss` (o clique
       fora fecha; nasce desligada para não mudar forms existentes); o Esc com o foco dentro
       fecha;
     - **dicas pintadas** (a do `Chart` e a bolha do `SeekBar`): o lugar pelo `place_popup`,
       dentro do controle/do form perto das bordas.
     - o `Headless::settle` roda o que foi para o `post` (como a janela antes de cada quadro):
       o menu do SplitButton e o `popup` do Popover abrem nos testes.
     Testes: `crates/aylis/tests/popups.rs` (todas as classes que abrem camada, perto de cada
     canto: cabe no form, não cobre o dono, o clique fora, o Esc, o dono liberado, escondido e
     desabilitado, a camada fechada não pega clique, a pintura por parte ao abrir; o menu mais
     alto que o form; o foco de volta no Popover; as folhas com e sem `light_dismiss`; o
     SplitButton pelo teclado em `split_button_works_by_keyboard`) e os
     testes de unidade do `place_popup` em `aylis-core/src/popup.rs`.
     Medido em release (`giant_screen`, contra `medicoes/giant_screen.json`, sem regravar a
     base; a máquina carregada por outras sessões): pintura inteira 779 ms (base 696), quadros
     digitar 1,50 / relógio 1,38 / 60 barras 3,33 / mouse 1,40 / deslizar 3,36 / rolar 11,95 ms
     (base 1,31 / 4,57 / 3,09 / 1,19 / 2,99 / 19,55), dentro da folga; `partial_paint` 15/15
     (339 quadros por parte em Skia e em Direct2D).
     *Esperado:* num form de 480 × 360, um DateEdit no pé abre o calendário em cima do campo; um
     TimeEdit num form baixo mostra o relógio menor, sem cobrir o campo; o ▾ de um TabStrip com
     30 abas mostra a lista inteira dentro do form, rolando com a roda; clicar fora de um
     Popover aberto fecha e o foco volta ao botão.

346. **Os componentes de aparelho e os provedores (lote dispositivos-provedores da auditoria)**
     (10/12). O `PushTrigger` com uma ação do app roda também onde a plataforma executa as regras
     (Android), com o app aberto. A `Location` negada deixa `available` falso e dispara o
     `on_change` (todos os sensores avisam quando o `available` muda; no Windows, a medida que
     falha marca a negada). O `Phone` solta a vigia ao desligar `watch_state`, confere o nome do
     método antes do serviço e recusa número vazio; o `Vibration`, o `LockScreen` e o `Phone`
     avisam no `on_error` quando falta a plataforma. O `Gamepad` diz no `on_disconnect` qual saiu
     e não consulta a 60 Hz sem controle; o BackgroundService, o LockScreen, o PushTrigger e o
     NotifyAction param o timer quando não há o que fazer. O `Nfc` recusa gravar se um registro
     não grava. O `Compass` fica em 0..360; o `Network.kind` virou o enum `NetworkKind`. O CSV:
     número com o separador entre aspas, `\t` digitado é a tabulação, `escape_formulas` (ligado)
     põe `'` antes de `=`, `+`, `-` e `@`, NaN e infinito saem vazios; na leitura, sem o BOM, a
     coluna "PK", o separador contado fora das aspas e o Windows-1252. O `MediaInfo` relê com o
     provedor novo; o `WebSocketClient` com endereço recusado não reconecta; o PDF recusa página
     acima de 14.400 pt; o `OfficeConverter` aceita a extensão maiúscula. Testes:
     `crates/aylis-controls/tests/device_services.rs`, `crates/aylis-providers/tests/csv.rs`,
     `websocket.rs`, `pdf.rs`, `office.rs` e `crates/aylis-media/tests/media_info.rs`.
     *Esperado:* exportar com `separator` `,` um preço 1,5 e abrir no Excel: duas colunas, o
     preço inteiro; um nome `=1+1` aparece como texto. Um CSV salvo pelo Excel em português
     (com "José") abre no DocViewer com o acento. Num Android, a localização negada nas
     configurações deixa `available` falso.
347. **As listas e as datas (lote listas-datas da auditoria)** (10/12). Os defeitos que
     sobraram depois do serviço de popup e das faixas, as decisões e a acessibilidade:
     - **Calendar** (a decisão do autor): as setas andam um destaque (o anel do foco), Enter ou
       Espaço escolhem, Home/End vão ao começo e ao fim da semana, Ctrl+Home a hoje; o modo
       intervalo não fecha a faixa a cada seta; no modo mês, as setas andam pelos meses e a roda
       por ano; o `on_change` só quando a data muda. Aberto por um DateEdit, o campo muda no
       Enter (ou no clique) e o calendário fecha.
     - **DateEdit, DateTimeEdit, TimeEdit:** o ano com 2 dígitos é o mais perto de hoje, a data
       sem o ano é do ano atual, o ISO vale em qualquer idioma; o texto que não é data ou hora
       fica no campo marcado ("Data inválida"); o valor inválido pelo código vira vazio; o
       TimeEdit lê `143015`, apaga com o Enter no campo vazio e não perde os segundos no
       relógio. **TimePicker:** PageUp/PageDown e Home/End.
     - **ListView:** a área vazia e a barra de rolagem não dão `on_item_click`; o `item_index`
       pelo código rola até o item. **TreeView:** `on_expand`/`on_collapse` só quando muda, → num
       nó aberto vai ao primeiro filho, o escondido continua do pai visível, um `on_click` por
       clique, o duplo clique abre o nó só sem quem ouça o `on_dbl_click`, e as linhas visíveis
       guardadas (100 mil nós sem custo por tecla). **VirtualList:** ←/→ na grade e na
       horizontal; o clique com um modelo `Label` escolhe.
     - **EventCalendar:** o evento de vários dias em cada dia; o texto do evento pelo contraste
       (não mais branco fixo). **FileInput e FileDropZone:** Enter e Espaço abrem o diálogo (a
       FileDropZone recebe o foco), o filtro `*.png` sem descrição filtra, os arquivos que não
       cabem viram "+N arquivos". **CommandPalette:** a roda rola, a busca tem cursor (←/→,
       Home/End, Delete, Ctrl+A, Ctrl+V), PgUp/PgDn e Ctrl+Home/End na lista. **WheelPicker:** o
       `on_change` pelo código traz o texto. **ImageList:** o nome igual antes da posição.
     - Apertar num lugar e soltar noutro não executa (listas, arquivos, Pagination,
       EventCalendar, CommandPalette); papel e itens para o leitor de tela na Pagination,
       WheelPicker, EventCalendar, CommandPalette, EmojiPicker, FileInput, FileDropZone,
       TimePicker e ListHeader.
     Testes: `crates/aylis-controls/tests/lists_and_dates.rs` (31); a bateria do `aylis-controls` (com o `partial_paint`), o `popups`, o `classes` e o `focus_every_class` passam. As faltas (min/max nas
     datas, teclado no EventCalendar, no EmojiPicker e no ListHeader, a hora no popup do
     DateTimeEdit) estão nos pendentes.
     *Esperado:* num Calendar com o foco, → e ↓ andam o anel sem mudar a data, e o Enter
     escolhe; num DateEdit, digitar `24/10` dá o dia 24 deste ano e `31/02/2026` fica no campo
     em vermelho; num TreeView, → num nó aberto desce ao primeiro filho; a CommandPalette rola
     com a roda e deixa mover o cursor na busca; o leitor de tela lê os botões da Pagination.
348. **Os layouts e os menus (lote layouts-menus da auditoria)** (10/12). O que sobrou depois
     do foco e dos popups no núcleo:
     - **ScrollBox:** PgUp/PgDn, Home/End e as setas do eixo rolam quando o controle com o foco
       não usa a tecla (na ponta, a tecla segue para o pai); o clique no trilho fora do
       polegar anda uma página. Os dois eixos ao mesmo tempo: duas caixas aninhadas
       (documentado). **Splitter:** o outro lado guarda o `min_size` (a divisória não sai do
       form); com `can_focus` (desligado por padrão), as setas andam 10 e Ctrl+seta, 1.
     - **TabControl:** liberar a aba atual mostra a vizinha e dispara o `on_change`; ←/→ param
       nas pontas, Ctrl+Tab dá a volta, Home/End. **TabStrip:** com `can_focus`, ←/→,
       Home/End, Ctrl+Tab, Ctrl+W/Ctrl+F4 (com `closable`); Ctrl+Tab também com o foco numa
       página; o Esc durante o arrasto devolve a aba (com o `on_reorder` de volta); com
       `auto_close`, o `on_close` pode recusar; as abas para o leitor de tela. **Expander:** o
       filho que o app escondeu continua escondido ao abrir.
     - **Navegação:** o NavigationDrawer recebe o foco (↑/↓, Home/End), rola com muitos itens,
       avisa `on_open`/`on_close` (novos) no dedo, no Esc e no clique fora; BottomNavigation
       com Home/End; NavigationRail e AppBar com o teclado (na AppBar, ←/→ entre os botões e
       Enter/Espaço apertam); todos com o anel do foco e os itens para o leitor de tela. A
       BottomSheet nunca passa da altura do form; a SideSheet guarda a largura posta no
       `width` e tem o "Fechar" para o leitor. **Carousel:** ←/→ e Home/End, arrastar com o
       mouse por cima do slide, o slide acrescentado ou liberado em execução, sem setas usa a
       largura toda, e o `interval` espera com o mouse em cima ou o foco dentro.
     - **Menus:** o `&` some do texto (sublinha a letra) na barra, no menu aberto e no leitor
       de tela; Alt+letra abre o menu da barra e F10 abre o primeiro (menos quando um item usa
       F10); no menu aberto, Home/End, a letra do `&` escolhe e a primeira letra marca. O
       atalho de um item dentro de um submenu desligado ou escondido não dispara.
     - **Frame:** trocar o `form` em execução, depois do conteúdo carregado, é recusado (com o
       caminho: o `create_in` gerado); no designer muda à vontade.
     Núcleo: o `LayoutHooks::tracks_children` (opcional) avisa o pai do filho acrescentado ou
     liberado (`child_added`/`child_freed`). Testes: `crates/aylis-controls/tests/
     containers_keyboard.rs` (7), `tabs_and_navigation.rs` (23) e `menu_keyboard.rs` (6). O Alt
     sozinho, as faltas F1 a F11 e os nomes das ações da AppBar estão nos pendentes.
     *Esperado:* num form com MainMenu "&Arquivo", o A aparece sublinhado e Alt+A abre o menu;
     num ScrollBox comprido com o foco num botão, PgDn rola; num TabControl, liberar a última
     aba (a atual) mostra a anterior; num Carousel com `interval`, o mouse em cima segura o
     slide.
349. **Os gráficos e o desenho (lote graficos-desenho da auditoria)** (10/12). Os defeitos
     que sobraram depois do núcleo e o teclado dos controles do lote.
     - **Chart:** recebe o foco (←/→ e Home/End no ponto destacado, Enter clica, +/- no zoom,
       Esc desiste da faixa ou do arrasto); o clique na legenda não dispara o `on_click`; a
       legenda quebra em linhas; a dica do heatmap e do sparkline usa o `value_format` dele;
       o zoom vai até uns 10 pontos à vista; `series` que não dá nenhuma série avisa em debug.
     - **MapView:** foco, setas e +/-; o duplo clique aproxima (Shift afasta) sem o
       `on_map_click`; os blocos que falharam são pedidos de novo quando o mapa se move ou a
       rede volta; fundo pelo tema.
     - **BI:** o PivotTable lê `1.234,56` e `1.200` na mesma coluna, rola as colunas (Shift+roda,
       primeira coluna parada), tem teclado e não clica soltando noutra célula; o Slicer ignora
       maiúsculas, tem teclado e só avisa quando muda; o ChoroplethMap relê o `geojson` novo.
     - **Trader:** `data` e `drawings` (novo) do CandleChart por nome, `push` e
       `clear_drawings`; Watchlist.`update` (ativo novo entra no `symbols`), rola e tem
       teclado; TimeAndSales.`add` e `clear`; os títulos traduzidos.
     - **NodeGraph:** Delete num nó pergunta no `on_node_delete` (novo) e, aceito, apaga o nó e
       os cabos. **PaintCanvas:** Ctrl+Z/Y/A/C/X/V; o clique que não muda pixel não entra no
       desfazer. **Wire:** liga componentes de outros contêineres; cor pelo tema.
     - **DocViewer:** `file` vazio fecha; PDF cortado dá `corrupt`; `page_count` não trava (o
       `wait_page_count` espera); carregando mostra só o nome. **WebView** (`eval`, `back`,
       `forward`, `reload`) e **Model3D** (`restart`, `clips`, `cameras`) com métodos por nome.
       **Path** recusa um `data` que não é caminho SVG. Desligar uma animação `looping` para.
     Testes: `crates/aylis-controls/tests/charts_and_drawing_behavior.rs` (23) e
     `crates/aylis-docview/tests/viewer_close_and_errors.rs` (3). As faltas estão nos pendentes.
     *Esperado:* num Chart de barras com o foco, → destaca a próxima barra e Enter dispara o
     `on_click`; num PivotTable largo, Shift+roda traz as colunas da direita; no NodeGraph,
     Delete num nó tira o nó e os cabos dele.
350. **Os botões e as escolhas (lote botoes-escolhas da auditoria)** (10/12). Os defeitos e as
     decisões do lote:
     - **RadioButton:** marcar pelo código (ou dois marcados no form) desmarca os outros do
       grupo, com o `on_change(false)` deles; o Tab para uma vez por grupo, entrando pelo
       marcado (D1; o núcleo ganhou o `Component::tab_group_leader`).
     - **RadioGroup:** com `columns`, a ordem é por coluna (A C / B D) e as setas andam pela
       posição na tela (D2); Home/End; com `auto_size`, a altura cabe todas as opções.
     - **Button** com `group_index`: marcar pelo código desmarca o outro do grupo.
     - **ListBox:** o `item_index` mudado pelo código rola até o item.
     - **Chip:** Espaço/Enter clicam, Delete/Backspace fecham (com `closable`); um clique do
       mouse dá um `on_click` só (eram dois), e o × não clica.
     - **ChipGroup e ButtonGroup:** o teclado (as setas escolhem; com `multiple`, andam e o
       Espaço alterna), o anel no item do teclado, os itens repetidos viram um; o ChipGroup
       com `auto_size` cresce até a última linha.
     - **Rating:** sem `on_change` no limite, Home/End, a estrela pela cor do tema.
     - **RangeSlider:** o Tab passa de uma ponta à outra (o anel na ativa), Home/End/PgUp/PgDn
       (D5). **TrackBar e RangeSlider:** o passo 0,1 dá 0,3 exato.
     - **ProgressCircle:** `min` e `max` (D6). **Icon:** com `hint`, recebe o mouse e a dica
       aparece. **Panel** `interactive`: foco, anel e Espaço/Enter (D8). **Image:** o
       `invoke` lê o PNG de 16 bits como o Rust.
     - **Acessibilidade:** os papéis do SplitButton, Chip, Rating, RangeSlider (com `low – high`),
       ProgressCircle, SegmentedControl, ButtonGroup, ChipGroup, Icon e do painel `interactive`.
     Testes: `crates/aylis-controls/tests/button_choices.rs` (16), o
     `choice_controls_have_roles_and_values` do `aylis-platform-winit` e o
     `invoke_keeps_the_16_bits_like_the_rust_call` do `aylis-controls-base`. O SplitButton
     (teclado e menu) ficou com a sessão dos popups; as faltas estão nos pendentes.
     *Esperado:* num form com dois rádios e um campo depois, o Tab vai do marcado direto ao
     campo; num ChipGroup com o foco, → escolhe o chip seguinte com o anel nele; num
     RangeSlider, Tab e → mexem na ponta de cima.
351. **Os avisos, os indicadores e a navegação (lote visuais-feedback da auditoria)** (10/12).
     Os defeitos e as decisões do lote:
     - **Snackbar:** o `show`/`enqueue` pelo Rust some no `timeout` e a fila anda (o núcleo
       ganhou o `Timed::timer_take_restart`, e o `Ui::get_mut`/`invoke` ressincronizam o timer);
       mostrar de novo recomeça o prazo; o `snackbar()` fica preso ao rodapé (âncora de baixo);
       o texto longo quebra; com ação, entra no Tab (Enter/Espaço acionam, Esc fecha); a ação só
       com apertar e soltar nela; `show(texto)` e `enqueue(texto, ação)` pelo nome; as cores
       pelos tokens `inverse_surface`/`on_inverse_surface`/`primary_inverse`.
     - **ToastStack:** o prazo corre sem pintura (com a pilha escondida também) e o vencido não
       volta; os que não cabem esperam a vez com o prazo adiado; `ttl` 0 fica até o clique e o
       negativo é recusado; renovar troca o tipo; o `on_dismiss` uma vez e só ao soltar no
       cartão; o teclado (↑/↓, Enter/Delete/Esc) com a pilha no Tab só com avisos.
     - **Banner:** o × com apertar e soltar, no Tab com `closable` (Enter/Espaço/Esc);
       `auto_size` cresce com o texto. **EmptyState:** o botão sempre dentro (o ícone encolhe ou
       sai, o texto é cortado), apertar e soltar nele, Enter/Espaço.
     - **Badge:** some com o alvo escondido e cresce com o `font_size`. **AvatarGroup:** as
       mesmas iniciais do Avatar. **Avatar:** o `image` gravado por nome carrega na hora
       (`has_picture` certo antes da pintura).
     - **Breadcrumb:** estreito, o começo vira "…" e a atual fica à vista; navega ao soltar na
       mesma parte, a atual não navega; ←/→/Home/End/Enter. **Stepper:** as setas e Enter,
       `linear` (desligado, vai a qualquer etapa). **PageControl:** as setas, Home/End; soltar
       fora não troca.
     - **Timeline:** o título termina antes da data; `items` que não é JSON é recusado.
       **Gauge:** as casas pela faixa ou `decimals`.
     - **DirectionPad:** escorregar troca a direção; as setas (duas dão a diagonal), Enter no
       centro. **Joystick:** `x`/`y` só de leitura; as setas levam o botão à borda.
     - **AngleDial:** Home, PgUp/PgDn de `snap` em `snap`; o botão direito não arrasta.
     - **EasingEditor e TimingEditor:** a demonstração anda uma volta ao aparecer e a cada
       mudança, e para; o botão direito não arrasta; sem `on_commit` sem mudança; `x1`/`x2` em
       0..1 e tempos negativos viram 0; a alça do começo responde com duração curta; o
       TimingEditor manda a animação no formato do CSS (`300ms ease-out 100ms`); o teclado
       (Espaço troca o ponto; ←/→ e Ctrl no TimingEditor). **ShadowEditor:** as setas no
       deslocamento. Os textos dos editores traduzidos (`messages::t`); o rótulo do `snap`
       agora é "Passo do ajuste".
     - **TitleBar:** o vermelho do × pelos tokens `window_close`/`on_window_close`.
       **ActivityIndicator:** o anel usa a cor própria.
     - **Acessibilidade:** os papéis das classes do lote no `access.rs` e as regiões ao vivo
       (Snackbar e ToastStack educados, Banner assertivo).
     Testes: `crates/aylis-controls/tests/notices_and_navigation.rs` (22),
     `crates/aylis-controls/tests/value_editors_input.rs` (5) e o
     `notices_and_visuals_have_roles_and_live_regions` do `aylis-platform-winit`. O SpeedDial
     (teclado) ficou com a sessão dos popups; os dois dedos no Joystick (B24) e as faltas estão
     nos pendentes.
     *Esperado:* na galeria, um Snackbar mostrado pelo código some em 4 s; um Breadcrumb estreito
     mostra "… › Dezembro"; o EasingEditor anima a bolinha uma vez e para (o gerenciador de
     tarefas sem CPU parado); um Gauge de 0 a 1 mostra "0,46".

352. **A digitação e os campos de texto (lote texto-entrada da auditoria)** (10/12). Os defeitos e
     as decisões do lote:
     - **O caractere que se vê:** Backspace, Delete e as setas do Edit, do Memo (e do
       CodeEditor) e do RichEditor andam pelo grafema: o emoji de família, a bandeira, o tom de
       pele e o acento combinado saem inteiros (`aylis_core::grapheme`, com o
       `unicode-segmentation`, que já vinha na árvore). O `max_length` não corta um emoji ao
       meio, e a documentação dele diz que vale só para o que se digita e cola (o `text` pelo
       código fica como veio).
     - **Edit:** colar duas linhas deixa um espaço entre elas; digitar no meio de uma máscara
       mantém o cursor depois do caractere digitado; na senha, Ctrl+←/→/Backspace vão até a
       ponta (sem revelar as palavras).
     - **NumberBox:** o `read_only` barra as setas, o botão e a roda; `1.234` no pt-BR é mil
       duzentos e trinta e quatro (`NumberBox::parse_in`, com o separador de milhar do
       idioma); a roda de lado não mexe no número (nem no TrackBar, nem na lista do ComboBox);
       o Esc só desfaz a digitação e, sem nada digitado, chega ao Cancelar.
     - **UpDown:** segurar o botão repete (o núcleo sincroniza o timer depois de cada evento
       entregue a um componente com `Timed`), e para com o ponteiro fora do botão; o passo
       decimal não acumula erro (0,1 × 3 = 0,3).
     - **OtpInput:** Ctrl+V cola só o que cabe ("123 456" vira 123456, com o `on_complete`); o
       `text`, o `length` e o `digits` gravados pelo código passam pela mesma regra.
     - **HotkeyEdit:** o nome da tecla física (Ctrl+Shift+1, não Ctrl+Shift+!); "Ctrl++"
       pintado com as tampinhas certas; Esc e Enter sozinhos passam adiante; a propriedade nova
       `allow_plain` (ligada: aceita a tecla sem modificador).
     - **PopupEdit e HotkeyEdit:** os textos padrão traduzidos (`messages::t`), e o PopupEdit
       com a fonte do tema (e não 14 fixo).
     - **ChatView:** as mensagens pelo nome (`add_messages` com a lista de registros
       `ChatMessageRecord`, `set_status`, `remove_message`, `clear`, `scroll_to_end`, `messages`,
       `count`), para o form, o protocolo e as 7 linguagens; a mensagem nova só dispõe ela mesma;
       a fonte pequena segue a do tema, o visto de lida vem do tema e a roda usa o passo do app.
     - **ComboBox:** o Tab aceita a opção marcada na pesquisa; a lista alarga até a opção mais
       comprida, sem sair do form.
     - **AnimatedText:** `seek` e `duration` em milissegundos, como os efeitos (o parâmetro
       agora se chama `ms`); com o movimento reduzido do sistema, o estado final direto.
     - **Markdown:** gravar o `text` que continua o anterior (a resposta que chega aos
       pedaços) mantém a rolagem.
     - **Acessibilidade:** o UpDown como `SpinButton` (valor e limites), OtpInput, HotkeyEdit e
       PopupEdit como campos de texto, o RichEditor multilinha, o ChatView como registro e o
       Markdown como documento.
     Testes: `crates/aylis-controls/tests/text_entry.rs` (31), o
     `appending_text_keeps_the_scroll` do `aylis-markdown` e o `text_entry_controls_have_roles`
     do `aylis-platform-winit`. As faltas do lote estão nos pendentes.
     *Esperado:* num Edit, digitar 👨‍👩‍👧 e apertar Backspace uma vez apaga a família inteira; um
     NumberBox no pt-BR com `1.234` digitado mostra 1234; segurar o + de um UpDown sobe sem parar
     até soltar; Ctrl+V de "123 456" num OtpInput preenche as seis caixas.
353. **A mídia (lote midia da auditoria)** (10/12). Os defeitos e as decisões do lote:
     - **CropBox:** `sel_x`/`sel_y`/`sel_width`/`sel_height` pelo código são ajustados (perto da
       borda, a seleção se afasta em vez de encolher); o clique parado não dá `on_change`; com o
       foco, as setas movem pelo `snap` (×10 com Ctrl), Shift+setas mudam o tamanho e Esc no meio
       do arraste volta ao que era.
     - **SeekBar:** as teclas só dão `on_seek` quando a posição muda (← no começo, Home de novo);
       ↑/↓ e PgUp/PgDn (um décimo da duração, pelo menos 30 s).
     - **Waveform:** os picos na propriedade `peaks` (JSON, protocolo, 7 linguagens); sem picos,
       a onda de exemplo só no designer; `on_change` no arraste e `on_seek` ao soltar (D3); o
       arraste cancelado volta; foco, ←/→, Home/End.
     - **RecordButton, MediaCard e ScreenLayout:** recebem foco. RecordButton: Enter. MediaCard:
       Enter abre, Espaço seleciona, F2 renomeia; a miniatura por `set_image_bytes`,
       `set_image_file` e `clear_image`. ScreenLayout: as telas na propriedade `screens`, a
       miniatura por `set_image_bytes`/`set_image_file`, setas, Home/End e Espaço; é folha (com
       `auto_size` não some). **FrameView:** `set_frame_bytes`, `clear_frame` e `set_shift`, que
       repintam.
     - **MediaPlayer:** o `stop` enquanto abre vale; o `seek` fica entre 0 e a duração; o
       `autoplay` ligado depois do `file` toca.
     - **VideoPlayer:** o `on_ready` já sabe a duração e o tamanho (e o arquivo inválido dá o
       erro ao abrir, sem esperar o `play`); o erro aparece no player; escondido, o `on_end`
       chega; `keyboard_controls` (desligado por padrão: Espaço, ←/→, Home/End) (D1).
     - **Playlist:** sem player, recusa sem mexer no `index`; um arquivo ruim dá um `on_error` e
       pula; `next` na última para; o `index` pelo código abre a faixa (e toca, se tocava); o
       aleatório começa a volta pela faixa escolhida e sorteia de novo a cada volta (D2); toca
       num `VideoPlayer` (D4).
     - **MediaInfo e MediaSession** seguem o `VideoPlayer` (D4); o `file` vazio limpa as tags; a
       sessão liberada, ou com o player liberado, sai dos controles do sistema.
     - **AudioMixer:** o `record` com o mixer desligado liga e grava. **AudioSpectrum:** em
       execução, sem sinal, zerado. **Sound:** o `play` pelo nome não devolve nada (D5).
       **Microphone:** o `device` que não existe diz o nome dele; em silêncio, confere o nível
       4 vezes por segundo em vez de 30 (D6).
     - **Lottie:** desligar o `playing` para onde está; sem `repeat`, no fim o `playing` desliga,
       a `position` fica no último quadro e sai o `on_end` (D7); sem duração, não pede quadros.
     - **Mensagens** da mídia traduzidas (`messages::t`); a descrição do MediaPlayer diz só
       "áudio"; **acessibilidade:** SeekBar e Waveform como `Slider` (posição e duração),
       LevelMeter `Meter`, RecordButton e MediaCard `Button`, VideoPlayer e CameraView `Video`,
       os desenhos `Image`.
     Testes: `crates/aylis-media/tests/players.rs` (19),
     `crates/aylis-controls/tests/media_controls_input.rs` (9),
     `crates/aylis-vector/tests/lottie_playback.rs` (3) e o
     `notices_and_visuals_have_roles_and_live_regions` do `aylis-platform-winit`. As faltas do
     lote estão nos pendentes.
     *Esperado:* numa Playlist com `shuffle` e `repeat` = `all`, oito faixas tocam sem repetir
     antes de passar por todas; um VideoPlayer com um `.mp4` que é texto mostra o ⚠ com o erro
     logo ao definir o `file`; com o foco num Waveform, → anda 5 s.
354. **O × de limpar, a lista que cresce no alto, a zona de arquivos e o foco das abas (0.22.1)**
     (10/12).
     - O "×" de limpar do `Edit` reage ao mouse: um halo redondo (`hover_overlay` do tema), o
       "×" na cor do texto e a mãozinha.
     - Na `VirtualList` com `measure_items`, a linha à vista que muda de altura guarda a medida
       antiga até a nova: cortada no alto, ela não tira a lista do lugar.
     - A `FileDropZone` e o `FileInput` só abrem o diálogo pelo Enter e pelo Espaço com o foco
       neles: o Espaço digitado num campo de dentro da zona não abre mais o seletor de arquivos.
     - Trocar a página do `TabControl` (e o slide do `Carousel`) pelo código com o foco num campo
       dela leva o foco para um controle à vista (`Ui::drop_unusable_focus`, agora público).
     Testes: `modern::edit_clear_button_reacts_to_the_mouse`,
     `virtual_list_chat::a_row_cut_at_the_top_that_changes_size_keeps_the_list_in_place`,
     `lists_and_dates::file_drop_zone_ignores_the_keys_of_a_control_inside_it` e
     `tabs_and_navigation::tab_control_changed_by_code_takes_the_focus_out_of_the_hidden_page`.
     *Esperado:* numa `FileDropZone` com um `Edit` dentro, digitar "a b" no `Edit` não abre o
     diálogo; com o mouse no "×" de um `Edit.search`, o halo aparece.
355. **Uma janela parada não repinta pelo que acontece nas outras (0.22.2)** (11/12). Antes, o
     `set_timeout`, o `get_mut`, o `component_mut`, o desenho que vazava numa pintura parcial, a
     dica que abria, o toque longo, o `on_paint`, uma ação do leitor de tela e o painel de
     memória do app com `dev` (um `set_timeout` de 1 s) pediam o `request_repaint`, que repinta
     **todas** as janelas abertas, inteiras. Agora cada um repinta só a janela dele, e o
     `set_timeout` não pede quadro: o laço acorda na hora pelo `next_wake`. Novo:
     `Ui::repaint_window(id)`. O `request_repaint` continua repintando todas (o tema, o zoom, os
     ícones), e a documentação dele agora diz isso.
     Testes: `frame_requests::what_happens_in_one_window_does_not_repaint_the_others` e
     `a_timeout_wakes_the_loop_without_a_frame`.
     *Esperado:* um app com duas janelas, uma com vídeo e outra parada com uma tabela grande: no
     profiler da IDE, a parada não pinta enquanto ninguém mexe nela (antes, um quadro 100% por
     segundo, pelo painel de memória).
356. **A revisão dos componentes, um por um** (11/12; `examples/RevisaoComponentes`). Um app para
     conferir os 266 componentes: a lista à esquerda (pela aba da paleta, com ○ pendente, ✓
     funcionou, ✗ problema e – pulado, o filtro e a busca), o texto do componente (para que serve,
     os recursos e o comportamento esperado, de `assets/catalogo.json`), o componente de verdade no
     palco com o conteúdo de exemplo da galeria (`aylis::samples`) e, à direita, as abas
     Propriedades (o `PropertyInspector`, item 361), Métodos (chamar com argumentos em JSON) e Eventos
     (o que o componente disparou, pelo `EventInterceptor`, com as contagens). "Funcionou" (F2),
     "Não funcionou" (F3, pede a observação e grava junto o tema, as propriedades mudadas, os
     últimos eventos e o esperado), "Pular" (F4) e "Recriar" (F5). Cada marcação vai na hora para
     `%USERPROFILE%\.aylis\revisao-componentes.json` (`AYLIS_REVIEW_FILE` troca), e o app reabre no
     primeiro pendente. Teste: `revisao::a_revisao_mostra_cada_componente_e_grava_as_marcacoes`
     (põe as 266 classes no palco, uma depois da outra, e confere a gravação e a reabertura).
     Rodar: `cargo run -p revisao_componentes` (ou abrir `RevisaoComponentes.aylisproj` na IDE e F9).
     *Esperado:* marcar dois componentes, fechar e abrir de novo: volta no terceiro, com "2 de 266
     revisados"; o JSON tem os dois.
356. **"Abrir pasta do projeto" e "Abrir local do executável"** (11/12). O "Abrir pasta do
     projeto" passava o caminho para o Explorer como vinha. Com `C:/...` (o que o MCP e as
     sessões mandam), com `\\?\` ou relativo, o Explorer abria a pasta Documentos. Agora o
     caminho vai no formato do Windows (`aylis_tools::shell::open_folder`), e uma pasta que
     não existe dá um aviso na barra de status. Novo: **Abrir local do executável**, no menu
     Projeto e no menu de contexto dos forms. Ele abre a pasta do executável compilado mais
     recente (debug ou release, ou a cópia da pasta de saída) com o arquivo selecionado. Teste:
     `shell::tests::the_folder_path_is_what_the_explorer_understands`.
     *Esperado:* com o projeto aberto pelo Claude, **Projeto → Abrir pasta do projeto** abre a
     pasta do `.aylisproj`; depois de compilar, **Abrir local do executável** abre a pasta com o
     `.exe` selecionado; sem compilar, a barra diz que o executável ainda não foi compilado.
357. **O `Gamepad` lê joysticks** (11/12). Um joystick, volante, pedaleira ou painel de botões
     (o que não é um controle padrão) agora aparece. Os botões sem nome chegam como `button_1`,
     `button_2`... no `on_button_down`/`on_button_up` e no `pressed`. Os eixos vêm pelo método
     `axis(n)` (de 1 a `axis_count`, de -1 a 1, com a zona morta). O `pressed_buttons` lista os
     apertados agora. Teste: `device::gamepad_reads_the_buttons_and_axes_of_a_joystick` (com um
     aparelho simulado).
     *Esperado:* com um joystick ligado, um `Gamepad` com um `on_button_down` que mostra o
     nome dá `button_1`, `button_2`... para cada botão; o manche mexe o `axis(1)` e o
     `axis(2)`. A numeração no Linux segue o evdev e precisa ser conferida com um aparelho real.
358. **Projeto de console** (11/12, tipos de projeto, parte 1). No **Novo projeto**, o passo 1
     tem o **Tipo** (Aplicativo, Console, Serviço, Biblioteca; nas outras linguagens, veja o 363). O console
     nasce com o DataModule `dmPrincipal` e o handler do `on_create`, e o designer não cria forms
     visuais. Roda sem janela (`run_console`) e termina quando não há mais nada agendado. Testes:
     `aylis-project/project_kinds` e `aylis-tools/project_kinds::the_console_runs_without_a_window_and_ends_when_idle`.
     Guia: `docs/tipos-de-projeto.md`.
     *Esperado:* crie um Console, escreva no `on_create` um `println!("oi")` e um
     `ui.set_timeout(1000, |_| println!("fim"))` e dê F9: em Mensagens sai "oi", um segundo depois
     "fim" e "Programa terminou."; Arquivo → Novo form recusa ("não tem forms visuais: acrescente um
     DataModule"). Num terminal,
     `aylis-tool new <pasta> Lote --kind console` cria o mesmo.
359. **Projeto de serviço** (11/12, parte 2). O DataModule nasce com um `ServiceEvents`
     (`on_start`, `on_stop`; `on_pause` e `on_continue` com `allow_pause`). O F9 roda como console:
     Ctrl+C (ou `aylis::service::stop(ui)`) chama o `on_stop`. O executável se registra com
     `--install` (que já inicia, com `start: auto`) e sai com `--uninstall`. O Publicar põe a
     unidade do systemd e o `.plist` ao lado no Linux e no macOS; no Windows, o instalador (o 362).
     Teste: `aylis-tools/project_kinds::the_service_runs_as_a_console_with_start_and_stop`.
     No Linux (o Ubuntu do WSL com systemd), `--install`, `systemctl stop` (o `on_stop` rodou) e
     `--uninstall` foram conferidos.
     *Esperado:* num terminal **como administrador**, na pasta publicada,
     `Servico.exe --install` e `sc start <nome>`: o `services.msc` mostra o serviço rodando (o
     `on_start` gravou o que você pôs nele); `sc stop <nome>` roda o `on_stop`;
     `Servico.exe --uninstall` tira. Sem administrador, o `--install` diz que falhou com a mensagem
     do `sc`.
360. **Projeto de biblioteca (DLL)** (11/12, parte 3). O `Cargo.toml` é `cdylib`, sem executável;
     o `src/lib.rs` exporta a `show_main_form` (mostra o form principal) e a `last_error`. O F9
     compila a DLL e chama a função pelo `aylis-tool load-library` (ou roda o programa hospedeiro do
     `output.host`, com a DLL em `AYLIS_LIBRARY`). O ícone e a versão (o `.res`) vão na própria
     DLL (`aylis_build::res_link_lines`: o `rustc-cdylib-link-arg`, porque o cargo recusa o
     `-bins` sem programa). Teste:
     `aylis-tools/project_kinds::the_library_is_loaded_and_the_exported_function_is_called`.
     *Esperado:* crie uma Biblioteca, ponha um botão no form e dê F9: a DLL compila e o form abre;
     fechar termina com "Programa terminou.". Publicar gera a pasta com a `.dll`. No Linux, o 364.
361. **O `PropertyInspector`** (11/12; aba Additional). Um componente novo do framework: as
     propriedades de outro componente (`target`) com um editor para cada tipo, como o Object
     Inspector da IDE: lista de opções no enum, no estilo e no tema; caixa de marcação no lógico;
     número com a faixa da propriedade; seletor de cor; texto no resto (Enter ou sair grava, Esc
     desfaz). A propriedade sem valor (a cor ou o tamanho da fonte que vêm do tema) fica num campo vazio, e apagar o campo volta ao tema. Agrupa por categoria (`categories`, títulos traduzidos), filtra pelo nome
     (`filter`), tem `read_only`, `name_width` e `row_height`; avisa `on_change` (o nome da
     propriedade) e `on_error` (o valor recusado, e o editor volta). Acompanha o componente sem
     timer: depois de cada mexida do usuário no app, relê e troca só os editores que mudaram
     (`refresh` relê na hora). O app de revisão (item 356) usa ele na aba Propriedades. Testes:
     `property_inspector` (4) e `revisao` (a lista do ActivityRings, o enum numa lista, o
     AngleDial arrastado).
     *Esperado:* no app de revisão, num componente com enum (o `h_align` de um Label), a
     propriedade abre uma lista para escolher; arrastar o ponteiro de um AngleDial muda o número
     do `angle` na hora; digitar um valor inválido nas margens mostra "Recusado" e o campo volta.
362. **O instalador do serviço no Windows** (11/12). Com o instalador marcado, o Publicar de um
     serviço gera o do tipo do projeto, que pede administrador e instala em `Arquivos de Programas`,
     sem atalhos. O **MSI** registra pelo próprio Windows Installer (`ServiceInstall` com
     `--service`, `ServiceControl` que inicia ao instalar com `start: auto` e para e tira ao
     desinstalar); o **NSIS** e o **Inno** chamam o `--install` do executável ao instalar (e o
     `--uninstall` antes de atualizar e ao desinstalar), com a mensagem se o nome já estiver em uso.
     De carona, uma correção de todo MSI de app em Rust sem `static_crt`: cada arquivo extra (o
     runtime do Visual C++) virou o seu componente, e o WiX parou de recusar (WIX0368). Testes:
     `win_installer::the_service_installers_register_the_service_with_the_exe` (compila no ISCC e no
     makensis) e `publish::the_service_msi_registers_the_service` (compila no `wix build`).
     Conferido aqui: o `Servico-1.0.0.msi` publicado de verdade e, na VM do Windows 11 como
     administrador (11/12), o `msiexec /i` registrou o serviço (`LocalSystem`, automático,
     `--service`) e iniciou, o `on_start` e o `on_stop` rodaram no `sc start`/`sc stop`, e o
     `msiexec /x` tirou o serviço e a pasta; o `Servico.exe --install`/`--uninstall` também.
     **Não conferido:** o instalador NSIS/Inno instalado e o `sc pause`/`sc continue` (veja
     `docs/testes-em-dispositivos.md`).
     *Esperado:* num PowerShell **como administrador**, `msiexec /i Servico-1.0.0.msi`: o
     `services.msc` mostra o serviço rodando; `sc stop <nome>` roda o `on_stop`; desinstalar em
     Aplicativos tira o serviço e a pasta.
363. **Console e serviço nas outras 7 linguagens** (11/12). Python, Free Pascal, C++, Go, C#,
     TypeScript e Java criam console e serviço (o Novo projeto, o `aylis-tool new --kind`, o MCP).
     Sem janela, o `aylis-host` (o F9) e a casca publicada rodam o laço do Aylis com o backend ao
     lado: o `print` do handler sai como saída do programa; o console termina quando a tela e o
     backend param (o `ping`/`pong`, `aylis_remote::remote_idle`); o serviço recebe `on_start` e
     `on_stop` (também quando o backend manda `close`). A **biblioteca** fica só em Rust: as outras
     linguagens são recusadas com o motivo (`ProjectKind::refused_in`). De carona: o `on_create`
     de um DataModule raiz chamava um `sender_as_data_module` que não existia nas 7 linguagens (o
     gerador agora monta o componente pelo evento; `GENERATOR_VERSION` 44). Testes:
     `aylis-host/kind_projects` (console e serviço em cada linguagem; pula a que não tem a
     ferramenta) e `the_library_is_refused_outside_rust`; os 15 rodaram aqui, nenhum pulado.
     Conferido também o Publicar de um console em Python: o `ConsolePy.exe` escreveu o `print` e
     terminou sozinho (saída 0). A casca publicada usa o Aylis do crates.io (o `sdk` padrão):
     funciona para quem publica a partir da próxima versão do Aylis (até lá, com o `sdk` local).
     *Esperado:* crie um Console em Python, ponha `print("oi")` no `dm_principal_create` e dê F9:
     em Mensagens sai "oi" e "Programa terminou.". Um Serviço em C# com `Console.WriteLine` no
     `on_start` e no `on_stop`: F9 mostra o primeiro, Parar mostra o segundo. Uma Biblioteca em Go:
     o Novo projeto recusa ("a biblioteca (DLL) por enquanto só em Rust").
364. **Biblioteca e serviço para Linux pelo WSL** (11/12). Com o alvo Linux no Windows, o F9 de
     uma biblioteca compila a `lib<nome>.so` no WSL (`cargo build --lib`) e chama a função pelo
     `aylis-tool load-library` de Linux (a janela no WSLg); o Publicar gera a `.so` (com a glibc
     conferida) e, num serviço, o executável com a `<nome>.service` ao lado. Teste:
     `wsl::the_library_runs_through_the_linux_load_library`. Conferido aqui: o F9 da biblioteca
     de exemplo escreveu "ola da biblioteca (linux)"; o Publicar gerou a `libbiblioteca.so` e o
     serviço com a unidade.
     *Esperado:* numa Biblioteca, alvo Linux e F9: o form abre no WSLg; Publicar para Linux gera a
     `.so`.
365. **Pedidos de 12/12: a lista, os campos, o `Markdown`, a tela cheia, o `WebView` e o
     `app_command`.**
     - **A linha cortada no alto que cresce** (`VirtualList` com `measure_items`): a âncora
       passa a ser o primeiro item inteiro à vista abaixo da linha cortada; o que a pessoa vê
       fica parado, e a cortada cresce para cima. Teste:
       `virtual_list_chat::a_row_cut_at_the_top_that_changes_size_keeps_the_list_in_place`
       (agora confere a linha de baixo parada).
       *Esperado:* num chat, rolando para cima com as imagens das mensagens antigas chegando, o
       que está na tela não pula.
     - **A linha de foco do `Edit`** (Windows 11, Material): a cor do destaque do controle
       (`accent_color`), depois o token `field_bottom_focus` do tema e, sem nenhum, o
       `primary` (como antes). Transparente, a linha some. Teste:
       `modern::the_focused_edit_underline_follows_the_accent_and_the_theme`.
       *Esperado:* um `Edit` com `accent_color` vermelha mostra a linha vermelha com foco.
     - **O `Markdown`:** a cor da seleção pelo estilo (`Markdown.<variante>.selection`, o
       `fill`; sem ele, o `primary` a 28%) e o link visitado (`Markdown.link_visited`; o
       controle guarda o clicado em `visited_links`, e o app pode pôr os de antes). Teste:
       `code_blocks_and_spans::an_opened_link_takes_the_visited_style`.
       *Esperado:* clicar num link troca a cor dele para a do `link_visited` do tema.
     - **A tela cheia pedida por código não fica guardada:** o `placements.json` só leva a tela
       cheia do `window_state` do form; o `WindowCommand::SetFullscreen` de um visualizador não
       reabre mais a janela em tela cheia. **E os cantos:** na tela cheia, retos
       (`DWMWCP_DONOTROUND`), e os de antes ao sair.
       *Esperado:* um form com `remember_placement`, `border_style: custom`; `SetFullscreen(true)`
       por código: cantos retos; fechar o app assim e abrir de novo: a janela volta normal.
     - **O `DocViewer` na verificação:** o `aylis-tool check`/`build`, o Executar e o designer
       registram o `DocViewer` (como o 3D). Teste: `check_tests::the_check_loads_a_form_with_a_doc_viewer`.
       *Esperado:* um form com `DocViewer` roda pelo F9 sem "classe 'DocViewer' não registrada".
     - **`WebView.scripts`** (ligado por padrão, decidido em 12/12): desligado, a página não roda
       JavaScript (WebView2, WebKit, Android; no navegador, o `sandbox` sem `allow-scripts`).
       Teste: `environment::turning_scripts_off_reaches_the_platform_and_the_iframe_sandbox`.
       *Esperado:* `html` = `<p id=x>a</p><script>x.textContent='b'</script>` com `scripts`
       desligado mostra "a".
     - **O `wheel` no `app_command`:** `notches` (dentes, com o passo do app) ou `delta_x`/`delta_y`
       (pixels, o touchpad), com `modifiers`. Teste:
       `protocol::the_wheel_command_reaches_the_on_wheel_of_the_control`.
     - **O aviso do `request_repaint`:** a verificação do projeto avisa o código de form (Rust)
       que chama o `request_repaint()`, sugerindo o `repaint_window(self.form.id)` ou o
       `damage`; o guia `docs/tempo-de-execucao.md` traz a tabela dos três. Teste:
       `check::request_repaint_in_form_code_is_warned`.
366. **A limpeza da pasta de compilação única** (12/12; a pasta continua uma só). Conferido no
     cargo: a trava cobre o build inteiro, mas o `cargo test` a solta antes de rodar os testes,
     que leem `deps` sem ela. A limpeza agora distingue ninguém usando, só compilando (as regras
     rodam perfil a perfil, com a trava) e alguém lendo sem a trava (`cargo test`, rustdoc, um
     executável de teste, o `test-all`: não apaga unidade). Também:
     - a emergência de disco vai em etapas e nunca tira o usado na última hora;
     - a unidade com arquivo preso fica inteira;
     - a marca `.aylis-cleanup` anda no Windows;
     - o `check` e o build do mesmo alvo não se apagam.

     O aviso de disco acabando sai na IDE (barra e Mensagens) e no `aylis-tool`. Testes: os 17 do
     `cleanup` (6 novos).
     *Esperado:* com a IDE aberta, a pasta para de crescer a cada versão; um `cargo test` com o
     disco quase cheio não falha mais com LNK1120.
