//! O áudio do Windows que o `cpal` não alcança: qual dispositivo é o padrão de cada papel
//! (o geral e o de comunicação, pelo `IMMDeviceEnumerator`) e o loopback por processo, que grava
//! o som do sistema sem o do próprio app (`loopback:exclude-self`, Windows 10 2004+).

use std::sync::atomic::Ordering;
use std::sync::{Arc, Condvar, Mutex};

use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0};
use windows::Win32::System::Com::{BLOB, CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree};
use windows::Win32::System::Threading::{CreateEventW, GetCurrentProcessId, WaitForSingleObject};
use windows::Win32::System::Variant::VT_BLOB;
use windows::core::{HRESULT, IUnknown, Interface, implement};

/// Os ids (o `IMMDevice::GetId`, o mesmo do `cpal`) do padrão geral e do padrão de
/// comunicação de um sentido (`capture`: entradas; senão, saídas).
pub(crate) fn default_endpoint_ids(capture: bool) -> (Option<String>, Option<String>) {
    // SAFETY: chamadas COM com os parâmetros válidos; a cadeia do id é liberada com o
    // CoTaskMemFree, como pede o GetId.
    unsafe {
        // Na thread da tela o COM já está em STA: o erro de modo é esperado e o COM vale.
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(enumerator) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { return (None, None) };
        let flow = if capture { eCapture } else { eRender };
        let id_of = |role| -> Option<String> {
            let device = enumerator.GetDefaultAudioEndpoint(flow, role).ok()?;
            let raw = device.GetId().ok()?;
            let text = raw.to_string().ok();
            CoTaskMemFree(Some(raw.0 as *const _));
            text
        };
        (id_of(eConsole), id_of(eCommunications))
    }
}

/// Avisa quando a ativação assíncrona terminou.
#[implement(IActivateAudioInterfaceCompletionHandler)]
struct Activated(Arc<(Mutex<bool>, Condvar)>);

impl IActivateAudioInterfaceCompletionHandler_Impl for Activated_Impl {
    fn ActivateCompleted(&self, _: windows::core::Ref<IActivateAudioInterfaceAsyncOperation>) -> windows::core::Result<()> {
        let (done, signal) = &*self.0;
        if let Ok(mut d) = done.lock() {
            *d = true;
        }
        signal.notify_all();
        Ok(())
    }
}

/// A taxa e os canais pedidos ao loopback por processo (ele não tem formato próprio: o
/// sistema converte para o pedido).
pub(crate) const PROCESS_LOOPBACK_RATE: u32 = 48_000;
pub(crate) const PROCESS_LOOPBACK_CHANNELS: u16 = 2;

/// Abre o cliente de áudio que grava tudo o que toca no sistema menos a árvore de processos
/// deste app.
fn open_process_loopback() -> Result<IAudioClient, String> {
    let mut params = AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
            ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                // SAFETY: sem parâmetros; só lê o id do processo.
                TargetProcessId: unsafe { GetCurrentProcessId() },
                ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE,
            },
        },
    };
    // Sem o `Drop` do PROPVARIANT: ele chamaria o PropVariantClear, que libera o blob com o
    // CoTaskMemFree, e o blob é desta pilha.
    let variant = std::mem::ManuallyDrop::new(PROPVARIANT {
        Anonymous: PROPVARIANT_0 {
            Anonymous: std::mem::ManuallyDrop::new(PROPVARIANT_0_0 {
                vt: VT_BLOB,
                Anonymous: PROPVARIANT_0_0_0 {
                    blob: BLOB { cbSize: std::mem::size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32, pBlobData: (&raw mut params).cast() },
                },
                ..Default::default()
            }),
        },
    });
    let state = Arc::new((Mutex::new(false), Condvar::new()));
    let handler: IActivateAudioInterfaceCompletionHandler = Activated(state.clone()).into();
    // SAFETY: o PROPVARIANT e o blob (`params`) vivem até a ativação terminar (esperada logo
    // abaixo); o PROPVARIANT não é liberado com PropVariantClear (o blob é nosso, na pilha).
    let operation = unsafe {
        ActivateAudioInterfaceAsync(VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, &IAudioClient::IID, Some(&*variant as *const PROPVARIANT), &handler)
            .map_err(|e| format!("loopback sem o app: {e}"))?
    };
    {
        let (done, signal) = &*state;
        let mut d = done.lock().map_err(|e| e.to_string())?;
        while !*d {
            let (next, timeout) = signal.wait_timeout(d, std::time::Duration::from_secs(5)).map_err(|e| e.to_string())?;
            d = next;
            if timeout.timed_out() {
                return Err("loopback sem o app: o sistema não respondeu".into());
            }
        }
    }
    let mut result = HRESULT(0);
    let mut unknown: Option<IUnknown> = None;
    // SAFETY: a operação terminou (o aviso chegou); os dois ponteiros de saída são locais.
    unsafe { operation.GetActivateResult(&mut result, &mut unknown) }.map_err(|e| format!("loopback sem o app: {e}"))?;
    result.ok().map_err(|e| format!("loopback sem o app (Windows 10 2004 ou mais novo): {e}"))?;
    unknown.ok_or("loopback sem o app: sem cliente")?.cast::<IAudioClient>().map_err(|e| e.to_string())
}

