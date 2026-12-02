use std::f64::consts::TAU;

use yew::prelude::*;

use crate::{distributed::Operation, fractal::WorkerStage};

const MESH_SIDE: usize = 8;
const RING_CHIPS: usize = 5;
const TORUS_COLUMNS: usize = 32;
const TORUS_ROWS: usize = 8;
const TORUS_CHIPS: usize = TORUS_COLUMNS * TORUS_ROWS;

type Point = (f64, f64);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Topology {
    Single,
    Dual,
    Ring,
    Mesh,
    Torus,
}

impl Topology {
    pub(crate) const ALL: [Self; 5] = [
        Self::Single,
        Self::Dual,
        Self::Ring,
        Self::Mesh,
        Self::Torus,
    ];

    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::Single => "Single",
            Self::Dual => "Dual",
            Self::Ring => "Ring",
            Self::Mesh => "Mesh",
            Self::Torus => "Torus",
        }
    }

    fn caption(self) -> &'static str {
        match self {
            Self::Single => "",
            Self::Dual => "2 chips joined by one point-to-point serial link.",
            Self::Ring => "5 chips in a closed loop, with two serial links per chip.",
            Self::Mesh => "64 chips in an 8×8 grid. Interior chips have four serial links.",
            Self::Torus => {
                "256 chips in a 32×8 grid. Both pairs of edges wrap, giving every chip four neighbors."
            }
        }
    }

    pub(crate) fn participants(self) -> usize {
        match self {
            Self::Single => 1,
            Self::Dual => 2,
            Self::Ring => RING_CHIPS,
            Self::Mesh => MESH_SIDE * MESH_SIDE - 2,
            Self::Torus => TORUS_CHIPS,
        }
    }

    pub(crate) fn layout(self) -> Layout {
        match self {
            Self::Single => Layout {
                chips: vec![(50.0, 50.0)],
                links: Vec::new(),
            },
            Self::Dual => Layout {
                chips: vec![(25.0, 50.0), (75.0, 50.0)],
                links: vec![(0, 1)],
            },
            Self::Ring => Layout {
                chips: (0..RING_CHIPS)
                    .map(|index| {
                        let angle = TAU * index as f64 / RING_CHIPS as f64;
                        (50.0 + 35.0 * angle.sin(), 50.0 - 35.0 * angle.cos())
                    })
                    .collect(),
                links: (0..RING_CHIPS)
                    .map(|index| (index, (index + 1) % RING_CHIPS))
                    .collect(),
            },
            Self::Mesh => mesh_layout(),
            Self::Torus => torus_layout(),
        }
    }
}

#[derive(Default)]
pub(crate) struct Layout {
    pub(crate) chips: Vec<(f64, f64)>,
    pub(crate) links: Vec<(usize, usize)>,
}

fn mesh_layout() -> Layout {
    let mut layout = Layout::default();
    for row in 0..MESH_SIDE {
        for column in 0..MESH_SIDE {
            let index = row * MESH_SIDE + column;
            layout.chips.push((
                12.0 + 76.0 * column as f64 / (MESH_SIDE - 1) as f64,
                12.0 + 76.0 * row as f64 / (MESH_SIDE - 1) as f64,
            ));
            if column + 1 < MESH_SIDE {
                layout.links.push((index, index + 1));
            }
            if row + 1 < MESH_SIDE {
                layout.links.push((index, index + MESH_SIDE));
            }
        }
    }
    layout
}

fn torus_layout() -> Layout {
    let mut layout = Layout::default();
    for row in 0..TORUS_ROWS {
        for column in 0..TORUS_COLUMNS {
            let index = row * TORUS_COLUMNS + column;
            let around = TAU * column as f64 / TORUS_COLUMNS as f64;
            let tube = TAU * row as f64 / TORUS_ROWS as f64;
            let radius = 31.0 + 12.0 * tube.cos();
            layout.chips.push((
                50.0 + radius * around.cos(),
                50.0 + 0.69 * radius * around.sin() - 0.72 * 12.0 * tube.sin(),
            ));
            layout
                .links
                .push((index, row * TORUS_COLUMNS + (column + 1) % TORUS_COLUMNS));
            layout
                .links
                .push((index, ((row + 1) % TORUS_ROWS) * TORUS_COLUMNS + column));
        }
    }
    layout
}

