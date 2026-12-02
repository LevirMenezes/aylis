//! MapView: mapa de blocos (o OpenStreetMap por padrão, ou outro servidor de tiles no mesmo
//! formato). Arrastar move, a roda e a pinça dão zoom (no ponto
//! do mouse ou entre os dedos), duplo clique aproxima. Marcadores com rótulo, com a gota
//! colorida com uma letra e, os `draggable`, arrastáveis; linhas (`lines`, uma rota) e camadas
//! por cima do mapa (`layers`).
//!
//! Os blocos vêm pelo [`HttpService`](aylis_core::platform::HttpService) da plataforma e
//! ficam num cache da thread da tela, comum a todos os mapas, pela URL do bloco e com limite de
//! memória ([`set_tile_cache_limit`]): dois mapas do mesmo lugar (ou o mesmo form aberto de
//! novo) não pedem o bloco outra vez. Respeite a política do servidor de tiles: o do
//! OpenStreetMap é para uso leve, com a atribuição na tela (o controle desenha) — para muito
//! tráfego, ligue em `provider` um provedor de mapa (o `TileServerProvider`, com o endereço e o
//! crédito de um servidor próprio ou pago). O servidor vem só do provedor: sem ele, o
//! OpenStreetMap.
//!
//! Com `interactive` desligado, o mapa vira imagem: não arrasta nem dá zoom, e a roda e o clique
//! passam para quem está por baixo (o mapa dentro de uma lista que rola). Com `dark_filter`, no
//! tema escuro, os blocos aparecem invertidos e com as cores de volta (a água azul, o parque
//! verde), pelas misturas `Difference` e `Hue`, que os três renderizadores desenham igual.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;

use aylis_core::{
    BlendMode, Brush, Canvas, Color, Component, ComponentId, ControlBase, CursorShape, EventArgs, EventCtx, GestureEvent, Image, PaintCtx,
    Path, PointF, PointerButton, PointerEvent, RectF, Stroke, TextAlign, Ui, WheelEvent, properties,
};

use aylis_core::providers::{MapTileProvider, Provided, TileServer};

use crate::leaf_control;
use crate::records::{RecordCache, record_event};

/// O registro de um marcador (o `markers` do [`MapView`]).
pub const MAP_MARKER: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "MapMarker",
    fields: &[
        ("latitude", aylis_core::PropKind::Float),
        ("longitude", aylis_core::PropKind::Float),
        ("label", aylis_core::PropKind::String),
        ("color", aylis_core::PropKind::String),
        ("text", aylis_core::PropKind::String),
        ("draggable", aylis_core::PropKind::Bool),
    ],
};

/// Um marcador do mapa: onde fica e o rótulo (vazio: só o alfinete). Com `color` ou `text`, a
/// gota da cor (um nome do tema ou da paleta do projeto, como `primary` ou `success`, ou
/// `#RRGGBB`) com o texto curto dentro (uma letra, um número). `draggable`: o usuário arrasta o
/// marcador (o `on_marker_drag` durante, o `on_marker_move` ao soltar).
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub struct MapMarker {
    pub latitude: f64,
    pub longitude: f64,
    pub label: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub color: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub draggable: bool,
}

/// O registro do ponto clicado (o `on_map_click`) e dos pontos de uma linha.
pub const MAP_POINT: aylis_core::RecordInfo =
    aylis_core::RecordInfo { name: "MapPoint", fields: &[("latitude", aylis_core::PropKind::Float), ("longitude", aylis_core::PropKind::Float)] };

/// O ponto do mapa que o `on_map_click` leva, em graus.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub struct MapPoint {
    pub latitude: f64,
    pub longitude: f64,
}

record_event!(MapPoint, MAP_POINT);

/// O registro de uma linha (o `lines` do [`MapView`]).
pub const MAP_LINE: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "MapLine",
    fields: &[
        ("points", aylis_core::PropKind::RecordList(&MAP_POINT)),
        ("color", aylis_core::PropKind::String),
        ("width", aylis_core::PropKind::Float),
        ("opacity", aylis_core::PropKind::Float),
        ("dashed", aylis_core::PropKind::Bool),
    ],
};

/// Uma linha sobre o mapa (uma rota, um trajeto): os pontos, a cor (um nome do tema ou da
/// paleta, ou `#RRGGBB`; vazio: `primary`), a espessura em pixels (0: 4), a opacidade (0 a 1;
/// 0: inteira) e tracejada.
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub struct MapLine {
    pub points: Vec<MapPoint>,
    pub color: String,
    pub width: f64,
    pub opacity: f64,
    pub dashed: bool,
}

