//! # aylis-docview
//!
//! O componente [`DocViewer`]: mostra documentos dentro do form, sem programa externo.
//!
//! | Formato | Como |
//! |---|---|
//! | PDF | `hayro` (Rust puro): cada página rasterizada numa thread, na escala da tela |
//! | XLSX, XLSM, XLS, XLSB, ODS | `calamine`: planilha com cabeçalho de colunas e abas |
//! | CSV, TSV | separador detectado (`;`, `,`, tabulação) |
//! | DOCX, ODT | o texto do documento: parágrafos, títulos e tabelas (sem imagens) |
//! | DOC, PPTX e os outros do Office | pelo provedor ligado em `provider` (o `OfficeConverter` do `aylis-providers`: o Office ou o LibreOffice instalado converte para PDF); sem ele, os de cima pelo próprio leitor e o resto como não suportado |
//!
//! O `on_page_change` (a página, a partir de 0) e o `on_zoom_change` avisam o que a roda, a
//! pinça, as teclas e os métodos (`go_to_page`, `next_page`, `zoom_in`...) mudaram. O
//! `on_error` traz a mensagem para o usuário (sem o caminho), e o `error_kind`, o tipo.

pub mod office;
pub mod pdf;
mod viewer;

pub use viewer::{DocErrorKind, DocViewer};

/// Registra o `DocViewer` na paleta (categoria "Additional").
pub fn register(ui: &mut aylis_core::Ui) {
    ui.register_class::<DocViewer>("Additional");
}
