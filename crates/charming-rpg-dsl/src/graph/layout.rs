//! Where each node of a graph is drawn, and the way each wire goes, so the
//! page and `charming-rpg graph --format svg` draw the same picture every time
//! (see The graph in MVP44.md).
//!
//! It is a layered layout, left to right, as Node-RED's flows read:
//! 1. Wires which would make a loop are turned round. A loop in a game
//!    nearly always goes through a meeting point: an attribute one block
//!    changes and another reads, an event, or a roll tag. So wires out of
//!    those are turned first: the rest are searched for loops in the order
//!    of the nodes' ids, then each wire out of a meeting point is added
//!    unless it would close one
//! 2. Each node goes in a column after everything wired into it. One with
//!    nothing wired in sits just before the first it is wired to
//! 3. A wire across several columns passes through a point in each
//! 4. The order down each column is sorted, several times, by where its
//!    neighbours are, so fewer wires cross
//! 5. Each node is moved towards its neighbours, without overlapping
//!
//! Everything is whole numbers of pixels, worked out in a fixed order, so
//! there is no floating point (see Stable maths in AGENTS.md).

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use super::{Graph, NodeKind, WireKind};

/// A node's height: two lines, its kind and its name.
pub const NODE_HEIGHT: i64 = 40;
/// Width per character of a node's name, in the monospace font it is drawn in.
const CHAR_WIDTH: i64 = 8;
/// Room either side of the name, for the ports.
const NODE_PADDING: i64 = 28;
const MIN_NODE_WIDTH: i64 = 100;
/// Between columns, where the wires go.
const COLUMN_GAP: i64 = 90;
/// Between nodes in a column.
const ROW_GAP: i64 = 16;
/// Below a point a wire passes through, which needs little room.
const PASSING_GAP: i64 = 2;
/// The room a wire passing through a column takes.
const PASSING_HEIGHT: i64 = 8;
/// Room round the picture, for wires which loop back out of their output.
const MARGIN: i64 = 50;
/// How many times the order down the columns is sorted.
const SWEEPS: usize = 8;
/// How many times nodes are moved towards their neighbours.
const SETTLES: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct At {
    pub x: i64,
    pub y: i64,
}

/// A node, where it is drawn: its top left corner, and its size.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Placed {
    pub id: String,
    pub x: i64,
    pub y: i64,
    pub width: i64,
    pub height: i64,
}

/// A wire: from its node's output, on the right, through a point in each
/// column it crosses, to the other's input, on the left.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Route {
    pub from: String,
    pub to: String,
    pub kind: WireKind,
    pub points: Vec<At>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Layout {
    pub width: i64,
    pub height: i64,
    pub nodes: Vec<Placed>,
    pub wires: Vec<Route>,
}

/// A node, or a point a wire passes through, in a column.
struct Item {
    column: usize,
    width: i64,
    height: i64,
    /// Where it is down its column, from 0.
    order: usize,
    y: i64,
    before: Vec<usize>,
    after: Vec<usize>,
}

/// The width a node needs for its name.
pub fn node_width(name: &str) -> i64 {
    let chars = i64::try_from(name.chars().count()).unwrap_or(i64::MAX / CHAR_WIDTH);
    (chars * CHAR_WIDTH + NODE_PADDING).max(MIN_NODE_WIDTH)
}

