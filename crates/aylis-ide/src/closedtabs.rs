//! As abas fechadas, para o Ctrl+Shift+T reabrir (a mais recente primeiro), como nos navegadores
//! e no VS Code. Guarda o arquivo de cada uma: o form (`.json`) ou o fonte do editor de código.
//! Fica numa lista da thread da interface porque o editor de código fecha as abas dele sem o
//! `State` da IDE; trocar de projeto limpa a lista.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};

use aylis_core::Ui;

use crate::app::Ids;
use crate::state::Shared;

/// Quantas abas fechadas ficam guardadas.
const LIMIT: usize = 50;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Closed {
    Form(PathBuf),
    Code(PathBuf),
}

thread_local! {
    static CLOSED: RefCell<Vec<Closed>> = const { RefCell::new(Vec::new()) };
    /// Fechando sem guardar (o código que sai junto com o form dele).
    static QUIET: Cell<bool> = const { Cell::new(false) };
}

/// Anota uma aba que acabou de fechar (a mesma de novo sobe para o topo).
pub fn push(closed: Closed) {
    if QUIET.with(Cell::get) {
        return;
    }
    CLOSED.with(|c| {
        let mut list = c.borrow_mut();
        list.retain(|x| *x != closed);
        list.push(closed);
        if list.len() > LIMIT {
            list.remove(0);
        }
    });
}

/// Fecha o que `f` fechar sem anotar (o fonte que sai junto com o form: reabrir o form basta).
pub fn quietly<R>(f: impl FnOnce() -> R) -> R {
    let before = QUIET.with(|q| q.replace(true));
    let result = f();
    QUIET.with(|q| q.set(before));
    result
}

/// Tira a aba fechada mais recente.
pub fn pop() -> Option<Closed> {
    CLOSED.with(|c| c.borrow_mut().pop())
}

/// Tira o fonte fechado mais recente (a janela de código de fora só reabre fontes).
pub fn pop_code() -> Option<PathBuf> {
    CLOSED.with(|c| {
        let mut list = c.borrow_mut();
        let i = list.iter().rposition(|x| matches!(x, Closed::Code(_)))?;
        match list.remove(i) {
            Closed::Code(file) => Some(file),
            Closed::Form(_) => None,
        }
    })
}

/// Esquece todas (ao trocar de projeto: as abas eram do outro).
pub fn clear() {
    CLOSED.with(|c| c.borrow_mut().clear());
}

/// Quantas estão guardadas.
pub fn len() -> usize {
    CLOSED.with(|c| c.borrow().len())
}

/// Reabre a aba fechada mais recente (Ctrl+Shift+T). A que não abre mais (o arquivo saiu do
/// disco) deixa o erro na barra de status.
pub fn reopen(ui: &mut Ui, state: &Shared, _ids: &Ids) {
    match pop() {
        Some(Closed::Form(path)) => {
            crate::actions::open_form_path(state, &path);
            // A aba do form volta no designer (é o que se fechou).
            state.borrow_mut().code_view = false;
        }
        Some(Closed::Code(file)) => reopen_code(ui, state, &file),
        None => state.borrow_mut().status = "Nenhuma aba fechada para reabrir".into(),
    }
}

fn reopen_code(ui: &mut Ui, state: &Shared, file: &Path) {
    if let Err(e) = crate::codewindow::open(ui, file, 0) {
        state.borrow_mut().status = format!("⚠ {e}");
    }
}
