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

/// Найти все совпадения. Порядок — по номеру цепи.
pub fn run(program: &Program, index: &Index, query: &str) -> Vec<Hit> {
    let q = query.trim();
    if q.is_empty() {
        return Vec::new();
    }
    let mut hits: Vec<Hit> = Vec::new();
    let kind = classify(q);
    let upper = q.to_ascii_uppercase();
    let word_alias = upper.strip_prefix('W').is_some_and(|digits| {
        !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
            && classify(&format!("W#{digits}")) == Kind::Word
    });
    let bit_alias = q.bytes().all(|b| b.is_ascii_digit())
        && index.get(q).is_some_and(|s| s.kind == Kind::Bit);

    if kind != Kind::Constant || word_alias || bit_alias {
        // Алиасы индекса не должны превращаться в поиск подстроки.
        let addr = normalize(q);
        if let Some(signal) = index.get(&addr) {
            for u in &signal.uses {
                hits.push(Hit {
                    rung: u.rung,
                    section: u.section,
                    rung_index: u.rung_index,
                    line: u.line,
                    kind: match u.role {
                        crate::instr::Role::Write => HitKind::Write,
                        crate::instr::Role::ReadWrite => HitKind::ReadWrite,
                        crate::instr::Role::Read => HitKind::Read,
                    },
                    what: format!("{} · {}", q, u.op),
                });
            }
        }
        return finish(hits);
    }

    let by_op = instr::known(&upper);
    let lower = q.to_lowercase();
    let mut global = 0usize;
    for (section, sec) in program.sections.iter().enumerate() {
        for rung in &sec.rungs {
            global += 1;
            let text = rung.text().to_lowercase();
            if by_op {
                if let Some(line) = rung.instrs.iter().find(|i| i.op.eq_ignore_ascii_case(&upper) || (upper == "GRP" && i.op == "GSTR")).map(|i| i.line) {
                    hits.push(Hit {
                        rung: global,
                        section,
                        rung_index: rung.index,
                        line,
                        kind: HitKind::Instruction,
                        what: upper.clone(),
                    });
                }
            } else if text.contains(&lower) {
                hits.push(Hit {
                    rung: global,
                    section,
                    rung_index: rung.index,
                    line: rung.instrs.iter().find(|i| i.raw.to_lowercase().contains(&lower)).map_or(rung.line, |i| i.line),
                    kind: HitKind::Text,
                    what: q.to_string(),
                });
            }
        }
    }
    finish(hits)
}

fn finish(mut hits: Vec<Hit>) -> Vec<Hit> {
    hits.sort_by_key(|h| (h.rung, h.line, h.what.clone()));
    // Совпадения по адресу не склеиваем: один адрес может встречаться в сети
    // несколько раз (например, в контакте и в катушке). Текстовые и
    // инструкционные совпадения группируем по сети.
    hits.dedup_by(|a, b| {
        a.rung == b.rung
            && a.kind == b.kind
            && !matches!(a.kind, HitKind::Read | HitKind::Write | HitKind::ReadWrite)
    });
    hits
}

fn normalize(q: &str) -> String {
    crate::signals::normalize(q)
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
