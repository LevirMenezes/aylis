//! [`VirtualList`]: lista de itens desenhados com um modelo seu (como o `RecyclerView` do
//! Android). Só existem as linhas visíveis (e mais duas): ao
//! rolar, as que saem por um lado são reaproveitadas para os itens que entram pelo outro,
//! então uma lista de um milhão de itens custa o mesmo que uma de vinte.
//!
//! O modelo é o primeiro filho da lista (desenhado no próprio designer: um painel com
//! imagem, textos, botões...) ou um form inteiro do projeto (`item_form`). Cada linha é
//! uma cópia dele. Ao mostrar o item `i` numa linha, a lista preenche os componentes de
//! `item_bindings` com os valores da fonte (se houver) e dispara `on_bind` com `i`: o handler
//! acha a linha com [`VirtualList::item`] e preenche o resto. Perto do fim, `on_load_more`
//! avisa (uma vez por tamanho) para a lista infinita: o handler busca mais e aumenta
//! `item_count`.
//!
//! Formatos: lista vertical (o normal) ou horizontal (`orientation`), e grade com `columns`
//! itens por linha (ou por coluna, na horizontal). O tamanho de cada item pode variar: `sizes`
//! (`80;120;80`, o resto com `item_height`) ou, pelo código, [`VirtualList::set_sizer`]; as
//! posições ficam somadas, e achar o primeiro item à vista é uma busca binária.
//!
//! Decidido em 22/11 (o relatório de um player de música portado para o Aylis), sem impor
//! colunas à linha: a seleção (`selection`, `item_index`, `selected`) com a linha marcada pelo
//! estado `checked` do tema, os eventos com o índice (`on_item_click`, `on_item_dbl_click`,
//! `on_item_activate`, `on_change`), o teclado, a barra de rolagem (`scroll_bar`) e vários
//! modelos de linha: cada filho direto é um modelo, e `kinds` (ou `kind_field`, ou
//! [`VirtualList::set_kind`]) diz qual vale em cada item. O cabeçalho é outro componente, o
//! `ListHeader`, que alinha títulos a componentes do modelo pelo nome.
//!
//! O chat: `anchor: end` abre no fim e fica no fim quando chegam itens (se já estava lá);
//! `load_more_at: start` (ou `both`) pede as mensagens antigas pelo `on_load_previous`, e
//! [`VirtualList::insert_items`] as põe no começo sem mexer no que se lê nem preencher de novo
//! as linhas à vista. [`VirtualList::scroll_to_item`] rola até um item no começo, no meio ou no
//! fim da área (com `animated`, deslizando; a pessoa rolando no meio para o deslize),
//! `scroll_offset` lê e grava a rolagem, `scroll_by` anda uma distância e `item_extent` dá a
//! largura útil do item. O `on_scroll` avisa a rolagem da pessoa (roda, dedo, barra, teclado),
//! não a do código.
//!
//! Altura pelo conteúdo: com `measure_items`, cada linha que aparece é medida pelo `auto_size`
//! (a altura que o conteúdo pede na largura do item), depois do `on_bind` e antes da pintura; os
//! itens que ainda não apareceram ficam com o `item_height`, e o item à vista não pula quando a
//! medida corrige a posição. Mudou o conteúdo de um item: [`VirtualList::invalidate_sizes`]. As
//! somas dos tamanhos ficam numa árvore: com um milhão de itens, rolar, medir e trocar um
//! tamanho custam o que aparece, não o total.
//!
//! Com `auto_size`, a lista fica da altura de todas as linhas (mais o padding, dentro do
//! `min_height` e do `max_height`). Com muitos itens, use o `max_height`: sem ele, todas as
//! linhas ficam à vista e são criadas.

use std::cell::RefCell;
use std::collections::HashMap;

use aylis_core::{ArrangeItem, ChildPointer, Component, ComponentId, ControlBase, EventArgs, EventCtx, Key, KeyEvent, PointF, PointerEvent, PropEnum, PropValue, RectF, Ui, WheelEvent, properties};

use crate::leaf_control;

/// De onde vêm os valores dos itens (um dataset, uma lista em memória...).
pub trait RowSource {
    /// Quantos itens.
    fn count(&self, ui: &Ui) -> usize;
    /// O valor do campo `field` no item `row`, como texto.
    fn value(&self, ui: &Ui, row: usize, field: &str) -> Option<String>;
    /// O campo como aparece na tela (o formato, o lógico traduzido), para as propriedades de
    /// texto; o padrão é o [`value`](Self::value). Os tipos (lógico, número, cor) leem o valor.
    fn text(&self, ui: &Ui, row: usize, field: &str) -> Option<String> {
        self.value(ui, row, field)
    }
}

/// Linhas a mais além das visíveis (as que estão entrando na tela).
const SPARE: usize = 2;
/// A quantos itens do fim `on_load_more` avisa.
const LOAD_MORE_AHEAD: usize = 5;

/// Para onde a lista corre.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ListOrientation {
    #[default]
    Vertical,
    Horizontal,
}

impl PropEnum for ListOrientation {
    const NAMES: &'static [&'static str] = &["vertical", "horizontal"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Vertical, Self::Horizontal].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// O tamanho de cada item, pelo código (variável).
pub type Sizer = Box<dyn Fn(usize) -> f32>;

/// O modelo de cada item, pelo código: o nome de um dos modelos (vazio: o primeiro).
pub type Kinder = Box<dyn Fn(usize) -> String>;

/// Quantas linhas a lista deixa escolher.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SelectionMode {
    /// Nenhuma (como antes): a lista não marca linha nem recebe o foco.
    #[default]
    None,
    Single,
    /// Várias, com Ctrl (uma a uma) e Shift (o intervalo).
    Multiple,
}

impl PropEnum for SelectionMode {
    const NAMES: &'static [&'static str] = &["none", "single", "multiple"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::None, Self::Single, Self::Multiple].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Quando aparece a barra de rolagem da lista.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScrollBarMode {
    /// Nunca (como antes): rola pela roda e pelo toque.
    #[default]
    None,
    /// Quando os itens passam da área.
    Auto,
    Always,
}

impl PropEnum for ScrollBarMode {
    const NAMES: &'static [&'static str] = &["none", "auto", "always"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::None, Self::Auto, Self::Always].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// A largura da barra de rolagem.
const BAR: f32 = 10.0;

/// Quanto leva a rolagem animada do código (`scroll_to` e `scroll_to_item` com `animated`).
const SCROLL_MS: f32 = 320.0;

/// Onde a lista se apoia (a `VirtualList.anchor`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ListAnchor {
    /// No começo (o normal).
    #[default]
    Start,
    /// No fim (o chat): abre no fim e fica no fim quando chegam itens ou as linhas medidas
    /// mudam de altura, se já estava lá.
    End,
}

impl PropEnum for ListAnchor {
    const NAMES: &'static [&'static str] = &["start", "end"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Start, Self::End].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// De que lado a lista pede mais itens (a `VirtualList.load_more_at`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LoadMoreAt {
    /// Perto do fim: o `on_load_more` (o normal).
    #[default]
    End,
    /// Perto do começo: o `on_load_previous` (as mensagens antigas de um chat).
    Start,
    Both,
}