impl Graph {
    /// Where everything is drawn.
    pub fn layout(&self) -> Layout {
        let n = self.nodes.len();
        let index: BTreeMap<&str, usize> = self
            .nodes
            .iter()
            .enumerate()
            .map(|(i, node)| (node.id.as_str(), i))
            .collect();
        let pairs: BTreeSet<(usize, usize)> = self
            .wires
            .iter()
            .filter_map(|w| Some((*index.get(w.from.as_str())?, *index.get(w.to.as_str())?)))
            .filter(|(a, b)| a != b)
            .collect();
        let state: Vec<bool> = self
            .nodes
            .iter()
            .map(|node| {
                matches!(
                    node.kind,
                    NodeKind::Attribute | NodeKind::Derived | NodeKind::Event | NodeKind::RollTag
                )
            })
            .collect();
        let turned = loops(n, &pairs, &state);
        let forward: BTreeSet<(usize, usize)> = pairs
            .iter()
            .map(|&(a, b)| {
                if turned.contains(&(a, b)) {
                    (b, a)
                } else {
                    (a, b)
                }
            })
            .collect();
        let columns = columns(n, &forward);

        // The nodes, then the points each long wire passes through.
        let mut items: Vec<Item> = self
            .nodes
            .iter()
            .enumerate()
            .map(|(i, node)| Item {
                column: columns[i],
                width: node_width(&super::label(node)),
                height: NODE_HEIGHT,
                order: 0,
                y: 0,
                before: Vec::new(),
                after: Vec::new(),
            })
            .collect();
        let mut through: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
        for &(a, b) in &forward {
            let mut last = a;
            let mut passing = Vec::new();
            for column in columns[a] + 1..columns[b] {
                items.push(Item {
                    column,
                    width: 0,
                    height: PASSING_HEIGHT,
                    order: 0,
                    y: 0,
                    before: vec![last],
                    after: Vec::new(),
                });
                let p = items.len() - 1;
                items[last].after.push(p);
                passing.push(p);
                last = p;
            }
            items[last].after.push(b);
            items[b].before.push(last);
            through.insert((a, b), passing);
        }

        let count = columns.iter().copied().max().map_or(0, |c| c + 1);
        let mut down: Vec<Vec<usize>> = vec![Vec::new(); count];
        for (i, item) in items.iter().enumerate() {
            down[item.column].push(i);
        }
        order(&mut items, &mut down);

        // Each column as wide as its widest node.
        let mut lefts = Vec::with_capacity(count);
        let mut x = MARGIN;
        for column in &down {
            lefts.push(x);
            let widest = column.iter().map(|&i| items[i].width).max().unwrap_or(0);
            x += widest + COLUMN_GAP;
        }
        let width = x - COLUMN_GAP + MARGIN;
        let centres: Vec<i64> = down
            .iter()
            .zip(&lefts)
            .map(|(column, left)| {
                left + column.iter().map(|&i| items[i].width).max().unwrap_or(0) / 2
            })
            .collect();
        settle(&mut items, &down);
        let height = items.iter().map(|i| i.y + i.height).max().unwrap_or(0) + MARGIN;

        let nodes: Vec<Placed> = self
            .nodes
            .iter()
            .enumerate()
            .map(|(i, node)| Placed {
                id: node.id.clone(),
                x: lefts[items[i].column],
                y: items[i].y,
                width: items[i].width,
                height: items[i].height,
            })
            .collect();
        let wires = self
            .wires
            .iter()
            .filter_map(|w| {
                let (a, b) = (*index.get(w.from.as_str())?, *index.get(w.to.as_str())?);
                let from = &nodes[a];
                let to = &nodes[b];
                let mut points = vec![At {
                    x: from.x + from.width,
                    y: from.y + from.height / 2,
                }];
                let passing: Vec<usize> = if turned.contains(&(a, b)) {
                    through
                        .get(&(b, a))
                        .into_iter()
                        .flatten()
                        .rev()
                        .copied()
                        .collect()
                } else {
                    through.get(&(a, b)).cloned().unwrap_or_default()
                };
                points.extend(passing.iter().map(|&p| At {
                    x: centres[items[p].column],
                    y: items[p].y + items[p].height / 2,
                }));
                points.push(At {
                    x: to.x,
                    y: to.y + to.height / 2,
                });
                Some(Route {
                    from: w.from.clone(),
                    to: w.to.clone(),
                    kind: w.kind,
                    points,
                })
            })
            .collect();
        Layout {
            width,
            height,
            nodes,
            wires,
        }
    }
}

/// The wires to turn round so nothing loops: among the wires out of
/// anything but a meeting point (`state`), those a search from each node in
/// turn finds closing a loop; then each wire out of a meeting point, in
/// order, which would close one with what is kept so far.
fn loops(n: usize, pairs: &BTreeSet<(usize, usize)>, state: &[bool]) -> BTreeSet<(usize, usize)> {
    let mut out: Vec<Vec<usize>> = vec![Vec::new(); n];
    for &(a, b) in pairs.iter().filter(|(a, _)| !state[*a]) {
        out[a].push(b);
    }
    // 0 not yet reached, 1 on the way, 2 done
    let mut seen = vec![0u8; n];
    let mut turned = BTreeSet::new();
    for start in 0..n {
        if seen[start] != 0 {
            continue;
        }
        seen[start] = 1;
        let mut stack: Vec<(usize, usize)> = vec![(start, 0)];
        while let Some(&(v, next)) = stack.last() {
            if let Some(&w) = out[v].get(next) {
                if let Some(top) = stack.last_mut() {
                    top.1 += 1;
                }
                match seen[w] {
                    0 => {
                        seen[w] = 1;
                        stack.push((w, 0));
                    }
                    1 => {
                        turned.insert((v, w));
                    }
                    _ => {}
                }
            } else {
                seen[v] = 2;
                stack.pop();
            }
        }
    }
    // What is kept, as it is laid out, to add the reads to
    let mut kept: Vec<Vec<usize>> = vec![Vec::new(); n];
    for &(a, b) in pairs.iter().filter(|(a, _)| !state[*a]) {
        if turned.contains(&(a, b)) {
            kept[b].push(a);
        } else {
            kept[a].push(b);
        }
    }
    for &(a, b) in pairs.iter().filter(|(a, _)| state[*a]) {
        if reaches(&kept, b, a) {
            turned.insert((a, b));
            kept[b].push(a);
        } else {
            kept[a].push(b);
        }
    }
    turned
}

/// Whether `to` can be reached from `from`.
fn reaches(out: &[Vec<usize>], from: usize, to: usize) -> bool {
    let mut seen = vec![false; out.len()];
    let mut stack = vec![from];
    while let Some(v) = stack.pop() {
        if v == to {
            return true;
        }
        if !std::mem::replace(&mut seen[v], true) {
            stack.extend(&out[v]);
        }
    }
    false
}

