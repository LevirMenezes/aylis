//! NodeGraph: editor de nós e cabos (roteamento de áudio, fluxos, pipelines).
//!
//! - fundo de pontos numa grade; os nós encaixam nela;
//! - arrastar o fundo move a vista, a roda dá zoom no ponto do mouse; botões de zoom e
//!   "enquadrar tudo" no canto;
//! - arrastar um nó o move (`on_node_moved`); arrastar da porta de saída (direita) até um
//!   nó com entrada cria um cabo (`on_connect`);
//! - clicar seleciona nó (`on_node_click`) ou cabo (`on_cable_click`); Delete apaga o cabo
//!   selecionado (`on_cable_delete`).
//! - com `snap`, o nó desliza de ponto em ponto da grade (`glide_duration_ms` e a curva
//!   `glide_easing`, que pode ser uma `cubic-bezier` com os pontos de controle);
//! - áreas ([`GraphZone`]): o nó com [`GraphNode::zones`] só fica dentro delas; solto fora,
//!   desliza até o lugar válido mais perto.
//!
//! Os eventos levam o id (texto) do nó ou do cabo; os dados ficam no próprio controle
//! ([`NodeGraph::node`], [`NodeGraph::cable`]).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use aylis_core::{
    Brush, Canvas, Color, Component, ControlBase, Easing, EventArgs, EventCtx, FontWeight, Key, KeyEvent,
    PaintCtx, Path, PointF, PointerButton, PointerEvent, RectF, Stroke, TextAlign, Trimming, WheelEvent, properties,
};

use crate::leaf_control;

/// Um nó do grafo. Posição e tamanho em unidades do "mundo" (antes do zoom).
#[derive(Clone, Debug, PartialEq)]
pub struct GraphNode {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub icon: String,
    /// Cor de destaque (barra lateral, portas, cabos que saem dele). `None` = `primary`.
    pub color: Option<Color>,
    pub position: PointF,
    pub width: f32,
    pub has_input: bool,
    pub has_output: bool,
    /// Medidor de nível embaixo (0 a 1); `None` = sem medidor.
    pub level: Option<f32>,
    /// Selos em cima, à direita ("exclusivo", "5.0 ms").
    pub badges: Vec<String>,
    /// As áreas ([`GraphZone`], pelo id) onde o nó pode ficar; vazio = em qualquer lugar.
    /// Solto fora delas, ele desliza até o lugar válido mais perto.
    pub zones: Vec<String>,
}

impl GraphNode {
    pub fn new(id: impl Into<String>, title: impl Into<String>, x: f32, y: f32) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            subtitle: String::new(),
            icon: String::new(),
            color: None,
            position: PointF::new(x, y),
            width: 300.0,
            has_input: true,
            has_output: true,
            level: None,
            badges: Vec::new(),
            zones: Vec::new(),
        }
    }

    /// Acrescenta uma área onde o nó pode ficar (veja [`GraphNode::zones`]).
    pub fn zone(mut self, id: impl Into<String>) -> Self {
        self.zones.push(id.into());
        self
    }

    pub fn subtitle(mut self, s: impl Into<String>) -> Self {
        self.subtitle = s.into();
        self
    }

    pub fn icon(mut self, s: impl Into<String>) -> Self {
        self.icon = s.into();
        self
    }

    pub fn color(mut self, c: Color) -> Self {
        self.color = Some(c);
        self
    }

    /// Só saída (uma fonte: microfone).
    pub fn source(mut self) -> Self {
        self.has_input = false;
        self
    }

    /// Só entrada (um destino: alto-falante).
    pub fn sink(mut self) -> Self {
        self.has_output = false;
        self
    }

    pub fn level(mut self, v: f32) -> Self {
        self.level = Some(v);
        self
    }

    pub fn badge(mut self, b: impl Into<String>) -> Self {
        self.badges.push(b.into());
        self
    }

    fn height(&self) -> f32 {
        if self.level.is_some() { 84.0 } else { 72.0 }
    }

    fn rect(&self) -> RectF {
        RectF::new(self.position.x, self.position.y, self.width, self.height())
    }

    fn out_port(&self) -> PointF {
        PointF::new(self.position.x + self.width, self.position.y + self.height() / 2.0)
    }

    fn in_port(&self) -> PointF {
        PointF::new(self.position.x, self.position.y + self.height() / 2.0)
    }
}

/// Uma área do grafo (no mundo, como os nós): desenhada no fundo, com o título no canto, e o
/// lugar onde ficam os nós que a citam em [`GraphNode::zones`]. Uma área do tamanho de um nó
/// é uma vaga fixa.
#[derive(Clone, Debug, PartialEq)]
pub struct GraphZone {
    pub id: String,
    pub title: String,
    pub rect: RectF,
    /// Cor do fundo e da borda em destaque. `None` = `primary`.
    pub color: Option<Color>,
}

