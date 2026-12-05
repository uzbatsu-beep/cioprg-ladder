//! Bounded signal-hop traversal; Both is two directed searches, not an
//! undirected connected component. Cycles describe structural feedback only.
use super::*;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction { Backward, Forward, Both }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits { pub depth: usize, pub nodes: usize }
impl Default for Limits {
    fn default() -> Self { Self { depth: 2, nodes: 250 } }
}
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Boundary {
    MissingRoot(String), PartialWord(String), NoLocalWriter(NodeId),
    NoLocalReader(NodeId), Unresolved(NodeId), DepthLimit, NodeLimit, IncompleteModel,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathStatus {
    NotRequested,
    Found { nodes: Vec<NodeId>, edges: Vec<EdgeId>, potential: bool },
    NotFound,
    Indeterminate,
}
#[derive(Debug)]
pub struct TraceResult {
    pub roots: Vec<NodeId>,
    pub nodes: BTreeSet<NodeId>,
    pub edges: BTreeSet<EdgeId>,
    pub backward_depth: BTreeMap<NodeId, usize>,
    pub forward_depth: BTreeMap<NodeId, usize>,
    pub boundaries: BTreeSet<Boundary>,
    pub cycles: Vec<Vec<NodeId>>,
    pub path: PathStatus,
}
impl TraceResult {
    pub fn incomplete(&self) -> bool {
        self.boundaries.iter().any(|b| matches!(b, Boundary::MissingRoot(_) |
            Boundary::PartialWord(_) | Boundary::Unresolved(_) | Boundary::DepthLimit |
            Boundary::NodeLimit | Boundary::IncompleteModel))
    }
}
impl Graph {
    pub fn trace(&self, address: &str, direction: Direction, limits: Limits) -> TraceResult {
        self.run(address, direction, limits, None)
    }
    /// Finds a directed path minimizing signal hops within the configured bounds.
    /// A path is a potential influence, not proof of Boolean sensitization.
    pub fn path(&self, from: &str, to: &str, limits: Limits) -> TraceResult {
        self.run(from, Direction::Forward, limits, Some(to))
    }
    /// One multi-source forward traversal, with a common node budget for all
    /// roots. The predecessor map contains one minimum signal-hop witness.
    /// Used by COMPARE; roots must be graph-local signal IDs.
    pub(crate) fn forward_many(&self, roots: Vec<NodeId>, limits: Limits)
        -> (TraceResult, BTreeMap<NodeId, EdgeId>) {
        let mut r = TraceResult { roots, nodes: BTreeSet::new(),
            edges: BTreeSet::new(), backward_depth: BTreeMap::new(),
            forward_depth: BTreeMap::new(), boundaries: BTreeSet::new(),
            cycles: vec![], path: PathStatus::NotRequested };
        if !self.diagnostics.is_empty() { r.boundaries.insert(Boundary::IncompleteModel); }
        let (dist, prev) = self.walk(true, limits, &mut r);
        r.forward_depth = dist;
        r.cycles = self.cycles(&r);
        (r, prev)
    }
    fn run(&self, address: &str, direction: Direction, limits: Limits, target: Option<&str>) -> TraceResult {
        let mut r = TraceResult { roots: self.signal_roots(address), nodes: BTreeSet::new(),
            edges: BTreeSet::new(), backward_depth: BTreeMap::new(), forward_depth: BTreeMap::new(),
            boundaries: BTreeSet::new(), cycles: vec![], path: PathStatus::NotRequested };
        if !self.diagnostics.is_empty() { r.boundaries.insert(Boundary::IncompleteModel); }
        self.check_roots(address, &r.roots.clone(), &mut r);
        let targets = target.map(|t| {
            let ids = self.signal_roots(t);
            self.check_roots(t, &ids, &mut r);
            ids
        });
        if direction != Direction::Forward {
            let (dist, _) = self.walk(false, limits, &mut r);
            r.backward_depth = dist;
        }
        if direction != Direction::Backward {
            let (dist, prev) = self.walk(true, limits, &mut r);
            if let Some(targets) = targets {
                let found = targets.iter().filter_map(|id| dist.get(id).map(|d| (*d, *id))).min();
                r.path = if let Some((_, mut current)) = found {
                    let mut nodes = vec![current];
                    let mut edges = vec![];
                    while let Some(&e) = prev.get(&current) {
                        edges.push(e);
                        current = self.edges[e].from;
                        nodes.push(current);
                    }
                    nodes.reverse(); edges.reverse();
                    let potential = edges.iter().any(|&e| self.edges[e].certainty == Certainty::Potential);
                    PathStatus::Found { nodes, edges, potential }
                } else if r.incomplete() { PathStatus::Indeterminate } else { PathStatus::NotFound };
            }
            r.forward_depth = dist;
        }
        r.cycles = self.cycles(&r);
        r
    }
    fn check_roots(&self, address: &str, ids: &[NodeId], r: &mut TraceResult) {
        if ids.is_empty() { r.boundaries.insert(Boundary::MissingRoot(address.into())); }
        let upper = address.trim().to_ascii_uppercase();
        if upper.starts_with('W') && ids.len() != 16 {
            r.boundaries.insert(Boundary::PartialWord(address.into()));
        }
    }
    fn walk(&self, forward: bool, limits: Limits, r: &mut TraceResult)
        -> (BTreeMap<NodeId, usize>, BTreeMap<NodeId, EdgeId>) {
        let mut dist = BTreeMap::new();
        let mut prev = BTreeMap::new();
        let mut queue = VecDeque::new();
        for id in r.roots.clone() {
            if !r.nodes.contains(&id) && r.nodes.len() >= limits.nodes {
                r.boundaries.insert(Boundary::NodeLimit); continue;
            }
            r.nodes.insert(id); dist.insert(id, 0usize); queue.push_back((id, 0usize));
        }
        while let Some((id, d)) = queue.pop_front() {
            if dist.get(&id) != Some(&d) { continue; }
            if matches!(&self.nodes[id].kind, NodeKind::Unresolved(_)) {
                r.boundaries.insert(Boundary::Unresolved(id));
            }
            let adj = if forward { &self.outgoing[id] } else { &self.incoming[id] };
            if adj.is_empty() && self.is_signal(id) {
                r.boundaries.insert(if forward { Boundary::NoLocalReader(id) } else { Boundary::NoLocalWriter(id) });
            }
            for &eid in adj {
                let edge = &self.edges[eid];
                let next = if forward { edge.to } else { edge.from };
                let cost = if self.is_signal(next) { 1 } else { 0 };
                let nd = d.saturating_add(cost);
                // Stop expansion at a reached signal on the depth frontier.
                // Retain a closing edge to an already visited node (cycle).
                if (self.is_signal(id) && d >= limits.depth) || nd > limits.depth {
                    if dist.contains_key(&next) && r.nodes.contains(&next) { r.edges.insert(eid); }
                    else { r.boundaries.insert(Boundary::DepthLimit); }
                    continue;
                }
                if !r.nodes.contains(&next) && r.nodes.len() >= limits.nodes {
                    r.boundaries.insert(Boundary::NodeLimit); continue;
                }
                r.nodes.insert(next);
                r.edges.insert(eid);
                if dist.get(&next).is_none_or(|&old| nd < old) {
                    dist.insert(next, nd);
                    prev.insert(next, eid);
                    if cost == 0 { queue.push_front((next, nd)); } else { queue.push_back((next, nd)); }
                }
            }
        }
        (dist, prev)
    }
    // Iterative Kosaraju on the returned subgraph; no recursion on feedback.
    // A truncated result can omit cycles, so an empty list is not a proof of absence.
    fn cycles(&self, r: &TraceResult) -> Vec<Vec<NodeId>> {
        let mut adj: BTreeMap<NodeId, Vec<NodeId>> = r.nodes.iter().map(|&n| (n, vec![])).collect();
        let mut rev = adj.clone();
        for &id in &r.edges {
            let e = &self.edges[id];
            if let Some(a) = adj.get_mut(&e.from) { a.push(e.to); }
            if let Some(a) = rev.get_mut(&e.to) { a.push(e.from); }
        }
        let mut seen = BTreeSet::new();
        let mut order = vec![];
        for &root in &r.nodes {
            if !seen.insert(root) { continue; }
            let mut stack = vec![(root, 0usize)];
            while let Some((v, i)) = stack.pop() {
                if i < adj[&v].len() {
                    stack.push((v, i + 1));
                    let next = adj[&v][i];
                    if seen.insert(next) { stack.push((next, 0)); }
                } else { order.push(v); }
            }
        }
        seen.clear();
        let mut cycles = vec![];
        for root in order.into_iter().rev() {
            if !seen.insert(root) { continue; }
            let mut stack = vec![root];
            let mut component = vec![];
            while let Some(v) = stack.pop() {
                component.push(v);
                for &next in &rev[&v] {
                    if seen.insert(next) { stack.push(next); }
                }
            }
            if component.len() > 1 || adj[&root].contains(&root) {
                component.sort_unstable(); cycles.push(component);
            }
        }
        cycles.sort();
        cycles
    }
}
