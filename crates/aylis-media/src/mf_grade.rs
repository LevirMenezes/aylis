//! A correção de cor do vídeo na placa (Windows): o mesmo cálculo do [`crate::ColorGrade`]
//! num shader do Aylis, logo depois do conversor de vídeo. O quadro chega ao canvas já
//! corrigido, e nenhum renderizador muda. A interpolação do LUT é feita à mão (as oito
//! leituras), e não pelo filtro da placa, para dar o mesmo resultado da CPU.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use windows::Win32::Graphics::Direct3D::Fxc::{D3DCOMPILE_OPTIMIZATION_LEVEL3, D3DCompile};
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::s;

use crate::{ColorGrade, Lut3d};

const SOURCE: &str = r#"
Texture2D<float4> src : register(t0);
Texture3D<float4> lut : register(t1);
cbuffer Params : register(b0) {
    float4 lift; float4 gamma; float4 gain;
    float sat; float amount; float size; float hdr;
    float4 dmin; float4 dmax;
};

float4 vs_main(uint id : SV_VertexID) : SV_Position {
    float2 uv = float2((id << 1) & 2, id & 2);
    return float4(uv * float2(2, -2) + float2(-1, 1), 0, 1);
}

float3 to_linear(float3 v) {
    float3 a = abs(v);
    return sign(v) * (a <= 0.04045 ? a / 12.92 : pow((a + 0.055) / 1.055, 2.4));
}

float3 to_encoded(float3 v) {
    float3 a = abs(v);
    return sign(v) * (a <= 0.0031308 ? a * 12.92 : 1.055 * pow(a, 1.0 / 2.4) - 0.055);
}

float tone(float v, int k) {
    float x = max(gain[k] * (v + lift[k] * (1 - v)), 0);
    return (gamma[k] == 1 || gamma[k] <= 0) ? x : pow(x, 1 / gamma[k]);
}

float3 at(int3 i) { return lut.Load(int4(i, 0)).rgb; }

float3 sample_lut(float3 c) {
    int n = (int)size;
    float3 t = saturate((c - dmin.xyz) / max(dmax.xyz - dmin.xyz, 1e-6)) * (n - 1);
    int3 i = min((int3)floor(t), n - 2);
    float3 f = t - i;
    float3 c00 = lerp(at(i), at(i + int3(1, 0, 0)), f.x);
    float3 c10 = lerp(at(i + int3(0, 1, 0)), at(i + int3(1, 1, 0)), f.x);
    float3 c01 = lerp(at(i + int3(0, 0, 1)), at(i + int3(1, 0, 1)), f.x);
    float3 c11 = lerp(at(i + int3(0, 1, 1)), at(i + int3(1, 1, 1)), f.x);
    return lerp(lerp(c00, c10, f.y), lerp(c01, c11, f.y), f.z);
}

float4 ps_main(float4 pos : SV_Position) : SV_Target {
    float4 c = src.Load(int3(pos.xy, 0));
    float3 v = hdr > 0.5 ? to_encoded(c.rgb) : c.rgb;
    float3 t = float3(tone(v.r, 0), tone(v.g, 1), tone(v.b, 2));
    float l = dot(t, float3(0.2126, 0.7152, 0.0722));
    float3 o = l + (t - l) * sat;
    if (amount > 0 && size >= 2) o = lerp(o, sample_lut(o), min(amount, 1));
    o = hdr > 0.5 ? to_linear(o) : saturate(o);
    return float4(o, c.a);
}
"#;

fn compile(entry: windows::core::PCSTR, target: windows::core::PCSTR) -> Option<Vec<u8>> {
    let mut code = None;
    let mut errors = None;
    // SAFETY: o texto e os ponteiros de saída vivem até a volta; o blob devolvido é lido pelo
    // tamanho que ele mesmo informa.
    unsafe {
        if D3DCompile(SOURCE.as_ptr().cast(), SOURCE.len(), s!("grade.hlsl"), None, None, entry, target, D3DCOMPILE_OPTIMIZATION_LEVEL3, 0, &mut code, Some(&mut errors)).is_err() {
            if let Some(e) = errors {
                let text = std::slice::from_raw_parts(e.GetBufferPointer() as *const u8, e.GetBufferSize());
                eprintln!("aylis-media: o shader da correção de cor não compilou: {}", String::from_utf8_lossy(text));
            }
            return None;
        }
        let code: ID3DBlob = code?;
        Some(std::slice::from_raw_parts(code.GetBufferPointer() as *const u8, code.GetBufferSize()).to_vec())
    }
}

fn bytecode() -> Option<&'static (Vec<u8>, Vec<u8>)> {
    static CODE: OnceLock<Option<(Vec<u8>, Vec<u8>)>> = OnceLock::new();
    CODE.get_or_init(|| Some((compile(s!("vs_main"), s!("vs_4_0"))?, compile(s!("ps_main"), s!("ps_4_0"))?))).as_ref()
}

