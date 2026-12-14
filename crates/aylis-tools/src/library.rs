//! O Executar de um projeto de biblioteca (`kind: library`) sem programa hospedeiro: o
//! `aylis-tool load-library` carrega a biblioteca compilada (DLL, `.so`, `.dylib`) num processo
//! próprio e chama uma função exportada `extern "C" fn() -> i32` (a `show_main_form` do
//! esqueleto). É o "programa hospedeiro" mínimo, para depurar uma DLL sem escrever um.

/// Carrega `library` e chama a função `entry` (`extern "C" fn() -> i32`). Devolve o que ela
/// devolveu (0 = certo). Com erro (diferente de 0), a mensagem do `last_error` exportado pelo
/// esqueleto, se houver, vai junto. Fora do navegador (lá não há biblioteca a carregar).
#[cfg(not(target_arch = "wasm32"))]
pub fn call(library: &std::path::Path, entry: &str) -> Result<i32, String> {
    if !aylis_project::is_identifier(entry) {
        return Err(format!("'{entry}' não é nome de função"));
    }
    // SAFETY: carregar uma biblioteca roda o código de inicialização dela; é a biblioteca do
    // próprio projeto, que o usuário pediu para executar (como um programa compilado por ele).
    let lib = unsafe { libloading::Library::new(library) }.map_err(|e| format!("não consegui carregar {}: {e}", library.display()))?;
    // SAFETY: o tipo é o que o esqueleto do Aylis exporta (`extern "C" fn() -> i32`); outra
    // assinatura com o mesmo nome é erro do projeto, avisado no Projeto → Opções.
    let f: libloading::Symbol<'_, extern "C" fn() -> i32> =
        unsafe { lib.get(entry.as_bytes()) }.map_err(|e| format!("a biblioteca não exporta '{entry}': {e}"))?;
    let code = f();
    if code != 0 {
        // SAFETY: a `last_error` do esqueleto devolve um texto C que vale até a próxima chamada.
        if let Ok(last) = unsafe { lib.get::<extern "C" fn() -> *const std::ffi::c_char>(b"last_error") } {
            let ptr = last();
            if !ptr.is_null() {
                // SAFETY: o texto termina em zero (o `CString` do `aylis::library`).
                let text = unsafe { std::ffi::CStr::from_ptr(ptr) }.to_string_lossy().into_owned();
                if !text.is_empty() {
                    eprintln!("{entry}: {text}");
                }
            }
        }
    }
    Ok(code)
}

/// O `aylis-tool` que carrega a biblioteca: este processo, se for ele; senão o que está ao lado
/// do executável (a IDE) ou uma pasta acima (os testes, que rodam em `deps`).
pub fn tool_exe() -> Option<std::path::PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let name = format!("aylis-tool{}", std::env::consts::EXE_SUFFIX);
    if exe.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(&name)) {
        return Some(exe);
    }
    let dir = exe.parent()?;
    [dir.join(&name), dir.parent()?.join(&name)].into_iter().find(|p| p.is_file())
}