/// O registro de uma camada (o `layers` do [`MapView`]).
pub const MAP_LAYER: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "MapLayer",
    fields: &[("url", aylis_core::PropKind::String), ("max_zoom", aylis_core::PropKind::Int), ("attribution", aylis_core::PropKind::String)],
};

/// Uma camada de blocos por cima do mapa (o relevo, o trânsito, o radar do tempo): o endereço
/// com `{z}`, `{x}` e `{y}` (e `{s}`), o maior zoom que o servidor tem (0: 19; acima dele, a
/// camada some) e o crédito que a licença pede.
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub struct MapLayer {
    pub url: String,
    pub max_zoom: i64,
    pub attribution: String,
}

/// O registro do marcador arrastado (o `on_marker_drag` e o `on_marker_move`).
pub const MAP_MARKER_MOVE: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "MapMarkerMove",
    fields: &[
        ("index", aylis_core::PropKind::Int),
        ("latitude", aylis_core::PropKind::Float),
        ("longitude", aylis_core::PropKind::Float),
        ("label", aylis_core::PropKind::String),
    ],
};

/// O marcador arrastado: a posição dele em `markers` (a partir de 0), onde está e o rótulo.
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub struct MapMarkerMove {
    pub index: i64,
    pub latitude: f64,
    pub longitude: f64,
    pub label: String,
}

record_event!(MapMarkerMove, MAP_MARKER_MOVE);

const TILE: f64 = 256.0;
const MIN_ZOOM: f64 = 1.0;
const MAX_ZOOM: f64 = 19.0;

/// Seis casas (uns 10 cm): o JSON não leva o ruído do ponto flutuante.
fn round6(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
}

/// Longitude/latitude (graus) → pixels do mundo no zoom `z` (Mercator da web).
pub fn project(lat: f64, lon: f64, z: f64) -> (f64, f64) {
    let size = TILE * 2f64.powf(z);
    let lat = lat.clamp(-85.0511, 85.0511).to_radians();
    let x = (lon + 180.0) / 360.0 * size;
    let y = (1.0 - (lat.tan() + 1.0 / lat.cos()).ln() / PI) / 2.0 * size;
    (x, y)
}

/// Pixels do mundo no zoom `z` → latitude/longitude.
pub fn unproject(x: f64, y: f64, z: f64) -> (f64, f64) {
    let size = TILE * 2f64.powf(z);
    let lon = x / size * 360.0 - 180.0;
    let n = PI - 2.0 * PI * y / size;
    let lat = n.sinh().atan().to_degrees();
    (lat, lon)
}

// ---------------------------------------------------------------------------
// O cache de blocos da thread da tela

/// O que um bloco ocupa no cache: o arquivo e a imagem decodificada (256 × 256 RGBA) que o
/// renderizador guarda dele.
const DECODED_TILE: usize = 256 * 256 * 4;

/// O limite padrão do cache de blocos (96 MB: umas 350 imagens).
pub const TILE_CACHE_LIMIT: usize = 96 * 1024 * 1024;

#[derive(Default)]
struct TileCache {
    /// A imagem, o que ela ocupa e o último uso.
    images: HashMap<String, (Image, usize, u64)>,
    bytes: usize,
    clock: u64,
    /// 0: o padrão ([`TILE_CACHE_LIMIT`]).
    limit: usize,
}

impl TileCache {
    fn get(&mut self, url: &str) -> Option<Image> {
        self.clock += 1;
        let now = self.clock;
        self.images.get_mut(url).map(|(image, _, used)| {
            *used = now;
            image.clone()
        })
    }

    fn put(&mut self, url: String, image: Image, size: usize) {
        self.clock += 1;
        if let Some((_, old, _)) = self.images.insert(url, (image, size, self.clock)) {
            self.bytes -= old;
        }
        self.bytes += size;
        self.trim();
    }

    /// Sai o usado há mais tempo até caber no limite.
    fn trim(&mut self) {
        let limit = if self.limit == 0 { TILE_CACHE_LIMIT } else { self.limit };
        while self.bytes > limit {
            let Some(old) = self.images.iter().min_by_key(|(_, (_, _, used))| *used).map(|(k, _)| k.clone()) else { break };
            if let Some((_, size, _)) = self.images.remove(&old) {
                self.bytes -= size;
            }
        }
    }
}

thread_local! {
    static TILE_CACHE: RefCell<TileCache> = RefCell::default();
}

