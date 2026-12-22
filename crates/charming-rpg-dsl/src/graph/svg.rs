//! A graph drawn as SVG, from its layout, in the manner of Node-RED: each
//! node a box with an input on its left and an output on its right, and
//! curved wires between them (see The graph in MVP44.md).

use std::collections::{BTreeMap, BTreeSet};

use super::layout::{At, Layout};
use super::{Graph, NodeKind};

/// Each kind's colour, as Node-RED colours its nodes by what they are.
fn colour(kind: NodeKind) -> &'static str {
    match kind {
        NodeKind::Attribute => "#e2d96e",
        NodeKind::Derived => "#e7e7ae",
        NodeKind::Event => "#c0deed",
        NodeKind::Action => "#a6bbcf",
        NodeKind::Command => "#d8bfd8",
        NodeKind::Ask => "#e6e0f8",
        NodeKind::Rule => "#fdd0a2",
        NodeKind::Watcher => "#ffcc66",
        NodeKind::Reaction => "#e9967a",
        NodeKind::Procedure => "#c7e9c0",
        NodeKind::Function => "#dbe9d0",
        NodeKind::Definition => "#f3f3f3",
        NodeKind::Status => "#f5b7b1",
        NodeKind::RollModifier => "#aed6f1",
        NodeKind::RollTag => "#d6eaf8",
        NodeKind::Outcome => "#d1f2eb",
        NodeKind::Encounter => "#fad7a0",
    }
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
    out
}

/// A curve through each point, leaving its first to the right and
/// arriving at its last from the left, as Node-RED's wires do. Between,
/// it goes the way it is going, so a wire which closes a loop, and goes
/// back to the left, loops out of its output and back into its input.
fn path(points: &[At]) -> String {
    let Some(first) = points.first() else {
        return String::new();
    };
    let last = points.len() - 1;
    // Which way the wire runs at each point: to the right at either end
    let heading = |k: usize| -> i64 {
        if k == 0 || k == last {
            1
        } else if points[k + 1].x < points[k - 1].x {
            -1
        } else {
            1
        }
    };
    let mut d = format!("M{} {}", first.x, first.y);
    for k in 0..last {
        let (a, b) = (points[k], points[k + 1]);
        let pull = ((b.x - a.x).abs() / 2).max(40);
        d.push_str(&format!(
            " C{} {} {} {} {} {}",
            a.x + heading(k) * pull,
            a.y,
            b.x - heading(k + 1) * pull,
            b.y,
            b.x,
            b.y
        ));
    }
    d
}

impl Graph {
    /// As an SVG picture, from its layout.
    pub fn to_svg(&self) -> String {
        self.svg_of(&self.layout())
    }

    /// As an SVG picture, from a layout of it.
    pub fn svg_of(&self, layout: &Layout) -> String {
        let mut out = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\" font-family=\"monospace\" font-size=\"12\">\n",
            w = layout.width,
            h = layout.height
        );
        out.push_str(concat!(
            "<style>\n",
            "  svg { background: #fff; }\n",
            "  .wire { fill: none; stroke: #999; stroke-width: 2; }\n",
            "  .reads { stroke-dasharray: 6 4; }\n",
            "  .changes { stroke: #c0392b; stroke-width: 3; }\n",
            "  .emits, .hears { stroke: #2471a3; }\n",
            "  .calls { stroke: #555; }\n",
            "  .grants, .holds, .offers, .makes { stroke: #7d3c98; stroke-dasharray: 2 3; }\n",
            "  .starts, .ends, .has { stroke: #b03a2e; stroke-dasharray: 2 3; }\n",
            "  .modifies, .rolls, .grades { stroke: #1f618d; stroke-dasharray: 2 3; }\n",
            "  .node rect.box { stroke: #777; }\n",
            "  .node rect.port { fill: #eee; stroke: #777; }\n",
            "  .node text { fill: #222; }\n",
            "  .node text.kind { font-size: 10px; fill: #555; }\n",
            "  @media (prefers-color-scheme: dark) {\n",
            "    svg { background: #1e1e1e; }\n",
            "    .wire { stroke: #888; }\n",
            "  }\n",
            "</style>\n",
        ));
        for route in &layout.wires {
            out.push_str(&format!(
                "<path class=\"wire {kind}\" d=\"{d}\"><title>{from} {kind} {to}</title></path>\n",
                kind = route.kind.word(),
                d = path(&route.points),
                from = escape(&route.from),
                to = escape(&route.to)
            ));
        }
        let inputs: BTreeSet<&str> = self.wires.iter().map(|w| w.to.as_str()).collect();
        let outputs: BTreeSet<&str> = self.wires.iter().map(|w| w.from.as_str()).collect();
        let nodes: BTreeMap<&str, &super::Node> =
            self.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
        for placed in &layout.nodes {
            let Some(node) = nodes.get(placed.id.as_str()) else {
                continue;
            };
            let (x, y, w, h) = (placed.x, placed.y, placed.width, placed.height);
            let title = match &node.at {
                Some(at) => format!("{} ({at})", node.id),
                None => node.id.clone(),
            };
            out.push_str(&format!(
                "<g class=\"node {kind}\" data-id=\"{id}\"><title>{title}</title>\n",
                kind = node.kind.word(),
                id = escape(&node.id),
                title = escape(&title)
            ));
            // A stack is cards behind it, up and to the right
            if !node.stack.is_empty() {
                for back in [8, 4] {
                    out.push_str(&format!(
                        "  <rect class=\"box behind\" x=\"{}\" y=\"{}\" width=\"{w}\" height=\"{h}\" rx=\"5\" fill=\"{}\"/>\n",
                        x + back,
                        y - back,
                        colour(node.kind)
                    ));
                }
            }
            out.push_str(&format!(
                "  <rect class=\"box\" x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" rx=\"5\" fill=\"{}\"/>\n",
                colour(node.kind)
            ));
            if inputs.contains(node.id.as_str()) {
                out.push_str(&format!(
                    "  <rect class=\"port\" x=\"{}\" y=\"{}\" width=\"10\" height=\"10\" rx=\"3\"/>\n",
                    x - 5,
                    y + h / 2 - 5
                ));
            }
            if outputs.contains(node.id.as_str()) {
                out.push_str(&format!(
                    "  <rect class=\"port\" x=\"{}\" y=\"{}\" width=\"10\" height=\"10\" rx=\"3\"/>\n",
                    x + w - 5,
                    y + h / 2 - 5
                ));
            }
            out.push_str(&format!(
                "  <text class=\"kind\" x=\"{}\" y=\"{}\">{}</text>\n",
                x + 14,
                y + 15,
                node.kind.word()
            ));
            out.push_str(&format!(
                "  <text x=\"{}\" y=\"{}\">{}</text>\n</g>\n",
                x + 14,
                y + 31,
                escape(&super::label(node))
            ));
        }
        out.push_str("</svg>\n");
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wire_curves_out_of_one_side_and_into_the_other() {
        let d = path(&[At { x: 0, y: 0 }, At { x: 100, y: 50 }]);
        assert_eq!(d, "M0 0 C50 0 50 50 100 50");
    }

    #[test]
    fn a_wire_back_to_the_left_loops_out_and_back_in() {
        let d = path(&[
            At { x: 300, y: 0 },
            At { x: 200, y: 80 },
            At { x: 100, y: 0 },
        ]);
        assert_eq!(d, "M300 0 C350 0 250 80 200 80 C150 80 50 0 100 0");
    }

    #[test]
    fn text_is_escaped() {
        assert_eq!(escape("a<b & \"c\""), "a&lt;b &amp; &quot;c&quot;");
    }
}