impl PropEnum for LoadMoreAt {
    const NAMES: &'static [&'static str] = &["end", "start", "both"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::End, Self::Start, Self::Both].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Onde o item fica na área ao rolar até ele ([`VirtualList::scroll_to_item`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScrollAlign {
    /// O começo do item no começo da área.
    #[default]
    Start,
    Center,
    /// O fim do item no fim da área.
    End,
}

impl PropEnum for ScrollAlign {
    const NAMES: &'static [&'static str] = &["start", "center", "end"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Start, Self::Center, Self::End].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// A soma dos tamanhos das linhas (uma árvore de Fenwick): o começo de uma linha, a linha num
/// ponto e a troca do tamanho de uma linha custam `log n`; itens novos no fim entram um a um.
/// Em `f64`: um milhão de linhas de 64 pontos passa da precisão do `f32`.
#[derive(Default)]
struct SizeTree {
    /// Montada para os tamanhos de agora (cai quando a regra dos tamanhos muda).
    valid: bool,
    sizes: Vec<f32>,
    /// Os nós, a partir de 1 (`nodes[0]` não é usado).
    nodes: Vec<f64>,
}

impl SizeTree {
    fn len(&self) -> usize {
        self.sizes.len()
    }

    fn rebuild(&mut self, sizes: &[f32]) {
        let n = sizes.len();
        let mut nodes = vec![0.0f64; n + 1];
        for i in 1..=n {
            nodes[i] += f64::from(sizes[i - 1]);
            let j = i + (i & i.wrapping_neg());
            if j <= n {
                nodes[j] += nodes[i];
            }
        }
        self.sizes = sizes.to_vec();
        self.nodes = nodes;
        self.valid = true;
    }

    fn push(&mut self, size: f32) {
        if self.nodes.is_empty() {
            self.nodes.push(0.0);
        }
        self.sizes.push(size);
        let i = self.sizes.len();
        let low = i & i.wrapping_neg();
        let node = f64::from(size) + self.prefix(i - 1) - self.prefix(i - low);
        self.nodes.push(node);
    }

    fn truncate(&mut self, n: usize) {
        self.sizes.truncate(n);
        self.nodes.truncate(n + 1);
    }

    fn set(&mut self, line: usize, size: f32) {
        let Some(old) = self.sizes.get(line).copied() else { return };
        if old == size {
            return;
        }
        self.sizes[line] = size;
        let delta = f64::from(size) - f64::from(old);
        let mut i = line + 1;
        while i < self.nodes.len() {
            self.nodes[i] += delta;
            i += i & i.wrapping_neg();
        }
    }

    /// A soma das `k` primeiras linhas (o começo da linha `k`).
    fn prefix(&self, k: usize) -> f64 {
        let mut i = k.min(self.sizes.len());
        let mut sum = 0.0;
        while i > 0 {
            sum += self.nodes[i];
            i -= i & i.wrapping_neg();
        }
        sum
    }

    /// A última linha que começa em `pos` ou antes.
    fn find(&self, pos: f64) -> usize {
        let n = self.sizes.len();
        let (mut k, mut rest) = (0usize, pos);
        let mut step = if n == 0 { 0 } else { 1usize << (usize::BITS - 1 - n.leading_zeros()) };
        while step > 0 {
            let next = k + step;
            if next <= n && self.nodes[next] <= rest {
                k = next;
                rest -= self.nodes[next];
            }
            step >>= 1;
        }
        k
    }
}

/// Uma ligação do `item_bindings`: o componente do modelo, a propriedade (vazia: a principal) e
/// o campo da fonte.
#[derive(Clone, Debug, Default, serde::Deserialize)]
#[serde(default)]
struct ItemBinding {
    component: String,
    property: String,
    field: String,
}

/// O registro das ligações do `VirtualList.item_bindings`.
pub const ITEM_BINDING: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "ItemBinding",
    fields: &[("component", aylis_core::PropKind::String), ("property", aylis_core::PropKind::String), ("field", aylis_core::PropKind::String)],
};

/// Lista virtual com modelo de item e reciclagem.
pub struct VirtualList {
    pub base: ControlBase,
    /// Quantos itens (com uma fonte, vem dela).
    pub item_count: i64,
    /// A altura de cada item, em pontos (na vertical).
    pub item_height: f32,
    /// Na horizontal: a largura de cada item.
    pub item_width: f32,
    /// Para onde a lista rola: `vertical` (um embaixo do outro) ou `horizontal` (lado a lado).
    pub orientation: ListOrientation,
    /// Grade: quantos itens lado a lado (na horizontal, um embaixo do outro). 1 = lista.
    pub columns: i64,
    /// Tamanhos próprios dos itens, em ordem (`80;120;80`; os que faltam usam `item_height`
    /// ou `item_width`). Só na lista (uma coluna).
    pub sizes: String,
    /// Um form do projeto como modelo (vazio: o primeiro filho da lista).
    pub item_form: String,
    /// O que cada componente do modelo mostra da fonte: a lista de [`ITEM_BINDING`] em JSON
    /// (`[{"component": "lblNome", "field": "nome"}, {"component": "pinEstado", "property":
    /// "fill", "field": "cor"}]`). Sem `property`: o texto, a imagem, o valor ou a marca (a
    /// primeira que o componente tiver).
    pub item_bindings: String,
    /// As ligações lidas de `item_bindings` (refeitas só quando o texto muda).
    parsed_bindings: (String, Vec<ItemBinding>),
    sizer: Option<Sizer>,
    /// Os tamanhos das linhas somados (com tamanhos variáveis): achar o começo de uma linha, a
    /// linha num ponto e trocar o tamanho de uma custam `log n` (um milhão de itens medidos um
    /// a um não refazem a soma inteira).
    tree: RefCell<SizeTree>,
    /// O `sizes` lido (refeito só quando o texto muda).
    parsed_sizes: RefCell<(String, Vec<Option<f32>>)>,
    /// O que a lista mediu de cada item com `measure_items` (a altura, e em que largura).
    measured: RefCell<HashMap<usize, (f32, f32)>>,
    /// Os itens à vista cujo tamanho mudou (`invalidate_sizes`): a medida antiga continua na
    /// soma até a nova, para o item à vista não sair do lugar pela estimativa.
    stale: RefCell<std::collections::HashSet<usize>>,
    /// A largura em que os itens são medidos agora (a do item, sem a barra).
    measure_width: std::cell::Cell<f32>,
    /// De qual peça do modelo veio cada peça de cada linha (feito no clone): o `part` pela
    /// identidade.
    part_maps: RefCell<HashMap<ComponentId, HashMap<ComponentId, ComponentId>>>,
    /// O deslize do `scroll_to` animado (o da roda do `ScrollBox`) e, rolando até um item, o
    /// item, o alinhamento e a distância (o destino é refeito se os tamanhos mudarem no caminho).
    glide: Option<crate::wheel_glide::WheelGlide>,
    glide_item: Option<(usize, ScrollAlign, f32)>,
    /// A rolagem máxima na última arrumação e se ela estava no fim (o `anchor: end`).
    last_max: std::cell::Cell<f32>,
    was_at_end: std::cell::Cell<bool>,
    /// Já abriu com itens (o `anchor: end` abre no fim uma vez).
    opened: bool,
    /// Quando a lista começa a mostrar os itens: `start` (o normal) ou `end` (o chat: abre no
    /// fim e fica no fim quando chegam itens, se já estava lá).
    pub anchor: ListAnchor,
    /// De que lado pede mais itens: `end` (o `on_load_more`, o normal), `start` (o
    /// `on_load_previous`, as mensagens antigas de um chat) ou `both`.
    pub load_more_at: LoadMoreAt,
    /// Mede cada linha que aparece pelo `auto_size` (a altura que o conteúdo pede na largura do
    /// item), depois do `on_bind`; os itens ainda não medidos ficam com o `item_height`. Com
    /// `set_sizer`, vale o sizer. Só na lista vertical de uma coluna.
    pub measure_items: bool,
    /// A quantidade de itens na última arrumação (o `arrange` não tem o `Ui`).
    known_count: std::cell::Cell<usize>,
    offset: f32,
    template: Option<ComponentId>,
    /// As linhas: (instância, item mostrado).
    pool: RefCell<Vec<(ComponentId, Option<usize>)>>,
    source: Option<Box<dyn RowSource>>,
    /// `on_load_more` já avisou com esta quantidade.
    loaded_more_for: Option<usize>,
    /// `on_load_previous` já avisou com esta quantidade.
    loaded_previous_for: Option<usize>,
    /// O efeito de fim da rolagem no toque (`auto`: o do sistema; veja `aylis_core::overscroll`).
    pub overscroll: aylis_core::Overscroll,
    /// As ações que aparecem ao deslizar uma linha para a esquerda com o dedo
    /// (`Arquivar;Excluir`; vazio: sem). O toque numa dispara `on_swipe_action`.
    pub swipe_actions: String,
    /// A linha deslizada agora: (item, quanto andou para a esquerda, negativo).
    swiped: std::cell::Cell<Option<(usize, f32)>>,
    /// O dedo está arrastando a linha (até o `touch_end`).
    row_drag: std::cell::Cell<bool>,
    /// Quantas linhas dá para escolher (`none`: nenhuma, como antes).
    pub selection: SelectionMode,
    /// O item escolhido (-1: nenhum); com `multiple`, o último escolhido.
    pub item_index: i64,
    /// Com `multiple`, os itens escolhidos, em ordem (`2;5;7`).
    pub selected: String,
    /// A barra de rolagem: `none` (como antes), `auto` ou `always`.
    pub scroll_bar: ScrollBarMode,
    /// O modelo de cada item, pelo nome do filho (`pnlMusica;pnlMusica;pnlSecao`; o que falta e
    /// o nome desconhecido: o primeiro). Como o `sizes`, uma lista por item.
    pub kinds: String,
    /// O campo da fonte (o `DataRepeater`) com o nome do modelo de cada item, no lugar de `kinds`.
    pub kind_field: String,
    kinder: Option<Kinder>,
    /// Os modelos: o nome, o componente, a altura desenhada e o `max_width` (0: sem).
    templates: Vec<(String, ComponentId, f32, f32)>,
    /// As margens laterais de cada modelo (somadas), para a coluna do `max_width`.
    template_margins: RefCell<HashMap<ComponentId, f32>>,
    /// O último `scroll_to_item` sem animação: refeito depois que as linhas são medidas (a
    /// conta usou a altura estimada). Sai quando a pessoa rola ou quando as medidas param.
    pending_scroll: Option<(usize, ScrollAlign, f32)>,
    /// O modelo de cada linha (a posição em `templates`).
    row_kind: RefCell<HashMap<ComponentId, usize>>,
    /// Onde começou a escolha com Shift.
    shift_anchor: Option<usize>,
    /// Arrastando a barra: a distância do mouse ao começo do cursor dela.
    bar_drag: Option<f32>,
    /// A largura da barra: a do tema (`ScrollBar`, ou o `scroll_bar` do estilo) ou [`BAR`].
    /// Guardada porque entra na arrumação das linhas e no clique.
    bar: f32,
    /// O mouse sobre o cursor da barra (o `hover` do estilo `ScrollBar`).
    bar_hover: bool,
    /// O item apertado na própria lista (o modelo que não pega o mouse, como um `Label`): o
    /// `on_item_click` sai se soltar nele.
    pressed_item: Option<usize>,
    /// Algum modelo tem animação: só então a linha reciclada recomeça as animações.
    animated: bool,
    /// O item que cada linha mostrou por último com as animações dele (não muda no
    /// `refresh_item`, que volta ao mesmo item sem recomeçar).
    bound: RefCell<HashMap<ComponentId, usize>>,
    /// Os itens cujo `appear` já rodou (decidido em 22/11: uma vez por item). Esquecidos no
    /// `refresh` e quando a quantidade muda.
    appeared_items: RefCell<std::collections::HashSet<usize>>,
    /// O `refresh` pediu: todas as linhas à vista são preenchidas de novo no próximo `sync`,
    /// cada item na linha em que já estava (desfazer as linhas e redistribuí-las mudava o item
    /// de linha, e o segundo clique de um duplo clique, que compara a linha, contava como
    /// primeiro).
    rebind_all: std::cell::Cell<bool>,
}

/// A largura de cada ação revelada ao deslizar a linha.
const SWIPE_ACTION_WIDTH: f32 = 80.0;

impl Default for VirtualList {
    fn default() -> Self {
        let mut base = ControlBase::new(320.0, 400.0);
        base.set_clip_children(true);
        Self { swipe_actions: String::new(), swiped: std::cell::Cell::new(None), row_drag: std::cell::Cell::new(false), overscroll: aylis_core::Overscroll::Auto, rebind_all: std::cell::Cell::new(false),
            base,
            item_count: 0,
            item_height: 64.0,
            item_width: 160.0,
            orientation: ListOrientation::Vertical,
            columns: 1,
            sizes: String::new(),
            item_form: String::new(),
            item_bindings: String::new(),
            parsed_bindings: (String::new(), Vec::new()),
            sizer: None,
            tree: RefCell::default(),
            parsed_sizes: RefCell::default(),
            measured: RefCell::default(),
            stale: RefCell::default(),
            measure_width: std::cell::Cell::new(0.0),
            part_maps: RefCell::default(),
            glide: None,
            glide_item: None,
            last_max: std::cell::Cell::new(0.0),
            was_at_end: std::cell::Cell::new(false),
            opened: false,
            anchor: ListAnchor::Start,
            load_more_at: LoadMoreAt::End,
            measure_items: false,
            known_count: std::cell::Cell::new(0),
            offset: 0.0,
            template: None,
            pool: RefCell::default(),
            source: None,
            loaded_more_for: None,
            loaded_previous_for: None,
            selection: SelectionMode::None,
            item_index: -1,
            selected: String::new(),
            scroll_bar: ScrollBarMode::None,
            kinds: String::new(),
            kind_field: String::new(),
            kinder: None,
            templates: Vec::new(),
            template_margins: RefCell::default(),
            pending_scroll: None,
            row_kind: RefCell::default(),
            shift_anchor: None,
            bar_drag: None,
            bar: BAR,
            bar_hover: false,
            pressed_item: None,
            animated: false,
            bound: RefCell::default(),
            appeared_items: RefCell::default(),
        }
    }
}

impl VirtualList {
    /// A linha que mostra o item `index` agora (`None` se ele não está à vista).
    pub fn item(ui: &Ui, list: ComponentId, index: usize) -> Option<ComponentId> {
        ui.get::<VirtualList>(list)?.pool.borrow().iter().find(|(_, i)| *i == Some(index)).map(|(id, _)| *id)
    }

    /// O item da linha onde está `component` (um botão dentro do cartão): num clique dentro
    /// da linha, de qual registro ela é (`None`: fora das linhas).
    pub fn index_of(ui: &Ui, list: ComponentId, component: ComponentId) -> Option<usize> {
        let l = ui.get::<VirtualList>(list)?;
        l.row_index(ui, list, component)
    }

    /// Na linha do item `index`, a cópia de `part`, um componente do modelo dado pelo acesso
    /// tipado (`self.lblNome`): no `on_bind`, mexer na peça da linha sem procurar pelo nome em
    /// texto.
    pub fn part(ui: &Ui, list: ComponentId, index: usize, part: ComponentId) -> Option<ComponentId> {
        ui.get::<VirtualList>(list)?.row_part(ui, index, part)
    }

    /// O item da linha onde está `component` (de dentro de um componente que envolve a lista,
    /// como o `DataRepeater`, onde o [`index_of`](Self::index_of) não acha a lista no `Ui`).
    pub fn row_index(&self, ui: &Ui, list: ComponentId, component: ComponentId) -> Option<usize> {
        let pool = self.pool.borrow();
        let mut current = Some(component);
        while let Some(id) = current {
            if let Some((_, index)) = pool.iter().find(|(row, _)| *row == id) {
                return *index;
            }
            if id == list {
                return None;
            }
            current = ui.parent(id);
        }
        None
    }

    /// A cópia de `part` na linha do item: pelo mapa feito no clone (a peça do modelo → a da
    /// linha), não pela posição entre os filhos, que muda quando um controle cria filhos
    /// próprios.
    fn row_part(&self, ui: &Ui, index: usize, part: ComponentId) -> Option<ComponentId> {
        let row = self.pool.borrow().iter().find(|(_, i)| *i == Some(index)).map(|(id, _)| *id)?;
        if let Some(map) = self.part_maps.borrow().get(&row) {
            return map.get(&part).copied().filter(|&c| ui.contains(c));
        }
        // O modelo de `part` (com vários, o da linha tem de ser o mesmo).
        let mut path = Vec::new();
        let mut current = part;
        let kind = loop {
            if let Some(k) = self.templates.iter().position(|(_, t, _, _)| *t == current) {
                break k;
            }
            if self.templates.is_empty() && Some(current) == self.template {
                break 0;
            }
            let parent = ui.parent(current)?;
            path.push(ui.children(parent).iter().position(|&c| c == current)?);
            current = parent;
        };
        if self.row_kind.borrow().get(&row).copied().unwrap_or(0) != kind {
            return None;
        }
        path.iter().rev().try_fold(row, |at, &i| ui.children(at).get(i).copied())
    }

    /// Na linha do item `index`, o componente do modelo com o nome `name` (o `ListHeader` acha
    /// as colunas assim).
    pub fn part_named(ui: &Ui, list: ComponentId, index: usize, name: &str) -> Option<ComponentId> {
        let row = ui.get::<VirtualList>(list)?.pool.borrow().iter().find(|(_, i)| *i == Some(index)).map(|(id, _)| *id)?;
        ui.find_in(row, name)
    }

    /// As linhas (cópias dos modelos) e os modelos: quem muda a largura de uma peça em todas
    /// (o `ListHeader`).
    pub fn rows_and_templates(ui: &Ui, list: ComponentId) -> Vec<ComponentId> {
        let Some(l) = ui.get::<VirtualList>(list) else { return Vec::new() };
        let mut out: Vec<ComponentId> = l.pool.borrow().iter().map(|(id, _)| *id).collect();
        out.extend(l.templates.iter().map(|(_, t, _, _)| *t));
        out
    }

    /// O item escolhido (-1: nenhum) e, com `multiple`, todos.
    pub fn selected(ui: &Ui, list: ComponentId) -> Vec<usize> {
        ui.get::<VirtualList>(list).map(|l| l.selected_items()).unwrap_or_default()
    }

    /// Escolhe o item `index` (com `selection` ligada), rolando até ele.
    pub fn select(ui: &mut Ui, list: ComponentId, index: usize) {
        ui.send_message(list, &Select(index));
    }

    /// Mostra de novo só o item `index` (o `on_bind` dele de novo): a música que passou a tocar.
    pub fn refresh_item(ui: &mut Ui, list: ComponentId, index: usize) {
        if let Some(l) = ui.get_mut::<VirtualList>(list) {
            for (_, i) in l.pool.borrow_mut().iter_mut() {
                if *i == Some(index) {
                    *i = None;
                }
            }
        }
        ui.send_message(list, &Refresh);
    }

    /// O modelo de cada item pelo código: o nome de um dos filhos (vazio: o primeiro).
    pub fn set_kind(ui: &mut Ui, list: ComponentId, kind: impl Fn(usize) -> String + 'static) {
        if let Some(l) = ui.get_mut::<VirtualList>(list) {
            l.kinder = Some(Box::new(kind));
            l.tree.borrow_mut().valid = false;
        }
        Self::refresh(ui, list);
    }

    /// Os itens escolhidos (com `single`, o `item_index`).
    fn selected_items(&self) -> Vec<usize> {
        match self.selection {
            SelectionMode::None => Vec::new(),
            SelectionMode::Single => usize::try_from(self.item_index).ok().into_iter().collect(),
            SelectionMode::Multiple => self.selected.split([';', ',']).filter_map(|s| s.trim().parse::<usize>().ok()).collect(),
        }
    }

    fn set_selected_items(&mut self, items: &[usize]) {
        self.selected = items.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(";");
    }

    /// Marca as linhas escolhidas pelo estado `checked` (o tema desenha).
    fn mark_rows(&self, ctx: &mut EventCtx<'_>) {
        self.mark_rows_with(ctx, &[]);
    }

    /// Como [`mark_rows`](Self::mark_rows); as linhas de `instant` acabaram de receber outro item
    /// e chegam no estado dele sem animar (a escolhida que volta à tela).
    fn mark_rows_with(&self, ctx: &mut EventCtx<'_>, instant: &[ComponentId]) {
        let chosen = self.selected_items();
        let rows: Vec<(ComponentId, bool)> = self.pool.borrow().iter().map(|(id, i)| (*id, i.is_some_and(|i| chosen.contains(&i)))).collect();
        for (id, on) in rows {
            if instant.contains(&id) {
                ctx.ui.set_checked_state_instant(id, on);
            } else {
                ctx.ui.set_checked_state(id, on);
            }
        }
    }

    /// Escolhe `index` (o clique, o teclado, o `select`): com Ctrl, junta ou tira (só
    /// `multiple`); com Shift, o intervalo desde o último escolhido.
    fn choose(&mut self, ctx: &mut EventCtx<'_>, index: usize, ctrl: bool, shift: bool) {
        if self.selection == SelectionMode::None {
            return;
        }
        let before = (self.item_index, self.selected.clone());
        if self.selection == SelectionMode::Multiple {
            let mut items = self.selected_items();
            if shift {
                let from = self.shift_anchor.unwrap_or(index);
                items = (from.min(index)..=from.max(index)).collect();
            } else if ctrl {
                match items.iter().position(|&i| i == index) {
                    Some(at) => {
                        items.remove(at);
                    }
                    None => items.push(index),
                }
                self.shift_anchor = Some(index);
            } else {
                items = vec![index];
                self.shift_anchor = Some(index);
            }
            self.set_selected_items(&items);
        } else {
            self.shift_anchor = Some(index);
        }
        self.item_index = index as i64;
        self.mark_rows(ctx);
        if before != (self.item_index, self.selected.clone()) {
            ctx.fire("on_change", EventArgs::Value(PropValue::Int(index as i64)));
        }
    }

    /// Rola o mínimo para o item `index` ficar à vista (o `DataRepeater` segue o registro atual).
    pub fn ensure_visible(&mut self, ctx: &mut EventCtx<'_>, index: usize) {
        let count = self.count(ctx.ui);
        let line = index / self.lanes();
        let (start, size) = (self.line_start(line, count), self.line_size(line));
        let view = self.viewport();
        if start < self.offset {
            self.offset = start;
        } else if start + size > self.offset + view {
            self.offset = start + size - view;
        }
        self.sync(ctx);
    }

    /// O modelo do item `index` (a posição em `templates`).
    fn kind_index(&self, ui: &Ui, index: usize) -> usize {
        if self.templates.len() <= 1 {
            return 0;
        }
        let name = if let Some(k) = &self.kinder {
            k(index)
        } else if let (Some(source), false) = (&self.source, self.kind_field.trim().is_empty()) {
            source.value(ui, index, self.kind_field.trim()).unwrap_or_default()
        } else {
            self.kinds.split(';').nth(index).unwrap_or_default().trim().to_string()
        };
        self.templates.iter().position(|(n, _, _, _)| n.eq_ignore_ascii_case(name.trim())).unwrap_or(0)
    }

    /// O modelo do item pela lista `kinds` ou pelo código (sem o `Ui`: a altura de cada linha).
    fn kind_without_ui(&self, index: usize) -> Option<usize> {
        if self.templates.len() <= 1 {
            return None;
        }
        let name = match &self.kinder {
            Some(k) => k(index),
            None if !self.kinds.trim().is_empty() => self.kinds.split(';').nth(index).unwrap_or_default().trim().to_string(),
            None => return None,
        };
        Some(self.templates.iter().position(|(n, _, _, _)| n.eq_ignore_ascii_case(name.trim())).unwrap_or(0))
    }

    /// A barra de rolagem aparece agora: só com o que rolar (no `always` também; ele guarda o
    /// lugar dela, veja [`Self::reserves_bar`], mas não desenha a barra vazia).
    fn shows_bar(&self, count: usize) -> bool {
        match self.scroll_bar {
            ScrollBarMode::None => false,
            ScrollBarMode::Always | ScrollBarMode::Auto => self.line_start(self.lines(count), count) > self.viewport() + 0.5,
        }
    }

    /// O lugar da barra sai da largura das linhas: no `always` sempre (a largura dos itens não
    /// muda quando a barra aparece, e o texto não quebra de novo), no `auto` quando ela aparece.
    fn reserves_bar(&self, count: usize) -> bool {
        match self.scroll_bar {
            ScrollBarMode::Always => true,
            _ => self.shows_bar(count),
        }
    }

    /// O trilho da barra e o cursor dela (nas coordenadas da lista).
    fn bar_rects(&self, count: usize, width: f32, height: f32) -> (RectF, RectF) {
        let total = self.line_start(self.lines(count), count).max(1.0);
        let bar = self.bar;
        let (track, view) = if self.horizontal() { (RectF::new(0.0, height - bar, width, bar), width) } else { (RectF::new(width - bar, 0.0, bar, height), height) };
        let length = if self.horizontal() { track.width } else { track.height };
        let thumb_len = (view / total * length).clamp(24.0_f32.min(length), length);
        let max = self.max_offset(count);
        let at = if max > 0.0 { self.offset / max * (length - thumb_len) } else { 0.0 };
        let side = (bar - 4.0).max(1.0);
        let thumb = if self.horizontal() { RectF::new(track.x + at, track.y + 2.0, thumb_len, side) } else { RectF::new(track.x + 2.0, track.y + at, side, thumb_len) };
        (track, thumb)
    }

    /// Relê a largura da barra no tema; mudou: as linhas são arrumadas de novo.
    fn refresh_bar(&mut self, ctx: &mut EventCtx<'_>) {
        let width = crate::scroll_bar::look_of(ctx.ui, ctx.id, &*self, false).width.unwrap_or(BAR);
        if width != self.bar {
            self.bar = width;
            ctx.invalidate();
        }
    }

    /// O mouse na barra (a posição no sentido da lista): leva o cursor até lá.
    fn bar_to(&mut self, ctx: &mut EventCtx<'_>, pos: f32, grab: f32) {
        let count = self.count(ctx.ui);
        let b = self.base.bounds();
        let (track, thumb) = self.bar_rects(count, b.width, b.height);
        let (length, thumb_len) = if self.horizontal() { (track.width, thumb.width) } else { (track.height, thumb.height) };
        let free = (length - thumb_len).max(1.0);
        self.stop_glide();
        let before = self.offset;
        self.offset = ((pos - grab) / free * self.max_offset(count)).clamp(0.0, self.max_offset(count));
        self.sync(ctx);
        self.user_scrolled(ctx, before);
        ctx.repaint();
    }

    /// Os itens à vista agora, em ordem.
    pub fn visible(ui: &Ui, list: ComponentId) -> Vec<usize> {
        let Some(l) = ui.get::<VirtualList>(list) else { return Vec::new() };
        let mut out: Vec<usize> = l.pool.borrow().iter().filter_map(|(_, i)| *i).collect();
        out.sort_unstable();
        out
    }

    /// Liga uma fonte de valores (os `item_bindings` e a quantidade vêm dela).
    pub fn set_source(ui: &mut Ui, list: ComponentId, source: Box<dyn RowSource>) {
        if let Some(l) = ui.get_mut::<VirtualList>(list) {
            l.source = Some(source);
        }
        Self::refresh(ui, list);
    }

    /// Mostra de novo todos os itens à vista (os dados mudaram). Pedido de dentro de um
    /// handler da própria lista (o `on_bind` que descobre que os dados mudaram), quando ela
    /// está ocupada, é feito assim que o handler termina.
    pub fn refresh(ui: &mut Ui, list: ComponentId) {
        if ui.is_busy(list) {
            ui.poster().post_to(list, move |ui| VirtualList::refresh(ui, list));
            return;
        }
        if let Some(l) = ui.get_mut::<VirtualList>(list) {
            l.rebind_all.set(true);
            l.forget_items();
        }
        ui.send_message(list, &Refresh);
    }

    /// Rola até o item `index` ficar no topo.
    pub fn scroll_to(ui: &mut Ui, list: ComponentId, index: usize) {
        ui.send_message(list, &ScrollTo(index, ScrollAlign::Start, 0.0, false));
    }

    /// Rola até o item `index` ficar no começo, no meio ou no fim da área (`align`), afastado
    /// `offset` pontos para dentro; `animated`: com o deslize da roda (para se a pessoa rolar).
    /// Não dispara o `on_scroll`.
    pub fn scroll_to_item(ui: &mut Ui, list: ComponentId, index: usize, align: ScrollAlign, offset: f32, animated: bool) {
        ui.send_message(list, &ScrollTo(index, align, offset, animated));
    }

    /// Rola `delta` pontos (positivo: para o fim). Não dispara o `on_scroll`.
    pub fn scroll_by(ui: &mut Ui, list: ComponentId, delta: f32) {
        ui.send_message(list, &ScrollBy(delta));
    }

    /// `count` itens novos a partir de `at` (as mensagens antigas no começo de um chat): as
    /// linhas à vista ficam com os itens delas (sem preencher de novo), o item à vista fica no
    /// mesmo pixel e, com `anchor: end` no fim, a lista continua no fim. Sem fonte, o
    /// `item_count` cresce junto.
    pub fn insert_items(ui: &mut Ui, list: ComponentId, at: usize, count: usize) {
        ui.send_message(list, &InsertItems(at, count));
    }

    /// Os itens de `from` a `from + count` mudaram de tamanho (o texto de uma mensagem): só
    /// esse trecho é refeito, com o item à vista no mesmo pixel. Com `measure_items`, as linhas
    /// à vista do trecho são medidas de novo.
    pub fn invalidate_sizes(ui: &mut Ui, list: ComponentId, from: usize, count: usize) {
        ui.send_message(list, &InvalidateSizes(from, count));
    }

    /// A largura útil de um item (na horizontal, a altura): a da área sem o padding e sem a
    /// barra de rolagem, dividida pelas colunas; com o `max_width` no modelo, a da coluna.
    pub fn item_extent(ui: &Ui, list: ComponentId) -> f32 {
        ui.get::<VirtualList>(list).map_or(0.0, |l| l.extent(l.known_count.get()))
    }

    /// O item sob o ponto `at` (nas coordenadas da lista): arrastar, a seleção por retângulo.
    /// `None`: fora das linhas (no padding, na barra ou depois do último item).
    pub fn index_at_point(ui: &Ui, list: ComponentId, at: PointF) -> Option<usize> {
        let l = ui.get::<VirtualList>(list)?;
        l.item_at(l.count(ui), at)
    }

    fn item_at(&self, count: usize, at: PointF) -> Option<usize> {
        let p = self.base.padding();
        let (main, cross) = if self.horizontal() { (at.x - p.left, at.y - p.top) } else { (at.y - p.top, at.x - p.left) };
        let lane = self.lane(count);
        if main < 0.0 || cross < 0.0 || main >= self.viewport() || lane <= 0.0 || cross >= lane * self.lanes() as f32 {
            return None;
        }
        let pos = main + self.offset;
        if pos >= self.line_start(self.lines(count), count) {
            return None;
        }
        let index = self.line_at(pos, count) * self.lanes() + (cross / lane) as usize;
        (index < count).then_some(index)
    }

    /// A largura útil de um item, com `count` itens (a barra aparece ou não): a coluna do
    /// modelo padrão.
    fn extent(&self, count: usize) -> f32 {
        self.column(0, self.lane(count)).1
    }

    /// A coluna de uma linha do modelo `kind` na faixa de largura `lane`: (onde começa, a
    /// largura). O `max_width` do modelo (mais as margens dele) limita a linha, que fica no
    /// meio da faixa, como um controle com `max_width` alinhado em cima; a barra continua na
    /// borda da lista. Só na lista vertical de uma coluna.
    fn column(&self, kind: usize, lane: f32) -> (f32, f32) {
        let Some(&(_, template, _, max)) = self.templates.get(kind) else { return (0.0, lane) };
        if max <= 0.0 || self.horizontal() || self.lanes() != 1 {
            return (0.0, lane);
        }
        let margins = self.template_margins.borrow().get(&template).copied().unwrap_or_default();
        let width = lane.min(max + margins);
        ((lane - width) / 2.0, width)
    }

    /// A faixa de cada item, com `count` itens: a área sem o padding e sem a barra, dividida
    /// pelas colunas.
    fn lane(&self, count: usize) -> f32 {
        let (size, p) = (self.base.inner_size(), self.base.padding());
        let bar = if self.reserves_bar(count) { self.bar } else { 0.0 };
        let cross = if self.horizontal() { size.height - p.vertical() } else { size.width - p.horizontal() };
        ((cross - bar) / self.lanes() as f32).max(0.0)
    }

    /// A rolagem no fim (com uma folga de meio ponto).
    fn at_end(&self, count: usize) -> bool {
        self.offset >= self.max_offset(count) - 0.5
    }

    /// Onde a rolagem fica para mostrar o item `index` alinhado.
    fn item_target(&self, count: usize, index: usize, align: ScrollAlign, inset: f32) -> f32 {
        let line = index.min(count.saturating_sub(1)) / self.lanes();
        let (start, size, view) = (self.line_start(line, count), self.line_size_now(line, count), self.viewport());
        let target = match align {
            ScrollAlign::Start => start - inset,
            ScrollAlign::Center => start + size / 2.0 - view / 2.0,
            ScrollAlign::End => start + size - view + inset,
        };
        target.clamp(0.0, self.max_offset(count))
    }

    /// O tamanho da linha como está na soma (o que a arrumação usa).
    fn line_size_now(&self, line: usize, count: usize) -> f32 {
        if !self.variable() {
            return self.uniform();
        }
        self.ensure_tree(count);
        self.tree.borrow().sizes.get(line).copied().unwrap_or_else(|| self.uniform())
    }

    /// Rolou pelo usuário (a roda, o dedo, a barra, o teclado): o deslize do código para e o
    /// `on_scroll` avisa com a posição nova.
    fn user_scrolled(&mut self, ctx: &mut EventCtx<'_>, before: f32) {
        if (self.offset - before).abs() > 0.001 {
            ctx.fire("on_scroll", EventArgs::Value(PropValue::Float(f64::from(self.offset))));
        }
    }

    /// Para o deslize do código (a pessoa rolou no meio) e esquece o pedido de rolagem
    /// guardado.
    fn stop_glide(&mut self) {
        self.glide = None;
        self.glide_item = None;
        self.pending_scroll = None;
    }

    /// O `scroll_offset` (a rolagem, em pontos no sentido da lista).
    fn scroll_offset_value(&self) -> f32 {
        self.offset
    }

    fn set_scroll_offset_value(&mut self, v: f32) {
        self.offset = v.max(0.0);
    }

    /// Rola o código até `target`: na hora ou com o deslize.
    fn code_scroll(&mut self, ctx: &mut EventCtx<'_>, target: f32, animated: bool, item: Option<(usize, ScrollAlign, f32)>) {
        if animated && (target - self.offset).abs() > 0.5 {
            let now = ctx.ui.time();
            self.glide = Some(match self.glide {
                Some(g) => g.retarget(target, now, SCROLL_MS),
                None => crate::wheel_glide::WheelGlide::start(self.offset, target, now, SCROLL_MS),
            });
            self.glide_item = item;
            ctx.ui.request_frames(ctx.id);
            return;
        }
        self.stop_glide();
        self.offset = target;
        if self.measures() {
            self.pending_scroll = item;
        }
        self.sync(ctx);
    }

    /// Mede as linhas à vista que ainda não têm medida nesta largura (depois do `on_bind`, no
    /// quadro antes da pintura) e corrige a rolagem: o item à vista fica no mesmo pixel ou,
    /// com `anchor: end` no fim, a lista continua no fim. Devolve se algum tamanho mudou.
    fn measure_rows(&mut self, ctx: &mut EventCtx<'_>) -> bool {
        if !self.measures() {
            return false;
        }
        let count = self.count(ctx.ui);
        let width = self.lane(count);
        if (width - self.measure_width.get()).abs() >= 0.5 {
            self.measure_width.set(width);
            self.tree.borrow_mut().valid = false;
        }
        let stick = self.anchor == ListAnchor::End && self.was_at_end.get();
        let anchor = self.view_anchor_before(count);
        let rows: Vec<(ComponentId, usize)> = self.pool.borrow().iter().filter_map(|&(id, i)| Some((id, i?))).collect();
        let mut changed = Vec::new();
        for (row, item) in rows {
            let known = self.measured.borrow().get(&item).copied();
            if known.is_some_and(|(w, _)| (w - width).abs() < 0.5) && !self.stale.borrow().contains(&item) {
                continue;
            }
            let m = ctx.ui.control(row).map(|cb| cb.margins()).unwrap_or_default();
            let kind = self.row_kind.borrow().get(&row).copied().unwrap_or(0);
            let column = self.column(kind, width).1;
            let Some(h) = ctx.ui.content_height(row, (column - m.horizontal()).max(0.0)) else { continue };
            let h = (h + m.vertical()).max(1.0);
            self.measured.borrow_mut().insert(item, (width, h));
            self.stale.borrow_mut().remove(&item);
            // Medida de outra largura: a árvore já voltou às estimativas no `sync`,
            // então a linha entra mesmo com a altura igual à de antes.
            if known.is_none_or(|(w, old)| (w - width).abs() >= 0.5 || (old - h).abs() >= 0.01) {
                changed.push(item);
            }
        }
        if changed.is_empty() && self.tree.borrow().valid {
            return false;
        }
        self.update_lines(count, changed.iter().copied());
        if let Some((index, align, inset)) = self.pending_scroll {
            // O `scroll_to_item` foi feito com a estimativa: refeito com as medidas.
            self.offset = self.item_target(count, index, align, inset);
        } else if stick {
            self.offset = self.max_offset(count);
        } else if let Some(a) = anchor {
            self.restore_anchor(count, a);
        }
        true
    }

    /// O item à vista e quanto dele passou, pela soma de antes da medida (sem refazer a soma
    /// com os tamanhos novos).
    fn view_anchor_before(&self, count: usize) -> Option<(usize, f32)> {
        if count == 0 {
            return None;
        }
        Some(self.view_anchor(count))
    }

    /// Os itens a partir de `at` andam `n` para a frente (os guardados por item).
    fn shift_items(&mut self, at: usize, n: usize) {
        let shift = |i: usize| if i >= at { i + n } else { i };
        for (_, index) in self.pool.borrow_mut().iter_mut() {
            *index = index.map(shift);
        }
        for v in self.bound.borrow_mut().values_mut() {
            *v = shift(*v);
        }
        let appeared: std::collections::HashSet<usize> = self.appeared_items.borrow().iter().map(|&i| shift(i)).collect();
        *self.appeared_items.borrow_mut() = appeared;
        let measured: HashMap<usize, (f32, f32)> = self.measured.borrow().iter().map(|(&i, &m)| (shift(i), m)).collect();
        *self.measured.borrow_mut() = measured;
        let stale: std::collections::HashSet<usize> = self.stale.borrow().iter().map(|&i| shift(i)).collect();
        *self.stale.borrow_mut() = stale;
        if let Ok(i) = usize::try_from(self.item_index) {
            self.item_index = shift(i) as i64;
        }
        if self.selection == SelectionMode::Multiple {
            let items: Vec<usize> = self.selected_items().into_iter().map(shift).collect();
            self.set_selected_items(&items);
        }
        self.shift_anchor = self.shift_anchor.map(shift);
        self.pending_scroll = self.pending_scroll.map(|(i, a, d)| (shift(i), a, d));
        self.swiped.set(self.swiped.get().map(|(i, x)| (shift(i), x)));
    }

    /// Troca a fonte (para componentes que embrulham a lista, como a `DataRepeater`):
    /// as linhas são preenchidas de novo no próximo [`resync`](Self::resync).
    /// As ações do deslizar (`swipe_actions`), na ordem.
    fn actions(&self) -> Vec<&str> {
        self.swipe_actions.split(';').map(str::trim).filter(|a| !a.is_empty()).collect()
    }

    /// Põe cada linha no deslocamento dela: a deslizada, onde o dedo deixou; as outras (e as
    /// recicladas), no lugar.
    fn apply_swipe(&self, ctx: &mut EventCtx<'_>) {
        let swiped = self.swiped.get();
        // Sem `swipe_actions`, o `translate_x` da linha é do app (uma animação do modelo): a
        // lista não mexe. Com elas, é do deslizar.
        if swiped.is_none() && self.actions().is_empty() {
            return;
        }
        for &(row, index) in self.pool.borrow().iter() {
            let want = match (swiped, index) {
                (Some((i, x)), Some(index)) if i == index => x,
                _ => 0.0,
            };
            if ctx.ui.control(row).is_some_and(|cb| cb.translate().x != want) {
                // Como as animações de lugar: só o lugar muda (o desenho de dentro continua).
                let _ = ctx.ui.set_prop(row, "translate_x", want as f64);
            }
        }
    }

    /// O retângulo da faixa das ações da linha `index` (nas coordenadas da lista).
    fn actions_band(&self, index: usize, count: usize, width: f32) -> RectF {
        let total = SWIPE_ACTION_WIDTH * self.actions().len() as f32;
        let line = index / self.lanes();
        RectF::new(width - total, self.line_start(line, count) - self.offset, total, self.line_size(line))
    }

    pub fn set_row_source(&mut self, source: Option<Box<dyn RowSource>>) {
        self.source = source;
        self.loaded_more_for = None;
        self.loaded_previous_for = None;
        for (_, index) in self.pool.borrow_mut().iter_mut() {
            *index = None;
        }
    }

    /// Esquece o que cada linha mostra e preenche de novo (os dados mudaram).
    pub fn resync(&mut self, ctx: &mut EventCtx<'_>) {
        self.rebind_all.set(true);
        self.forget_items();
        self.sync(ctx);
    }

    /// Os dados mudaram: os itens já não são os mesmos, então as linhas recomeçam as animações
    /// e o `appear` vale de novo para todos.
    fn forget_items(&self) {
        self.bound.borrow_mut().clear();
        self.appeared_items.borrow_mut().clear();
    }

    /// Tamanho variável por código: `size(i)` é a altura (na horizontal, a largura) do item
    /// `i`. Só na lista (uma coluna).
    pub fn set_sizer(ui: &mut Ui, list: ComponentId, size: impl Fn(usize) -> f32 + 'static) {
        if let Some(l) = ui.get_mut::<VirtualList>(list) {
            l.sizer = Some(Box::new(size));
            l.tree.borrow_mut().valid = false;
        }
        Self::refresh(ui, list);
    }

    /// Onde começa o item `index` e o tamanho dele, no sentido da lista (para rolar até ele,
    /// para testes).
    pub fn item_span(ui: &Ui, list: ComponentId, index: usize) -> Option<(f32, f32)> {
        let l = ui.get::<VirtualList>(list)?;
        let count = l.count(ui);
        let line = index / l.lanes();
        Some((l.line_start(line, count), l.line_size(line)))
    }

    /// Os itens lado a lado (as colunas da grade).
    fn lanes(&self) -> usize {
        self.columns.max(1) as usize
    }

    fn horizontal(&self) -> bool {
        self.orientation == ListOrientation::Horizontal
    }

    /// O tamanho de um item sem tamanho próprio.
    fn uniform(&self) -> f32 {
        if self.horizontal() { self.item_width.max(8.0) } else { self.item_height.max(8.0) }
    }

    /// Os tamanhos variam (lista com `sizes`, com o tamanho pelo código, medida pela lista ou
    /// com modelos de alturas diferentes).
    fn variable(&self) -> bool {
        self.lanes() == 1 && (self.sizer.is_some() || self.measures() || !self.sizes.trim().is_empty() || self.kind_without_ui(0).is_some())
    }

    /// A lista mede as linhas que aparecem (`measure_items`, sem sizer, vertical, uma coluna).
    fn measures(&self) -> bool {
        self.measure_items && self.sizer.is_none() && self.lanes() == 1 && !self.horizontal()
    }

    /// O tamanho da linha `line` (na grade, todas iguais).
    fn line_size(&self, line: usize) -> f32 {
        if !self.variable() {
            return self.uniform();
        }
        if let Some(s) = &self.sizer {
            return s(line).max(1.0);
        }
        // Medida pela lista nesta largura; sem medida, a estimativa de sempre.
        if self.measures() {
            let width = self.measure_width.get();
            if let Some(&(w, h)) = self.measured.borrow().get(&line) {
                if (w - width).abs() < 0.5 {
                    return h.max(1.0);
                }
            }
        }
        // Com vários modelos (pela lista ou pelo código): a altura desenhada do modelo do item.
        let by_kind = || self.kind_without_ui(line).and_then(|k| self.templates.get(k)).map(|(_, _, h, _)| *h).filter(|h| *h > 0.0);
        self.listed_size(line).or_else(by_kind).unwrap_or_else(|| self.uniform()).max(1.0)
    }

    /// O tamanho do item `line` no `sizes` (lido uma vez por texto: o `nth` a cada item
    /// refazia a lista inteira).
    fn listed_size(&self, line: usize) -> Option<f32> {
        if self.sizes.trim().is_empty() {
            return None;
        }
        let mut parsed = self.parsed_sizes.borrow_mut();
        if parsed.0 != self.sizes {
            *parsed = (self.sizes.clone(), self.sizes.split(';').map(|s| s.trim().parse::<f32>().ok()).collect());
        }
        parsed.1.get(line).copied().flatten()
    }

    fn lines(&self, count: usize) -> usize {
        count.div_ceil(self.lanes())
    }

    /// A soma dos tamanhos para `count` itens: refeita inteira só quando os tamanhos mudam de
    /// regra (`sizes`, o sizer, o `item_height`...); mais itens no fim entram um a um.
    fn ensure_tree(&self, count: usize) {
        let lines = self.lines(count);
        let (valid, len) = {
            let t = self.tree.borrow();
            (t.valid, t.len())
        };
        if !valid {
            let sizes: Vec<f32> = (0..lines).map(|l| self.line_size(l)).collect();
            self.tree.borrow_mut().rebuild(&sizes);
        } else if len < lines {
            let sizes: Vec<f32> = (len..lines).map(|l| self.line_size(l)).collect();
            let mut t = self.tree.borrow_mut();
            for size in sizes {
                t.push(size);
            }
        } else if len > lines {
            self.tree.borrow_mut().truncate(lines);
        }
    }

    /// Onde começa a linha `line`.
    fn line_start(&self, line: usize, count: usize) -> f32 {
        if !self.variable() {
            return line as f32 * self.uniform();
        }
        self.ensure_tree(count);
        self.tree.borrow().prefix(line) as f32
    }

    /// A linha em `pos` (no sentido da lista).
    fn line_at(&self, pos: f32, count: usize) -> usize {
        if !self.variable() {
            return (pos / self.uniform()).floor().max(0.0) as usize;
        }
        self.ensure_tree(count);
        self.tree.borrow().find(f64::from(pos.max(0.0)))
    }

    /// O item à vista no começo da área e quanto dele já passou: o que fica no mesmo pixel
    /// quando os tamanhos ou os itens antes dele mudam.
    ///
    /// Com a linha do alto cortada, a âncora é a primeira inteira abaixo dela: o que a pessoa
    /// vê fica parado, e a cortada que cresce ou encolhe muda para cima (as mensagens antigas
    /// entrando por cima no chat, com as imagens ainda chegando).
    fn view_anchor(&self, count: usize) -> (usize, f32) {
        let lines = self.lines(count);
        let line = self.line_at(self.offset, count).min(lines.saturating_sub(1));
        let delta = self.offset - self.line_start(line, count);
        if delta > 0.5 && line + 1 < lines {
            let next = line + 1;
            return (next * self.lanes(), self.offset - self.line_start(next, count));
        }
        (line * self.lanes(), delta)
    }

    /// Volta o item `item` para o mesmo pixel (`delta` dele passado do começo da área).
    fn restore_anchor(&mut self, count: usize, (item, delta): (usize, f32)) {
        self.offset = self.line_start(item / self.lanes(), count) + delta;
    }

    /// Troca o tamanho guardado das linhas `lines` (o `invalidate_sizes`, uma medida nova):
    /// só elas, na soma.
    fn update_lines(&self, count: usize, lines: impl Iterator<Item = usize>) {
        if !self.variable() {
            return;
        }
        self.ensure_tree(count);
        let sizes: Vec<(usize, f32)> = {
            let len = self.tree.borrow().len();
            lines.filter(|&l| l < len).map(|l| (l, self.line_size(l))).collect()
        };
        let mut t = self.tree.borrow_mut();
        for (line, size) in sizes {
            t.set(line, size);
        }
    }

    /// O tamanho da área à vista, no sentido da lista: o que o layout deu (`bounds`, com
    /// `align: client` maior que o desenhado), não o `width`/`height` do projeto (o relatório
    /// do RTSPlayer de 13/11, item 1: 8 linhas de 13 numa tela de 900).
    fn viewport(&self) -> f32 {
        let (size, p) = (self.base.inner_size(), self.base.padding());
        if self.horizontal() { (size.width - p.horizontal()).max(0.0) } else { (size.height - p.vertical()).max(0.0) }
    }

    fn count(&self, ui: &Ui) -> usize {
        match &self.source {
            Some(s) => s.count(ui),
            None => self.item_count.max(0) as usize,
        }
    }

    fn max_offset(&self, count: usize) -> f32 {
        (self.line_start(self.lines(count), count) - self.viewport()).max(0.0)
    }

    /// Acha (ou cria) os modelos e esconde: as linhas são cópias deles. Os modelos são os
    /// filhos diretos da lista (ou o form de `item_form`); o primeiro é o padrão.
    fn ensure_template(&mut self, ctx: &mut EventCtx<'_>) -> Option<ComponentId> {
        // Um modelo que entrou depois (o app monta um por tipo de item, quando aparece o primeiro)
        // também refaz a lista dos modelos: os que já havia ficam na mesma posição.
        let added = self.item_form.is_empty() && {
            let pool = self.pool.borrow();
            ctx.ui.children(ctx.id).iter().filter(|c| !pool.iter().any(|(id, _)| id == *c)).count() != self.templates.len()
        };
        if !added && self.template.is_some_and(|t| ctx.ui.contains(t)) && self.templates.iter().all(|(_, t, _, _)| ctx.ui.contains(*t)) {
            return self.template;
        }
        let pool: Vec<ComponentId> = self.pool.borrow().iter().map(|(id, _)| *id).collect();
        let list: Vec<ComponentId> = if self.item_form.is_empty() {
            ctx.ui.children(ctx.id).iter().copied().filter(|c| !pool.contains(c)).collect()
        } else {
            let form = ctx.ui.create_form(&self.item_form).ok()?;
            vec![ctx.ui.clone_component(form, Some(ctx.id)).ok()?]
        };
        self.templates.clear();
        for t in &list {
            let (height, max_width) = ctx.ui.control(*t).map_or((0.0, 0.0), |cb| (cb.height(), cb.max_width()));
            self.templates.push((ctx.ui.name(*t).unwrap_or_default().to_string(), *t, height, max_width));
            let margins = ctx.ui.control(*t).map_or(0.0, |cb| cb.margins().horizontal());
            self.template_margins.borrow_mut().insert(*t, margins);
            if let Some(cb) = ctx.ui.control_mut(*t) {
                cb.set_visible(false);
            }
        }
        self.template = list.first().copied();
        self.animated = list.iter().any(|t| ctx.ui.has_animations(*t));
        self.tree.borrow_mut().valid = false;
        self.template
    }

    /// Os itens novos de [`VirtualList::insert_items`].
    fn insert(&mut self, ctx: &mut EventCtx<'_>, at: usize, n: usize) {
        if n == 0 {
            return;
        }
        let before = self.count(ctx.ui);
        let at = at.min(before);
        let stick = self.anchor == ListAnchor::End && before > 0 && self.at_end(before);
        let anchor = (before > 0).then(|| self.view_anchor(before));
        if self.source.is_none() {
            self.item_count += n as i64;
        }
        self.shift_items(at, n);
        // No fim, a soma só cresce; no meio, os tamanhos andam e a soma é refeita.
        if at < before && self.variable() {
            self.tree.borrow_mut().valid = false;
        }
        let count = self.count(ctx.ui);
        if let Some((item, delta)) = anchor {
            let item = if item >= at { item + n } else { item };
            self.restore_anchor(count, (item, delta));
        }
        if stick {
            self.offset = self.max_offset(count);
        }
        // O conteúdo cresceu de propósito: a regra do `anchor: end` já foi aplicada aqui.
        self.last_max.set(self.max_offset(count));
        self.was_at_end.set(stick);
        self.sync(ctx);
    }

    /// Os tamanhos de [`VirtualList::invalidate_sizes`]: só o trecho.
    fn invalidate(&mut self, ctx: &mut EventCtx<'_>, from: usize, n: usize) {
        let count = self.count(ctx.ui);
        let end = from.saturating_add(n).min(count);
        if from >= end {
            return;
        }
        let stick = self.anchor == ListAnchor::End && self.at_end(count);
        let anchor = self.view_anchor(count);
        {
            // Os à vista guardam a medida antiga até a nova (no quadro): com a estimativa, o
            // item cortado no alto perdia o lugar (a rolagem caía num item de depois).
            let bound: std::collections::HashSet<usize> = self.pool.borrow().iter().filter_map(|&(_, i)| i).collect();
            let mut measured = self.measured.borrow_mut();
            let mut stale = self.stale.borrow_mut();
            for i in from..end {
                if bound.contains(&i) && measured.contains_key(&i) {
                    stale.insert(i);
                } else {
                    measured.remove(&i);
                }
            }
        }
        let lanes = self.lanes();
        self.update_lines(count, (from / lanes)..end.div_ceil(lanes));
        if stick {
            self.offset = self.max_offset(count);
        } else {
            self.restore_anchor(count, anchor);
        }
        self.last_max.set(self.max_offset(count));
        self.was_at_end.set(stick);
        self.sync(ctx);
    }

    /// Põe as linhas nos itens à vista, criando as que faltam e reaproveitando as que
    /// saíram. Os itens que mudaram de linha recebem os valores e o `on_bind`.
    fn sync(&mut self, ctx: &mut EventCtx<'_>) {
        if ctx.ui.design_mode() {
            return; // no designer, o modelo aparece como foi desenhado
        }
        let Some(template) = self.ensure_template(ctx) else { return };
        let count = self.count(ctx.ui);
        if self.measures() {
            let width = self.lane(count);
            if (width - self.measure_width.get()).abs() >= 0.5 {
                self.measure_width.set(width);
                self.tree.borrow_mut().valid = false;
            }
        }
        let max = self.max_offset(count);
        // `anchor: end`: abre no fim e, se estava no fim, fica nele quando o conteúdo cresce ou
        // encolhe (a rolagem da pessoa não muda o máximo e não volta ao fim).
        if self.anchor == ListAnchor::End && count > 0 && (!self.opened || (self.was_at_end.get() && (max - self.last_max.get()).abs() > 0.01)) {
            self.offset = max;
        }
        if count > 0 {
            self.opened = true;
        }
        self.offset = self.offset.clamp(0.0, max);
        self.last_max.set(max);
        self.was_at_end.set(self.offset >= max - 0.5);
        self.known_count.set(count);
        // As linhas à vista (e mais algumas), e os itens delas.
        let first = self.line_at(self.offset, count);
        let last = self.line_at((self.offset + self.viewport() - 0.01).max(self.offset), count) + SPARE;
        let lanes = self.lanes();
        let wanted: Vec<usize> = (first * lanes..((last + 1) * lanes).min(count)).collect();

        let _ = template;
        // O modelo de cada item à vista.
        let kinds: Vec<usize> = wanted.iter().map(|&i| self.kind_index(ctx.ui, i)).collect();
        // As que continuam no lugar (o mesmo item e o mesmo modelo) ficam; as outras ficam livres.
        let mut fresh = Vec::new();
        let mut unplaced = Vec::new();
        {
            let mut pool = self.pool.borrow_mut();
            let row_kind = self.row_kind.borrow();
            for (id, index) in pool.iter_mut() {
                let keep = index.and_then(|i| wanted.iter().position(|&w| w == i)).is_some_and(|at| row_kind.get(id).copied().unwrap_or(0) == kinds[at]);
                if !keep {
                    *index = None;
                }
            }
            let kept: Vec<usize> = pool.iter().filter_map(|(_, i)| *i).collect();
            // Depois do `refresh`, as que ficam no lugar também são preenchidas de novo.
            if self.rebind_all.take() {
                fresh.extend(pool.iter().filter_map(|&(id, i)| Some((id, i?))));
            }
            for (at, &item) in wanted.iter().enumerate().filter(|(_, i)| !kept.contains(i)) {
                let kind = kinds[at];
                match pool.iter_mut().find(|(id, i)| i.is_none() && row_kind.get(id).copied().unwrap_or(0) == kind) {
                    Some((id, index)) => {
                        *index = Some(item);
                        fresh.push((*id, item));
                    }
                    None => unplaced.push((item, kind)),
                }
            }
        }
        // Linhas que faltam: cópias do modelo do item.
        for (item, kind) in unplaced {
            let Some(model) = self.templates.get(kind).map(|(_, t, _, _)| *t).or(self.template) else { continue };
            let Ok((copy, map)) = ctx.ui.clone_component_mapped(model, Some(ctx.id)) else { break };
            self.part_maps.borrow_mut().insert(copy, map.into_iter().collect());
            if let Some(cb) = ctx.ui.control_mut(copy) {
                // Quem põe a linha no lugar é a lista (`arrange`, que só recebe os soltos): o
                // modelo desenhado com `align: top` (o natural no designer) seria empilhado pelo
                // align, sem `sizes` nem rolagem (RTSPlayer, 13/11, item 2). O modelo fica como
                // foi desenhado.
                cb.set_visible(true).set_align(aylis_core::Align::None);
            }
            self.pool.borrow_mut().push((copy, Some(item)));
            self.row_kind.borrow_mut().insert(copy, kind);
            fresh.push((copy, item));
        }
        for (id, _) in self.pool.borrow().iter() {
            let shown = self.pool.borrow().iter().any(|(p, i)| p == id && i.is_some());
            if let Some(cb) = ctx.ui.control_mut(*id) {
                cb.set_visible(shown);
            }
        }
        let instant = self.restart_animations(ctx, &fresh);
        self.mark_rows_with(ctx, &instant);
        for (id, index) in fresh {
            self.bind(ctx, id, index);
            ctx.fire("on_bind", EventArgs::Value(PropValue::Int(index as i64)));
        }
        // Lista infinita: perto do fim, pede mais (uma vez por quantidade); perto do começo, com
        // `load_more_at` `start` ou `both`, as anteriores.
        let (at_end_side, at_start_side) = match self.load_more_at {
            LoadMoreAt::End => (true, false),
            LoadMoreAt::Start => (false, true),
            LoadMoreAt::Both => (true, true),
        };
        if at_end_side && count > 0 && wanted.last().is_some_and(|&last| last + LOAD_MORE_AHEAD >= count) && self.loaded_more_for != Some(count) {
            self.loaded_more_for = Some(count);
            ctx.fire("on_load_more", EventArgs::Value(PropValue::Int(count as i64)));
        }
        if at_start_side && count > 0 && wanted.first().is_some_and(|&first| first <= LOAD_MORE_AHEAD) && self.loaded_previous_for != Some(count) {
            self.loaded_previous_for = Some(count);
            ctx.fire("on_load_previous", EventArgs::Value(PropValue::Int(count as i64)));
        }
        // As linhas que aparecem são medidas no quadro, depois do `on_bind` delas.
        if self.measures() {
            let width = self.measure_width.get();
            let pending = self.pool.borrow().iter().any(|&(_, i)| i.is_some_and(|i| self.stale.borrow().contains(&i) || self.measured.borrow().get(&i).is_none_or(|(w, _)| (w - width).abs() >= 0.5)));
            if pending {
                ctx.ui.request_frames(ctx.id);
            }
        }
        // A linha deslizada segue o item quando as linhas são recicladas.
        self.apply_swipe(ctx);
        ctx.ui.invalidate();
    }

    /// As linhas que foram para outro item recomeçam as animações (decidido em 22/11): a do item
    /// anterior para e volta ao valor de antes, o `appear` roda só para o item que ainda não
    /// apareceu, e o estado do item novo chega sem animar. Devolve essas linhas. Sem animação
    /// nos modelos, não faz nada.
    fn restart_animations(&self, ctx: &mut EventCtx<'_>, fresh: &[(ComponentId, usize)]) -> Vec<ComponentId> {
        if !self.animated {
            return Vec::new();
        }
        let mut moved = Vec::new();
        for &(row, item) in fresh {
            let previous = self.bound.borrow_mut().insert(row, item);
            if previous == Some(item) {
                continue; // o `refresh_item`: o mesmo item, as animações seguem
            }
            if ctx.ui.reset_animations(row) {
                if let Some(p) = previous {
                    self.appeared_items.borrow_mut().insert(p);
                }
            }
            if self.appeared_items.borrow().contains(&item) {
                ctx.ui.finish_appear(row);
            }
            moved.push(row);
        }
        moved
    }

    /// As ligações de `item_bindings`, lidas de novo só quando o texto muda.
    fn bindings(&mut self) -> &[ItemBinding] {
        if self.parsed_bindings.0 != self.item_bindings {
            self.parsed_bindings = (self.item_bindings.clone(), crate::records::parse_list(&self.item_bindings));
        }
        &self.parsed_bindings.1
    }

    /// Preenche os componentes de `item_bindings` da linha com os valores do item: a
    /// propriedade dada (`fill`, `visible`...) ou, sem ela, o texto, a imagem, o valor ou a
    /// marca (a primeira que o componente tiver); o valor do campo, como texto, convertido para
    /// o tipo da propriedade.
    fn bind(&mut self, ctx: &mut EventCtx<'_>, row: ComponentId, index: usize) {
        let bindings = self.bindings().to_vec();
        let Some(source) = &self.source else { return };
        for b in &bindings {
            let Some(target) = ctx.ui.find_in(row, b.component.trim()) else { continue };
            let property = Some(b.property.trim()).filter(|p| !p.is_empty()).or_else(|| ["text", "source", "value", "checked"].into_iter().find(|p| ctx.ui.prop_info(target, p).is_some()));
            let Some(property) = property else { continue };
            let kind = ctx.ui.prop_info(target, property).map(|i| i.kind);
            use aylis_core::PropKind as K;
            let typed_kind = matches!(kind, Some(K::Bool | K::Int | K::Float | K::Angle | K::Duration | K::Color));
            let field = b.field.trim();
            let value = if typed_kind { source.value(ctx.ui, index, field) } else { source.text(ctx.ui, index, field) }.unwrap_or_default();
            let typed = match kind {
                Some(aylis_core::PropKind::Bool) => PropValue::Bool(matches!(value.trim().to_ascii_lowercase().as_str(), "true" | "1" | "sim" | "yes")),
                Some(aylis_core::PropKind::Int) => PropValue::Int(value.trim().parse::<f64>().unwrap_or(0.0) as i64),
                Some(aylis_core::PropKind::Float | aylis_core::PropKind::Angle | aylis_core::PropKind::Duration) => PropValue::Float(value.trim().parse().unwrap_or(0.0)),
                Some(aylis_core::PropKind::Color) => match aylis_core::Color::from_hex(&value) {
                    Some(c) => PropValue::Color(c),
                    None => PropValue::String(value),
                },
                _ => PropValue::String(value),
            };
            let _ = ctx.ui.set_prop(target, property, typed);
        }
    }
}

/// Mensagem interna: refazer as linhas (dados novos).
struct Refresh;
/// Mensagem interna: rolar até um item (o alinhamento, a distância e se anima).
struct ScrollTo(usize, ScrollAlign, f32, bool);
/// Mensagem interna: rolar uma distância.
struct ScrollBy(f32);
/// Mensagem interna: itens novos (a partir de onde, quantos).
struct InsertItems(usize, usize);
/// Mensagem interna: tamanhos que mudaram (de onde, quantos).
struct InvalidateSizes(usize, usize);
/// Mensagem interna: escolher um item.
struct Select(usize);

impl Component for VirtualList {
    fn layout_hooks(&self) -> Option<&dyn aylis_core::LayoutHooks> {
        Some(self)
    }

    fn timed(&self) -> Option<&dyn aylis_core::Timed> {
        Some(self)
    }

    fn timed_mut(&mut self) -> Option<&mut dyn aylis_core::Timed> {
        Some(self)
    }

    leaf_control!("VirtualList");

    properties! {
        overscroll: aylis_core::Overscroll => "Behavior",
        item_count: i64 [min(0.0), max(1e12)] => "Behavior",
        item_height: f32 => "Appearance",
        item_width: f32 => "Appearance",
        orientation: ListOrientation => "Layout",
        columns: i64 [min(1.0), max(1000.0)] => "Layout",
        sizes: String as NumberList => "Appearance",
        item_form: String as FormName => "Behavior",
        item_bindings: String as RecordList(&ITEM_BINDING) => "Behavior",
        swipe_actions: String => "Behavior",
        selection: SelectionMode => "Behavior",
        item_index: i64 [min(-1.0)] => "Data",
        selected: String as NumberList => "Data",
        scroll_bar: ScrollBarMode => "Appearance",
        kinds: String as List => "Behavior",
        kind_field: String => "Behavior",
        anchor: ListAnchor => "Behavior",
        load_more_at: LoadMoreAt => "Behavior",
        measure_items: bool => "Behavior";
        events: on_bind: i64, on_load_more: i64, on_load_previous: i64, on_scroll: f64, on_swipe_action: SwipeAction, on_change: i64, on_item_click: i64, on_item_dbl_click: i64, on_item_activate: i64;
        computed: scroll_offset: f32 => scroll_offset_value / set_scroll_offset_value
    }

    fn child_pointer_mut(&mut self) -> Option<&mut dyn ChildPointer> {
        Some(self)
    }

    fn captures_key(&self, event: &KeyEvent) -> bool {
        // ←/→ só onde andam: na grade e na lista horizontal (na lista vertical simples, ficam
        // para quem estiver em volta).
        let sideways = self.horizontal() || self.lanes() > 1;
        self.selection != SelectionMode::None
            && (matches!(event.key, Key::Up | Key::Down | Key::PageUp | Key::PageDown | Key::Home | Key::End | Key::Enter) || (sideways && matches!(event.key, Key::Left | Key::Right)))
    }

    /// O teclado com `selection`: as setas, Page Up/Down, Home/End andam (com Shift, o
    /// intervalo em `multiple`) e rolam até o item; Enter dispara o `on_item_activate`. Na
    /// grade vertical, ↑/↓ andam uma linha e ←/→ um item; na horizontal, ←/→ andam uma coluna
    /// e ↑/↓ um item.
    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        if self.selection == SelectionMode::None {
            return;
        }
        let count = self.count(ctx.ui);
        if count == 0 {
            return;
        }
        let current = usize::try_from(self.item_index).ok();
        let page = ((self.viewport() / self.uniform()).floor() as usize).max(1) * self.lanes();
        let lanes = self.lanes();
        let last = count - 1;
        // A seta que anda uma linha (de `lanes` itens) e a que anda um item.
        let (back, forward, prev, next) = if self.horizontal() { (Key::Left, Key::Right, Key::Up, Key::Down) } else { (Key::Up, Key::Down, Key::Left, Key::Right) };
        let sideways = self.horizontal() || lanes > 1;
        let target = match (event.key, current) {
            (Key::Enter, Some(i)) => {
                ctx.fire("on_item_activate", EventArgs::Value(PropValue::Int(i as i64)));
                ctx.set_handled();
                return;
            }
            (k, Some(i)) if k == back => i.saturating_sub(lanes),
            (k, Some(i)) if k == forward => (i + lanes).min(last),
            (k, Some(i)) if sideways && k == prev => i.saturating_sub(1),
            (k, Some(i)) if sideways && k == next => (i + 1).min(last),
            (Key::Left | Key::Right, None) if sideways => 0,
            (Key::PageUp, Some(i)) => i.saturating_sub(page),
            (Key::PageDown, Some(i)) => (i + page).min(last),
            (Key::Home, _) => 0,
            (Key::End, _) => last,
            (Key::Up | Key::Down | Key::PageUp | Key::PageDown, None) => 0,
            _ => return,
        };
        self.stop_glide();
        let before = self.offset;
        self.choose(ctx, target, false, event.modifiers.shift);
        self.ensure_visible(ctx, target);
        self.user_scrolled(ctx, before);
        ctx.set_handled();
    }

    fn methods(&self) -> &'static [aylis_core::MethodInfo] {
        use aylis_core::{MethodInfo, PropKind};
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("index_of", &[PropKind::Component], Some(PropKind::Int)).params(&["component"]),
            MethodInfo::new("part", &[PropKind::Int, PropKind::Component], Some(PropKind::Component)).params(&["index", "component"]),
            MethodInfo::new("select", &[PropKind::Int], None).params(&["index"]),
            MethodInfo::new("scroll_to", &[PropKind::Int, PropKind::Bool], None).params(&["index", "animated"]),
            MethodInfo::new("scroll_to_item", &[PropKind::Int, PropKind::Enum(ScrollAlign::NAMES), PropKind::Float, PropKind::Bool], None)
                .params(&["index", "align", "offset", "animated"])
                .types(&["", "ScrollAlign", "", ""], ""),
            MethodInfo::new("scroll_by", &[PropKind::Float], None).params(&["delta"]),
            MethodInfo::new("insert_items", &[PropKind::Int, PropKind::Int], None).params(&["at", "count"]),
            MethodInfo::new("invalidate_sizes", &[PropKind::Int, PropKind::Int], None).params(&["from", "count"]),
            MethodInfo::new("item_extent", &[], Some(PropKind::Float)),
            MethodInfo::new("index_at_point", &[PropKind::Float, PropKind::Float], Some(PropKind::Int)).params(&["x", "y"]),
            MethodInfo::new("refresh_item", &[PropKind::Int], None).params(&["index"]),
            MethodInfo::new("refresh", &[], None),
        ];
        METHODS
    }

    /// `index_of(componente)`: o item da linha onde ele está (-1: fora das linhas);
    /// `part(índice, componente do modelo)`: a cópia dele na linha do item (veja
    /// [`VirtualList::index_of`] e [`VirtualList::part`]).
    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        let component = |i: usize| match args.get(i) {
            Some(PropValue::Component(Some(id))) => Ok(*id),
            _ => Err(aylis_core::messages::t("informe o componente")),
        };
        match method {
            "index_of" => Ok(PropValue::Int(self.row_index(ctx.ui, ctx.id, component(0)?).map_or(-1, |i| i as i64))),
            "part" => {
                let index = match args.first() {
                    Some(PropValue::Int(i)) if *i >= 0 => *i as usize,
                    _ => return Err(aylis_core::messages::t("informe o índice do item")),
                };
                Ok(PropValue::Component(self.row_part(ctx.ui, index, component(1)?)))
            }
            "select" | "scroll_to" | "refresh_item" => {
                let index = match args.first() {
                    Some(PropValue::Int(i)) if *i >= 0 => *i as usize,
                    _ => return Err(aylis_core::messages::t("informe o índice do item")),
                };
                match method {
                    "select" => {
                        self.choose(ctx, index, false, false);
                        self.ensure_visible(ctx, index);
                    }
                    "scroll_to" => {
                        let count = self.count(ctx.ui);
                        let animated = matches!(args.get(1), Some(PropValue::Bool(true)));
                        let target = self.item_target(count, index, ScrollAlign::Start, 0.0);
                        self.code_scroll(ctx, target, animated, Some((index, ScrollAlign::Start, 0.0)));
                    }
                    _ => {
                        for (_, i) in self.pool.borrow_mut().iter_mut() {
                            if *i == Some(index) {
                                *i = None;
                            }
                        }
                        self.sync(ctx);
                    }
                }
                Ok(PropValue::Null)
            }
            "refresh" => {
                self.resync(ctx);
                Ok(PropValue::Null)
            }
            "scroll_to_item" => {
                let index = match args.first() {
                    Some(PropValue::Int(i)) if *i >= 0 => *i as usize,
                    _ => return Err(aylis_core::messages::t("informe o índice do item")),
                };
                let align = match args.get(1) {
                    Some(PropValue::Enum(n) | PropValue::String(n)) => <ScrollAlign as PropEnum>::NAMES.iter().position(|x| x.eq_ignore_ascii_case(n.trim())).and_then(ScrollAlign::from_index).unwrap_or_default(),
                    _ => ScrollAlign::Start,
                };
                let inset = args.get(2).and_then(|v| v.to_f64().ok()).unwrap_or(0.0) as f32;
                let animated = matches!(args.get(3), Some(PropValue::Bool(true)));
                let count = self.count(ctx.ui);
                let target = self.item_target(count, index, align, inset);
                self.code_scroll(ctx, target, animated, Some((index, align, inset)));
                Ok(PropValue::Null)
            }
            "scroll_by" => {
                let delta = args.first().and_then(|v| v.to_f64().ok()).unwrap_or(0.0) as f32;
                let target = (self.offset + delta).clamp(0.0, self.max_offset(self.count(ctx.ui)));
                self.code_scroll(ctx, target, false, None);
                Ok(PropValue::Null)
            }
            "insert_items" | "invalidate_sizes" => {
                let int = |i: usize| match args.get(i) {
                    Some(PropValue::Int(n)) if *n >= 0 => Ok(*n as usize),
                    _ => Err(aylis_core::messages::t("informe o índice do item")),
                };
                let (a, n) = (int(0)?, int(1)?);
                if method == "insert_items" {
                    self.insert(ctx, a, n);
                } else {
                    self.invalidate(ctx, a, n);
                }
                Ok(PropValue::Null)
            }
            "item_extent" => Ok(PropValue::Float(f64::from(self.extent(self.count(ctx.ui))))),
            "index_at_point" => {
                let coord = |i: usize| args.get(i).and_then(|v| v.to_f64().ok()).unwrap_or(0.0) as f32;
                let at = PointF::new(coord(0), coord(1));
                Ok(PropValue::Int(self.item_at(self.count(ctx.ui), at).map_or(-1, |i| i as i64)))
            }
            _ => Err(format!("VirtualList não tem o método '{method}'")),
        }
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        match name {
            "item_form" => {
                // Outro modelo: as linhas são refeitas.
                for (id, _) in self.pool.take() {
                    ctx.ui.free(id);
                }
                self.part_maps.borrow_mut().clear();
                self.row_kind.borrow_mut().clear();
                if let Some(t) = self.template.take().filter(|_| !self.item_form.is_empty()) {
                    ctx.ui.free(t);
                }
                self.sync(ctx);
            }
            "selection" => {
                // Escolher pede o foco (o teclado); sem escolha, como antes.
                let on = self.selection != SelectionMode::None;
                self.base.set_can_focus(on);
                self.mark_rows(ctx);
            }
            "item_index" | "selected" => self.mark_rows(ctx),
            // Gravar a rolagem é o código posicionando: sem `on_scroll`.
            "scroll_offset" => {
                self.stop_glide();
                self.sync(ctx);
            }
            "anchor" | "load_more_at" => self.sync(ctx),
            "measure_items" => {
                self.measured.borrow_mut().clear();
                self.stale.borrow_mut().clear();
                self.tree.borrow_mut().valid = false;
                if !self.pool.borrow().is_empty() {
                    self.sync(ctx);
                }
            }
            "scroll_bar" => ctx.ui.invalidate(),
            // Outro estilo ou tema: a barra pode ter outra largura.
            "style" | "theme" => self.refresh_bar(ctx),
            "item_count" | "item_height" | "item_width" | "orientation" | "columns" | "sizes" | "kinds" | "kind_field" => {
                // As posições somadas são refeitas (mais itens no fim só entram na soma).
                if name != "item_count" {
                    self.tree.borrow_mut().valid = false;
                }
                if name == "item_count" && self.count(ctx.ui) < self.loaded_more_for.unwrap_or(0) {
                    self.loaded_more_for = None; // a lista diminuiu (filtro, recarga)
                    self.loaded_previous_for = None;
                }
                // Menos itens (filtro, recarga): os itens já não são os mesmos. Mais (a lista
                // infinita carregando): os que já apareceram continuam.
                if name == "item_count" && self.count(ctx.ui) < self.known_count.get() {
                    self.forget_items();
                    // Os itens já não são os mesmos: as medidas também não.
                    self.measured.borrow_mut().clear();
                    self.stale.borrow_mut().clear();
                    self.tree.borrow_mut().valid = false;
                }
                // Antes da primeira medida (carregando o layout) as linhas esperam: os
                // handlers ainda estão sendo ligados.
                if !self.pool.borrow().is_empty() {
                    self.sync(ctx);
                }
            }
            _ => {}
        }
    }

    fn resized(&mut self, ctx: &mut EventCtx<'_>) {
        self.refresh_bar(ctx);
        self.sync(ctx);
    }

    fn scroll_axes(&self) -> (bool, bool) {
        (self.horizontal(), !self.horizontal())
    }

    fn wheel(&mut self, ctx: &mut EventCtx<'_>, event: &WheelEvent) {
        // O dedo para os lados numa lista vertical com `swipe_actions`: arrasta a linha tocada
        // (decidido em 14/11); o `touch_end` deixa aberta ou fecha.
        let actions = self.actions().len();
        if actions > 0 && event.touch && !self.horizontal() && self.lanes() == 1 {
            let sideways = event.delta.x != 0.0 && event.delta.x.abs() > event.delta.y.abs() * 1.5;
            if self.row_drag.get() || sideways {
                let count = self.count(ctx.ui);
                let index = match (self.row_drag.get(), self.swiped.get()) {
                    (true, Some((i, _))) => i,
                    _ => self.line_at(event.position.y + self.offset, count),
                };
                if index < count {
                    let total = SWIPE_ACTION_WIDTH * actions as f32;
                    let before = self.swiped.get().filter(|(i, _)| *i == index).map_or(0.0, |(_, x)| x);
                    self.swiped.set(Some((index, (before + event.delta.x).clamp(-total, 0.0))));
                    self.row_drag.set(true);
                    self.apply_swipe(ctx);
                    ctx.repaint();
                    ctx.set_handled();
                    return;
                }
            }
        }
        // Rolar fecha a linha aberta.
        if self.swiped.get().is_some() && !self.row_drag.get() && event.delta.y != 0.0 {
            self.swiped.set(None);
            self.apply_swipe(ctx);
            ctx.repaint();
        }
        let max = self.max_offset(self.count(ctx.ui));
        // Na horizontal, a roda comum (vertical) também anda.
        let delta = if self.horizontal() && event.delta.x != 0.0 { event.delta.x } else { event.delta.y };
        let target = (self.offset - delta).clamp(0.0, max);
        if (target - self.offset).abs() < 0.01 {
            return; // no limite: a rolagem passa para os pais
        }
        self.stop_glide();
        let before = self.offset;
        self.offset = target;
        self.sync(ctx);
        self.user_scrolled(ctx, before);
        ctx.set_handled();
    }

    fn touch_end(&mut self, ctx: &mut EventCtx<'_>) {
        if !self.row_drag.replace(false) {
            return;
        }
        // Passou da metade das ações: fica aberta; senão, fecha.
        let total = SWIPE_ACTION_WIDTH * self.actions().len() as f32;
        self.swiped.set(self.swiped.get().filter(|(_, x)| *x < -total / 2.0).map(|(i, _)| (i, -total)));
        self.apply_swipe(ctx);
        ctx.repaint();
    }

    // O toque numa ação revelada (a faixa à direita da linha deslizada, que a linha descobriu):
    // `on_swipe_action` com o item e a ação; qualquer toque na lista fecha a linha.
    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &aylis_core::PointerEvent) {
        if self.bar_drag.take().is_some() {
            return;
        }
        if let Some(i) = self.pressed_item.take() {
            if self.item_at(self.count(ctx.ui), event.position) == Some(i) {
                ctx.fire("on_item_click", EventArgs::Value(PropValue::Int(i as i64)));
            }
        }
        let Some((index, x)) = self.swiped.get() else { return };
        let actions: Vec<String> = self.actions().iter().map(|a| a.to_string()).collect();
        let band = self.actions_band(index, self.count(ctx.ui), self.base.bounds().width);
        self.swiped.set(None);
        self.apply_swipe(ctx);
        ctx.repaint();
        if x >= 0.0 || !band.contains(event.position) {
            return;
        }
        let hit = ((event.position.x - band.x) / SWIPE_ACTION_WIDTH) as usize;
        if let Some(action) = actions.get(hit) {
            let args = crate::records::to_json(&SwipeAction { index: index as i64, action: action.clone() });
            ctx.fire("on_swipe_action", EventArgs::Text(args));
        }
        ctx.set_handled();
    }

    /// A barra de rolagem: apertar no cursor arrasta; no trilho, leva até o ponto. Fora dela,
    /// numa linha cujo modelo não pega o mouse (um `Label`, o vazio de um `Layout`), o mesmo que
    /// apertar a linha: escolhe e, no duplo clique, o `on_item_dbl_click`.
    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        self.pressed_item = None;
        let count = self.count(ctx.ui);
        let b = self.base.bounds();
        let (track, thumb) = self.bar_rects(count, b.width, b.height);
        if !self.shows_bar(count) || !track.contains(event.position) {
            if event.button != aylis_core::PointerButton::Primary {
                return;
            }
            let Some(index) = self.item_at(count, event.position) else { return };
            if self.selection != SelectionMode::None {
                self.choose(ctx, index, event.modifiers.ctrl || event.modifiers.meta, event.modifiers.shift);
            }
            if event.click_count == 2 {
                ctx.fire("on_item_dbl_click", EventArgs::Value(PropValue::Int(index as i64)));
                ctx.fire("on_item_activate", EventArgs::Value(PropValue::Int(index as i64)));
            }
            self.pressed_item = Some(index);
            return;
        }
        let pos = if self.horizontal() { event.position.x } else { event.position.y };
        let start = if self.horizontal() { thumb.x - track.x } else { thumb.y - track.y };
        let len = if self.horizontal() { thumb.width } else { thumb.height };
        let grab = if thumb.contains(event.position) { pos - start } else { len / 2.0 };
        self.bar_drag = Some(grab);
        self.bar_to(ctx, pos, grab);
        ctx.set_handled();
    }

    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if let Some(grab) = self.bar_drag {
            let pos = if self.horizontal() { event.position.x } else { event.position.y };
            self.bar_to(ctx, pos, grab);
            return;
        }
        // O mouse sobre o cursor da barra: o `hover` do estilo `ScrollBar`.
        let count = self.known_count.get();
        let b = self.base.bounds();
        let over = self.shows_bar(count) && self.bar_rects(count, b.width, b.height).1.inflate(2.0).contains(event.position);
        if over != self.bar_hover {
            self.bar_hover = over;
            ctx.repaint();
        }
    }

    fn pointer_leave(&mut self, ctx: &mut EventCtx<'_>) {
        if std::mem::take(&mut self.bar_hover) {
            ctx.repaint();
        }
    }

    // As ações por baixo da linha deslizada (a linha anda para a esquerda e as descobre) e a
    // barra de rolagem.
    fn paint(&self, canvas: &mut dyn aylis_core::Canvas, ctx: &aylis_core::PaintCtx<'_>) {
        let count = self.known_count.get();
        if self.shows_bar(count) {
            let (track, thumb) = self.bar_rects(count, ctx.rect.width, ctx.rect.height);
            let at = |r: RectF| r.offset(ctx.rect.x, ctx.rect.y);
            // Pelo tema (`ScrollBar` e o `scroll_bar` do estilo); sem ele, a de antes: 10 px, o
            // trilho quase invisível, o cursor mais forte arrastando.
            let muted = ctx.theme.color("text_muted");
            let dragging = self.bar_drag.is_some();
            let look = crate::scroll_bar::resolve(ctx, dragging || self.bar_hover, crate::scroll_bar::Defaults {
                width: self.bar,
                track: Some(muted.with_opacity(0.08)),
                thumb: muted.with_opacity(if dragging { 0.7 } else { 0.45 }),
            });
            look.paint(canvas, Some(at(track)), at(thumb), (self.bar - 4.0).max(0.0) / 2.0);
        }
        let Some((index, x)) = self.swiped.get().filter(|(_, x)| *x < 0.0) else { return };
        let _ = x;
        let actions = self.actions();
        let band = self.actions_band(index, self.known_count.get(), ctx.rect.width);
        let mut style = ctx.text_style();
        style.color = ctx.theme.color("on_primary");
        style.h_align = aylis_core::TextAlign::Center;
        style.v_align = aylis_core::TextAlign::Center;
        for (k, action) in actions.iter().enumerate() {
            let r = RectF::new(band.x + k as f32 * SWIPE_ACTION_WIDTH, band.y, SWIPE_ACTION_WIDTH, band.height);
            // A última (a de mais efeito, como excluir) na cor de erro; as outras, na principal.
            let color = if k + 1 == actions.len() { ctx.theme.color("error") } else { ctx.theme.color("primary") };
            canvas.fill_rect(r, 0.0, &aylis_core::Brush::Solid(color));
            canvas.draw_text(action, r, &style);
        }
    }

    fn message(&mut self, ctx: &mut EventCtx<'_>, message: &dyn std::any::Any) {
        if message.is::<Refresh>() {
            self.sync(ctx);
        } else if let Some(&ScrollTo(index, align, inset, animated)) = message.downcast_ref::<ScrollTo>() {
            let count = self.count(ctx.ui);
            let target = self.item_target(count, index, align, inset);
            self.code_scroll(ctx, target, animated, Some((index, align, inset)));
        } else if let Some(&ScrollBy(delta)) = message.downcast_ref::<ScrollBy>() {
            let target = (self.offset + delta).clamp(0.0, self.max_offset(self.count(ctx.ui)));
            self.code_scroll(ctx, target, false, None);
        } else if let Some(&InsertItems(at, n)) = message.downcast_ref::<InsertItems>() {
            self.insert(ctx, at, n);
        } else if let Some(&InvalidateSizes(from, n)) = message.downcast_ref::<InvalidateSizes>() {
            self.invalidate(ctx, from, n);
        } else if let Some(Select(index)) = message.downcast_ref::<Select>() {
            self.choose(ctx, *index, false, false);
            self.ensure_visible(ctx, *index);
        }
    }

}