/// O limite de memória do cache de blocos da thread (comum a todos os mapas dela), em bytes;
/// 0 volta ao padrão ([`TILE_CACHE_LIMIT`]). Os blocos usados há mais tempo saem.
pub fn set_tile_cache_limit(bytes: usize) {
    TILE_CACHE.with(|c| {
        let mut c = c.borrow_mut();
        c.limit = bytes;
        c.trim();
    });
}

/// Quantos blocos o cache da thread guarda e quanto ocupam, em bytes.
pub fn tile_cache_usage() -> (usize, usize) {
    TILE_CACHE.with(|c| {
        let c = c.borrow();
        (c.images.len(), c.bytes)
    })
}

/// Põe um bloco no cache da thread (o que chegou do servidor).
pub fn cache_tile(url: &str, bytes: Vec<u8>) {
    let size = bytes.len() + DECODED_TILE;
    TILE_CACHE.with(|c| c.borrow_mut().put(url.to_string(), Image::encoded(bytes), size));
}

fn cached_tile(url: &str) -> Option<Image> {
    TILE_CACHE.with(|c| c.borrow_mut().get(url))
}

/// Um bloco: a camada (0: o mapa; 1 em diante: as de `layers`), o zoom, x e y.
type Key = (u8, u8, u32, u32);

#[derive(Default)]
struct Tiles {
    /// O endereço de cada bloco já pedido (a imagem fica no cache da thread).
    urls: HashMap<Key, String>,
    pending: HashSet<String>,
    failed: HashSet<String>,
    /// Pedidos montados na pintura, feitos logo depois (fora dela).
    wanted: Vec<Key>,
}

/// O arrasto em curso: o mapa (o ponto e o centro de quando começou) ou um marcador.
#[derive(Clone, Copy)]
enum Drag {
    Map(PointF, f64, f64),
    /// O marcador (a posição em `markers`), a distância do ponteiro até a ponta e se já mexeu.
    Marker(usize, PointF, bool),
}

/// Mapa interativo de blocos.
pub struct MapView {
    pub base: ControlBase,
    /// A latitude do centro do mapa, em graus (negativa ao sul).
    pub latitude: f64,
    /// A longitude do centro do mapa, em graus (negativa a oeste).
    pub longitude: f64,
    /// 1 (o mundo) a 19 (a rua); pode ser fracionário.
    pub zoom: f64,
    /// Os marcadores, em JSON: `[{"latitude": -23.56, "longitude": -46.65, "label": "MASP"}]`
    /// ([`MapMarker`]).
    pub markers: String,
    markers_read: RecordCache<MapMarker>,
    /// As linhas, em JSON ([`MapLine`]): `[{"points": [{"latitude": ..., "longitude": ...}],
    /// "color": "primary", "width": 4, "dashed": true}]`.
    pub lines: String,
    lines_read: RecordCache<MapLine>,
    /// As camadas por cima do mapa, em JSON ([`MapLayer`]): `[{"url":
    /// "https://tiles.exemplo.com/{z}/{x}/{y}.png", "max_zoom": 12, "attribution": "Exemplo"}]`.
    pub layers: String,
    layers_read: RecordCache<MapLayer>,
    /// Quem fornece os blocos (um provedor de mapa, item 25): o endereço e o crédito são os
    /// dele; sem ele, os do OpenStreetMap ([`TileServer`]).
    pub provider: Option<ComponentId>,
    /// Desligado, o mapa é só imagem: não arrasta nem dá zoom, e a roda e o clique passam para
    /// quem está por baixo.
    pub interactive: bool,
    /// No tema escuro, os blocos invertidos com as cores de volta (desligado: como o servidor
    /// manda).
    pub dark_filter: bool,
    /// O crédito do servidor (lido ao pedir os blocos: a pintura não tem o `Ui`).
    attribution: RefCell<String>,
    tiles: RefCell<Tiles>,
    drag: Option<Drag>,
}

impl Default for MapView {
    fn default() -> Self {
        let mut base = ControlBase::new(480.0, 320.0);
        base.set_cursor(CursorShape::Pointer).set_clip_children(true);
        // O dedo arrasta o mapa (não rola a tela).
        base.set_pan_on_touch(false);
        Self {
            base,
            // São Paulo.
            latitude: -23.5505,
            longitude: -46.6333,
            zoom: 12.0,
            markers: String::new(),
            markers_read: RecordCache::default(),
            lines: String::new(),
            lines_read: RecordCache::default(),
            layers: String::new(),
            layers_read: RecordCache::default(),
            provider: None,
            interactive: true,
            dark_filter: false,
            attribution: RefCell::new(TileServer::default().attribution),
            tiles: RefCell::default(),
            drag: None,
        }
    }
}

