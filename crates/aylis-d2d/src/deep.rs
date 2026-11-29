//! A saída de 10 bits e a HDR (`color_output = deep` e `hdr`).
//!
//! **10 bits:** o Direct2D não desenha num alvo de 10 bits (`R10G10B10A2`, conferido em 29/11:
//! "o formato de pixels do bitmap não tem suporte"), mas desenha num de 16 bits inteiros
//! (`R16G16B16A16_UNORM`), com os mesmos valores do de 8 bits e mais precisão. O quadro guardado
//! fica nesse formato, e um shader do Aylis copia as áreas que mudaram para o buffer de trás da
//! swap chain de 10 bits, ponto a ponto (`Load`, sem filtro).
//!
//! **HDR:** a swap chain é de meia precisão em scRGB (linear, 1,0 = 80 nits). O quadro guardado
//! também é de meia precisão, mas com os valores de sempre (o sRGB que o Direct2D desenha), que
//! podem passar de 1,0 (o que é mais claro que o branco). Na cópia, o shader passa cada valor
//! para linear e multiplica pelo branco do SDR do sistema (`white`, em múltiplos de 80 nits):
//! os controles saem no mesmo brilho dos outros programas. O que chega em linear (o vídeo HDR,
//! [`aylis_core::SurfaceColor::LinearScrgb`]) faz o caminho inverso antes de ser desenhado
//! ([`Encoder`]), e o que passava do branco continua passando.

use std::sync::OnceLock;

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D::Fxc::{D3DCOMPILE_OPTIMIZATION_LEVEL3, D3DCompile};
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows_core::{Interface, Result, s};

/// Qual saída: a de 10 bits ou a HDR.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Deep,
    Hdr,
}

impl Kind {
    /// O formato do quadro guardado.
    pub(crate) fn frame_format(self) -> DXGI_FORMAT {
        match self {
            Kind::Deep => DXGI_FORMAT_R16G16B16A16_UNORM,
            Kind::Hdr => DXGI_FORMAT_R16G16B16A16_FLOAT,
        }
    }

    /// O formato da swap chain.
    pub(crate) fn swap_format(self) -> DXGI_FORMAT {
        match self {
            Kind::Deep => DXGI_FORMAT_R10G10B10A2_UNORM,
            Kind::Hdr => DXGI_FORMAT_R16G16B16A16_FLOAT,
        }
    }

    /// Bits por cor na saída.
    pub(crate) fn bits(self) -> u32 {
        match self {
            Kind::Deep => 10,
            Kind::Hdr => 16,
        }
    }
}

const SOURCE: &str = r#"
Texture2D<float4> frame : register(t0);
cbuffer Params : register(b0) { float white; float3 pad; };

float4 vs_main(uint id : SV_VertexID) : SV_Position {
    // Um triângulo que cobre a tela toda; o scissor recorta a área.
    float2 uv = float2((id << 1) & 2, id & 2);
    return float4(uv * float2(2, -2) + float2(-1, 1), 0, 1);
}

// A curva do sRGB, valendo também acima de 1 e abaixo de 0 (o scRGB estendido).
float3 to_linear(float3 v) {
    float3 a = abs(v);
    float3 lin = a <= 0.04045 ? a / 12.92 : pow((a + 0.055) / 1.055, 2.4);
    return sign(v) * lin;
}

float3 to_encoded(float3 v) {
    float3 a = abs(v);
    float3 enc = a <= 0.0031308 ? a * 12.92 : 1.055 * pow(a, 1.0 / 2.4) - 0.055;
    return sign(v) * enc;
}

// 10 bits: a cópia como está.
float4 ps_copy(float4 pos : SV_Position) : SV_Target {
    return frame.Load(int3(pos.xy, 0));
}

// HDR: do quadro (sRGB, alfa pré-multiplicado) para o scRGB linear no branco do SDR.
float4 ps_hdr(float4 pos : SV_Position) : SV_Target {
    float4 c = frame.Load(int3(pos.xy, 0));
    float3 rgb = c.a > 0 ? c.rgb / c.a : float3(0, 0, 0);
    return float4(to_linear(rgb) * white * c.a, c.a);
}

// O caminho inverso, para o que chega em linear (o vídeo HDR).
float4 ps_encode(float4 pos : SV_Position) : SV_Target {
    float4 c = frame.Load(int3(pos.xy, 0));
    return float4(to_encoded(c.rgb / white), c.a);
}
"#;