impl ChildPointer for VirtualList {
    /// O apertar numa linha: escolhe o item (com Ctrl e Shift em `multiple`) e, no duplo
    /// clique, o `on_item_dbl_click` e o `on_item_activate`.
    fn child_pressed(&mut self, ctx: &mut EventCtx<'_>, child: ComponentId, event: &PointerEvent) {
        let Some(index) = self.row_index(ctx.ui, ctx.id, child) else { return };
        if self.selection != SelectionMode::None {
            if self.base.can_focus() {
                ctx.ui.set_focus(ctx.id);
            }
            self.choose(ctx, index, event.modifiers.ctrl || event.modifiers.meta, event.modifiers.shift);
        }
        if event.click_count == 2 {
            ctx.fire("on_item_dbl_click", EventArgs::Value(PropValue::Int(index as i64)));
            ctx.fire("on_item_activate", EventArgs::Value(PropValue::Int(index as i64)));
        }
    }

    fn child_clicked(&mut self, ctx: &mut EventCtx<'_>, child: ComponentId) {
        if let Some(index) = self.row_index(ctx.ui, ctx.id, child) {
            ctx.fire("on_item_click", EventArgs::Value(PropValue::Int(index as i64)));
        }
    }
}

impl aylis_core::Timed for VirtualList {
    /// Um quadro: mede as linhas que acabaram de aparecer (com `measure_items`, já com o
    /// `on_bind` delas) e anda o deslize do `scroll_to` animado.
    fn frame(&mut self, ctx: &mut EventCtx<'_>) -> bool {
        // As medidas: até três voltas (uma medida nova pode trazer outras linhas à vista).
        for round in 0..3 {
            if !self.measure_rows(ctx) {
                // Nada mudou: as medidas pararam e o pedido de rolagem já valeu.
                if round == 0 {
                    self.pending_scroll = None;
                }
                break;
            }
            self.sync(ctx);
            ctx.ui.process_events();
        }
        let Some(glide) = self.glide else { return false };
        // Rolando até um item: o destino segue o item se os tamanhos mudaram no caminho.
        let count = self.count(ctx.ui);
        let glide = match self.glide_item {
            Some((index, align, inset)) => {
                let target = self.item_target(count, index, align, inset);
                if (target - glide.to).abs() > 0.5 { glide.retarget(target, ctx.ui.time(), SCROLL_MS) } else { glide }
            }
            None => glide,
        };
        let (y, done) = glide.position(ctx.ui.time());
        self.offset = if done { y } else { crate::wheel_glide::snap_to_pixel(ctx.ui, ctx.id, y) };
        self.glide = if done { None } else { Some(glide) };
        if done {
            self.glide_item = None;
        }
        self.sync(ctx);
        !done
    }
}

