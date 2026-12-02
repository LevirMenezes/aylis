//! O destino de soltura de arquivos do Windows (`IDropTarget`), no lugar do que o winit registra.
//!
//! O do winit manda um evento por arquivo e nenhum movimento durante o arrasto (o mouse está com
//! o programa de origem): a zona sob o mouse ficava parada onde o arrasto entrou, e N arquivos
//! viravam N `on_files_drop`. Este entrega a lista inteira de uma vez e a posição de cada
//! movimento.
//!
//! O OLE chama o destino na thread da tela, de dentro do laço de mensagens (fora do `App`): cada
//! chamada só anota o que houve e acorda o laço, e o `idle_work` entrega ao `Ui` ([`take`]).

use std::cell::{Cell, RefCell};

use aylis_core::Poster;
use windows::Win32::Foundation::{HWND, POINT, POINTL};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::Com::{DVASPECT_CONTENT, FORMATETC, IDataObject, TYMED_HGLOBAL};
use windows::Win32::System::Ole::{
    CF_HDROP, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_NONE, IDropTarget, IDropTarget_Impl, OleInitialize, RegisterDragDrop, ReleaseStgMedium, RevokeDragDrop,
};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
use windows_core::Ref;

/// O que aconteceu no arrasto sobre uma janela.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum DropKind {
    /// Os arquivos passando por cima, no ponto (a entrada e cada movimento).
    Hover(Vec<String>),
    /// Saíram da janela (ou o arrasto foi cancelado).
    Leave,
    /// Soltos, todos de uma vez.
    Drop(Vec<String>),
}

/// Um passo do arrasto: a janela (`HWND`), o ponto (pixels físicos a partir do canto da área
/// cliente) e o que houve.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DropEvent {
    pub hwnd: isize,
    pub at: (i32, i32),
    pub kind: DropKind,
}

thread_local! {
    /// Os passos anotados pelo destino e ainda não entregues ao `Ui`.
    static EVENTS: RefCell<Vec<DropEvent>> = const { RefCell::new(Vec::new()) };
}

/// Os passos do arrasto desde a última vez, na ordem.
pub(crate) fn take() -> Vec<DropEvent> {
    EVENTS.with(|e| std::mem::take(&mut *e.borrow_mut()))
}

/// Troca o destino de soltura do winit pelo nosso na janela. Sem ele, a janela fica com o do
/// winit (um evento por arquivo).
pub(crate) fn register(window: &winit::window::Window, poster: Poster) {
    let Some(hwnd) = crate::win32::hwnd_of(window) else { return };
    let target: IDropTarget = DropTarget::new(hwnd, Some(poster)).into();
    // SAFETY: a janela existe e é desta thread (a da tela, em que o winit já iniciou o OLE; o
    // `OleInitialize` de novo só soma uma referência). O winit tira o registro no `WM_DESTROY`,
    // e com ele a referência ao destino.
    unsafe {
        let _ = OleInitialize(None);
        let _ = RevokeDragDrop(hwnd);
        if let Err(e) = RegisterDragDrop(hwnd, &target) {
            eprintln!("aylis: o destino de soltura de arquivos não foi registrado: {e}");
        }
    }
}

#[windows_core::implement(IDropTarget)]
pub(crate) struct DropTarget {
    hwnd: isize,
    /// Acorda o laço a cada passo anotado (nos testes, sem laço, nada).
    poster: Option<Poster>,
    /// Os arquivos do arrasto em curso (vazia: o arrasto não traz arquivos).
    paths: RefCell<Vec<String>>,
    /// O último ponto anotado: o OLE repete o `DragOver` parado, e o repetido não vira passo.
    last: Cell<Option<(i32, i32)>>,
}

impl DropTarget {
    pub(crate) fn new(hwnd: HWND, poster: Option<Poster>) -> Self {
        Self { hwnd: hwnd.0 as isize, poster, paths: RefCell::new(Vec::new()), last: Cell::new(None) }
    }

    /// O ponto da tela na área cliente da janela.
    fn client(&self, pt: &POINTL) -> (i32, i32) {
        let mut p = POINT { x: pt.x, y: pt.y };
        // SAFETY: `p` vive até o fim da chamada; com a janela já destruída, o ponto fica como está.
        unsafe {
            let _ = ScreenToClient(HWND(self.hwnd as *mut _), &mut p);
        }
        (p.x, p.y)
    }

    fn note(&self, at: (i32, i32), kind: DropKind) {
        EVENTS.with(|e| e.borrow_mut().push(DropEvent { hwnd: self.hwnd, at, kind }));
        if let Some(p) = &self.poster {
            p.wake();
        }
    }

