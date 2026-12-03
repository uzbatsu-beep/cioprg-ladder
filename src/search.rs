//! Поиск по программе: адреса, инструкции, текст.

use crate::instr;
use crate::model::Program;
use crate::signals::{classify, Index, Kind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitKind {
    /// Адрес найден как операнд (роль — чтение).
    Read,
    /// Адрес найден как приёмник (роль — запись).
    Write,
    ReadWrite,
    /// Совпадение по мнемонике инструкции.
    Instruction,
    /// Совпадение по тексту строки.
    Text,
}

impl HitKind {
    pub fn ru(self) -> &'static str {
        match self {
            HitKind::Read => "чтение",
            HitKind::Write => "запись",
            HitKind::ReadWrite => "чтение/запись",
            HitKind::Instruction => "инструкция",
            HitKind::Text => "текст",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Hit {
    /// Глобальный номер цепи, с 1.
    pub rung: usize,
    /// Индекс секции.
    pub section: usize,
    /// Номер цепи в секции.
    pub rung_index: usize,
    pub line: usize,
    pub kind: HitKind,
    /// Что именно совпало: адрес, мнемоника или фрагмент.
    pub what: String,
}

/// Разобрать запрос: адрес, мнемоника или произвольный текст.
pub fn classify_query(q: &str) -> Kind {
    let t = q.trim();
    if t.is_empty() {
        return Kind::Constant;
    }
    let kind = classify(t);
    if kind != Kind::Constant {
        return kind;
    }
    let upper = t.to_ascii_uppercase();
    if instr::known(&upper) {
        return Kind::Constant;
    }
    Kind::Constant
}

/// Explicit query modes; Auto retains backward-compatible address/op/text detection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode { Auto, Address, Read, Write, Op, Text }

pub fn query_parts(query: &str) -> (Mode, &str) {
    let q = query.trim();
    if let Some((prefix, value)) = q.split_once(':') {
        let mode = match prefix.to_ascii_lowercase().as_str() {
            "addr" => Mode::Address, "read" => Mode::Read, "write" => Mode::Write,
            "op" => Mode::Op, "text" => Mode::Text,
            _ => return (Mode::Auto, q),
        };
        (mode, value.trim())
    } else { (Mode::Auto, q) }
}
/// A canonical exact address or None. Bare digits only become addresses
/// in Auto when the caller finds an existing bit in the index.
pub fn address_key(q: &str) -> Option<String> {
    let upper = q.trim().to_ascii_uppercase();
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) && s.parse::<u64>().is_ok();
    if classify(&upper) != Kind::Constant
        || upper.strip_prefix('W').is_some_and(digits)
        || (digits(&upper) && upper.ends_with(|c: char| ('0'..='7').contains(&c))) {
        Some(crate::signals::normalize(&upper))
    } else { None }
}

/// Exact indexed occurrences, not guesses from text.
pub fn run(program: &Program, index: &Index, query: &str) -> Vec<Hit> {
    let (mut mode, q) = query_parts(query);
    if q.is_empty() { return Vec::new(); }
    let key = address_key(q);
    let upper = q.to_ascii_uppercase();
    if mode == Mode::Auto {
        mode = if classify(q) != Kind::Constant || upper.starts_with('#') || upper.starts_with("W#")
            || upper.strip_prefix('W').is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
            || key.as_ref().is_some_and(|k| index.get(k).is_some_and(|s| s.kind == Kind::Bit)) {
            Mode::Address
        } else if instr::known(&upper) { Mode::Op } else { Mode::Text };
    }
    let mut hits = Vec::new();
    if matches!(mode, Mode::Address | Mode::Read | Mode::Write) {
        if let Some(signal) = key.as_ref().and_then(|k| index.get(k)) {
            for u in &signal.uses {
                use crate::instr::Role;
                if mode == Mode::Read && !matches!(u.role, Role::Read | Role::ReadWrite) { continue; }
                if mode == Mode::Write && !matches!(u.role, Role::Write | Role::ReadWrite) { continue; }
                hits.push(Hit { rung:u.rung, section:u.section, rung_index:u.rung_index, line:u.line,
                    kind:match u.role { Role::Read=>HitKind::Read, Role::Write=>HitKind::Write, Role::ReadWrite=>HitKind::ReadWrite },
                    what:format!("{} · {}",q,u.op) });
            }
        }
    } else {
        let lower = q.to_lowercase();
        let mut global = 0;
        for (section, sec) in program.sections.iter().enumerate() {
            for rung in &sec.rungs {
                global += 1;
                for i in &rung.instrs {
                    let matched = if mode == Mode::Op {
                        i.op.eq_ignore_ascii_case(&upper) || (upper == "GRP" && i.op == "GSTR")
                    } else { i.raw.to_lowercase().contains(&lower) };
                    if matched {
                        hits.push(Hit { rung:global, section, rung_index:rung.index,line:i.line,
                            kind:if mode==Mode::Op {HitKind::Instruction} else {HitKind::Text},
                            what:i.raw.clone() });
                    }
                }
            }
        }
    }
    hits.sort_by(|a,b| (a.rung,a.line).cmp(&(b.rung,b.line)));
    hits
}

/// CLI compatibility: multiple separately supplied terms are ANDed by rung.
/// All exact occurrences of each term in the intersection are retained.
pub fn run_all(program: &Program, index: &Index, queries: &[String]) -> Vec<Hit> {
    use std::collections::BTreeSet;
    let groups: Vec<_> = queries.iter().map(|q|run(program,index,q)).collect();
    let Some(first)=groups.first() else { return Vec::new(); };
    let mut common:BTreeSet<_>=first.iter().map(|h|h.rung).collect();
    for group in groups.iter().skip(1) {
        let rungs:BTreeSet<_>=group.iter().map(|h|h.rung).collect();
        common.retain(|r|rungs.contains(r));
    }
    let mut hits:Vec<_>=groups.into_iter().flatten().filter(|h|common.contains(&h.rung)).collect();
    hits.sort_by_key(|h|(h.rung,h.line));
    hits
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser;

    const DEMO: &str = include_str!("../samples/demo.lst");

    fn setup() -> (Program, Index) {
        let p = parser::parse(DEMO);
        let i = Index::build(&p);
        (p, i)
    }

    #[test]
    fn finds_address_in_several_rungs() {
        let (p, i) = setup();
        let hits = run(&p, &i, "#10010");
        assert!(hits.len() >= 3, "ожидалось несколько использований, получено {}", hits.len());
        assert!(hits.iter().all(|h| h.kind == HitKind::Read));
    }

    #[test]
    fn finds_output_write() {
        let (p, i) = setup();
        let hits = run(&p, &i, "#20010");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].kind, HitKind::Write);
    }

    #[test]
    fn finds_instruction_by_mnemonic() {
        let (p, i) = setup();
        let hits = run(&p, &i, "MOV");
        assert_eq!(hits.len(), 4);
        assert!(hits.iter().all(|h| h.kind == HitKind::Instruction));
    }

    #[test]
    fn search_is_case_insensitive() {
        let (p, i) = setup();
        assert_eq!(run(&p, &i, "mov").len(), 4);
        assert_eq!(run(&p, &i, "M010").len(), run(&p, &i, "m010").len());
    }
}