impl aylis_core::LayoutHooks for VirtualList {
    /// Com `auto_size`, a altura de todas as linhas (pelo sizer, pelo `sizes`, pelas medidas ou
    /// pelo `item_height`; na grade, por linha) mais o padding, dentro do `min_height` e do
    /// `max_height`. Com muitos itens, use o `max_height`: sem ele, todas as linhas ficam à
    /// vista (e são criadas). Só na lista vertical.
    fn auto_height(&self, ui: &Ui, _id: ComponentId, _width: f32) -> Option<f32> {
        if self.horizontal() {
            return None;
        }
        let count = self.count(ui);
        let total = self.line_start(self.lines(count), count) + self.base.padding().vertical();
        Some(self.base.clamp_height(total))
    }

    /// Cada item no lugar dele (a linha e, na grade, a coluna); o modelo e as linhas sem
    /// item ficam fora.
    fn arrange(&self, area: RectF, children: &[ArrangeItem]) -> Option<Vec<RectF>> {
        let pool = self.pool.borrow();
        if pool.is_empty() {
            return None; // ainda sem linhas (designer, antes do primeiro sync): o normal
        }
        let lanes = self.lanes();
        let count = self.known_count.get();
        // A barra de rolagem fica fora das linhas (o mouse nela é da lista).
        let bar = if self.reserves_bar(count) { self.bar } else { 0.0 };
        let cross_total = if self.horizontal() { area.height - bar } else { area.width - bar };
        let lane_size = cross_total / lanes as f32;
        Some(
            children
                .iter()
                .map(|c| match pool.iter().find(|(id, _)| *id == c.id).and_then(|(_, i)| *i) {
                    Some(i) => {
                        let (line, lane) = (i / lanes, i % lanes);
                        let main = self.line_start(line, count) - self.offset;
                        let size = self.line_size(line);
                        let kind = self.row_kind.borrow().get(&c.id).copied().unwrap_or(0);
                        let (start, lane_size) = self.column(kind, lane_size);
                        let cross = lane as f32 * lane_size + start;
                        let m = c.margins;
                        // O lugar inteiro do item, menos as margens do modelo.
                        if self.horizontal() {
                            RectF::new(area.x + main + m.left, area.y + cross + m.top, (size - m.left - m.right).max(0.0), (lane_size - m.top - m.bottom).max(0.0))
                        } else {
                            RectF::new(area.x + cross + m.left, area.y + main + m.top, (lane_size - m.left - m.right).max(0.0), (size - m.top - m.bottom).max(0.0))
                        }
                    }
                    None => RectF::new(area.x, area.y, 0.0, 0.0),
                })
                .collect(),
        )
    }
}

/// O toque numa ação da linha deslizada (o `on_swipe_action` da `VirtualList`): o item e o
/// texto da ação (um dos `swipe_actions`).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SwipeAction {
    pub index: i64,
    pub action: String,
}

/// O registro do [`SwipeAction`] no acesso tipado.
pub const SWIPE_ACTION: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "SwipeAction",
    fields: &[("index", aylis_core::PropKind::Int), ("action", aylis_core::PropKind::String)],
};

impl aylis_core::EventValue for SwipeAction {
    const ARG: aylis_core::EventArg = aylis_core::EventArg::Value(aylis_core::PropKind::Record(&SWIPE_ACTION));
    fn from_args(args: &EventArgs) -> Option<Self> {
        crate::records::from_event(args)
    }
}
