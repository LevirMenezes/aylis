//! O AppUserModelID do processo no Windows (`publish.windows.app_user_model_id`): posto antes da
//! primeira janela, para a barra de tarefas agrupar o app com o atalho do instalador (que leva o
//! mesmo id) e as notificações aparecerem com o nome dele.

/// Põe no processo o id que a partida guardou ([`aylis_core::providers::app_user_model_id`]).
/// Sem id, não faz nada (o Windows deriva do executável).
#[cfg(windows)]
pub(crate) fn apply() {
    let Some(id) = aylis_core::providers::app_user_model_id() else { return };
    let id = windows::core::HSTRING::from(id);
    // SAFETY: o texto é um HSTRING válido durante a chamada (terminado em zero), e a função só
    // copia o id para o processo.
    let _ = unsafe { windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(&id) };
}

/// Nos outros sistemas não há o que pôr.
#[cfg(not(windows))]
pub(crate) fn apply() {}