fn fail() -> String {
    "Direct3D 11: a correção de cor".to_string()
}

/// Os parâmetros do `cbuffer Params` (96 bytes): o lift, o gamma e o gain de cada canal.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Params {
    lift: [f32; 4],
    gamma: [f32; 4],
    gain: [f32; 4],
    sat: f32,
    amount: f32,
    size: f32,
    hdr: f32,
    dmin: [f32; 4],
    dmax: [f32; 4],
}

/// O shader e o que ele reaproveita de um quadro para o outro.
pub(crate) struct Grader {
    device: ID3D11Device,
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    params: ID3D11Buffer,
    rasterizer: ID3D11RasterizerState,
    /// O LUT como textura 3D (pelo endereço do `Arc`) e um vazio para quando não há LUT.
    lut: Option<(usize, ID3D11ShaderResourceView)>,
    empty: ID3D11ShaderResourceView,
    /// As vistas de alvo das texturas do vídeo (pelo id da textura).
    targets: HashMap<u64, ID3D11RenderTargetView>,
}

impl Grader {
    pub(crate) fn new(device: &ID3D11Device) -> Result<Self, String> {
        let (vs_code, ps_code) = bytecode().ok_or_else(fail)?;
        // SAFETY: chamadas COM do Direct3D com descrições locais; os ponteiros de saída são
        // locais.
        unsafe {
            let mut vs = None;
            device.CreateVertexShader(vs_code, None, Some(&mut vs)).map_err(|e| e.to_string())?;
            let mut ps = None;
            device.CreatePixelShader(ps_code, None, Some(&mut ps)).map_err(|e| e.to_string())?;
            let bd = D3D11_BUFFER_DESC { ByteWidth: std::mem::size_of::<Params>() as u32, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() };
            let mut params = None;
            device.CreateBuffer(&bd, None, Some(&mut params)).map_err(|e| e.to_string())?;
            let rd = D3D11_RASTERIZER_DESC { FillMode: D3D11_FILL_SOLID, CullMode: D3D11_CULL_NONE, DepthClipEnable: true.into(), ..Default::default() };
            let mut rasterizer = None;
            device.CreateRasterizerState(&rd, Some(&mut rasterizer)).map_err(|e| e.to_string())?;
            let empty = lut_view(device, &Lut3d { size: 2, data: vec![[0.0; 3]; 8], domain_min: [0.0; 3], domain_max: [1.0; 3] })?;
            Ok(Self {
                device: device.clone(),
                vs: vs.ok_or_else(fail)?,
                ps: ps.ok_or_else(fail)?,
                params: params.ok_or_else(fail)?,
                rasterizer: rasterizer.ok_or_else(fail)?,
                lut: None,
                empty,
                targets: HashMap::new(),
            })
        }
    }

    /// Corrige `source` (o quadro que o conversor escreveu) em `target` (a textura `id` que vai
    /// ao canvas), do tamanho `size`. `hdr`: as duas em scRGB linear. Com o `context` travado
    /// por quem chama.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn run(
        &mut self,
        context: &ID3D11DeviceContext,
        grade: &ColorGrade,
        source: &ID3D11ShaderResourceView,
        target: &ID3D11Texture2D,
        id: u64,
        size: (u32, u32),
        hdr: bool,
    ) -> Result<(), String> {
        let lut = match grade.lut.as_ref().filter(|_| grade.lut_amount > 0.0) {
            Some(l) => {
                let key = Arc::as_ptr(l) as usize;
                if self.lut.as_ref().is_none_or(|(k, _)| *k != key) {
                    self.lut = Some((key, lut_view(&self.device, l)?));
                }
                self.lut.as_ref().map(|(_, v)| v.clone())
            }
            None => None,
        };
        if !self.targets.contains_key(&id) {
            let mut rtv = None;
            // SAFETY: a textura do vídeo, criada com `BIND_RENDER_TARGET`.
            unsafe { self.device.CreateRenderTargetView(target, None, Some(&mut rtv)) }.map_err(|e| e.to_string())?;
            self.targets.insert(id, rtv.ok_or_else(fail)?);
        }
        let rtv = self.targets.get(&id).ok_or_else(fail)?.clone();
        let l = grade.lut.as_ref().filter(|_| lut.is_some());
        let ch = [grade.channel(0), grade.channel(1), grade.channel(2)];
        let p = Params {
            lift: [ch[0].0, ch[1].0, ch[2].0, 0.0],
            gamma: [ch[0].1, ch[1].1, ch[2].1, 1.0],
            gain: [ch[0].2, ch[1].2, ch[2].2, 1.0],
            sat: grade.saturation,
            amount: if lut.is_some() { grade.lut_amount } else { 0.0 },
            size: l.map_or(0.0, |l| l.size as f32),
            hdr: if hdr { 1.0 } else { 0.0 },
            dmin: l.map_or([0.0; 4], |l| [l.domain_min[0], l.domain_min[1], l.domain_min[2], 0.0]),
            dmax: l.map_or([1.0; 4], |l| [l.domain_max[0], l.domain_max[1], l.domain_max[2], 1.0]),
        };
        // SAFETY: chamadas COM no contexto imediato (travado por quem chama), com objetos vivos;
        // o estado ligado aqui é desligado no fim.
        unsafe {
            let c = context;
            c.UpdateSubresource(&self.params, 0, None, (&p as *const Params).cast(), 0, 0);
            c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            c.IASetInputLayout(None);
            c.VSSetShader(&self.vs, None);
            c.PSSetShader(&self.ps, None);
            c.PSSetConstantBuffers(0, Some(&[Some(self.params.clone())]));
            c.PSSetShaderResources(0, Some(&[Some(source.clone()), Some(lut.unwrap_or_else(|| self.empty.clone()))]));
            c.RSSetState(&self.rasterizer);
            c.OMSetBlendState(None, None, u32::MAX);
            c.OMSetRenderTargets(Some(&[Some(rtv)]), None);
            c.RSSetViewports(Some(&[D3D11_VIEWPORT { TopLeftX: 0.0, TopLeftY: 0.0, Width: size.0 as f32, Height: size.1 as f32, MinDepth: 0.0, MaxDepth: 1.0 }]));
            c.Draw(3, 0);
            c.PSSetShaderResources(0, Some(&[None, None]));
            c.OMSetRenderTargets(None, None);
        }
        Ok(())
    }

    /// Esquece as vistas das texturas que saíram do conjunto.
    pub(crate) fn forget_targets(&mut self) {
        self.targets.clear();
    }
}

