//! Os projetos de biblioteca (`kind: library`): a DLL (`.so`, `.dylib`) que outro programa
//! carrega e chama pelo nome das funções exportadas. O que atravessa a fronteira segue as
//! regras da API C do Aylis (`aylis-capi`): números e textos C (UTF-8, terminados em zero), sem
//! pânico nem erro de Rust do outro lado.
//!
//! ```ignore
//! #[unsafe(no_mangle)]
//! pub extern "C" fn show_main_form() -> i32 {
//!     aylis::library::call(|| app()?.run())
//! }
//! ```
//!
//! Limite: a janela do Aylis usa o laço de eventos da thread principal do processo, e só um
//! por processo; o hospedeiro chama a função que mostra um form da thread principal, uma vez
//! por execução (as outras funções exportadas valem quantas vezes quiser).

use std::cell::RefCell;
use std::ffi::{CString, c_char};

use crate::Error;

thread_local! {
    /// A mensagem do último erro de [`call`] nesta thread, para o [`last_error`].
    static LAST_ERROR: RefCell<CString> = RefCell::new(CString::default());
}

/// Roda `f` para uma função exportada: devolve 0 quando deu certo e 1 com erro ou pânico (que
/// não atravessam a fronteira: um pânico que chega ao C é comportamento indefinido). A mensagem
/// fica no [`last_error`].
pub fn call(f: impl FnOnce() -> Result<(), Error>) -> i32 {
    let (failed, message) = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(Ok(())) => (false, String::new()),
        Ok(Err(e)) => (true, e.to_string()),
        Err(payload) => (true, format!("pânico: {}", aylis_core::exception::panic_message(payload.as_ref()))),
    };
    set_last_error(&message);
    i32::from(failed)
}

/// Guarda a mensagem do último erro desta thread (vazia: nenhum).
pub fn set_last_error(message: &str) {
    let text = CString::new(message.replace('\0', " ")).unwrap_or_default();
    LAST_ERROR.with(|e| *e.borrow_mut() = text);
}

/// A mensagem do último erro de [`call`] nesta thread, em UTF-8 terminada em zero (vazia quando
/// deu certo). Vale até a próxima chamada; o hospedeiro copia se precisar guardar.
pub fn last_error() -> *const c_char {
    LAST_ERROR.with(|e| e.borrow().as_ptr())
}