impl GraphZone {
    pub fn new(id: impl Into<String>, title: impl Into<String>, rect: RectF) -> Self {
        Self { id: id.into(), title: title.into(), rect, color: None }
    }

    pub fn color(mut self, c: Color) -> Self {
        self.color = Some(c);
        self
    }
}

/// Um cabo, de um nó (saída) a outro (entrada).
#[derive(Clone, Debug, PartialEq)]
pub struct GraphCable {
    pub id: String,
    pub from: String,
    pub to: String,
    /// Rótulo no meio ("0.0 dB", "mudo").
    pub label: String,
    /// Tracejado (desligado, mudo).
    pub dashed: bool,
    /// `None` = a cor do nó de origem.
    pub color: Option<Color>,
}

impl GraphCable {
    pub fn new(id: impl Into<String>, from: impl Into<String>, to: impl Into<String>) -> Self {
        Self { id: id.into(), from: from.into(), to: to.into(), label: String::new(), dashed: false, color: None }
    }

    pub fn label(mut self, l: impl Into<String>) -> Self {
        self.label = l.into();
        self
    }

    pub fn dashed(mut self, d: bool) -> Self {
        self.dashed = d;
        self
    }
}

/// O que está selecionado.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum GraphSelection {
    #[default]
    None,
    Node(String),
    Cable(String),
}

#[derive(Clone, Debug, PartialEq)]
enum Drag {
    None,
    Pan { start: PointF, origin: PointF },
    Node { id: String, grab: PointF, moved: bool },
    Wire { from: String, at: PointF },
}

const GRID: f32 = 24.0;
/// Menor passo da grade na tela (pixels); abaixo dele, o passo dobra.
const GRID_MIN_STEP: f32 = 16.0;
const MIN_ZOOM: f32 = 0.3;
const MAX_ZOOM: f32 = 2.0;
const PORT: f32 = 6.0;
const BUTTON: f32 = 30.0;

/// Um nó deslizando até a posição encaixada: o desenho vai de `from` a `to` (a posição real)
/// em `glide_duration_ms`. `start` é a hora do primeiro quadro; `shown`, onde o último quadro o pôs.
#[derive(Clone, Copy, Debug)]
struct Glide {
    from: PointF,
    to: PointF,
    start: Option<f64>,
    shown: PointF,
}

/// Editor de nós e cabos. Veja o módulo.
pub struct NodeGraph {
    pub base: ControlBase,
    /// Encaixa o nó na grade enquanto ele é arrastado e ao soltar.
    pub snap: bool,
    /// Pinta a grade de pontos no fundo.
    pub show_grid: bool,
    /// Quanto o nó leva para deslizar até o lugar (o ponto da grade, a área válida), em ms;
    /// 0 = pula direto.
    pub glide_duration_ms: f64,
    /// A curva do deslizar (a velocidade ao longo do tempo).
    pub glide_easing: Easing,
    nodes: Vec<GraphNode>,
    zones: Vec<GraphZone>,
    cables: Vec<GraphCable>,
    selection: GraphSelection,
    /// Deslocamento da vista (pixels) e zoom.
    pan: PointF,
    zoom: f32,
    drag: Drag,
    next_cable: u64,
    hover_port: Cell<Option<usize>>,
    /// A chave da camada da grade no último quadro (para soltar a anterior ao mudar o zoom).
    grid_key: Cell<u64>,
    /// Os nós deslizando até a grade (pelo id). Só o arraste com `snap` cria; a posição
    /// mudada pelo código (`add_node`, `node_mut`) aparece direto e descarta a animação.
    glides: RefCell<HashMap<String, Glide>>,
    /// O usuário já mexeu na vista (aí o controle não enquadra mais sozinho).
    user_view: bool,
    /// A vista já foi enquadrada uma vez com conteúdo: daí em diante, mudar de tamanho (um
    /// painel abrindo do lado) mantém o `pan` e o `zoom`.
    fitted: bool,
}

impl Default for NodeGraph {
    fn default() -> Self {
        let mut base = ControlBase::new(640.0, 400.0);
        base.set_can_focus(true).set_clip_children(true).set_pan_on_touch(false);
        Self {
            base,
            snap: true,
            show_grid: true,
            glide_duration_ms: 90.0,
            glide_easing: Easing::OutCubic,
            nodes: Vec::new(),
            zones: Vec::new(),
            cables: Vec::new(),
            selection: GraphSelection::None,
            pan: PointF::new(0.0, 0.0),
            zoom: 1.0,
            drag: Drag::None,
            next_cable: 1,
            hover_port: Cell::new(None),
            grid_key: Cell::new(0),
            glides: RefCell::new(HashMap::new()),
            user_view: false,
            fitted: false,
        }
    }
}

/// O ponto da grade do encaixe mais perto de `p` (no mundo).
fn snap_to_grid(p: PointF) -> PointF {
    PointF::new((p.x / GRID).round() * GRID, (p.y / GRID).round() * GRID)
}