fn compile(entry: windows_core::PCSTR, target: windows_core::PCSTR) -> Option<Vec<u8>> {
    let mut code = None;
    let mut errors = None;
    // SAFETY: o texto e os ponteiros de saída vivem até a volta; o blob devolvido é lido pelo
    // tamanho que ele mesmo informa.
    unsafe {
        let done = D3DCompile(SOURCE.as_ptr().cast(), SOURCE.len(), s!("deep.hlsl"), None, None, entry, target, D3DCOMPILE_OPTIMIZATION_LEVEL3, 0, &mut code, Some(&mut errors));
        if done.is_err() {
            if let Some(e) = errors {
                let text = std::slice::from_raw_parts(e.GetBufferPointer() as *const u8, e.GetBufferSize());
                eprintln!("aylis-d2d: o shader da saída de 10 bits e HDR não compilou: {}", String::from_utf8_lossy(text));
            }
            return None;
        }
        let code: ID3DBlob = code?;
        Some(std::slice::from_raw_parts(code.GetBufferPointer() as *const u8, code.GetBufferSize()).to_vec())
    }
}

/// O código do vértice e dos três pixels, compilado uma vez no processo.
struct Code {
    vs: Vec<u8>,
    copy: Vec<u8>,
    hdr: Vec<u8>,
    encode: Vec<u8>,
}

fn bytecode() -> Option<&'static Code> {
    static CODE: OnceLock<Option<Code>> = OnceLock::new();
    CODE.get_or_init(|| {
        Some(Code {
            vs: compile(s!("vs_main"), s!("vs_4_0"))?,
            copy: compile(s!("ps_copy"), s!("ps_4_0"))?,
            hdr: compile(s!("ps_hdr"), s!("ps_4_0"))?,
            encode: compile(s!("ps_encode"), s!("ps_4_0"))?,
        })
    })
    .as_ref()
}

fn fail() -> windows_core::Error {
    windows_core::Error::from(windows::Win32::Foundation::E_FAIL)
}

/// As peças comuns das duas passadas: os shaders, o *scissor* e os parâmetros.
struct Pass {
    context: ID3D11DeviceContext,
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    rasterizer: ID3D11RasterizerState,
    params: ID3D11Buffer,
}

impl Pass {
    fn new(device: &ID3D11Device, pixel: &[u8]) -> Result<Self> {
        let code = bytecode().ok_or_else(fail)?;
        // SAFETY: chamadas COM do Direct3D com descrições locais; os ponteiros de saída são
        // locais.
        unsafe {
            let mut vs = None;
            device.CreateVertexShader(&code.vs, None, Some(&mut vs))?;
            let mut ps = None;
            device.CreatePixelShader(pixel, None, Some(&mut ps))?;
            let mut rasterizer = None;
            let rd = D3D11_RASTERIZER_DESC { FillMode: D3D11_FILL_SOLID, CullMode: D3D11_CULL_NONE, ScissorEnable: true.into(), DepthClipEnable: true.into(), ..Default::default() };
            device.CreateRasterizerState(&rd, Some(&mut rasterizer))?;
            let bd = D3D11_BUFFER_DESC { ByteWidth: 16, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() };
            let mut params = None;
            device.CreateBuffer(&bd, None, Some(&mut params))?;
            Ok(Self {
                context: device.GetImmediateContext()?,
                vs: vs.ok_or_else(fail)?,
                ps: ps.ok_or_else(fail)?,
                rasterizer: rasterizer.ok_or_else(fail)?,
                params: params.ok_or_else(fail)?,
            })
        }
    }

    /// Desenha `source` em `target` (de `size`), só em `rects`, com o branco `white`.
    fn run(&self, source: &ID3D11ShaderResourceView, target: &ID3D11RenderTargetView, size: (u32, u32), rects: &[RECT], white: f32) {
        // SAFETY: chamadas COM do Direct3D no contexto imediato, com objetos vivos; o estado
        // que a passada liga é desligado no fim (o Direct2D liga o dele a cada desenho).
        unsafe {
            let c = &self.context;
            let values = [white, 0.0, 0.0, 0.0];
            c.UpdateSubresource(&self.params, 0, None, values.as_ptr().cast(), 0, 0);
            c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            c.IASetInputLayout(None);
            c.VSSetShader(&self.vs, None);
            c.PSSetShader(&self.ps, None);
            c.PSSetConstantBuffers(0, Some(&[Some(self.params.clone())]));
            c.PSSetShaderResources(0, Some(&[Some(source.clone())]));
            c.RSSetState(&self.rasterizer);
            c.OMSetBlendState(None, None, u32::MAX);
            c.OMSetRenderTargets(Some(&[Some(target.clone())]), None);
            let viewport = D3D11_VIEWPORT { TopLeftX: 0.0, TopLeftY: 0.0, Width: size.0 as f32, Height: size.1 as f32, MinDepth: 0.0, MaxDepth: 1.0 };
            c.RSSetViewports(Some(&[viewport]));
            for r in rects {
                c.RSSetScissorRects(Some(&[*r]));
                c.Draw(3, 0);
            }
            c.PSSetShaderResources(0, Some(&[None]));
            c.OMSetRenderTargets(None, None);
        }
    }
}