    /// O efeito que a origem vê: copiar (ou ligar, se ela não deixa copiar) quando há arquivos.
    /// Mover nunca: a origem apagaria o arquivo depois de soltar.
    fn effect(&self, effect: *mut DROPEFFECT) {
        if effect.is_null() {
            return;
        }
        // SAFETY: o OLE passa um ponteiro válido para o efeito, lido e escrito só nesta chamada.
        unsafe {
            let allowed = *effect;
            *effect = if self.paths.borrow().is_empty() {
                DROPEFFECT_NONE
            } else if allowed.0 & DROPEFFECT_COPY.0 != 0 {
                DROPEFFECT_COPY
            } else if allowed.0 & DROPEFFECT_LINK.0 != 0 {
                DROPEFFECT_LINK
            } else {
                DROPEFFECT_NONE
            };
        }
    }
}

impl IDropTarget_Impl for DropTarget_Impl {
    fn DragEnter(&self, data: Ref<IDataObject>, _keys: MODIFIERKEYS_FLAGS, pt: &POINTL, effect: *mut DROPEFFECT) -> windows_core::Result<()> {
        let paths = data.as_ref().map(paths_of).unwrap_or_default();
        let at = self.client(pt);
        self.last.set(Some(at));
        *self.paths.borrow_mut() = paths.clone();
        self.effect(effect);
        if !paths.is_empty() {
            self.note(at, DropKind::Hover(paths));
        }
        Ok(())
    }

    fn DragOver(&self, _keys: MODIFIERKEYS_FLAGS, pt: &POINTL, effect: *mut DROPEFFECT) -> windows_core::Result<()> {
        self.effect(effect);
        let at = self.client(pt);
        if self.last.replace(Some(at)) != Some(at) && !self.paths.borrow().is_empty() {
            let paths = self.paths.borrow().clone();
            self.note(at, DropKind::Hover(paths));
        }
        Ok(())
    }

    fn DragLeave(&self) -> windows_core::Result<()> {
        let had = !std::mem::take(&mut *self.paths.borrow_mut()).is_empty();
        if had {
            self.note(self.last.get().unwrap_or_default(), DropKind::Leave);
        }
        self.last.set(None);
        Ok(())
    }

    fn Drop(&self, data: Ref<IDataObject>, _keys: MODIFIERKEYS_FLAGS, pt: &POINTL, effect: *mut DROPEFFECT) -> windows_core::Result<()> {
        let mut paths = data.as_ref().map(paths_of).unwrap_or_default();
        if paths.is_empty() {
            paths = self.paths.borrow().clone();
        }
        *self.paths.borrow_mut() = paths.clone();
        self.effect(effect);
        self.paths.borrow_mut().clear();
        self.last.set(None);
        if !paths.is_empty() {
            self.note(self.client(pt), DropKind::Drop(paths));
        }
        Ok(())
    }
}