fn unwrapped_torus_position(index: usize) -> Point {
    let row = index / TORUS_COLUMNS;
    let column = index % TORUS_COLUMNS;
    (
        7.0 + 86.0 * column as f64 / (TORUS_COLUMNS - 1) as f64,
        23.0 + 54.0 * row as f64 / (TORUS_ROWS - 1) as f64,
    )
}

fn wire_segments(start: Point, end: Point, unwrapped: bool) -> Vec<(Point, Point)> {
    // In the flat view the seam is a pair of stubs. Orient each stub
    // in the sender-to-receiver direction, just like a normal wire.
    let (x, y) = start;
    let (end_x, end_y) = end;
    if unwrapped && (end_x - x).abs() > 50.0 {
        let (exit, entry) = if x < end_x { (2.0, 98.0) } else { (98.0, 2.0) };
        return vec![(start, (exit, y)), ((entry, end_y), end)];
    }
    if unwrapped && (end_y - y).abs() > 50.0 {
        let (exit, entry) = if y < end_y {
            (15.0, 85.0)
        } else {
            (85.0, 15.0)
        };
        return vec![(start, (x, exit)), ((end_x, entry), end)];
    }
    vec![(start, end)]
}

fn wire_segment(start: Point, end: Point, carrying: bool, idle: bool, seam: bool) -> Html {
    let (x, y) = start;
    let dx = end.0 - x;
    let dy = end.1 - y;
    let style = format!(
        "left:{x}%;top:{y}%;width:{}%;transform:rotate({}rad)",
        dx.hypot(dy),
        dy.atan2(dx)
    );
    html! {
        <span class={classes!("network-link", carrying.then_some("carrying"), idle.then_some("idle-link"), seam.then_some("wrap-stub"))}
            style={style} aria-hidden="true">
            {if carrying { html! { <span class="transfer-pulse"/> } } else { Html::default() }}
        </span>
    }
}

#[derive(Properties, PartialEq)]
pub(crate) struct NetworkProps {
    pub(crate) topology: Topology,
    pub(crate) selected: usize,
    pub(crate) on_select: Callback<usize>,
    pub(crate) operation: Option<Operation>,
    pub(crate) controls: Html,
    #[prop_or_default]
    pub(crate) frame_stages: Option<Vec<Option<WorkerStage>>>,
    #[prop_or_default]
    pub(crate) children: Children,
}