/// O LUT como textura 3D (RGBA de 32 bits por cor: lida com `Load`, sem filtro).
fn lut_view(device: &ID3D11Device, lut: &Lut3d) -> Result<ID3D11ShaderResourceView, String> {
    let n = lut.size as u32;
    let data: Vec<f32> = lut.data.iter().flat_map(|c| [c[0], c[1], c[2], 1.0]).collect();
    let desc = D3D11_TEXTURE3D_DESC {
        Width: n,
        Height: n,
        Depth: n,
        MipLevels: 1,
        Format: DXGI_FORMAT_R32G32B32A32_FLOAT,
        Usage: D3D11_USAGE_IMMUTABLE,
        BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
        CPUAccessFlags: 0,
        MiscFlags: 0,
    };
    let init = D3D11_SUBRESOURCE_DATA { pSysMem: data.as_ptr().cast(), SysMemPitch: n * 16, SysMemSlicePitch: n * n * 16 };
    // SAFETY: os dados vivem até a volta; a descrição é local.
    unsafe {
        let mut texture = None;
        device.CreateTexture3D(&desc, Some(&init), Some(&mut texture)).map_err(|e| e.to_string())?;
        let texture: ID3D11Texture3D = texture.ok_or_else(fail)?;
        let mut view = None;
        device.CreateShaderResourceView(&texture, None, Some(&mut view)).map_err(|e| e.to_string())?;
        view.ok_or_else(fail)
    }
}

/// Uma textura de passagem (o conversor escreve nela, o shader lê): a textura, a vista do
/// conversor e a vista do shader.
pub(crate) struct Scratch {
    pub(crate) view: ID3D11VideoProcessorOutputView,
    pub(crate) source: ID3D11ShaderResourceView,
    pub(crate) size: (u32, u32),
    pub(crate) hdr: bool,
}

impl Scratch {
    pub(crate) fn new(device: &ID3D11Device, video: &ID3D11VideoDevice, enumerator: &ID3D11VideoProcessorEnumerator, size: (u32, u32), hdr: bool) -> Result<Self, String> {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: size.0,
            Height: size.1,
            MipLevels: 1,
            ArraySize: 1,
            Format: if hdr { DXGI_FORMAT_R16G16B16A16_FLOAT } else { DXGI_FORMAT_B8G8R8A8_UNORM },
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        // SAFETY: chamadas COM com descrições locais; os ponteiros de saída são locais.
        unsafe {
            let mut texture = None;
            device.CreateTexture2D(&desc, None, Some(&mut texture)).map_err(|e| e.to_string())?;
            let texture: ID3D11Texture2D = texture.ok_or_else(fail)?;
            let view_desc = D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC {
                ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D,
                Anonymous: D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC_0 { Texture2D: D3D11_TEX2D_VPOV { MipSlice: 0 } },
            };
            let mut view = None;
            video.CreateVideoProcessorOutputView(&texture, enumerator, &view_desc, Some(&mut view)).map_err(|e| e.to_string())?;
            let mut source = None;
            device.CreateShaderResourceView(&texture, None, Some(&mut source)).map_err(|e| e.to_string())?;
            Ok(Self { view: view.ok_or_else(fail)?, source: source.ok_or_else(fail)?, size, hdr })
        }
    }
}