/// Curva que sai na horizontal e chega na horizontal (como a dos editores de nós).
fn cable_path(a: PointF, b: PointF) -> (Path, PointF) {
    let dx = b.x - a.x;
    let off = if dx >= 0.0 { 0.5 * dx } else { 6.25 * (-dx).sqrt() };
    let (c1, c2) = (PointF::new(a.x + off, a.y), PointF::new(b.x - off, b.y));
    let mut p = Path::new();
    p.move_to(a.x, a.y).cubic_to(c1.x, c1.y, c2.x, c2.y, b.x, b.y);
    let mid = PointF::new((a.x + 3.0 * c1.x + 3.0 * c2.x + b.x) / 8.0, (a.y + b.y) / 2.0);
    (p, mid)
}

impl NodeGraph {
    // ----- dados -----

    /// Acrescenta (ou substitui, pelo id) um nó.
    pub fn add_node(&mut self, node: GraphNode) {
        match self.nodes.iter_mut().find(|n| n.id == node.id) {
            Some(n) => *n = node,
            None => self.nodes.push(node),
        }
    }

    /// Remove o nó e os cabos dele.
    pub fn remove_node(&mut self, id: &str) {
        self.nodes.retain(|n| n.id != id);
        self.cables.retain(|c| c.from != id && c.to != id);
        if self.selection == GraphSelection::Node(id.to_string()) {
            self.selection = GraphSelection::None;
        }
    }

    pub fn node(&self, id: &str) -> Option<&GraphNode> {
        self.nodes.iter().find(|n| n.id == id)
    }

    pub fn node_mut(&mut self, id: &str) -> Option<&mut GraphNode> {
        self.nodes.iter_mut().find(|n| n.id == id)
    }

    pub fn nodes(&self) -> &[GraphNode] {
        &self.nodes
    }

    /// Nível do medidor de um nó (chamado várias vezes por segundo).
    pub fn set_level(&mut self, id: &str, level: f32) {
        if let Some(n) = self.node_mut(id) {
            n.level = Some(level.clamp(0.0, 1.0));
        }
    }

    /// Acrescenta (ou substitui, pelo id) um cabo.
    pub fn connect(&mut self, cable: GraphCable) {
        match self.cables.iter_mut().find(|c| c.id == cable.id) {
            Some(c) => *c = cable,
            None => self.cables.push(cable),
        }
    }

    pub fn disconnect(&mut self, id: &str) {
        self.cables.retain(|c| c.id != id);
        if self.selection == GraphSelection::Cable(id.to_string()) {
            self.selection = GraphSelection::None;
        }
    }

    pub fn cable(&self, id: &str) -> Option<&GraphCable> {
        self.cables.iter().find(|c| c.id == id)
    }

    pub fn cable_mut(&mut self, id: &str) -> Option<&mut GraphCable> {
        self.cables.iter_mut().find(|c| c.id == id)
    }

    /// Acrescenta (ou substitui, pelo id) uma área.
    pub fn add_zone(&mut self, zone: GraphZone) {
        match self.zones.iter_mut().find(|z| z.id == zone.id) {
            Some(z) => *z = zone,
            None => self.zones.push(zone),
        }
    }

    pub fn remove_zone(&mut self, id: &str) {
        self.zones.retain(|z| z.id != id);
    }

    pub fn zone(&self, id: &str) -> Option<&GraphZone> {
        self.zones.iter().find(|z| z.id == id)
    }

    pub fn zone_mut(&mut self, id: &str) -> Option<&mut GraphZone> {
        self.zones.iter_mut().find(|z| z.id == id)
    }

    pub fn zones(&self) -> &[GraphZone] {
        &self.zones
    }

