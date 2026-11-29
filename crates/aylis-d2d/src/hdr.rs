//! O que o monitor de uma janela diz sobre o HDR: se está ligado (o espaço de cor da saída do
//! DXGI é o PQ, `G2084`), o brilho máximo e o branco do SDR que o usuário escolheu nas
//! configurações do Windows ("Brilho do conteúdo SDR"). Sem HDR, o branco é o de 80 nits e
//! não há folga acima dele.

use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Gdi::*;
use windows_core::Interface;

/// O HDR de um monitor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct HdrInfo {
    /// O branco do SDR em múltiplos de 80 nits (o 1,0 do scRGB): onde os controles ficam.
    pub(crate) white: f32,
    /// Quantas vezes o brilho máximo passa do branco (1,0: sem HDR).
    pub(crate) headroom: f32,
}

impl Default for HdrInfo {
    fn default() -> Self {
        Self { white: 1.0, headroom: 1.0 }
    }
}

/// O HDR do monitor `monitor`.
pub(crate) fn info(monitor: HMONITOR) -> HdrInfo {
    let Some((hdr, max_nits)) = output_of(monitor) else { return HdrInfo::default() };
    if !hdr {
        return HdrInfo::default();
    }
    let white_nits = sdr_white_nits(monitor).unwrap_or(80.0).max(1.0);
    HdrInfo { white: white_nits / 80.0, headroom: (max_nits / white_nits).max(1.0) }
}

/// A saída do DXGI de `monitor`: se está em HDR e o brilho máximo (nits).
fn output_of(monitor: HMONITOR) -> Option<(bool, f32)> {
    // SAFETY: chamadas COM do DXGI que só leem; as descrições são locais.
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
        let mut a = 0;
        while let Ok(adapter) = factory.EnumAdapters1(a) {
            let mut o = 0;
            while let Ok(output) = adapter.EnumOutputs(o) {
                if let Ok(o6) = output.cast::<IDXGIOutput6>() {
                    if let Ok(d) = o6.GetDesc1() {
                        if d.Monitor == monitor {
                            return Some((d.ColorSpace == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020, d.MaxLuminance));
                        }
                    }
                }
                o += 1;
            }
            a += 1;
        }
        None
    }
}

/// O "Brilho do conteúdo SDR" do monitor, em nits (`DisplayConfigGetDeviceInfo`).
fn sdr_white_nits(monitor: HMONITOR) -> Option<f32> {
    // SAFETY: chamadas do Win32 com estruturas locais, do tamanho que elas informam.
    unsafe {
        let mut mi = MONITORINFOEXW::default();
        mi.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if !GetMonitorInfoW(monitor, &mut mi as *mut MONITORINFOEXW as *mut MONITORINFO).as_bool() {
            return None;
        }
        let gdi = &mi.szDevice;
        let (mut paths, mut modes) = (0u32, 0u32);
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut paths, &mut modes) != ERROR_SUCCESS {
            return None;
        }
        let mut path_list = vec![DISPLAYCONFIG_PATH_INFO::default(); paths as usize];
        let mut mode_list = vec![DISPLAYCONFIG_MODE_INFO::default(); modes as usize];
        if QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut paths, path_list.as_mut_ptr(), &mut modes, mode_list.as_mut_ptr(), None) != ERROR_SUCCESS {
            return None;
        }
        for p in &path_list[..paths as usize] {
            let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
            source.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
            source.header.size = std::mem::size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32;
            source.header.adapterId = p.sourceInfo.adapterId;
            source.header.id = p.sourceInfo.id;
            if DisplayConfigGetDeviceInfo(&mut source.header) != 0 {
                continue;
            }
            if source.viewGdiDeviceName != *gdi {
                continue;
            }
            let mut white = DISPLAYCONFIG_SDR_WHITE_LEVEL::default();
            white.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL;
            white.header.size = std::mem::size_of::<DISPLAYCONFIG_SDR_WHITE_LEVEL>() as u32;
            white.header.adapterId = p.targetInfo.adapterId;
            white.header.id = p.targetInfo.id;
            if DisplayConfigGetDeviceInfo(&mut white.header) != 0 {
                return None;
            }
            // Em milésimos do branco de 80 nits.
            return Some(white.SDRWhiteLevel as f32 / 1000.0 * 80.0);
        }
        None
    }
}
