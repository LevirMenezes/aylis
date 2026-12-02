### Como ligar ao DocViewer

O `OfficeConverter` é um provedor: ponha um no form e aponte o `provider` do `DocViewer` para
ele. Com o LibreOffice instalado, os documentos do Office (DOC, DOCX, XLS, XLSX, PPT, PPTX,
RTF) e do OpenDocument (ODT, ODS, ODP) são convertidos para PDF e aparecem como o programa os
imprimiria, com imagens e formatação. Sem o LibreOffice, o `DocViewer` segue com o que ele mesmo
lê (o texto do DOCX e do ODT, as planilhas) e mostra os outros formatos como não suportados.

```json
{ "class": "OfficeConverter", "name": "conversor", "timeout": 90 },
{ "class": "DocViewer", "name": "visualizador", "align": "client", "provider": "conversor", "file": "assets/docs/contrato.docx" }
```

### Como converte

- O LibreOffice é procurado na pasta de instalação de cada sistema e no PATH (`soffice`).
- Roda como processo, com os argumentos separados (`--headless --convert-to pdf`), nunca por
  shell, sem janela e com um perfil próprio numa pasta temporária (não briga com o LibreOffice
  aberto do usuário).
- O arquivo vai para a pasta temporária com um nome fixo (`documento.docx`): nada do nome ou do
  caminho original chega à linha de comando. A pasta sai no fim.
- Passou do `timeout` (segundos), o processo é encerrado e o visualizador lê sozinho.
- A conversão roda fora da thread da tela (o `async_load` do `DocViewer`).

### Onde funciona

No Windows, no macOS e no Linux, com o LibreOffice instalado. O Microsoft Office pela automação
não entra (a automação OLE do Aylis roda na thread da tela, e converter leva segundos): com o
Office e sem o LibreOffice, o visualizador fica com o próprio leitor. No celular e no navegador
o componente existe e não converte.
