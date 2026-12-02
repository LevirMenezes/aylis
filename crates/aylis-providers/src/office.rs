//! O `OfficeConverter`: o provedor de documentos do `DocViewer` que converte para PDF pelo
//! LibreOffice instalado (`soffice --headless --convert-to pdf`). Ligado no `provider` do
//! visualizador, os documentos do Office (DOC, DOCX, XLS, XLSX, PPT, PPTX) e do OpenDocument
//! (ODT, ODS, ODP) aparecem como o programa os imprimiria, com imagens e formatação; sem o
//! programa, o visualizador segue com o que ele mesmo lê (o texto e as planilhas).
//!
//! O LibreOffice roda como processo, com os argumentos separados (nunca por shell), sem janela,
//! com um perfil próprio numa pasta temporária (não briga com o LibreOffice aberto do usuário)
//! e com prazo: passou do `timeout`, o processo é encerrado e o visualizador segue sem ele.
//! O arquivo vai para a pasta temporária com um nome fixo (`documento.<extensão>`): nada do
//! caminho ou do nome original chega à linha de comando.
//!
//! O Microsoft Office pela automação não entra: a automação OLE do Aylis vive na thread da tela
//! (o `OleObject`), e converter leva segundos; com o Office e sem o LibreOffice, o visualizador
//! fica com o próprio leitor. No celular e no navegador não há programa para chamar: o
//! componente existe e não converte.

use std::path::{Path, PathBuf};

use aylis_core::providers::{DocumentConverterProvider, PdfConversion, Provided};
use aylis_core::{Component, properties};

/// As extensões que o LibreOffice converte para PDF.
pub const OFFICE_EXTENSIONS: [&str; 11] = ["doc", "docx", "odt", "rtf", "xls", "xlsx", "ods", "ppt", "pptx", "odp", "pps"];

/// Converte documentos do Office para PDF pelo LibreOffice instalado (o provedor de documentos
/// do `DocViewer`).
pub struct OfficeConverter {
    /// O prazo de uma conversão, em segundos (o LibreOffice abre devagar na primeira vez).
    pub timeout: u32,
}

impl Default for OfficeConverter {
    fn default() -> Self {
        Self { timeout: 60 }
    }
}

impl Component for OfficeConverter {
    fn class_name(&self) -> &'static str {
        "OfficeConverter"
    }

    properties! {
        timeout: u32 => "Behavior",
    }

    fn provided(&self) -> Option<Provided<'_>> {
        Some(Provided::DocumentConverter(self))
    }
}

impl DocumentConverterProvider for OfficeConverter {
    fn extensions(&self) -> Vec<String> {
        OFFICE_EXTENSIONS.iter().map(|e| e.to_string()).collect()
    }

    fn pdf_conversion(&self) -> Option<PdfConversion> {
        let program = soffice()?;
        let timeout = std::time::Duration::from_secs(u64::from(self.timeout.max(1)));
        Some(std::sync::Arc::new(move |bytes: &[u8], ext: &str| convert(&program, bytes, ext, timeout)))
    }
}

/// O `soffice` do LibreOffice instalado: nas pastas de instalação de cada sistema e no PATH.
/// `None` no celular, no navegador e sem o programa.
pub fn soffice() -> Option<PathBuf> {
    if cfg!(any(target_arch = "wasm32", target_os = "android", target_os = "ios")) {
        return None;
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    if cfg!(windows) {
        for var in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"] {
            if let Some(dir) = std::env::var_os(var) {
                candidates.push(PathBuf::from(dir).join("LibreOffice").join("program").join("soffice.exe"));
            }
        }
    } else if cfg!(target_os = "macos") {
        candidates.push(PathBuf::from("/Applications/LibreOffice.app/Contents/MacOS/soffice"));
    }
    let names: &[&str] = if cfg!(windows) { &["soffice.exe"] } else { &["soffice", "libreoffice"] };
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            candidates.extend(names.iter().map(|n| dir.join(n)));
        }
    }
    candidates.into_iter().find(|p| p.is_file())
}

/// Os argumentos do `soffice` para converter `input` em PDF na pasta `out`, com o perfil em
/// `profile` (cada um separado: nada passa por shell).
pub fn soffice_args(input: &Path, out: &Path, profile: &Path) -> Vec<std::ffi::OsString> {
    // O perfil vai como URL `file:///` (barras normais, também no Windows).
    let profile = format!("-env:UserInstallation=file:///{}", profile.display().to_string().replace('\\', "/").trim_start_matches('/'));
    let mut args: Vec<std::ffi::OsString> = ["--headless", "--norestore", "--nolockcheck", "--nodefault", "--nologo"].iter().map(Into::into).collect();
    args.push(profile.into());
    args.extend(["--convert-to".into(), "pdf".into(), "--outdir".into()]);
    args.push(out.as_os_str().to_owned());
    args.push(input.as_os_str().to_owned());
    args
}

/// Converte pelo `program` (o `soffice`): grava os bytes numa pasta temporária só desta
/// conversão, espera até o prazo e devolve o PDF. A pasta sai no fim, com ou sem PDF.
pub fn convert(program: &Path, bytes: &[u8], ext: &str, timeout: std::time::Duration) -> Result<Vec<u8>, String> {
    if !OFFICE_EXTENSIONS.contains(&ext) {
        return Err(format!("extensão não convertida: {ext}"));
    }
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("aylis-office-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("profile")).map_err(|e| e.to_string())?;
    let result = run(program, &dir, bytes, ext, timeout);
    let _ = std::fs::remove_dir_all(&dir);
    result
}

fn run(program: &Path, dir: &Path, bytes: &[u8], ext: &str, timeout: std::time::Duration) -> Result<Vec<u8>, String> {
    let input = dir.join(format!("documento.{ext}"));
    std::fs::write(&input, bytes).map_err(|e| e.to_string())?;
    let mut command = std::process::Command::new(program);
    command
        .args(soffice_args(&input, dir, &dir.join("profile")))
        .current_dir(dir)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command.spawn().map_err(|e| format!("LibreOffice: {e}"))?;
    let start = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if start.elapsed() > timeout => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("LibreOffice: prazo esgotado".into());
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(50)),
            Err(e) => return Err(e.to_string()),
        }
    }
    std::fs::read(dir.join("documento.pdf")).map_err(|_| "LibreOffice: não gerou o PDF".to_string())
}