/// A ponta do alfinete do marcador `marker` no controle de retângulo `r`, no centro e zoom do mapa.
fn marker_point(map: &MapView, r: RectF, marker: &MapMarker) -> PointF {
    let (px, py) = project(marker.latitude, marker.longitude, map.zoom);
    let (mcx, mcy) = project(map.latitude, map.longitude, map.zoom);
    PointF::new(r.x + r.width / 2.0 + (px - mcx) as f32, r.y + r.height / 2.0 + (py - mcy) as f32)
}

/// O desenho do marcador com a ponta em `p`: o alfinete de sempre, ou a gota (com `color` ou
/// `text`).
fn marker_rect(marker: &MapMarker, p: PointF) -> RectF {
    if marker.color.is_empty() && marker.text.is_empty() { RectF::new(p.x - 9.0, p.y - 26.0, 18.0, 26.0) } else { RectF::new(p.x - 13.0, p.y - 36.0, 26.0, 36.0) }
}

impl MapView {
    /// Os marcadores, lidos do `markers` (JSON inválido: nenhum).
    pub fn marker_list(&self) -> Vec<MapMarker> {
        self.markers_read.get(&self.markers).clone()
    }

    /// As linhas, lidas do `lines` (JSON inválido: nenhuma).
    pub fn line_list(&self) -> Vec<MapLine> {
        self.lines_read.get(&self.lines).clone()
    }

    /// As camadas, lidas do `layers` (JSON inválido: nenhuma).
    pub fn layer_list(&self) -> Vec<MapLayer> {
        self.layers_read.get(&self.layers).clone()
    }

    /// Centraliza em `lat`, `lon` (e muda o zoom, se der).
    pub fn go_to(ui: &mut Ui, id: ComponentId, lat: f64, lon: f64, zoom: Option<f64>) {
        if let Some(m) = ui.get_mut::<MapView>(id) {
            m.latitude = lat.clamp(-85.0, 85.0);
            m.longitude = lon;
            if let Some(z) = zoom {
                m.zoom = z.clamp(MIN_ZOOM, MAX_ZOOM);
            }
        }
        ui.request_repaint();
    }

    /// O ponto do mapa sob `at` (coordenadas do controle): (latitude, longitude).
    pub fn coordinate_at(&self, at: PointF) -> (f64, f64) {
        let b = self.base.bounds();
        let (cx, cy) = project(self.latitude, self.longitude, self.zoom);
        unproject(cx + at.x as f64 - b.width as f64 / 2.0, cy + at.y as f64 - b.height as f64 / 2.0, self.zoom)
    }

    /// O marcador arrastável sob `at` (coordenadas do controle), o de cima primeiro.
    fn draggable_marker_at(&self, at: PointF) -> Option<(usize, PointF)> {
        let b = self.base.bounds();
        let r = RectF::new(0.0, 0.0, b.width, b.height);
        let markers = self.markers_read.get(&self.markers);
        markers.iter().enumerate().rev().filter(|(_, m)| m.draggable).find_map(|(i, m)| {
            let p = marker_point(self, r, m);
            marker_rect(m, p).inflate(4.0).contains(at).then(|| (i, PointF::new(p.x - at.x, p.y - at.y)))
        })
    }

    /// Zoom por `factor` mantendo parado o ponto `at` (coordenadas do controle).
    fn zoom_at(&mut self, factor: f64, at: PointF) {
        let (lat, lon) = self.coordinate_at(at);
        self.zoom = (self.zoom + factor.log2()).clamp(MIN_ZOOM, MAX_ZOOM);
        // O ponto sob o cursor continua sob ele.
        let b = self.base.bounds();
        let (px, py) = project(lat, lon, self.zoom);
        let (cx, cy) = (px - at.x as f64 + b.width as f64 / 2.0, py - at.y as f64 + b.height as f64 / 2.0);
        let (clat, clon) = unproject(cx, cy, self.zoom);
        self.latitude = clat.clamp(-85.0, 85.0);
        self.longitude = (clon + 180.0).rem_euclid(360.0) - 180.0;
    }

    fn pan(&mut self, dx: f64, dy: f64) {
        let (cx, cy) = project(self.latitude, self.longitude, self.zoom);
        let (lat, lon) = unproject(cx - dx, cy - dy, self.zoom);
        self.latitude = lat.clamp(-85.0, 85.0);
        self.longitude = (lon + 180.0).rem_euclid(360.0) - 180.0;
    }

