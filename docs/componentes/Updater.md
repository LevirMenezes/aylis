### O manifesto

A publicação do Windows grava o `update.json` ao lado do `.exe` quando um form tem o
`Updater` (depois de assinar, para o SHA-256 ser o do arquivo que sobe):

```json
{ "aylis_update": 1, "version": "1.4.0", "url": "Loja.exe", "sha256": "9f2c…", "size": 18432000 }
```

Suba os dois para a mesma pasta de um servidor HTTPS e ponha o endereço do manifesto no
`manifest_url`. O `url` relativo é lido a partir do endereço do manifesto.

### O fluxo

1. `check()` (num timer, na partida ou num botão "Procurar atualização"): o `on_update_available`
   traz a versão, o endereço, o SHA-256 e o tamanho; sem versão mais nova, o `on_no_update`.
2. O app pergunta ao usuário (o `MessageDialog`) e chama `download()`.
3. O `on_downloaded` avisa que o arquivo está conferido; o app chama `apply()`, que troca o
   `.exe`, abre o novo e fecha este.

Em Rust, sem componente: `aylis::update::check`, `download` e `apply`.

### Segurança

- Só HTTPS, no manifesto e no `.exe` (nem `http://localhost`): o SHA-256 só vale se o
  manifesto chegou cifrado. Manifesto sem SHA-256 não baixa nada.
- O arquivo baixado tem de ter o SHA-256 do manifesto.
- Com o `.exe` atual assinado (Authenticode), o novo tem de estar assinado, válido e pelo mesmo
  publicador (o nome do certificado); senão, é recusado e apagado.
- A troca renomeia o atual para `<app>.exe.old` (o Windows deixa renomear o executável aberto),
  põe o novo no lugar e solta a instância única antes de abrir o novo.

### Onde funciona

No Windows (o app publicado é um `.exe` que se troca). Nos outros sistemas o componente existe
e os métodos respondem pelo `on_error` que a plataforma não tem atualização: o macOS, o Linux e o
celular se atualizam pelo pacote ou pela loja.