fn texture(device: &ID3D11Device, size: (u32, u32), format: DXGI_FORMAT) -> Result<ID3D11Texture2D> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: size.0.max(1),
        Height: size.1.max(1),
        MipLevels: 1,
        ArraySize: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
        CPUAccessFlags: 0,
        MiscFlags: 0,
    };
    let mut t = None;
    // SAFETY: descrição local; o ponteiro de saída é local.
    unsafe { device.CreateTexture2D(&desc, None, Some(&mut t))? };
    t.ok_or_else(fail)
}

fn views(device: &ID3D11Device, source: &ID3D11Texture2D) -> Result<ID3D11ShaderResourceView> {
    let mut v = None;
    // SAFETY: textura viva; o ponteiro de saída é local.
    unsafe { device.CreateShaderResourceView(source, None, Some(&mut v))? };
    v.ok_or_else(fail)
}

fn target_view(device: &ID3D11Device, target: &ID3D11Texture2D) -> Result<ID3D11RenderTargetView> {
    let mut v = None;
    // SAFETY: textura viva; o ponteiro de saída é local.
    unsafe { device.CreateRenderTargetView(target, None, Some(&mut v))? };
    v.ok_or_else(fail)
}

/// O quadro guardado (de 16 bits ou de meia precisão) e o que leva dele ao buffer de trás.
pub(crate) struct Deep {
    pub(crate) kind: Kind,
    pass: Pass,
    /// O quadro guardado (a textura do `frame` da `Swap`) e a vista dele para o shader.
    pub(crate) frame: ID3D11Texture2D,
    view: ID3D11ShaderResourceView,
    /// O buffer de trás, como alvo do shader.
    back: ID3D11RenderTargetView,
    size: (u32, u32),
    /// O branco do SDR em múltiplos de 80 nits (a HDR; na de 10 bits não conta).
    pub(crate) white: f32,
}

impl Deep {
    /// Cria o quadro de `size` e liga o buffer de trás `back` da swap chain.
    pub(crate) fn new(device: &ID3D11Device, back: &ID3D11Texture2D, size: (u32, u32), kind: Kind) -> Result<Self> {
        let code = bytecode().ok_or_else(fail)?;
        let pass = Pass::new(device, if kind == Kind::Hdr { &code.hdr } else { &code.copy })?;
        let frame = texture(device, size, kind.frame_format())?;
        Ok(Self { kind, pass, view: views(device, &frame)?, frame, back: target_view(device, back)?, size, white: 1.0 })
    }

    /// Leva `rects` (pixels; `None`: tudo) do quadro para o buffer de trás. Fora do
    /// `BeginDraw` do Direct2D (ele já mandou os comandos para o mesmo contexto do Direct3D).
    pub(crate) fn copy(&self, rects: Option<&[RECT]>) {
        let whole = [RECT { left: 0, top: 0, right: self.size.0 as i32, bottom: self.size.1 as i32 }];
        self.pass.run(&self.view, &self.back, self.size, rects.unwrap_or(&whole), self.white);
    }
}

/// O caminho inverso, para o que chega em linear (o vídeo HDR): cada textura de origem ganha
/// uma cópia nos valores do quadro, refeita a cada desenho (o vídeo reescreve a de origem).
pub(crate) struct Encoder {
    pass: Pass,
}

/// A cópia nos valores do quadro de uma textura linear, e as vistas das duas.
pub(crate) struct Encoded {
    source: ID3D11ShaderResourceView,
    pub(crate) texture: ID3D11Texture2D,
    target: ID3D11RenderTargetView,
    size: (u32, u32),
}

impl Encoder {
    pub(crate) fn new(device: &ID3D11Device) -> Result<Self> {
        Ok(Self { pass: Pass::new(device, &bytecode().ok_or_else(fail)?.encode)? })
    }

    /// Prepara a cópia de `source` (linear, meia precisão).
    pub(crate) fn prepare(device: &ID3D11Device, source: &ID3D11Texture2D) -> Result<Encoded> {
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        // SAFETY: lê a descrição da textura viva.
        unsafe { source.GetDesc(&mut desc) };
        let size = (desc.Width, desc.Height);
        let texture = texture(device, size, DXGI_FORMAT_R16G16B16A16_FLOAT)?;
        Ok(Encoded { source: views(device, source)?, target: target_view(device, &texture)?, texture, size })
    }