    /// Move o marcador `index` para o ponto do mapa sob `at` e grava no `markers`; devolve o
    /// registro do evento.
    fn move_marker(&mut self, index: usize, at: PointF) -> Option<MapMarkerMove> {
        let (lat, lon) = self.coordinate_at(at);
        let mut markers = self.marker_list();
        let marker = markers.get_mut(index)?;
        marker.latitude = round6(lat.clamp(-85.0, 85.0));
        marker.longitude = round6((lon + 180.0).rem_euclid(360.0) - 180.0);
        let moved = MapMarkerMove { index: index as i64, latitude: marker.latitude, longitude: marker.longitude, label: marker.label.clone() };
        self.markers = serde_json::to_string(&markers).unwrap_or_default();
        Some(moved)
    }

    /// Esquece os endereços dos blocos (outro provedor, outras camadas).
    fn reset_tiles(&mut self) {
        *self.tiles.borrow_mut() = Tiles::default();
    }

    /// O mapa como imagem (`interactive` desligado): o clique passa para quem está por baixo.
    fn apply_interactive(&mut self) {
        self.base.set_hit_test(self.interactive);
        self.base.set_cursor(if self.interactive { CursorShape::Pointer } else { CursorShape::Default });
        if !self.interactive {
            self.drag = None;
        }
    }

    /// Pede os blocos que a última pintura não tinha (fora da pintura: precisa do `Ui`).
    fn request_tiles(ui: &mut Ui, id: ComponentId) {
        let Some(m) = ui.get::<MapView>(id) else { return };
        let wanted: Vec<String> = {
            let mut t = m.tiles.borrow_mut();
            // O endereço e o crédito: os do provedor ligado ou os do OpenStreetMap, e os das camadas.
            let osm = TileServer::default();
            let tiles: &dyn MapTileProvider = match m.provider.and_then(|p| ui.provided(p)) {
                Some(Provided::MapTiles(tiles)) => tiles,
                _ => &osm,
            };
            let layers = m.layers_read.get(&m.layers);
            let credits: Vec<String> =
                std::iter::once(tiles.attribution()).chain(layers.iter().map(|l| l.attribution.trim().to_string())).filter(|c| !c.is_empty()).collect();
            *m.attribution.borrow_mut() = credits.join(" | ");
            let keys = std::mem::take(&mut t.wanted);
            let mut fetch = Vec::new();
            for key @ (layer, z, x, y) in keys {
                let url = match layer {
                    0 => tiles.tile_url(u32::from(z), x, y),
                    n => match layers.get(usize::from(n) - 1) {
                        Some(l) => TileServer::expand(&l.url, u32::from(z), x, y),
                        None => continue,
                    },
                };
                t.urls.insert(key, url.clone());
                // Já no cache da thread (outro mapa pediu): nada a buscar.
                if cached_tile(&url).is_some() || t.pending.contains(&url) || t.failed.contains(&url) {
                    continue;
                }
                t.pending.insert(url.clone());
                fetch.push(url);
            }
            fetch
        };
        ui.request_repaint();
        if wanted.is_empty() {
            return;
        }
        let poster = ui.poster();
        let Some(http) = ui.services_mut().http.as_mut() else { return };
        for url in wanted {
            let poster = poster.clone();
            let key = url.clone();
            http.get(
                &url,
                Box::new(move |result| {
                    poster.post(move |ui| {
                        // No cache da thread mesmo que o mapa tenha fechado (outro aproveita).
                        let ok = match result {
                            Ok(bytes) => {
                                cache_tile(&key, bytes);
                                true
                            }
                            Err(_) => false,
                        };
                        if let Some(m) = ui.get::<MapView>(id) {
                            let mut t = m.tiles.borrow_mut();
                            t.pending.remove(&key);
                            if !ok {
                                t.failed.insert(key);
                            }
                        }
                        ui.request_repaint();
                    });
                }),
            );
        }
    }

