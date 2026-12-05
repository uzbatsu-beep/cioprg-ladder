//! Offline, structural/semantic dependency graph. No controller execution.
mod builder;
mod query;

pub use query::{Boundary, Direction, Limits, PathStatus, TraceResult};
use crate::{model::Program, signals::{self, Kind, FlagEffect}};
use std::collections::BTreeMap;

pub type NodeId = usize;
pub type EdgeId = usize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile { Unspecified, Yrc1000 }

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Source {
    pub section: usize,
    pub network: usize,
    pub line: usize,
    pub operand: Option<usize>,
    pub lane: Option<usize>,
}
impl Source {
    fn operand(self, operand: usize, lane: Option<usize>) -> Self {
        Self { operand: Some(operand), lane, ..self }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Logic { Contact, Not, And, Or, True }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State { TimerElapsed, CounterZero, PreviousValue, EdgeHistory }

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeKind {
    Signal { address: String, kind: Kind },
    Expression { logic: Logic, lines: Vec<usize> },
    Instruction { opcode: String, lane: Option<usize> },
    State(State),
    Constant(String),
    Unresolved(String),
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub kind: NodeKind,
    pub source: Option<Source>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relation {
    Condition, Control, Data, Write, InvertedWrite,
    Count, Reset, Preset, CurrentValue, Completion,
    Retained, Set, ResetLatch, History, Implicit(FlagEffect), Unresolved,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Certainty { Modeled, Potential }
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edge {
    pub from: NodeId,
    pub to: NodeId,
    pub relation: Relation,
    pub certainty: Certainty,
    pub source: Source,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub source: Option<Source>,
    pub message: String,
}

/// IDs are valid only for this graph/document revision. Adjacency order is deterministic.
#[derive(Debug)]
pub struct Graph {
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    incoming: Vec<Vec<EdgeId>>,
    outgoing: Vec<Vec<EdgeId>>,
    signals: BTreeMap<String, NodeId>,
    diagnostics: Vec<Diagnostic>,
    profile: Profile,
}
impl Graph {
    pub fn build(program: &Program, profile: Profile) -> Self {
        builder::build(program, profile)
    }
    fn empty(profile: Profile) -> Self {
        Self { nodes: vec![], edges: vec![], incoming: vec![], outgoing: vec![],
            signals: BTreeMap::new(), diagnostics: vec![], profile }
    }
    pub fn nodes(&self) -> &[Node] { &self.nodes }
    pub fn edges(&self) -> &[Edge] { &self.edges }
    /// Incoming dependencies in build order, including operand-specific provenance.
    pub fn inputs(&self, id: NodeId) -> &[EdgeId] { &self.incoming[id] }
    /// Outgoing dependencies in build order.
    pub fn outputs(&self, id: NodeId) -> &[EdgeId] { &self.outgoing[id] }
    pub fn diagnostics(&self) -> &[Diagnostic] { &self.diagnostics }
    pub fn profile(&self) -> Profile { self.profile }
    pub fn node(&self, id: NodeId) -> Option<&Node> { self.nodes.get(id) }
    pub fn signal(&self, address: &str) -> Option<NodeId> {
        let key = canonical(address)?;
        self.signals.get(&key).copied()
    }
    /// Word queries are sets of bit roots, not alias edges: an alias edge would
    /// incorrectly make every bit influence every other bit. Missing lanes are
    /// reported by the query. Byte roots are explicit bit addresses (#...0 is a bit).
    pub fn signal_roots(&self, address: &str) -> Vec<NodeId> {
        let text = address.trim().to_ascii_uppercase();
        if let Some(rest) = text.strip_prefix("W#").or_else(|| text.strip_prefix('W')) {
            return signals::bits_of_word(&format!("W#{rest}")).unwrap_or_default()
                .iter().filter_map(|a| self.signal(a)).collect();
        }
        self.signal(address).into_iter().collect()
    }
    /// All write occurrences, in source order, including model-specific effects.
    pub fn writers(&self, address: &str) -> Vec<&Edge> {
        let mut out: Vec<_> = self.signal_roots(address).into_iter()
            .flat_map(|id| self.incoming[id].iter().map(|&e| &self.edges[e]))
            .collect();
        out.sort_by_key(|e| (e.source.section, e.source.line, e.source.operand, e.source.lane));
        out
    }
    fn add(&mut self, kind: NodeKind, source: Option<Source>) -> NodeId {
        let id = self.nodes.len();
        self.nodes.push(Node { kind, source });
        self.incoming.push(vec![]);
        self.outgoing.push(vec![]);
        id
    }
    fn intern(&mut self, raw: &str) -> Option<NodeId> {
        let key = canonical(raw)?;
        if let Some(id) = self.signals.get(&key) { return Some(*id); }
        let kind = signals::classify(&key);
        let id = self.add(NodeKind::Signal { address: key.clone(), kind }, None);
        self.signals.insert(key, id);
        Some(id)
    }
    fn edge(&mut self, from: NodeId, to: NodeId, relation: Relation, source: Source, certainty: Certainty) {
        let id = self.edges.len();
        self.edges.push(Edge { from, to, relation, source, certainty });
        self.outgoing[from].push(id);
        self.incoming[to].push(id);
    }
    fn issue(&mut self, source: Option<Source>, message: impl Into<String>) {
        self.diagnostics.push(Diagnostic { source, message: message.into() });
    }
    fn is_signal(&self, id: NodeId) -> bool {
        matches!(&self.nodes[id].kind, NodeKind::Signal { .. })
    }
}
fn canonical(raw: &str) -> Option<String> {
    let raw = raw.trim().to_ascii_uppercase();
    let raw = if !raw.is_empty() && raw.bytes().all(|b| b.is_ascii_digit()) {
        format!("#{raw}")
    } else { raw };
    match signals::classify(&raw) {
        Kind::Bit => Some(format!("#{}", signals::normalize(&raw))),
        Kind::Register => {
            let n = raw[1..].parse::<u64>().ok()?;
            Some(format!("{}{n}", &raw[..1]))
        }
        _ => None,
    }
}
