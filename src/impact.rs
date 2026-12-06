//! Bounded comparative forward impact. Results are structural possibilities,
//! never a simulation, a proof of equivalence, or a safety assessment.
use crate::{
    compare::{Change, Comparison, Location, Network},
    trace::{Boundary, Certainty, Diagnostic, Graph, Limits, NodeKind, Relation, Source},
};
use std::{collections::{BTreeMap, BTreeSet}, fmt::Write};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Scope {
    #[default] All,
    /// Indices into Comparison.sections and that section's networks.
    Network { section: usize, network: usize },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origin {
    pub location: Location,
    pub change: Change,
    pub reordered: bool,
    pub implicit: bool,
    pub potential: bool,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WitnessStep {
    pub source: Source,
    pub relation: Relation,
    pub potential: bool,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reach {
    /// Signal hops from one of the union roots; zero is the root itself.
    pub depth: usize,
    pub signals: Vec<String>,
    /// A single minimum-hop witness, not all possible paths.
    pub steps: Vec<WitnessStep>,
}
impl Reach {
    pub fn potential(&self) -> bool { self.steps.iter().any(|s| s.potential) }
    pub fn last_source(&self) -> Option<Source> { self.steps.last().map(|s| s.source) }
}
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SideImpact {
    /// Changed-network writes on this side, including implicit effects.
    pub writes: BTreeMap<String, Vec<Origin>>,
    /// Read context only; not propagation seeds.
    pub reads: BTreeMap<String, Vec<Location>>,
    /// Union roots absent from this graph; not a claim about physical I/O.
    pub absent_roots: BTreeSet<String>,
    /// Present roots excluded by the shared node budget.
    pub excluded_roots: BTreeSet<String>,
    pub reached: BTreeMap<String, Reach>,
    pub boundaries: BTreeSet<String>,
    pub diagnostics: Vec<Diagnostic>,
    pub visited_nodes: usize,
    pub cycles: usize,
    pub incomplete: bool,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Impact {
    pub scope: Scope,
    pub limits: Limits,
    pub roots: BTreeSet<String>,
    pub before: SideImpact,
    pub after: SideImpact,
    pub warnings: Vec<String>,
}
impl Impact {
    pub fn incomplete(&self) -> bool { self.before.incomplete || self.after.incomplete || !self.warnings.is_empty() }
    /// Union of observed signals and roots; absent and truncated cases remain distinct.
    pub fn addresses(&self) -> BTreeSet<String> {
        self.roots.iter().chain(self.before.reached.keys()).chain(self.after.reached.keys()).cloned().collect()
    }
}

fn collect(side: &mut SideImpact, net: &Network, change: Change, reordered: bool) {
    for addr in &net.access.reads {
        side.reads.entry(addr.clone()).or_default().push(net.location);
    }
    for (implicit, set) in [(false,&net.access.writes),(true,&net.access.implicit_writes)] {
        for addr in set {
            side.writes.entry(addr.clone()).or_default().push(Origin {
                location:net.location,change,reordered,implicit,potential:net.access.potential,
            });
        }
    }
}
fn signal(g: &Graph, node: usize) -> Option<&str> {
    match &g.node(node)?.kind { NodeKind::Signal {address,..}=>Some(address),_=>None }
}
fn traverse(g: &Graph, roots: &BTreeSet<String>, limits: Limits, side: &mut SideImpact) {
    let mut ids=Vec::new();
    for root in roots {
        if let Some(id)=g.signal(root) {ids.push(id);}
        else {side.absent_roots.insert(root.clone());}
    }
    let (r,prev)=g.forward_many(ids,limits);
    side.visited_nodes=r.nodes.len();
    side.cycles=r.cycles.len();
    side.incomplete=r.incomplete() || !side.diagnostics.is_empty();
    for addr in roots {
        if let Some(id)=g.signal(addr) {
            if !r.nodes.contains(&id) {side.excluded_roots.insert(addr.clone());}
        }
    }
    for (&id,&depth) in &r.forward_depth {
        let Some(addr)=signal(g,id) else{continue};
        let mut current=id;
        let mut steps=Vec::new();
        let mut signals=vec![addr.to_owned()];
        while let Some(&eid)=prev.get(&current) {
            let e=&g.edges()[eid];
            steps.push(WitnessStep{source:e.source,relation:e.relation,potential:e.certainty==Certainty::Potential});
            current=e.from;
            if let Some(addr)=signal(g,current){signals.push(addr.to_owned());}
        }
        steps.reverse();signals.reverse();
        side.reached.insert(addr.to_owned(),Reach{depth,signals,steps});
    }
    for b in &r.boundaries {
        let label=match b {
            Boundary::NoLocalReader(id)=>format!("No local reader: {}",signal(g,*id).unwrap_or("?")),
            Boundary::NoLocalWriter(id)=>format!("No local writer: {}",signal(g,*id).unwrap_or("?")),
            Boundary::Unresolved(id)=>format!("Unresolved: {:?}",g.node(*id).and_then(|n|n.source)),
            _=>format!("{b:?}"),
        };
        side.boundaries.insert(label);
    }
    // An address from a changed write must exist on its own graph. An absent
    // counterpart root is expected for added/deleted addresses.
    if side.writes.keys().any(|a|side.absent_roots.contains(a)) {
        side.incomplete=true;side.boundaries.insert("Changed write missing from own graph".into());
    }
}

/// Graphs must be built from the same two snapshots as the comparison.
/// Never connect graph-local node IDs across revisions.
pub fn analyze(c: &Comparison, before: &Graph, after: &Graph, scope: Scope, limits: Limits)
    -> Result<Impact, &'static str> {
    if before.profile()!=c.profile || after.profile()!=c.profile {return Err("Graph profile mismatch");}
    if let Scope::Network{section,network}=scope {
        if c.sections.get(section).and_then(|s|s.networks.get(network)).is_none(){return Err("Invalid comparison network");}
    }
    let mut result=Impact{scope,limits,roots:BTreeSet::new(),before:Default::default(),after:Default::default(),warnings:vec![]};
    result.before.diagnostics=c.before_diagnostics.clone();
    result.after.diagnostics=c.after_diagnostics.clone();
    if c.incomplete(){result.warnings.push("Comparison incomplete: diagnostics or ambiguous matches; inspect both listings".into());}
    if c.header_changed{result.warnings.push("Header/allocation changes are outside the dependency model".into());}
    for (si,s) in c.sections.iter().enumerate() {
        if (s.messages_changed || s.end_changed || (s.networks.is_empty() && s.change!=Change::Unchanged))
            && matches!(scope,Scope::All) {
            result.warnings.push(format!("Section {} metadata/content difference not modeled by impact",s.title));
        }
        for (ni,n) in s.networks.iter().enumerate() {
            if scope!=Scope::All && scope!=(Scope::Network{section:si,network:ni}) {continue;}
            let reordered=n.reordered||s.reordered;
            if n.change==Change::Unchanged && !reordered {continue;} // notes-only excluded
            for (net,side,label) in [(n.before.as_ref(),&mut result.before,"BEFORE"),(n.after.as_ref(),&mut result.after,"AFTER")] {
                if let Some(net)=net {
                    collect(side,net,n.change,reordered);
                    if net.access.writes.is_empty()&&net.access.implicit_writes.is_empty() {
                        result.warnings.push(format!("{label}: Changed network without modeled writes: section={} network={} line={}",
                            net.location.section+1,net.location.network,net.location.line));
                    }
                }
            }
        }
    }
    // Comparison rows are in baseline order; candidate origins may otherwise
    // be out of source order after a reorder or insertion.
    for side in [&mut result.before,&mut result.after] {
        for origins in side.writes.values_mut(){origins.sort_by_key(|o|o.location);}
        for locations in side.reads.values_mut(){locations.sort_unstable();}
    }
    result.roots=result.before.writes.keys().chain(result.after.writes.keys()).cloned().collect();
    traverse(before,&result.roots,limits,&mut result.before);
    traverse(after,&result.roots,limits,&mut result.after);
    Ok(result)
}

/// Human-readable report; includes all observed addresses regardless of UI filters.
pub fn report(impact: &Impact, before_label: &str, after_label: &str) -> String {
    let mut text=String::new();
    let _=writeln!(text,"COMPARE IMPACT | static structural influence, not runtime or safety proof\nBaseline snapshot: {before_label}\nCandidate snapshot: {after_label}");
    let _=writeln!(text,"Scope (comparison row indices zero-based): {:?} | depth={} | nodes per side={} | roots={} | observed addresses={}",
        impact.scope,impact.limits.depth,impact.limits.nodes,impact.roots.len(),impact.addresses().len());
    let _=writeln!(text,"Status: {}",if impact.incomplete(){"REVIEW REQUIRED"}else{"Within model and bounds"});
    for warning in &impact.warnings {let _=writeln!(text,"WARNING: {warning}");}
    for (label,side) in [("BEFORE",&impact.before),("AFTER",&impact.after)] {
        let _=writeln!(text,"\n{label}: visited={} structural cycles={} incomplete={}",side.visited_nodes,side.cycles,side.incomplete);
        for d in &side.diagnostics {let _=writeln!(text,"Diagnostic {:?}: {}",d.source,d.message);}
        for b in &side.boundaries {let _=writeln!(text,"Boundary: {b}");}
        for a in &side.absent_roots {let _=writeln!(text,"Absent root: {a}");}
        for a in &side.excluded_roots {let _=writeln!(text,"Excluded root (node limit): {a}");}
        for (a,origins) in &side.writes {
            for o in origins {let _=writeln!(text,"Changed write {a}: section={} network={} L{} {:?} reordered={} implicit={} potential={}",
                o.location.section+1,o.location.network,o.location.line,o.change,o.reordered,o.implicit,o.potential);}
        }
        for (a,locations) in &side.reads {
            for loc in locations {let _=writeln!(text,"Read context {a}: section={} network={} L{}",loc.section+1,loc.network,loc.line);}
        }
        for (a,r) in &side.reached {
            let _=writeln!(text,"Reached {a}: depth={} witness={} potential={}",r.depth,r.signals.join(" -> "),r.potential());
            for s in &r.steps {let _=writeln!(text,"  section={} network={} L{} operand={:?} lane={:?} {:?} potential={}",
                s.source.section+1,s.source.network,s.source.line,s.source.operand,s.source.lane,s.relation,s.potential);}
        }
    }
    let _=writeln!(text,"\nSignal comparison (observed only; no inference from absence at a limit):");
    for addr in impact.addresses() {
        let b=impact.before.reached.get(&addr).map(|r|r.depth);
        let a=impact.after.reached.get(&addr).map(|r|r.depth);
        let _=writeln!(text,"{addr}: BEFORE={b:?} AFTER={a:?}");
    }
    text
}
