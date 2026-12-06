//! Conservative offline comparison of two parsed listings. No runtime equivalence claim.
use crate::{
    model::{Program, Rung, Section, SectionKind},
    trace::{Certainty, Diagnostic, Graph, NodeKind, Profile, Relation},
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Location {
    /// Zero-based section index in the corresponding document.
    pub section: usize,
    /// One-based network index in the corresponding section.
    pub network: usize,
    pub line: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchKind {
    /// Same ordered, parsed instruction tokens (not proof of equivalent runtime behavior).
    Exact,
    /// Identical repeated networks in an otherwise identical section, paired by position.
    IdenticalSequence,
    /// Candidate match: unique remaining explicit destination set on each side.
    Destination,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Unchanged,
    Modified,
    Added,
    Removed,
    /// More than one plausible counterpart; no automatic pairing.
    Ambiguous,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Access {
    pub reads: BTreeSet<String>,
    pub writes: BTreeSet<String>,
    pub implicit_writes: BTreeSet<String>,
    pub potential: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Network {
    pub location: Location,
    pub text: String,
    pub access: Access,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkChange {
    pub before: Option<Network>,
    pub after: Option<Network>,
    pub change: Change,
    pub matched_by: Option<MatchKind>,
    /// A relative ordering inversion among paired networks, not a line-number shift.
    pub reordered: bool,
    pub notes_changed: bool,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionChange {
    pub before: Option<usize>,
    pub after: Option<usize>,
    pub title: String,
    pub change: Change,
    pub messages_changed: bool,
    pub end_changed: bool,
    pub reordered: bool,
    pub networks: Vec<NetworkChange>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comparison {
    pub profile: Profile,
    pub header_changed: bool,
    pub sections: Vec<SectionChange>,
    pub before_diagnostics: Vec<Diagnostic>,
    pub after_diagnostics: Vec<Diagnostic>,
}
impl Comparison {
    pub fn networks(&self) -> impl Iterator<Item = &NetworkChange> {
        self.sections.iter().flat_map(|s| s.networks.iter())
    }
    pub fn incomplete(&self) -> bool {
        !self.before_diagnostics.is_empty()
            || !self.after_diagnostics.is_empty()
            || self.sections.iter().any(|s| s.change == Change::Ambiguous
                || s.networks.iter().any(|n| n.change == Change::Ambiguous))
    }
}

type Signature = Vec<(String, Vec<String>)>;
fn signature(r: &Rung) -> Signature {
    // Ignore layout whitespace and source coordinates only. Do not normalize
    // unconfirmed operand aliases, reorder contacts, or simplify Boolean expressions.
    r.instrs.iter().map(|i| (i.op.clone(), i.args.clone())).collect()
}
fn section_key(s: &Section) -> (u8, &str) {
    (match s.kind {
        SectionKind::Part => 0, SectionKind::Alarm => 1,
        SectionKind::Message => 2, SectionKind::Other => 3,
    }, s.title.as_str())
}
type AccessMap = BTreeMap<(usize, usize), Access>;
fn accesses(g: &Graph) -> AccessMap {
    let mut result = AccessMap::new();
    for edge in g.edges() {
        let a = result.entry((edge.source.section, edge.source.network)).or_default();
        let a: &mut Access = a;
        a.potential |= edge.certainty == Certainty::Potential;
        if let NodeKind::Signal { address, .. } = &g.nodes()[edge.from].kind {
            a.reads.insert(address.clone());
        }
        if let NodeKind::Signal { address, .. } = &g.nodes()[edge.to].kind {
            if matches!(edge.relation, Relation::Implicit(_)) {
                a.implicit_writes.insert(address.clone());
            } else {
                a.writes.insert(address.clone());
            }
        }
    }
    result
}
fn network(r: &Rung, access: &AccessMap) -> Network {
    Network {
        location: Location { section: r.section, network: r.index, line: r.line },
        text: r.text(),
        access: access.get(&(r.section, r.index)).cloned().unwrap_or_default(),
    }
}
fn groups<K: Ord>(keys: impl Iterator<Item = (usize, K)>) -> BTreeMap<K, Vec<usize>> {
    let mut result = BTreeMap::<K, Vec<usize>>::new();
    for (i, key) in keys { result.entry(key).or_default().push(i); }
    result
}

/// Marks both ends of every inversion in O(n), without treating insertions as moves.
fn inversions(pairs: &[(usize, usize)]) -> BTreeSet<usize> {
    let mut result = BTreeSet::new();
    let mut max = None;
    for &(a, b) in pairs {
        if max.is_some_and(|m| m > b) { result.insert(a); }
        max = Some(max.map_or(b, |m: usize| m.max(b)));
    }
    let mut min = None;
    for &(a, b) in pairs.iter().rev() {
        if min.is_some_and(|m| m < b) { result.insert(a); }
        min = Some(min.map_or(b, |m: usize| m.min(b)));
    }
    result
}

fn compare_networks(old: &Section, new: &Section, oa: &AccessMap, na: &AccessMap) -> Vec<NetworkChange> {
    let a: Vec<_> = old.rungs.iter().map(signature).collect();
    let b: Vec<_> = new.rungs.iter().map(signature).collect();
    let mut pairs = BTreeMap::<usize, (usize, MatchKind)>::new();
    let mut used = BTreeSet::new();
    let mut ambiguous_a = BTreeSet::new();
    let mut ambiguous_b = BTreeSet::new();
    if a == b {
        for i in 0..a.len() { pairs.insert(i, (i, MatchKind::IdenticalSequence)); used.insert(i); }
    } else {
        let ag = groups(a.iter().enumerate().map(|(i, s)| (i, s)));
        let bg = groups(b.iter().enumerate().map(|(i, s)| (i, s)));
        for (key, left) in ag {
            if let Some(right) = bg.get(key) {
                if left.len() == 1 && right.len() == 1 {
                    pairs.insert(left[0], (right[0], MatchKind::Exact)); used.insert(right[0]);
                } else {
                    ambiguous_a.extend(left); ambiguous_b.extend(right.iter().copied());
                }
            }
        }
        // Do not use an implicit arithmetic flag as a rung identity anchor.
        let anchor = |r: &Rung, access: &AccessMap| access.get(&(r.section, r.index))
            .map(|a| a.writes.clone()).filter(|a| !a.is_empty());
        let ag = groups(old.rungs.iter().enumerate().filter(|(i, _)| !pairs.contains_key(i))
            .filter_map(|(i,r)| anchor(r, oa).map(|key| (i,key))));
        let bg = groups(new.rungs.iter().enumerate().filter(|(i, _)| !used.contains(i))
            .filter_map(|(i,r)| anchor(r, na).map(|key| (i,key))));
        for (key, left) in ag {
            if let Some(right) = bg.get(&key) {
                if left.len() == 1 && right.len() == 1
                    && !ambiguous_a.contains(&left[0]) && !ambiguous_b.contains(&right[0]) {
                    pairs.insert(left[0], (right[0], MatchKind::Destination)); used.insert(right[0]);
                } else {
                    ambiguous_a.extend(left); ambiguous_b.extend(right.iter().copied());
                }
            }
        }
    }
    let order = inversions(&pairs.iter().map(|(&i, &(j,_))| (i,j)).collect::<Vec<_>>());
    let mut result = Vec::new();
    for (i, r) in old.rungs.iter().enumerate() {
        if let Some(&(j, kind)) = pairs.get(&i) {
            result.push(NetworkChange {
                before: Some(network(r, oa)), after: Some(network(&new.rungs[j], na)),
                change: if a[i] == b[j] { Change::Unchanged } else { Change::Modified },
                matched_by: Some(kind), reordered: order.contains(&i),
                notes_changed: r.notes != new.rungs[j].notes,
            });
        } else {
            result.push(single(r, oa, true, ambiguous_a.contains(&i)));
        }
    }
    for (j, r) in new.rungs.iter().enumerate() {
        if !used.contains(&j) { result.push(single(r, na, false, ambiguous_b.contains(&j))); }
    }
    result
}
fn single(r: &Rung, access: &AccessMap, before: bool, ambiguous: bool) -> NetworkChange {
    let n = network(r, access);
    let (before, after, change) = if before { (Some(n), None, Change::Removed) }
        else { (None, Some(n), Change::Added) };
    NetworkChange { before, after, change: if ambiguous { Change::Ambiguous } else { change },
        matched_by: None, reordered: false, notes_changed: false }
}

fn diagnostics(p: &Program, g: &Graph) -> Vec<Diagnostic> {
    let mut result = g.diagnostics().to_vec();
    if let Some(message) = crate::check::instruction_diagnostic(p) {
        result.push(Diagnostic { source: None, message: message.into() });
    }
    let coverage = crate::check::roundtrip(p);
    if !coverage.ok() {
        result.push(Diagnostic { source: None, message: format!(
            "COMPARE: source instruction coverage mismatch (expected {}, actual {})",
            coverage.expected, coverage.actual) });
    }
    result
}

pub fn compare(before: &Program, after: &Program, profile: Profile) -> Comparison {
    let og = Graph::build(before, profile);
    let ng = Graph::build(after, profile);
    let oa = accesses(&og); let na = accesses(&ng);
    let ag = groups(before.sections.iter().enumerate().map(|(i,s)| (i,section_key(s))));
    let bg = groups(after.sections.iter().enumerate().map(|(i,s)| (i,section_key(s))));
    let mut pairs = BTreeMap::new();
    let mut used = BTreeSet::new();
    let mut amb_a = BTreeSet::new(); let mut amb_b = BTreeSet::new();
    for (key, left) in ag {
        if let Some(right) = bg.get(&key) {
            if left.len() == 1 && right.len() == 1 {
                pairs.insert(left[0], right[0]); used.insert(right[0]);
            } else { amb_a.extend(left); amb_b.extend(right.iter().copied()); }
        }
    }
    let order = inversions(&pairs.iter().map(|(&i,&j)| (i,j)).collect::<Vec<_>>());
    let mut sections = Vec::new();
    for (i,s) in before.sections.iter().enumerate() {
        if let Some(&j) = pairs.get(&i) {
            let n = &after.sections[j];
            let networks = compare_networks(s,n,&oa,&na);
            let messages_changed = s.messages != n.messages;
            let end_changed = s.end_line.is_some() != n.end_line.is_some();
            let reordered = order.contains(&i);
            let changed = messages_changed || end_changed || reordered || networks.iter()
                .any(|n| n.change != Change::Unchanged || n.reordered || n.notes_changed);
            sections.push(SectionChange { before: Some(i), after: Some(j), title: s.title.clone(),
                change: if changed { Change::Modified } else { Change::Unchanged },
                messages_changed, end_changed, reordered, networks });
        } else {
            sections.push(single_section(s,i,&oa,true,amb_a.contains(&i)));
        }
    }
    for (j,s) in after.sections.iter().enumerate() {
        if !used.contains(&j) { sections.push(single_section(s,j,&na,false,amb_b.contains(&j))); }
    }
    Comparison { profile, header_changed: before.header != after.header, sections,
        before_diagnostics: diagnostics(before, &og), after_diagnostics: diagnostics(after, &ng) }
}
fn single_section(s: &Section, i: usize, access: &AccessMap, before: bool, ambiguous: bool) -> SectionChange {
    let (old,new,change) = if before { (Some(i),None,Change::Removed) } else { (None,Some(i),Change::Added) };
    SectionChange { before: old, after: new, title: s.title.clone(),
        change: if ambiguous { Change::Ambiguous } else { change },
        messages_changed: false, end_changed: false, reordered: false,
        networks: s.rungs.iter().map(|r| single(r,access,before,ambiguous)).collect() }
}