    /// Desenha os blocos de uma camada no zoom `z` (o mapa ampliado entre os níveis inteiros);
    /// os que faltam vão para `missing`.
    fn paint_tiles(&self, canvas: &mut dyn Canvas, r: RectF, layer: u8, z: u8, missing: &mut Vec<Key>) {
        // Zoom fracionário: os blocos do nível inteiro, ampliados.
        let scale = 2f64.powf(self.zoom - z as f64);
        let tile = TILE * scale;
        let (cx, cy) = project(self.latitude, self.longitude, z as f64);
        let (cx, cy) = (cx * scale, cy * scale);
        let left = cx - r.width as f64 / 2.0;
        let top = cy - r.height as f64 / 2.0;
        let count = 1u32 << z;
        let t = self.tiles.borrow();
        let image_of = |key: &Key| t.urls.get(key).and_then(|url| cached_tile(url));
        let (x0, x1) = ((left / tile).floor() as i64, ((left + r.width as f64) / tile).floor() as i64);
        let (y0, y1) = ((top / tile).floor() as i64, ((top + r.height as f64) / tile).floor() as i64);
        for ty in y0.max(0)..=y1.min(count as i64 - 1) {
            for tx in x0..=x1 {
                let wrapped = tx.rem_euclid(count as i64) as u32;
                let key = (layer, z, wrapped, ty as u32);
                let dest = RectF::new(
                    r.x + (tx as f64 * tile - left) as f32,
                    r.y + (ty as f64 * tile - top) as f32,
                    tile.ceil() as f32 + 0.5,
                    tile.ceil() as f32 + 0.5,
                );
                if let Some(image) = image_of(&key) {
                    canvas.draw_image(&image, RectF::new(0.0, 0.0, TILE as f32, TILE as f32), dest, 1.0);
                    continue;
                }
                // Ainda não chegou: o bloco do nível de cima, ampliado (fica borrado, mas não
                // vazio).
                if z > 1 {
                    if let Some(image) = image_of(&(layer, z - 1, wrapped / 2, ty as u32 / 2)) {
                        let half = (TILE / 2.0) as f32;
                        let src = RectF::new((wrapped % 2) as f32 * half, (ty as u32 % 2) as f32 * half, half, half);
                        canvas.draw_image(&image, src, dest, 1.0);
                    }
                }
                if !t.urls.get(&key).is_some_and(|url| t.failed.contains(url) || t.pending.contains(url)) {
                    missing.push(key);
                }
            }
        }
    }

    /// As linhas (`lines`), com as cores do tema ou da paleta.
    fn paint_lines(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let lines = self.lines_read.get(&self.lines);
        for line in lines.iter().filter(|l| l.points.len() >= 2) {
            let spec = if line.color.trim().is_empty() { "primary" } else { line.color.trim() };
            let color = ctx.theme.resolve_color(spec).unwrap_or_else(|| ctx.theme.color("primary"));
            let opacity = if line.opacity <= 0.0 { 1.0 } else { line.opacity.min(1.0) as f32 };
            let width = if line.width <= 0.0 { 4.0 } else { line.width.min(64.0) as f32 };
            let mut path = Path::new();
            for (i, point) in line.points.iter().enumerate() {
                let p = marker_point(self, r, &MapMarker { latitude: point.latitude, longitude: point.longitude, ..Default::default() });
                if i == 0 {
                    path.move_to(p.x, p.y);
                } else {
                    path.line_to(p.x, p.y);
                }
            }
            let mut stroke = Stroke::new(color.with_opacity(opacity), width);
            stroke.cap = aylis_core::LineCap::Round;
            stroke.join = aylis_core::LineJoin::Round;
            if line.dashed {
                stroke = stroke.dashed(vec![width * 2.0, width * 1.5]);
            }
            canvas.stroke_path(&path, &stroke);
        }
    }

    /// Um marcador: o alfinete de sempre ou a gota da cor com o texto dentro.
    fn paint_marker(canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>, marker: &MapMarker, p: PointF) {
        if marker.color.is_empty() && marker.text.is_empty() {
            let pin = RectF::new(p.x - 9.0, p.y - 26.0, 18.0, 18.0);
            canvas.draw_line(PointF::new(p.x, pin.bottom() - 2.0), p, &Stroke::new(Color::rgb(0xC6, 0x28, 0x28), 3.0));
            canvas.fill_ellipse(pin, &Brush::Solid(Color::rgb(0xE5, 0x39, 0x35)));
            canvas.fill_ellipse(pin.inflate(-5.5), &Brush::Solid(Color::WHITE));
            return;
        }
        // A gota: o círculo e a ponta embaixo, com a borda da cor de fundo do tema.
        let spec = if marker.color.trim().is_empty() { "primary" } else { marker.color.trim() };
        let fill = ctx.theme.resolve_color(spec).unwrap_or_else(|| ctx.theme.color("primary"));
        let radius = 12.0;
        let center = PointF::new(p.x, p.y - 36.0 + radius);
        let mut drop = Path::new();
        drop.move_to(p.x, p.y);
        drop.line_to(center.x - radius * 0.72, center.y + radius * 0.7);
        drop.arc(center, radius, radius, 135.0, 270.0);
        drop.close();
        canvas.draw_shadow(RectF::new(center.x - radius, center.y - radius, radius * 2.0, radius * 2.0), radius, &aylis_core::Shadow::new(Color::rgba(0, 0, 0, 70), 4.0, 0.0, 1.5));
        canvas.fill_path(&drop, &Brush::Solid(fill));
        canvas.stroke_path(&drop, &Stroke::new(ctx.theme.color("surface"), 1.5));
        let text: String = marker.text.chars().take(3).collect();
        if !text.is_empty() {
            let mut style = ctx.text_style();
            style.font.size = if text.chars().count() > 1 { 10.0 } else { 12.0 };
            style.font.weight = aylis_core::FontWeight::Bold;
            style.h_align = TextAlign::Center;
            style.v_align = TextAlign::Center;
            // O texto claro na cor escura e vice-versa.
            let luminance = 0.299 * f32::from(fill.r) + 0.587 * f32::from(fill.g) + 0.114 * f32::from(fill.b);
            style.color = if luminance > 150.0 { Color::BLACK } else { Color::WHITE };
            canvas.draw_text(&text, RectF::new(center.x - radius, center.y - radius, radius * 2.0, radius * 2.0), &style);
        }
    }
}