    /// Onde o nó deve ficar se for solto em `at`: `at` mesmo, se ele não tem áreas ou já
    /// está inteiro dentro de uma delas; senão, o lugar mais perto dentro de uma das áreas
    /// dele (num ponto da grade, com `snap`, se couber). Área que não existe é ignorada; sem
    /// nenhuma que exista, fica em `at`.
    pub fn valid_position(&self, id: &str, at: PointF) -> PointF {
        let Some(n) = self.node(id) else { return at };
        let (w, h) = (n.width, n.height());
        let mut best: Option<(f32, PointF)> = None;
        for z in n.zones.iter().filter_map(|z| self.zone(z)) {
            let r = z.rect;
            if at.x >= r.x - 0.01 && at.y >= r.y - 0.01 && at.x + w <= r.right() + 0.01 && at.y + h <= r.bottom() + 0.01 {
                return at;
            }
            let p = PointF::new(self.clamp_axis(at.x, r.x, r.width, w), self.clamp_axis(at.y, r.y, r.height, h));
            let d = (p.x - at.x).powi(2) + (p.y - at.y).powi(2);
            if best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, p));
            }
        }
        best.map_or(at, |(_, p)| p)
    }

    /// `v` dentro de `[lo, lo + len - size]` (o nó inteiro na área), num ponto da grade com
    /// `snap` se houver um nesse intervalo. Nó maior que a área: encosta no começo dela.
    fn clamp_axis(&self, v: f32, lo: f32, len: f32, size: f32) -> f32 {
        let hi = lo + len - size;
        if hi < lo {
            return lo;
        }
        let x = v.clamp(lo, hi);
        if !self.snap {
            return x;
        }
        let s = (x / GRID).round() * GRID;
        let s = if s < lo { s + GRID } else if s > hi { s - GRID } else { s };
        if (lo..=hi).contains(&s) { s } else { x }
    }

    pub fn cables(&self) -> &[GraphCable] {
        &self.cables
    }

    pub fn selection(&self) -> &GraphSelection {
        &self.selection
    }

    pub fn select(&mut self, selection: GraphSelection) {
        self.selection = selection;
    }

    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    /// Um cabo novo de `from` para `to` é aceito? (não liga um nó nele mesmo nem repete).
    pub fn can_connect(&self, from: &str, to: &str) -> bool {
        from != to
            && self.node(from).is_some_and(|n| n.has_output)
            && self.node(to).is_some_and(|n| n.has_input)
            && !self.cables.iter().any(|c| c.from == from && c.to == to)
    }

    // ----- vista -----

    fn to_world(&self, p: PointF) -> PointF {
        PointF::new((p.x - self.pan.x) / self.zoom, (p.y - self.pan.y) / self.zoom)
    }

    /// Ponto do mundo (dos nós) na tela (local do controle).
    pub fn to_view(&self, p: PointF) -> PointF {
        PointF::new(p.x * self.zoom + self.pan.x, p.y * self.zoom + self.pan.y)
    }

    /// A grade de pontos. Com o zoom afastado, o passo dobra até ficar com pelo menos
    /// `GRID_MIN_STEP` pixels (os pontos que sobram ainda são da grade do encaixe), e o
    /// número de pontos fica limitado pela área. Na placa de vídeo, os pontos vão numa camada
    /// guardada que não depende do deslocamento da vista: arrastar a vista ou repintar os nós
    /// (os medidores) só recompõe a imagem, que é refeita quando o zoom, a cor ou o tamanho
    /// mudam. Na CPU, compor a camada do tamanho do controle custa mais que os pontos (medido
    /// em `tests/node_graph_grid.rs`), e eles são desenhados direto.
    fn paint_grid(&self, canvas: &mut dyn Canvas, r: RectF, dot: Color) {
        use std::hash::{Hash, Hasher};
        let mut step = GRID * self.zoom;
        while step < GRID_MIN_STEP {
            step *= 2.0;
        }
        let size = (1.6 * self.zoom).clamp(1.0, 2.2);
        // Um passo a mais à esquerda e em cima: a camada começa no ponto antes do primeiro
        // visível, e o desenho dentro dela é sempre o mesmo, qualquer que seja o `pan`.
        let x0 = self.pan.x.rem_euclid(step) - step;
        let y0 = self.pan.y.rem_euclid(step) - step;
        let layer = RectF::new(r.x + x0, r.y + y0, r.width + step + size, r.height + step + size);
        let mut h = std::collections::hash_map::DefaultHasher::new();
        ("NodeGraph.grid", step.to_bits(), size.to_bits(), dot, layer.width.to_bits(), layer.height.to_bits()).hash(&mut h);
        let key = h.finish();
        let cached = canvas.gpu_device().is_some();
        let old = self.grid_key.replace(if cached { key } else { 0 });
        if old != 0 && old != key {
            canvas.forget_cached(old);
        }
        if cached && canvas.begin_cached(key, layer) {
            return;
        }
        let brush = Brush::Solid(dot);
        let mut y = step;
        while y < layer.height {
            let mut x = step;
            while x < layer.width {
                canvas.fill_rect(RectF::new(layer.x + x - size / 2.0, layer.y + y - size / 2.0, size, size), size / 2.0, &brush);
                x += step;
            }
            y += step;
        }
        if cached {
            canvas.end_cached();
        }
    }

    /// Põe o nó `id` na posição `to` (já gravada nele) deslizando de onde ele está na tela:
    /// de `from` (a posição real de antes) ou, se já deslizava até ela, de onde o último quadro
    /// o pôs.
    fn glide(&self, id: &str, from: PointF, to: PointF) {
        if from == to || self.glide_duration_ms <= 0.0 {
            return;
        }
        let mut glides = self.glides.borrow_mut();
        let from = glides.get(id).filter(|g| g.to == from).map_or(from, |g| g.shown);
        glides.insert(id.to_string(), Glide { from, to, start: None, shown: from });
    }

    /// Onde o nó está desenhado agora: a posição real ou, enquanto desliza até ela, onde o
    /// último quadro o pôs.
    pub fn shown_position(&self, id: &str) -> Option<PointF> {
        let real = self.node(id)?.position;
        Some(self.glides.borrow().get(id).filter(|g| g.to == real).map_or(real, |g| g.shown))
    }

    /// Avança as animações até `time` e devolve o deslocamento do desenho de cada nó que
    /// ainda desliza (a posição na tela menos a real). As que terminaram, ou cujo nó mudou de
    /// posição pelo código, saem.
    fn glide_offsets(&self, time: f64) -> HashMap<String, PointF> {
        let mut out = HashMap::new();
        let mut glides = self.glides.borrow_mut();
        if glides.is_empty() {
            return out;
        }
        glides.retain(|id, g| {
            let Some(n) = self.node(id) else { return false };
            if n.position != g.to {
                return false;
            }
            let start = *g.start.get_or_insert(time);
            let t = ((time - start) * 1000.0 / self.glide_duration_ms.max(1.0)).clamp(0.0, 1.0) as f32;
            if t >= 1.0 {
                return false;
            }
            let e = self.glide_easing.apply(t);
            g.shown = PointF::new(g.from.x + (g.to.x - g.from.x) * e, g.from.y + (g.to.y - g.from.y) * e);
            out.insert(id.clone(), PointF::new(g.shown.x - g.to.x, g.shown.y - g.to.y));
            true
        });
        out
    }

    fn zoom_at(&mut self, factor: f32, at: PointF) {
        let world = self.to_world(at);
        self.zoom = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        self.pan = PointF::new(at.x - world.x * self.zoom, at.y - world.y * self.zoom);
    }

    /// Ajusta zoom e posição para todos os nós e áreas caberem.
    pub fn fit(&mut self) {
        let mut rects = self.nodes.iter().map(|n| n.rect()).chain(self.zones.iter().map(|z| z.rect));
        let Some(mut bounds) = rects.next() else {
            self.pan = PointF::new(0.0, 0.0);
            self.zoom = 1.0;
            return;
        };
        for r in rects {
            bounds = bounds.union(r);
        }
        let view = self.base.bounds();
        if view.width > 0.0 && view.height > 0.0 {
            self.fitted = true;
        }
        let margin = 40.0;
        let zx = (view.width - 2.0 * margin) / bounds.width.max(1.0);
        let zy = (view.height - 2.0 * margin) / bounds.height.max(1.0);
        self.zoom = zx.min(zy).clamp(MIN_ZOOM, 1.0);
        self.pan = PointF::new(
            view.width / 2.0 - (bounds.x + bounds.width / 2.0) * self.zoom,
            view.height / 2.0 - (bounds.y + bounds.height / 2.0) * self.zoom,
        );
    }

    /// Botões de zoom no canto de baixo à esquerda: (+, −, enquadrar).
    fn buttons(&self) -> [RectF; 3] {
        let h = self.base.bounds().height;
        let x = 12.0;
        let y = h - 12.0 - 3.0 * BUTTON;
        [0, 1, 2].map(|i| RectF::new(x, y + i as f32 * BUTTON, BUTTON, BUTTON))
    }

    // ----- testes de clique (em coordenadas do mundo) -----

    fn node_at(&self, w: PointF) -> Option<usize> {
        self.nodes.iter().rposition(|n| n.rect().contains(w))
    }

    fn out_port_at(&self, w: PointF) -> Option<usize> {
        let r = (PORT + 6.0) / self.zoom.min(1.0);
        self.nodes.iter().rposition(|n| {
            let p = n.out_port();
            n.has_output && (w.x - p.x).hypot(w.y - p.y) <= r
        })
    }

    fn cable_at(&self, w: PointF) -> Option<usize> {
        let tolerance = 6.0 / self.zoom;
        self.cables.iter().rposition(|c| {
            let (Some(a), Some(b)) = (self.node(&c.from), self.node(&c.to)) else { return false };
            cable_path(a.out_port(), b.in_port()).0.distance_to(w) <= tolerance
        })
    }

    /// Nó que aceita um cabo solto em `w` (dentro dele ou perto da porta de entrada).
    fn drop_target(&self, from: &str, w: PointF) -> Option<String> {
        let radius = 40.0 / self.zoom;
        self.nodes
            .iter()
            .filter(|n| self.can_connect(from, &n.id))
            .find(|n| n.rect().contains(w) || (w.x - n.in_port().x).hypot(w.y - n.in_port().y) <= radius)
            .map(|n| n.id.clone())
    }

    fn accent(&self, ctx: &PaintCtx<'_>, node: &GraphNode) -> Color {
        node.color.unwrap_or_else(|| ctx.theme.color("primary"))
    }
}