#[function_component(Network)]
pub(crate) fn network(props: &NetworkProps) -> Html {
    let top_view = use_state(|| false);
    let toggle_view = {
        let top_view = top_view.clone();
        Callback::from(move |_| top_view.set(!*top_view))
    };
    let mut layout = props.topology.layout();
    let torus = props.topology == Topology::Torus;
    let unwrapped = torus && *top_view;
    if unwrapped {
        layout.chips = (0..TORUS_CHIPS).map(unwrapped_torus_position).collect();
    }
    let mesh = props.topology == Topology::Mesh;
    let fractal = props.frame_stages.is_some();
    let participants = props
        .frame_stages
        .as_ref()
        .map_or_else(|| props.topology.participants(), Vec::len);
    html! {
        <section class="panel network-panel" aria-labelledby="network-title">
            <div class="panel-title">
                <h2 id="network-title">{format!("{} · {}", props.topology.title(), if fractal { "Fractal zoom" } else { "Distributed sum" })}</h2>
                <div class="controls">
                    <button type="button" aria-pressed={top_view.to_string()} onclick={toggle_view}>{if torus { "Unwrap grid" } else { "Top view" }}</button>
                    {props.controls.clone()}
                </div>
            </div>
            <div class="network-content">
                <div class="network-copy">
                    <p>{props.topology.caption()}</p>
                    {if fractal { html! {
                        <p>{"Chips 01–04 render frames. The browser reads back the results."}</p>
                    } } else { html! {
                        <>
                            <p>{"Transfers use a conceptual transport. Choose a chip to inspect its 144 nodes."}</p>
                            {if mesh { html! { <p>{"Chip 63 and Chip 64 are idle in this demo."}</p> } } else { Html::default() }}
                        </>
                    } }}
                    {if unwrapped { html! {
                        <p>{"Dashed wire ends meet the matching wire on the opposite edge."}</p>
                    } } else { Html::default() }}
                    <output aria-live="polite">{format!("Chip {:02} selected", props.selected + 1)}</output>
                    {for props.children.iter()}
                </div>
                <div class={classes!("network-viewport", mesh.then_some("mesh-view"), torus.then_some("torus-view"))}>
                    <div class={classes!("network-board", (*top_view).then_some("top-view"), unwrapped.then_some("unwrapped"))}>
                        {for layout.links.iter().map(|&(from, to)| {
                            let transfer = props.operation.as_ref().and_then(|operation| {
                                operation.incoming.iter().find_map(|&(sender, _)| {
                                    let pair = (sender, operation.chip);
                                    (pair == (from, to) || pair == (to, from)).then_some(pair)
                                })
                            });
                            let (start, end) = transfer.unwrap_or((from, to));
                            let idle = fractal || from >= participants || to >= participants;
                            let segments = wire_segments(layout.chips[start], layout.chips[end], unwrapped);
                            let seam = segments.len() == 2;
                            html! {
                                <>{for segments.into_iter().map(|(start, end)| {
                                    wire_segment(start, end, transfer.is_some(), idle, seam)
                                })}</>
                            }
                        })}
                        {for layout.chips.iter().enumerate().map(|(index, &(x, y))| {
                            let select = props.on_select.reform(move |_| index);
                            let active = props.operation.as_ref().is_some_and(|operation| operation.chip == index);
                            let idle = index >= participants;
                            let label = format!("Chip {:02}", index + 1);
                            let stage = props.frame_stages.as_ref().and_then(|stages| stages.get(index)).copied().flatten();
                            let status = match stage {
                                Some(WorkerStage::Computing) => Some("computing a frame"),
                                Some(WorkerStage::Queued) => Some("frame ready"),
                                Some(WorkerStage::Reading) => Some("reading back a frame"),
                                None if active => Some("active chip"),
                                None if idle => Some("idle chip"),
                                None => None,
                            };
                            html! {
                                <button key={index} type="button" class={classes!("package", active.then_some("processing"), idle.then_some("idle-package"),
                                        (stage == Some(WorkerStage::Computing)).then_some("rendering"),
                                        (stage == Some(WorkerStage::Reading)).then_some("streaming"))} style={format!("left:{x}%;top:{y}%")}
                                    aria-label={label.clone()} aria-description={status} title={label} aria-pressed={(index == props.selected).to_string()}
                                    onclick={select}/>
                            }
                        })}
                    </div>
                </div>
            </div>
        </section>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn torus_wraps_on_both_axes_without_diagonal_links() {
        let layout = Topology::Torus.layout();
        assert_eq!(layout.chips.len(), 256);
        let mut neighbors = vec![HashSet::new(); TORUS_CHIPS];
        for (a, b) in layout.links {
            assert!(neighbors[a].insert(b));
            assert!(neighbors[b].insert(a));
        }
        for (index, actual) in neighbors.iter().enumerate() {
            let row = index / TORUS_COLUMNS;
            let col = index % TORUS_COLUMNS;
            assert_eq!(
                *actual,
                HashSet::from([
                    row * TORUS_COLUMNS + (col + 1) % TORUS_COLUMNS,
                    row * TORUS_COLUMNS + (col + TORUS_COLUMNS - 1) % TORUS_COLUMNS,
                    ((row + 1) % TORUS_ROWS) * TORUS_COLUMNS + col,
                    ((row + TORUS_ROWS - 1) % TORUS_ROWS) * TORUS_COLUMNS + col,
                ])
            );
        }
    }

    #[test]
    fn unwrapped_wires_cross_seams_via_the_edges() {
        let corner = unwrapped_torus_position(0);
        let horizontal = wire_segments(corner, unwrapped_torus_position(31), true);
        let vertical = wire_segments(corner, unwrapped_torus_position(224), true);
        assert_eq!(
            horizontal,
            vec![(corner, (2.0, 23.0)), ((98.0, 23.0), (93.0, 23.0))]
        );
        assert_eq!(
            vertical,
            vec![(corner, (7.0, 15.0)), ((7.0, 85.0), (7.0, 77.0))]
        );
    }
}