impl Component for MapView {
    leaf_control!("MapView");

    properties! {
        latitude: f64 => "Data",
        longitude: f64 => "Data",
        zoom: f64 => "Data",
        markers: String as RecordList(&MAP_MARKER) => "Data",
        lines: String as RecordList(&MAP_LINE) => "Data",
        layers: String as RecordList(&MAP_LAYER) => "Data",
        provider: Option<ComponentId> => "Data",
        interactive: bool => "Behavior",
        dark_filter: bool => "Appearance";
        events: on_move: (), on_map_click: MapPoint, on_marker_drag: MapMarkerMove, on_marker_move: MapMarkerMove
    }

    /// Outro provedor ou outras camadas: os endereços guardados eram os de antes.
    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        match name {
            "provider" | "layers" => {
                self.reset_tiles();
                ctx.repaint();
            }
            "interactive" => {
                self.apply_interactive();
                ctx.repaint();
            }
            "lines" | "dark_filter" | "markers" => ctx.repaint(),
            _ => {}
        }
    }

    fn notification(&mut self, freed: ComponentId) {
        if self.provider == Some(freed) {
            self.provider = None;
            self.reset_tiles();
        }
    }

    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if !self.interactive || event.button != PointerButton::Primary {
            return;
        }
        // Um marcador arrastável sob o ponteiro: arrasta o alfinete, não o mapa.
        if let Some((index, offset)) = self.draggable_marker_at(event.position) {
            self.drag = Some(Drag::Marker(index, offset, false));
            return;
        }
        self.drag = Some(Drag::Map(event.position, self.latitude, self.longitude));
        if event.click_count == 2 {
            self.zoom_at(2.0, event.position);
            ctx.fire("on_move", EventArgs::None);
            ctx.repaint();
        }
    }

    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        match self.drag {
            Some(Drag::Map(start, lat, lon)) => {
                self.latitude = lat;
                self.longitude = lon;
                self.pan((event.position.x - start.x) as f64, (event.position.y - start.y) as f64);
                ctx.repaint();
            }
            Some(Drag::Marker(index, offset, _)) => {
                let tip = PointF::new(event.position.x + offset.x, event.position.y + offset.y);
                if let Some(moved) = self.move_marker(index, tip) {
                    self.drag = Some(Drag::Marker(index, offset, true));
                    ctx.fire("on_marker_drag", EventArgs::Text(serde_json::to_string(&moved).unwrap_or_default()));
                    ctx.repaint();
                }
            }
            None => {}
        }
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        match self.drag.take() {
            Some(Drag::Map(start, _, _)) => {
                let moved = (event.position.x - start.x).abs() + (event.position.y - start.y).abs();
                if moved < 4.0 {
                    let (lat, lon) = self.coordinate_at(event.position);
                    let point = MapPoint { latitude: round6(lat), longitude: round6(lon) };
                    ctx.fire("on_map_click", EventArgs::Text(serde_json::to_string(&point).unwrap_or_default()));
                } else {
                    ctx.fire("on_move", EventArgs::None);
                }
            }
            // Soltou o marcador: a posição final (já gravada no `markers`).
            Some(Drag::Marker(index, offset, true)) => {
                let tip = PointF::new(event.position.x + offset.x, event.position.y + offset.y);
                if let Some(moved) = self.move_marker(index, tip) {
                    ctx.fire("on_marker_move", EventArgs::Text(serde_json::to_string(&moved).unwrap_or_default()));
                }
                ctx.repaint();
            }
            Some(Drag::Marker(..)) | None => {}
        }
    }

    fn wheel(&mut self, ctx: &mut EventCtx<'_>, event: &WheelEvent) {
        // Sem `interactive`, a roda passa para quem está por baixo (a lista rola).
        if !self.interactive || event.delta.y == 0.0 {
            return;
        }
        self.zoom_at(if event.delta.y > 0.0 { 1.25 } else { 0.8 }, event.position);
        ctx.fire("on_move", EventArgs::None);
        ctx.repaint();
        ctx.set_handled();
    }

    fn gesture(&mut self, ctx: &mut EventCtx<'_>, event: &GestureEvent) {
        if !self.interactive {
            return;
        }
        self.drag = None;
        self.pan(event.pan.x as f64, event.pan.y as f64);
        if event.delta_scale > 0.0 {
            self.zoom_at(event.delta_scale as f64, event.center);
        }
        if event.phase == aylis_core::GesturePhase::End {
            ctx.fire("on_move", EventArgs::None);
        }
        ctx.repaint();
        ctx.set_handled();
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        // Os blocos das bordas passam do controle: corta.
        canvas.save();
        canvas.clip_rect(r);
        canvas.fill_rect(r, 0.0, &Brush::Solid(Color::rgb(0xE8, 0xE6, 0xE1)));
        let z = self.zoom.floor().clamp(MIN_ZOOM, MAX_ZOOM) as u8;
        let mut missing = Vec::new();
        self.paint_tiles(canvas, r, 0, z, &mut missing);
        // O filtro escuro: o negativo (a diferença com o branco) e o matiz de volta (a mistura
        // `Hue` com os blocos de novo): a luz invertida, as cores no lugar.
        if self.dark_filter && ctx.theme.dark {
            canvas.save_layer_blend(1.0, BlendMode::Difference, r);
            canvas.fill_rect(r, 0.0, &Brush::Solid(Color::WHITE));
            canvas.restore();
            canvas.save_layer_blend(1.0, BlendMode::Hue, r);
            let mut ignored = Vec::new();
            self.paint_tiles(canvas, r, 0, z, &mut ignored);
            canvas.restore();
        }
        // As camadas por cima, até o zoom que cada servidor tem.
        let layers = self.layers_read.get(&self.layers);
        for (i, layer) in layers.iter().enumerate().take(250) {
            let max = if layer.max_zoom <= 0 { MAX_ZOOM as i64 } else { layer.max_zoom };
            if !layer.url.trim().is_empty() && i64::from(z) <= max {
                self.paint_tiles(canvas, r, (i + 1) as u8, z, &mut missing);
            }
        }
        drop(layers);
        if !missing.is_empty() && !ctx.design {
            self.tiles.borrow_mut().wanted = missing;
            let id = ctx.id;
            ctx.ui.poster().post(move |ui| MapView::request_tiles(ui, id));
        }

        self.paint_lines(canvas, ctx);

        // Marcadores.
        let mut label = ctx.text_style();
        label.font.size = (label.font.size - 1.0).max(10.0);
        let markers = self.markers_read.get(&self.markers);
        for marker in markers.iter() {
            let p = marker_point(self, r, marker);
            if !r.inflate(40.0).contains(p) {
                continue;
            }
            Self::paint_marker(canvas, ctx, marker, p);
            if !marker.label.is_empty() {
                let top = marker_rect(marker, p).y;
                let w = canvas.measure_text(&marker.label, &label).width + 12.0;
                let box_r = RectF::new(p.x - w / 2.0, top - 26.0, w, 22.0);
                canvas.fill_rect(box_r, 6.0, &Brush::Solid(Color::WHITE.with_opacity(0.95)));
                let mut lt = label.clone();
                lt.h_align = TextAlign::Center;
                lt.color = Color::rgb(0x20, 0x20, 0x20);
                canvas.draw_text(&marker.label, box_r, &lt);
            }
        }

        // Atribuição (a licença pede): a do servidor e a das camadas.
        let attribution = self.attribution.borrow().clone();
        if !attribution.is_empty() {
            let mut at = ctx.text_style();
            at.font.size = 10.0;
            at.color = Color::rgb(0x33, 0x33, 0x33);
            let w = canvas.measure_text(&attribution, &at).width + 10.0;
            let box_r = RectF::new(r.right() - w, r.bottom() - 16.0, w, 16.0);
            canvas.fill_rect(box_r, 0.0, &Brush::Solid(Color::WHITE.with_opacity(0.75)));
            at.h_align = TextAlign::Center;
            canvas.draw_text(&attribution, box_r, &at);
        }
        canvas.restore();
    }
}
