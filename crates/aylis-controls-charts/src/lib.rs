//! # aylis-controls-charts
//!
//! Gráficos ([`Chart`]), BI ([`bi`]), o trader ([`trader`]), o grafo de nós ([`NodeGraph`]) e o
//! mapa ([`MapView`]). Os apps usam pelo `aylis-controls`, que registra as classes.

mod chart;
mod graph;
mod map;
mod records;
mod sync;
pub mod bi;
pub mod trader;

pub use chart::{CHART_SERIES, Chart, ChartKind, LegendPosition, PointStyle, TitleAlign, ValueFormat, Series, SeriesFill, SeriesKind, parse_time};
pub use graph::{GraphCable, GraphNode, GraphSelection, GraphZone, NodeGraph};
pub use sync::{ChartSync, SYNC_EVENT, SYNC_RANGE, SyncEvent, SyncKind};
pub use map::{
    MAP_LAYER, MAP_LINE, MAP_MARKER, MAP_MARKER_MOVE, MAP_POINT, MapLayer, MapLine, MapMarker, MapMarkerMove, MapPoint, MapView, TILE_CACHE_LIMIT, cache_tile, project,
    set_tile_cache_limit, tile_cache_usage, unproject,
};

pub(crate) use aylis_core::leaf_control;