impl Component for NodeGraph {
    leaf_control!("NodeGraph");

    properties! {
        snap: bool => "Behavior",
        show_grid: bool => "Appearance",
        glide_duration_ms: f64 => "Animation",
        glide_easing: Easing => "Animation";
        events: on_node_click: String, on_node_moved: String, on_cable_click: String, on_cable_delete: String, on_connect: String, on_pane_click: ()
    }

    /// Enquadra os nós ao ganhar tamanho, até a vista ser enquadrada uma vez com conteúdo (aqui
    /// ou pelo [`fit`](NodeGraph::fit) do código) ou o usuário mexer nela. Depois, mudar de
    /// tamanho (um painel abrindo do lado) não mexe na vista: o canto de cima à esquerda fica
    /// parado, e o que sai pela borda é cortado.
    fn resized(&mut self, ctx: &mut EventCtx<'_>) {
        if !self.user_view && !self.fitted {
            self.fit();
            ctx.repaint();
        }
    }

    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        let p = event.position;
        if event.button != PointerButton::Primary {
            return;
        }
        // Botões de zoom.
        let buttons = self.buttons();
        let center = PointF::new(self.base.bounds().width / 2.0, self.base.bounds().height / 2.0);
        if buttons.iter().any(|b| b.contains(p)) {
            self.user_view = true;
        }
        if buttons[0].contains(p) {
            self.zoom_at(1.2, center);
        } else if buttons[1].contains(p) {
            self.zoom_at(1.0 / 1.2, center);
        } else if buttons[2].contains(p) {
            self.fit();
        } else {
            let w = self.to_world(p);
            if let Some(i) = self.out_port_at(w) {
                self.drag = Drag::Wire { from: self.nodes[i].id.clone(), at: w };
            } else if let Some(i) = self.node_at(w) {
                let n = &self.nodes[i];
                let id = n.id.clone();
                self.drag = Drag::Node { id: id.clone(), grab: PointF::new(w.x - n.position.x, w.y - n.position.y), moved: false };
                // O nó escolhido fica por cima.
                let node = self.nodes.remove(i);
                self.nodes.push(node);
                self.selection = GraphSelection::Node(id.clone());
                ctx.fire("on_node_click", EventArgs::Text(id));
            } else if let Some(i) = self.cable_at(w) {
                let id = self.cables[i].id.clone();
                self.selection = GraphSelection::Cable(id.clone());
                ctx.fire("on_cable_click", EventArgs::Text(id));
            } else {
                self.drag = Drag::Pan { start: p, origin: self.pan };
                if self.selection != GraphSelection::None {
                    self.selection = GraphSelection::None;
                }
                ctx.fire("on_pane_click", EventArgs::None);
            }
        }
        ctx.repaint();
    }

    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        let p = event.position;
        let w = self.to_world(p);
        match &mut self.drag {
            Drag::None => {
                let hover = self.out_port_at(w);
                if hover != self.hover_port.get() {
                    self.hover_port.set(hover);
                    ctx.repaint();
                }
                return;
            }
            Drag::Pan { start, origin } => {
                self.pan = PointF::new(origin.x + p.x - start.x, origin.y + p.y - start.y);
                self.user_view = true;
            }
            Drag::Node { id, grab, moved } => {
                *moved = true;
                let (id, grab) = (id.clone(), *grab);
                // A posição vem do ponto agarrado (a inicial mais o deslocamento do mouse), e
                // com `snap` anda de ponto em ponto da grade já durante o arraste.
                let mut at = PointF::new(w.x - grab.x, w.y - grab.y);
                if self.snap {
                    at = snap_to_grid(at);
                }
                let snap = self.snap;
                let Some(n) = self.node_mut(&id) else { return };
                let from = n.position;
                if from == at {
                    return;
                }
                n.position = at;
                // Com `snap`, desliza de um ponto da grade ao outro em vez de pular.
                if snap {
                    self.glide(&id, from, at);
                }
            }
            Drag::Wire { at, .. } => *at = w,
        }
        ctx.repaint();
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        let w = self.to_world(event.position);
        match std::mem::replace(&mut self.drag, Drag::None) {
            Drag::Node { id, moved: true, .. } => {
                let snap = self.snap;
                if let Some(from) = self.node(&id).map(|n| n.position) {
                    let snapped = if snap { snap_to_grid(from) } else { from };
                    // Fora das áreas dele, vai para o lugar válido mais perto.
                    let to = self.valid_position(&id, snapped);
                    if let Some(n) = self.node_mut(&id) {
                        n.position = to;
                    }
                    self.glide(&id, from, to);
                }
                ctx.fire("on_node_moved", EventArgs::Text(id));
            }
            Drag::Wire { from, .. } => {
                if let Some(to) = self.drop_target(&from, w) {
                    let id = format!("cabo{}", self.next_cable);
                    self.next_cable += 1;
                    self.cables.push(GraphCable::new(id.clone(), from, to));
                    self.selection = GraphSelection::Cable(id.clone());
                    ctx.fire("on_connect", EventArgs::Text(id));
                }
            }
            _ => {}
        }
        ctx.repaint();
    }

    fn wheel(&mut self, ctx: &mut EventCtx<'_>, event: &WheelEvent) {
        let at = event.position;
        let factor = if event.delta.y > 0.0 { 1.1 } else { 1.0 / 1.1 };
        self.zoom_at(factor, at);
        self.user_view = true;
        ctx.repaint();
        ctx.set_handled();
    }

    /// Pinça: zoom no ponto entre os dedos; o centro andando arrasta a vista.
    fn gesture(&mut self, ctx: &mut EventCtx<'_>, event: &aylis_core::GestureEvent) {
        self.pan = self.pan + event.pan;
        self.zoom_at(event.delta_scale, event.center);
        self.user_view = true;
        ctx.repaint();
        ctx.set_handled();
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        if matches!(event.key, Key::Delete | Key::Backspace) {
            if let GraphSelection::Cable(id) = self.selection.clone() {
                self.disconnect(&id);
                ctx.fire("on_cable_delete", EventArgs::Text(id));
                ctx.repaint();
                ctx.set_handled();
            }
        }
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let theme = ctx.theme;
        let s = ctx.style;
        canvas.fill_rect(r, s.radius, &Brush::Solid(s.fill));
        canvas.save();
        canvas.clip_round_rect(r, s.radius);
        if self.show_grid {
            self.paint_grid(canvas, r, theme.color("text_muted").with_opacity(0.28));
        }
        // Os nós deslizando até a grade: o desenho (e os cabos deles) vão pela posição na
        // tela; pedem quadros só enquanto algum desliza.
        let offsets = self.glide_offsets(ctx.time);
        if !offsets.is_empty() {
            ctx.request_frame();
        }
        let shift = |id: &str, p: PointF| offsets.get(id).map_or(p, |o| PointF::new(p.x + o.x, p.y + o.y));
        canvas.save();
        canvas.translate(self.pan.x, self.pan.y);
        canvas.scale(self.zoom, self.zoom);
        let mut small = ctx.text_style();
        small.font.size = 12.0;
        small.h_align = TextAlign::Center;
        // Áreas: no fundo; as do nó sendo arrastado ficam em destaque.
        let dragged = match &self.drag {
            Drag::Node { id, .. } => self.node(id),
            _ => None,
        };
        for z in &self.zones {
            let color = z.color.unwrap_or_else(|| theme.color("primary"));
            let target = dragged.is_some_and(|n| n.zones.contains(&z.id));
            canvas.fill_rect(z.rect, 12.0, &Brush::Solid(color.with_opacity(if target { 0.14 } else { 0.06 })));
            let border = if target { Stroke::new(color, 2.0) } else { Stroke::new(theme.color("border"), 1.0).dashed(vec![6.0, 4.0]) };
            canvas.stroke_rect(z.rect, 12.0, &border);
            if !z.title.is_empty() {
                let mut title = ctx.text_style();
                title.font.size = 12.5;
                title.font.weight = FontWeight::SemiBold;
                title.color = if target { color } else { theme.color("text_muted") };
                title.trimming = Trimming::Character;
                canvas.draw_text(&z.title, RectF::new(z.rect.x + 12.0, z.rect.y + 8.0, (z.rect.width - 24.0).max(0.0), 18.0), &title);
            }
        }
        // Cabos.
        for c in &self.cables {
            let (Some(a), Some(b)) = (self.node(&c.from), self.node(&c.to)) else { continue };
            let (path, mid) = cable_path(shift(&a.id, a.out_port()), shift(&b.id, b.in_port()));
            let selected = self.selection == GraphSelection::Cable(c.id.clone());
            let color = c.color.unwrap_or_else(|| self.accent(ctx, a));
            let mut stroke = Stroke::new(color, if selected { 4.0 } else { 2.5 }).round();
            if c.dashed {
                stroke = stroke.dashed(vec![6.0, 6.0]);
                stroke.brush = Brush::Solid(theme.color("text_muted"));
            }
            if selected {
                canvas.stroke_path(&path, &Stroke::new(color.with_opacity(0.25), 10.0).round());
            }
            canvas.stroke_path(&path, &stroke);
            if !c.label.is_empty() {
                let w = canvas.measure_text(&c.label, &small).width + 14.0;
                let pill = RectF::new(mid.x - w / 2.0, mid.y - 11.0, w, 22.0);
                canvas.fill_rect(pill, 11.0, &Brush::Solid(theme.color("surface")));
                canvas.stroke_rect(pill, 11.0, &Stroke::new(if selected { color } else { theme.color("border") }, 1.0));
                small.color = theme.color("text");
                canvas.draw_text(&c.label, pill, &small);
            }
        }
        // Cabo sendo puxado.
        if let Drag::Wire { from, at } = &self.drag {
            if let Some(a) = self.node(from) {
                let (path, _) = cable_path(shift(&a.id, a.out_port()), *at);
                canvas.stroke_path(&path, &Stroke::new(self.accent(ctx, a), 2.5).round().dashed(vec![8.0, 6.0]));
            }
        }
        // Nós.
        for (i, n) in self.nodes.iter().enumerate() {
            let offset = offsets.get(&n.id).copied();
            if let Some(o) = offset {
                canvas.save();
                canvas.translate(o.x, o.y);
            }
            let rect = n.rect();
            let accent = self.accent(ctx, n);
            let selected = self.selection == GraphSelection::Node(n.id.clone());
            if let Some(shadow) = theme.shadows.get(if selected { "lg" } else { "md" }) {
                let mut glow = *shadow;
                if selected {
                    glow.color = accent.with_opacity(0.45);
                }
                canvas.draw_shadow(rect, 10.0, &glow);
            }
            canvas.fill_rect(rect, 10.0, &Brush::Solid(theme.color("surface")));
            canvas.stroke_rect(rect, 10.0, &Stroke::new(if selected { accent } else { theme.color("border") }, if selected { 2.0 } else { 1.0 }));
            canvas.save();
            canvas.clip_round_rect(rect, 10.0);
            canvas.fill_rect(RectF::new(rect.x, rect.y, 4.0, rect.height), 0.0, &Brush::Solid(accent));
            canvas.restore();
            let mut x = rect.x + 18.0;
            if !n.icon.is_empty() {
                let icon = RectF::new(x, rect.y + 18.0, 32.0, 32.0);
                canvas.fill_rect(icon, 8.0, &Brush::Solid(accent.with_opacity(0.15)));
                ctx.draw_icon(canvas, &n.icon, icon.deflate(aylis_core::Bounds::all(6.0)), accent);
                x += 44.0;
            }
            let mut title = ctx.text_style();
            title.font.weight = FontWeight::SemiBold;
            title.font.size = 15.0;
            title.trimming = Trimming::Character;
            let text_w = rect.right() - x - 14.0;
            canvas.draw_text(&n.title, RectF::new(x, rect.y + 14.0, text_w, 22.0), &title);
            if !n.subtitle.is_empty() {
                let mut sub = ctx.text_style();
                sub.color = theme.color("text_muted");
                sub.font.size = 12.5;
                canvas.draw_text(&n.subtitle, RectF::new(x, rect.y + 36.0, text_w, 18.0), &sub);
            }
            if let Some(level) = n.level {
                let track = RectF::new(x, rect.bottom() - 16.0, rect.right() - x - 16.0, 4.0);
                canvas.fill_rect(track, 2.0, &Brush::Solid(theme.color("track")));
                let w = track.width * level.clamp(0.0, 1.0);
                if w > 0.0 {
                    canvas.fill_rect(RectF::new(track.x, track.y, w, track.height), 2.0, &Brush::Solid(accent));
                }
            }
            // Selos em cima, encostados na borda direita.
            let mut bx = rect.right() - 12.0;
            for b in n.badges.iter().rev() {
                let w = canvas.measure_text(b, &small).width + 12.0;
                bx -= w;
                let pill = RectF::new(bx, rect.y - 10.0, w, 20.0);
                canvas.fill_rect(pill, 10.0, &Brush::Solid(theme.color("surface_2")));
                canvas.stroke_rect(pill, 10.0, &Stroke::new(theme.color("border"), 1.0));
                small.color = theme.color("text_muted");
                canvas.draw_text(b, pill, &small);
                bx -= 4.0;
            }
            // Portas.
            let port = |canvas: &mut dyn Canvas, p: PointF, big: bool| {
                let d = if big { PORT * 2.0 + 4.0 } else { PORT * 2.0 };
                let pr = RectF::new(p.x - d / 2.0, p.y - d / 2.0, d, d);
                canvas.fill_ellipse(pr, &Brush::Solid(accent));
                canvas.stroke_ellipse(pr, &Stroke::new(theme.color("surface"), 2.0));
            };
            if n.has_input {
                port(canvas, n.in_port(), false);
            }
            if n.has_output {
                port(canvas, n.out_port(), self.hover_port.get() == Some(i));
            }
            if offset.is_some() {
                canvas.restore();
            }
        }
        canvas.restore();
        // Botões de zoom (fora da escala).
        let icons = ["plus", "minus", "fullscreen"];
        let group = self.buttons();
        let all = group[0].union(group[2]);
        canvas.fill_rect(all, 8.0, &Brush::Solid(theme.color("surface")));
        canvas.stroke_rect(all, 8.0, &Stroke::new(theme.color("border"), 1.0));
        for (b, icon) in group.iter().zip(icons) {
            ctx.draw_icon(canvas, icon, b.deflate(aylis_core::Bounds::all(8.0)), theme.color("text"));
        }
        canvas.restore();
        if s.border_width > 0.0 {
            canvas.stroke_rect(r, s.radius, &Stroke::new(s.border_color, s.border_width));
        }
    }
}