    /// Refaz a cópia com o branco `white` (o do quadro; 1,0 fora da HDR).
    pub(crate) fn encode(&self, e: &Encoded, white: f32) {
        let whole = [RECT { left: 0, top: 0, right: e.size.0 as i32, bottom: e.size.1 as i32 }];
        self.pass.run(&e.source, &e.target, e.size, &whole, white);
    }
}

/// O buffer de trás da swap chain, como textura.
pub(crate) fn back_buffer(swap: &windows::Win32::Graphics::Dxgi::IDXGISwapChain1) -> Result<ID3D11Texture2D> {
    // SAFETY: o buffer 0 da swap chain viva.
    unsafe { swap.GetBuffer::<ID3D11Texture2D>(0) }
}

/// A textura como superfície do DXGI (para o Direct2D desenhar nela ou com ela).
pub(crate) fn surface(frame: &ID3D11Texture2D) -> Result<windows::Win32::Graphics::Dxgi::IDXGISurface> {
    frame.cast()
}

/// Os pixels de uma textura de 10 bits ou de meia precisão levados a RGBA de 8 bits (para os
/// testes; a de meia precisão, do linear de volta ao sRGB no branco `white`).
pub(crate) fn read_rgba8(device: &ID3D11Device, texture: &ID3D11Texture2D, white: f32) -> Option<Vec<u8>> {
    let (format, raw) = read_raw(device, texture)?;
    if format == DXGI_FORMAT_R16G16B16A16_FLOAT {
        let enc = |v: f32| {
            let a = (v / white).clamp(0.0, 1.0);
            let e = if a <= 0.003_130_8 { a * 12.92 } else { 1.055 * a.powf(1.0 / 2.4) - 0.055 };
            (e * 255.0).round() as u8
        };
        return Some(half_pixels(&raw).iter().flat_map(|p| [enc(p[0]), enc(p[1]), enc(p[2]), (p[3].clamp(0.0, 1.0) * 255.0).round() as u8]).collect());
    }
    let to8 = |v: u32| ((v as f32) * 255.0 / 1023.0).round() as u8;
    Some(
        raw.chunks_exact(4)
            .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .flat_map(|p| [to8(p & 0x3FF), to8((p >> 10) & 0x3FF), to8((p >> 20) & 0x3FF), ((p >> 30) * 85) as u8])
            .collect(),
    )
}

/// Os pixels de meia precisão (RGBA) em `f32`.
pub(crate) fn half_pixels(raw: &[u8]) -> Vec<[f32; 4]> {
    raw.chunks_exact(8)
        .map(|c| {
            let h = |k: usize| half_to_f32(u16::from_le_bytes([c[k], c[k + 1]]));
            [h(0), h(2), h(4), h(6)]
        })
        .collect()
}

/// Um número de meia precisão (IEEE 754 binary16) em `f32`.
pub(crate) fn half_to_f32(h: u16) -> f32 {
    let sign = if h & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exp = ((h >> 10) & 0x1F) as i32;
    let frac = (h & 0x3FF) as f32;
    match exp {
        0 => sign * frac * 2f32.powi(-24),
        31 => if frac == 0.0 { sign * f32::INFINITY } else { f32::NAN },
        e => sign * (1.0 + frac / 1024.0) * 2f32.powi(e - 15),
    }
}

/// Os bytes de uma textura (linha após linha, sem o passo), por uma cópia legível pela CPU, e
/// o formato dela.
pub(crate) fn read_raw(device: &ID3D11Device, texture: &ID3D11Texture2D) -> Option<(DXGI_FORMAT, Vec<u8>)> {
    // SAFETY: chamadas COM do Direct3D com descrições locais; o mapa é lido pelo passo que ele
    // informa e solto antes da volta.
    unsafe {
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        texture.GetDesc(&mut desc);
        let bytes = if desc.Format == DXGI_FORMAT_R16G16B16A16_FLOAT || desc.Format == DXGI_FORMAT_R16G16B16A16_UNORM { 8 } else { 4 };
        let staging_desc = D3D11_TEXTURE2D_DESC { Usage: D3D11_USAGE_STAGING, BindFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, MiscFlags: 0, ..desc };
        let mut staging = None;
        device.CreateTexture2D(&staging_desc, None, Some(&mut staging)).ok()?;
        let staging = staging?;
        let context = device.GetImmediateContext().ok()?;
        context.CopyResource(&staging, texture);
        let mut map = D3D11_MAPPED_SUBRESOURCE::default();
        context.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut map)).ok()?;
        let row = desc.Width as usize * bytes;
        let mut out = Vec::with_capacity(row * desc.Height as usize);
        for y in 0..desc.Height as usize {
            out.extend_from_slice(std::slice::from_raw_parts((map.pData as *const u8).add(y * map.RowPitch as usize), row));
        }
        context.Unmap(&staging, 0);
        Some((desc.Format, out))
    }
}