/// Os caminhos (`CF_HDROP`) que o objeto arrastado traz; nenhum se não traz arquivos.
pub(crate) fn paths_of(data: &IDataObject) -> Vec<String> {
    let format = FORMATETC { cfFormat: CF_HDROP.0, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
    let mut paths = Vec::new();
    // SAFETY: o `GetData` devolve um `STGMEDIUM` com o `HGLOBAL` de um `DROPFILES` (o formato
    // pedido), lido pelo `DragQueryFileW` com buffers do tamanho que ele mesmo informa, e
    // liberado no fim pelo `ReleaseStgMedium`.
    unsafe {
        let Ok(mut medium) = data.GetData(&format) else { return paths };
        if medium.tymed == TYMED_HGLOBAL.0 as u32 {
            let hdrop = HDROP(medium.u.hGlobal.0);
            let count = DragQueryFileW(hdrop, u32::MAX, None);
            for i in 0..count {
                let len = DragQueryFileW(hdrop, i, None) as usize;
                let mut buffer = vec![0u16; len + 1];
                let got = DragQueryFileW(hdrop, i, Some(&mut buffer)) as usize;
                paths.push(String::from_utf16_lossy(&buffer[..got.min(len)]));
            }
        }
        ReleaseStgMedium(&mut medium);
    }
    paths
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Foundation::{GlobalFree, HGLOBAL};
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, STGMEDIUM, STGMEDIUM_0};
    use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
    use windows::Win32::UI::Shell::{DROPFILES, SHCreateDataObject};

    /// Um objeto arrastado com os arquivos, como o Explorer entrega (`CF_HDROP`).
    fn data_with(paths: &[&str]) -> IDataObject {
        let mut wide: Vec<u16> = Vec::new();
        for p in paths {
            wide.extend(p.encode_utf16());
            wide.push(0);
        }
        wide.push(0);
        let header = std::mem::size_of::<DROPFILES>();
        // SAFETY: o bloco tem o cabeçalho e a lista dupla-terminada em zero, escritos dentro do
        // tamanho alocado; o objeto de dados fica com o bloco (`fRelease`).
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let memory: HGLOBAL = GlobalAlloc(GMEM_MOVEABLE, header + wide.len() * 2).expect("memória");
            let ptr = GlobalLock(memory);
            let files = DROPFILES { pFiles: header as u32, fWide: true.into(), ..Default::default() };
            std::ptr::write(ptr.cast::<DROPFILES>(), files);
            std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr.cast::<u8>().add(header).cast::<u16>(), wide.len());
            let _ = GlobalUnlock(memory);
            let data: IDataObject = SHCreateDataObject(None, None, None).expect("objeto de dados");
            let format = FORMATETC { cfFormat: CF_HDROP.0, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
            let medium = STGMEDIUM { tymed: TYMED_HGLOBAL.0 as u32, u: STGMEDIUM_0 { hGlobal: memory }, pUnkForRelease: Default::default() };
            if let Err(e) = data.SetData(&format, &medium, true) {
                let _ = GlobalFree(Some(memory));
                panic!("SetData: {e}");
            }
            data
        }
    }

    fn at(x: i32, y: i32) -> POINTL {
        POINTL { x, y }
    }

    /// A soltura chega inteira num passo só, com todos os arquivos, e cada movimento no meio
    /// leva o ponto novo (o destino do winit mandava um evento por arquivo e nenhum movimento).
    #[test]
    fn the_drop_target_hands_over_all_files_at_once_and_follows_the_mouse() {
        let _ = take();
        let data = data_with(&[r"C:\pasta\um.txt", r"C:\pasta\dois.png", r"C:\pasta\três.pdf"]);
        let paths: Vec<String> = [r"C:\pasta\um.txt", r"C:\pasta\dois.png", r"C:\pasta\três.pdf"].map(String::from).to_vec();
        assert_eq!(paths_of(&data), paths);
        // Sem janela (`HWND` nulo): o `ScreenToClient` falha e o ponto fica o da tela.
        let target: IDropTarget = DropTarget::new(HWND::default(), None).into();
        let mut effect = DROPEFFECT_COPY | DROPEFFECT_LINK | windows::Win32::System::Ole::DROPEFFECT_MOVE;
        // SAFETY: o efeito vive até o fim de cada chamada.
        unsafe {
            target.DragEnter(&data, MODIFIERKEYS_FLAGS(0), at(10, 20), &mut effect).unwrap();
            assert_eq!(effect, DROPEFFECT_COPY, "copiar, nunca mover");
            target.DragOver(MODIFIERKEYS_FLAGS(0), at(10, 20), &mut effect).unwrap();
            target.DragOver(MODIFIERKEYS_FLAGS(0), at(30, 45), &mut effect).unwrap();
            target.Drop(&data, MODIFIERKEYS_FLAGS(0), at(31, 46), &mut effect).unwrap();
        }
        let kinds: Vec<((i32, i32), DropKind)> = take().into_iter().map(|e| (e.at, e.kind)).collect();
        assert_eq!(
            kinds,
            vec![((10, 20), DropKind::Hover(paths.clone())), ((30, 45), DropKind::Hover(paths.clone())), ((31, 46), DropKind::Drop(paths))],
            "o parado não repete; a soltura é uma só"
        );
    }

    /// O arrasto sem arquivos (um texto) não vira passo nem aceita, e o cancelado avisa a saída.
    #[test]
    fn a_drag_without_files_is_refused_and_a_cancelled_one_leaves() {
        let _ = take();
        let target: IDropTarget = DropTarget::new(HWND::default(), None).into();
        // SAFETY: como acima.
        unsafe {
            let empty: IDataObject = SHCreateDataObject(None, None, None).expect("objeto de dados");
            let mut effect = DROPEFFECT_COPY;
            target.DragEnter(&empty, MODIFIERKEYS_FLAGS(0), at(1, 1), &mut effect).unwrap();
            assert_eq!(effect, DROPEFFECT_NONE);
            target.DragLeave().unwrap();
            assert!(take().is_empty());
            let data = data_with(&[r"C:\a.txt"]);
            let mut effect = DROPEFFECT_COPY;
            target.DragEnter(&data, MODIFIERKEYS_FLAGS(0), at(5, 6), &mut effect).unwrap();
            target.DragLeave().unwrap();
        }
        let kinds: Vec<DropKind> = take().into_iter().map(|e| e.kind).collect();
        assert_eq!(kinds, vec![DropKind::Hover(vec![r"C:\a.txt".into()]), DropKind::Leave]);
    }
}
