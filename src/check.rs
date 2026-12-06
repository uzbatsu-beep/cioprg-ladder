//! Статистика и проверка покрытия нормализованного списка инструкций, не побайтовый round-trip.

use std::collections::{BTreeMap, BTreeSet};

use crate::model::{Out, Program};

#[derive(Debug, Default)]
pub struct Stats {
    /// Уникальных адресов по типам (из общего индекса сигналов).
    pub bits: usize,
    pub words: usize,
    pub registers: usize,
    pub rungs: usize,
    pub instrs: usize,
    pub contacts: usize,
    pub negated_contacts: usize,
    pub coils: usize,
    pub funcs: usize,
    pub signals: usize,
    pub opcodes: BTreeMap<String, usize>,
}

pub fn stats(p: &Program) -> Stats {
    let mut s = Stats::default();
    // Единый источник истины — индекс сигналов (ширина, диапазоны BMOV/GRP, слова).
    let index = crate::signals::Index::build(p);
    for sig in index.iter() {
        match sig.kind {
            crate::signals::Kind::Bit => s.bits += 1,
            crate::signals::Kind::Word => s.words += 1,
            crate::signals::Kind::Register => s.registers += 1,
            crate::signals::Kind::Constant => {}
        }
    }
    s.signals = index.len();
    let mut sigs: BTreeSet<String> = BTreeSet::new();

    for rung in p.rungs() {
        s.rungs += 1;
        s.instrs += rung.instrs.len();
        for (c, _) in rung.conditions() {
            let mut list = Vec::new();
            c.contacts(&mut list);
            s.contacts += list.len();
            s.negated_contacts += list.iter().filter(|(_, neg)| *neg).count();
            for (bit, _) in list {
                sigs.insert(bit.addr.clone());
            }
        }
        for out in rung.outputs() {
            match out {
                Out::Coil { bit, .. } => {
                    s.coils += 1;
                    sigs.insert(bit.addr.clone());
                }
                Out::Func { args, .. } => {
                    s.funcs += 1;
                    for a in args {
                        if a.starts_with('#') {
                            sigs.insert(a.trim_start_matches('#').to_string());
                        }
                    }
                }
            }
        }
        for i in &rung.instrs {
            *s.opcodes.entry(i.op.clone()).or_insert(0) += 1;
        }
    }
    let _ = sigs;
    s
}

#[derive(Debug)]
pub struct RoundTrip {
    pub expected: usize,
    pub actual: usize,
    pub mismatches: Vec<(usize, String, String)>,
}

impl RoundTrip {
    pub fn ok(&self) -> bool {
        self.mismatches.is_empty() && self.expected == self.actual
    }
}

/// A zero-instruction listing cannot establish a complete Ladder analysis,
/// even when its instruction coverage is formally 0/0.
pub fn instruction_diagnostic(p: &Program) -> Option<&'static str> {
    (p.instr_count() == 0).then_some("No Ladder instructions (empty listing)")
}

/// Re-emit every instruction from the rung model and compare it with the file.
///
/// Проверяет порядок и наличие мнемоник, но не эквивалентность исполнения или полное содержимое файла.
pub fn roundtrip(p: &Program) -> RoundTrip {
    let actual: Vec<String> = p
        .rungs()
        .flat_map(|r| r.instrs.iter().map(|i| i.raw.clone()))
        .collect();
    let expected: Vec<String> = p.source_lines.iter().map(|(_, t)| t.clone()).collect();

    let mut mismatches = Vec::new();
    for i in 0..expected.len().max(actual.len()) {
        let e = expected.get(i).cloned().unwrap_or_default();
        let a = actual.get(i).cloned().unwrap_or_default();
        if e != a {
            mismatches.push((i + 1, e, a));
            if mismatches.len() >= 10 {
                break;
            }
        }
    }

    RoundTrip {
        expected: expected.len(),
        actual: actual.len(),
        mismatches,
    }
}

/// Independent structural oracle for the documented stateful idioms, not a PLC emulator.
/// Read original source order, not the builder's instruction partitions.
#[derive(Debug, Default)]
pub struct StatefulBoundaryReport {
    pub checked: usize,
    pub findings: Vec<String>,
}

pub fn stateful_boundaries(p: &Program) -> StatefulBoundaryReport {
    use crate::model::Instr;
    use std::collections::BTreeMap;
    let mut report = StatefulBoundaryReport::default();
    let mut owner = BTreeMap::new();
    for (n,r) in p.rungs().enumerate() {
        for instr in &r.instrs { owner.insert(instr.line,(n,r)); }
    }
    let mut depth:usize=0;
    let mut input_lines=Vec::new();
    let source:Vec<_>=p.source_lines.iter().map(|(line,raw)|Instr::parse(*line,raw)).collect();
    let part_starts:Vec<_>=p.sections.iter().filter(|s|s.kind==crate::model::SectionKind::Part).map(|s|s.line).collect();
    let mut section=0;
    for (i, ins) in source.iter().enumerate() {
        while section<part_starts.len() && part_starts[section]<ins.line {
            depth=0; input_lines.clear(); section+=1;
        }
        match ins.op.as_str() {
            "STR"|"STR-NOT"=>{depth+=1;input_lines.push(ins.line);}
            "AND"|"AND-NOT"|"OR"|"OR-NOT"=>input_lines.push(ins.line),
            "AND-STR"|"OR-STR"=>{depth=depth.saturating_sub(1);input_lines.push(ins.line);}
            "CNT"|"TMR"=>{
                report.checked+=1;
                let count=if ins.op=="CNT"{2}else{1};
                let valid=owner.get(&ins.line).is_some_and(|(n,r)|{
                    let source_inputs:Vec<_>=r.all_condition_instrs().map(|s|s.line).collect();
                    depth==count && r.conditions().count()==count &&
                    source_inputs==input_lines && r.stateful_result().is_some() &&
                    source.get(i+1).filter(|next|matches!(next.op.as_str(),"OUT"|"OUT-NOT"|"SET"|"RST"))
                        .is_none_or(|next|owner.get(&next.line).is_some_and(|(m,_)|m==n))
                });
                if !valid { report.findings.push(format!("stateful boundary: {} at line {}",ins.op,ins.line)); }
                depth=0;input_lines.clear();
            }
            _=>{depth=0;input_lines.clear();}
        }
    }
    report
}
