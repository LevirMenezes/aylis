//! Arrastar arquivos para fora da janela (o `Ui::begin_drag_files`): o arrasto do sistema
//! (`DoDragDrop`), que o Explorer, o e-mail e o navegador recebem.
//!
//! O objeto arrastado vem do próprio Shell (`IShellItemArray` → `IDataObject`), com o `CF_HDROP`
//! e os formatos que o Explorer espera; a origem ([`DropSource`]) solta quando o botão sobe e
//! cancela no Esc. O `DoDragDrop` roda o laço dele até soltar: o timer da janela acorda o laço do
//! app enquanto isso (o mesmo do arrasto da janela), e os vídeos e os timers continuam.

use windows::Win32::Foundation::{DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, HWND};
use windows::Win32::System::Com::IDataObject;
use windows::Win32::System::Ole::{DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DoDragDrop, IDropSource, IDropSource_Impl};
use windows::Win32::System::SystemServices::{MK_LBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{BHID_DataObject, ILCreateFromPathW, ILFree, IShellItemArray, SHCreateShellItemArrayFromIDLists};
use windows::core::{HRESULT, HSTRING};

#[windows_core::implement(IDropSource)]
struct DropSource;

impl IDropSource_Impl for DropSource_Impl {
    fn QueryContinueDrag(&self, escape: windows::core::BOOL, keys: MODIFIERKEYS_FLAGS) -> HRESULT {
        if escape.as_bool() {
            DRAGDROP_S_CANCEL
        } else if keys.0 & MK_LBUTTON.0 == 0 {
            DRAGDROP_S_DROP
        } else {
            HRESULT(0)
        }
    }

    fn GiveFeedback(&self, _effect: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

/// O `IDataObject` do Shell com os arquivos (`None` se algum caminho não existe).
fn data_object(paths: &[String]) -> Option<IDataObject> {
    let mut ids: Vec<*mut ITEMIDLIST> = Vec::new();
    for p in paths {
        // SAFETY: o caminho vai como texto terminado em zero (o `HSTRING`); o `ITEMIDLIST` criado é
        // liberado no fim com o `ILFree`.
        let id = unsafe { ILCreateFromPathW(&HSTRING::from(p.as_str())) };
        if id.is_null() {
            for id in ids {
                // SAFETY: criado acima pelo `ILCreateFromPathW`.
                unsafe { ILFree(Some(id)) };
            }
            return None;
        }
        ids.push(id);
    }
    let list: Vec<*const ITEMIDLIST> = ids.iter().map(|&p| p as *const _).collect();
    // SAFETY: os `ITEMIDLIST` vivem até o fim; o `IShellItemArray` guarda a cópia dele, e o
    // `BindToHandler` devolve o objeto de dados que o Shell monta para eles.
    let data = unsafe {
        let array: Option<IShellItemArray> = SHCreateShellItemArrayFromIDLists(&list).ok();
        let data = array.and_then(|a| a.BindToHandler::<_, IDataObject>(None, &BHID_DataObject).ok());
        for id in ids {
            ILFree(Some(id));
        }
        data
    };
    data
}

/// Arrasta `paths` da janela `hwnd` até soltar (ou cancelar). `true`: alguém aceitou.
pub(crate) fn drag(hwnd: isize, paths: &[String]) -> Result<bool, String> {
    let data = data_object(paths).ok_or_else(|| aylis_core::messages::t("Um dos arquivos a arrastar não existe."))?;
    let source: IDropSource = DropSource.into();
    let mut effect = DROPEFFECT(0);
    let window = HWND(hwnd as *mut _);
    crate::win32::keep_loop_awake(window, true);
    // SAFETY: o objeto de dados e a origem vivem até o fim; o `DoDragDrop` roda na thread da tela,
    // onde o OLE já foi iniciado (o destino de soltura da janela).
    let result = unsafe { DoDragDrop(&data, &source, DROPEFFECT_COPY | DROPEFFECT_LINK, &mut effect) };
    crate::win32::keep_loop_awake(window, false);
    Ok(result == DRAGDROP_S_DROP && effect.0 != 0)
}