/// A thread da entrada `loopback:exclude-self`: abre o loopback por processo e entrega cada
/// bloco a `take` (48 kHz, estéreo) até `quit`.
pub(crate) fn run_process_loopback(
    quit: &std::sync::atomic::AtomicBool,
    ready: &std::sync::mpsc::Sender<Result<(), String>>,
    take: &mut dyn FnMut(&mut dyn Iterator<Item = f32>),
) {
    // SAFETY: COM nesta thread (a da entrada, só dela).
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let client = match open_process_loopback() {
        Ok(c) => c,
        Err(e) => {
            let _ = ready.send(Err(e));
            return;
        }
    };
    let channels = PROCESS_LOOPBACK_CHANNELS;
    let format = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: channels,
        nSamplesPerSec: PROCESS_LOOPBACK_RATE,
        nAvgBytesPerSec: PROCESS_LOOPBACK_RATE * u32::from(channels) * 2,
        nBlockAlign: channels * 2,
        wBitsPerSample: 16,
        cbSize: 0,
    };
    // SAFETY: as chamadas do IAudioClient/IAudioCaptureClient seguem a ordem documentada
    // (Initialize, SetEventHandle, GetService, Start); o buffer de GetBuffer só é lido entre
    // ele e o ReleaseBuffer, com `frames * canais` amostras de 16 bits.
    unsafe {
        let flags = AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_EVENTCALLBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM;
        if let Err(e) = client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 2_000_000, 0, &format, None) {
            let _ = ready.send(Err(format!("loopback sem o app: {e}")));
            return;
        }
        let Ok(event) = CreateEventW(None, false, false, None) else {
            let _ = ready.send(Err("loopback sem o app: sem evento".into()));
            return;
        };
        let capture = match client.SetEventHandle(event).and_then(|_| client.GetService::<IAudioCaptureClient>()) {
            Ok(c) => c,
            Err(e) => {
                let _ = CloseHandle(event);
                let _ = ready.send(Err(format!("loopback sem o app: {e}")));
                return;
            }
        };
        if let Err(e) = client.Start() {
            let _ = CloseHandle(event);
            let _ = ready.send(Err(format!("loopback sem o app: {e}")));
            return;
        }
        let _ = ready.send(Ok(()));
        let mut block: Vec<f32> = Vec::new();
        while !quit.load(Ordering::Relaxed) {
            // O aviso do sistema, ou de 20 em 20 ms (o loopback por processo às vezes não avisa).
            let _ = WaitForSingleObject(event, 20) == WAIT_OBJECT_0;
            while capture.GetNextPacketSize().is_ok_and(|n| n > 0) {
                let mut data = std::ptr::null_mut();
                let mut frames = 0u32;
                let mut buffer_flags = 0u32;
                if capture.GetBuffer(&mut data, &mut frames, &mut buffer_flags, None, None).is_err() {
                    break;
                }
                let count = frames as usize * channels as usize;
                block.clear();
                if buffer_flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                    block.resize(count, 0.0);
                } else {
                    let samples = std::slice::from_raw_parts(data.cast::<i16>(), count);
                    block.extend(samples.iter().map(|&s| f32::from(s) / f32::from(i16::MAX)));
                }
                let _ = capture.ReleaseBuffer(frames);
                take(&mut block.iter().copied());
            }
        }
        let _ = client.Stop();
        let _ = CloseHandle(event);
    }
}
