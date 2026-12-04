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