/// The column of each node: after everything wired into it, and a node
/// with nothing wired in just before the first it is wired to.
fn columns(n: usize, forward: &BTreeSet<(usize, usize)>) -> Vec<usize> {
    let mut into = vec![0usize; n];
    let mut out: Vec<Vec<usize>> = vec![Vec::new(); n];
    for &(a, b) in forward {
        into[b] += 1;
        out[a].push(b);
    }
    let sources: Vec<bool> = into.iter().map(|&k| k == 0).collect();
    let mut column = vec![0usize; n];
    let mut ready: BTreeSet<usize> = (0..n).filter(|&v| into[v] == 0).collect();
    while let Some(v) = ready.pop_first() {
        for &w in &out[v] {
            column[w] = column[w].max(column[v] + 1);
            into[w] -= 1;
            if into[w] == 0 {
                ready.insert(w);
            }
        }
    }
    for v in 0..n {
        if sources[v]
            && let Some(first) = out[v].iter().map(|&w| column[w]).min()
        {
            column[v] = first.saturating_sub(1);
        }
    }
    column
}

/// Sorts each column by where its neighbours are, from left to right and
/// back again, so fewer wires cross. Ties keep their order.
fn order(items: &mut [Item], down: &mut [Vec<usize>]) {
    let renumber = |items: &mut [Item], column: &[usize]| {
        for (k, &i) in column.iter().enumerate() {
            items[i].order = k;
        }
    };
    for column in down.iter() {
        renumber(items, column);
    }
    for sweep in 0..SWEEPS {
        let rightwards = sweep % 2 == 0;
        let columns: Vec<usize> = if rightwards {
            (1..down.len()).collect()
        } else {
            (0..down.len().saturating_sub(1)).rev().collect()
        };
        for c in columns {
            let mut keyed: Vec<(usize, usize, usize)> = down[c]
                .iter()
                .map(|&i| {
                    let near = if rightwards {
                        &items[i].before
                    } else {
                        &items[i].after
                    };
                    // In thousandths, so neighbours half way between two
                    // places sort between them
                    let key = if near.is_empty() {
                        items[i].order * 1000
                    } else {
                        near.iter().map(|&j| items[j].order * 1000).sum::<usize>() / near.len()
                    };
                    (key, items[i].order, i)
                })
                .collect();
            keyed.sort_unstable();
            down[c] = keyed.into_iter().map(|(_, _, i)| i).collect();
            renumber(items, &down[c]);
        }
    }
}

/// The room below an item in its column: a node's gap, or a little for a
/// point a wire passes through.
fn gap(item: &Item) -> i64 {
    if item.width == 0 {
        PASSING_GAP
    } else {
        ROW_GAP
    }
}

/// Places each column's items down it, then moves each towards the middle
/// of its neighbours, keeping them in order and apart.
fn settle(items: &mut [Item], down: &[Vec<usize>]) {
    for column in down {
        let mut y = MARGIN;
        for &i in column {
            items[i].y = y;
            y += items[i].height + gap(&items[i]);
        }
    }
    for round in 0..SETTLES {
        let rightwards = round % 2 == 0;
        let columns: Vec<usize> = if rightwards {
            (1..down.len()).collect()
        } else {
            (0..down.len().saturating_sub(1)).rev().collect()
        };
        for c in columns {
            let column = &down[c];
            let wanted: Vec<i64> = column
                .iter()
                .map(|&i| {
                    let near = if rightwards {
                        &items[i].before
                    } else {
                        &items[i].after
                    };
                    if near.is_empty() {
                        items[i].y
                    } else {
                        let middles: i64 =
                            near.iter().map(|&j| items[j].y + items[j].height / 2).sum();
                        middles / i64::try_from(near.len()).unwrap_or(1) - items[i].height / 2
                    }
                })
                .collect();
            // Kept apart going down, pushing later ones down, and going up,
            // pushing earlier ones up: each keeps them apart, so the middle
            // of the two does, and drifts neither way
            let mut downwards = vec![0; column.len()];
            let mut top = i64::MIN;
            for (k, &i) in column.iter().enumerate() {
                downwards[k] = wanted[k].max(top);
                top = downwards[k] + items[i].height + gap(&items[i]);
            }
            let mut upwards = vec![0; column.len()];
            let mut bottom = i64::MAX;
            for (k, &i) in column.iter().enumerate().rev() {
                upwards[k] = wanted[k].min(bottom - items[i].height - gap(&items[i]));
                bottom = upwards[k];
            }
            for (k, &i) in column.iter().enumerate() {
                items[i].y = (downwards[k] + upwards[k]) / 2;
            }
        }
    }
    // Then the whole picture is moved to its margin.
    if let Some(highest) = items.iter().map(|i| i.y).min() {
        for item in items.iter_mut() {
            item.y += MARGIN - highest;
        }
    }
}
