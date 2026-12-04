//! Turns the flat instruction list of one section into ladder rungs.
//!
//! YASKAWA stores a ladder as the classic PLC stack program:
//!
//! * `STR` / `STR-NOT` begin a condition (a new contact that starts a branch);
//! * `AND` / `AND-NOT` / `OR` / `OR-NOT` extend the current condition;
//! * `AND-STR` / `OR-STR` (the `ANB` / `ORB` operations) join the previous
//!   branch with the current one, which is how parallel groups are closed;
//! * the first non-contact instruction (`OUT`, `SET`, `MOV`, `CNT`, ...)
//!   terminates the rung and is driven by the accumulated condition.
//!
//! The builder replays exactly that machine and keeps a tree instead of a
//! single boolean, which is what the ladder drawing needs.

use std::collections::HashMap;

use crate::model::{BitRef, CoilKind, CounterReset, Expr, Instr, Out, Rung};

const CONTACT_OPS: [&str; 6] = ["STR", "STR-NOT", "AND", "AND-NOT", "OR", "OR-NOT"];

// Viewer complexity bounds, not limits of controller firmware.
const MAX_STACK_DEPTH: usize = 128;
const MAX_CONDITION_INSTRS: usize = 512;

struct Condition {
    expr: Expr,
    source: Vec<Instr>,
}

struct Machine {
    acc: Option<Condition>,
    stack: Vec<Condition>,
    buf: Vec<Instr>,
    rung_line: usize,
    /// Предыдущая инструкция завершила цепь — следующая выходная инструкция
    /// без условия относится к той же цепи (каскад выходов).
    cascadable: bool,
}

impl Machine {
    fn new() -> Machine {
        Machine {
            acc: None,
            stack: Vec::new(),
            buf: Vec::new(),
            rung_line: 0,
            cascadable: false,
        }
    }

    fn exceeds_limit(&self, instr: &Instr) -> bool {
        let len = self.acc.as_ref().map_or(0, |a| a.source.len());
        match instr.op.as_str() {
            "STR" | "STR-NOT" => self.acc.is_some() && self.stack.len() >= MAX_STACK_DEPTH,
            "AND" | "AND-NOT" | "OR" | "OR-NOT" => len >= MAX_CONDITION_INSTRS,
            "AND-STR" | "OR-STR" => self.stack.last().is_some_and(|prev| {
                prev.source.len() + len + 1 > MAX_CONDITION_INSTRS
            }),
            _ => false,
        }
    }

    fn push_contact(&mut self, instr: &Instr, negated: bool) {
        self.cascadable = false;
        let leaf = Expr::bit(bit_of(instr), negated);
        match instr.op.as_str() {
            "STR" | "STR-NOT" => {
                if let Some(prev) = self.acc.take() { self.stack.push(prev); }
                self.acc = Some(Condition { expr: leaf, source: vec![instr.clone()] });
            }
            "AND" | "AND-NOT" | "OR" | "OR-NOT" => {
                let Some(mut prev) = self.acc.take() else { return; }; // validated in build
                prev.expr = if instr.op.starts_with("AND") {
                    Expr::and(prev.expr, leaf)
                } else {
                    Expr::or(prev.expr, leaf)
                };
                prev.source.push(instr.clone());
                self.acc = Some(prev);
            }
            _ => unreachable!(),
        }
    }

    fn join(&mut self, instr: &Instr) {
        self.cascadable = false;
        let (Some(mut prev), Some(cur)) = (self.stack.pop(), self.acc.take()) else { return; };
        prev.expr = if instr.op == "AND-STR" {
            Expr::and(prev.expr, cur.expr)
        } else {
            Expr::or(prev.expr, cur.expr)
        };
        prev.source.extend(cur.source);
        prev.source.push(instr.clone());
        self.acc = Some(prev);
    }
}

// Групповая передача разрешена только как полная пара.
fn valid_group_operand(instr: &Instr) -> bool {
    instr.args.len() == 1
        && crate::signals::classify(&instr.args[0]) == crate::signals::Kind::Bit
        && instr.args[0].ends_with('0')
        && crate::signals::offset_addr(&instr.args[0], 7).is_some()
}

fn bit_of(instr: &Instr) -> BitRef {
    match instr.args.first() {
        Some(a) => BitRef::new(a),
        None => BitRef::new("#"),
    }
}

/// Build the rungs of one section.
///
/// `notes` maps the first source line of a rung to comment lines found above
/// it, so the UI can show them.
pub fn build(
    instrs: &[Instr],
    section: usize,
    notes: &HashMap<usize, Vec<String>>,
) -> (Vec<Rung>, Vec<String>) {
    let mut m = Machine::new();
    let mut rungs: Vec<Rung> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();

    let mut recovering = false;
    let mut i = 0usize;
    while i < instrs.len() {
        let instr = &instrs[i];
        let op = instr.op.as_str();
        if recovering && !matches!(op, "STR" | "STR-NOT") {
            warnings.push(format!("[ERROR PAR-RECOVERY] строка {}: {} пропущена после повреждения цепи", instr.line, op));
            i += 1;
            continue;
        }
        recovering = false;
        let coil = matches!(op, "OUT" | "OUT-NOT" | "SET" | "RST");
        let contact = CONTACT_OPS.contains(&op);
        let join = matches!(op, "AND-STR" | "OR-STR");
        let expected = if coil || contact { Some(1) } else { crate::instr::info(op).map(|info| info.params.len()) };
        let malformed = expected.is_some_and(|n| n != instr.args.len())
            || instr.args.iter().any(|a| a.is_empty())
            || ((coil || contact) && instr.args.first().is_some_and(|a| crate::signals::classify(a) != crate::signals::Kind::Bit))
            || (contact && !matches!(op, "STR" | "STR-NOT") && m.acc.is_none())
            || (join && (m.stack.is_empty() || m.acc.is_none()));
        let unsupported = expected.is_none();
        // Проверяем оба члена пары до построения GRP: нельзя принять GOUT
        // с лишним/пустым операндом или считать одиночную команду обычным блоком.
        let invalid_group = match op {
            "GSTR" => !valid_group_operand(instr) || !instrs.get(i + 1)
                .is_some_and(|next| next.op == "GOUT" && valid_group_operand(next)),
            "GOUT" => true,
            _ => false,
        };
        if invalid_group {
            let end = if op == "GSTR" && instrs.get(i + 1).is_some_and(|next| next.op == "GOUT") {
                let next = &instrs[i + 1];
                warnings.push(format!("[ERROR PAR-GRP] строка {}: {} — некорректная пара с GSTR (строка {})", next.line, next.raw, instr.line));
                2
            } else { 1 };
            warnings.push(format!("[ERROR PAR-GRP] строка {}: {} — требуется корректная пара GSTR/GOUT с началом байта", instr.line, instr.raw));
            m = Machine::new();
            recovering = true;
            i += end;
            continue;
        }
        if malformed || unsupported {
            warnings.push(format!("[ERROR {}] строка {}: {} — {}", if unsupported { "PAR-UNSUPPORTED" } else { "PAR-INVALID" }, instr.line, instr.raw, if unsupported { "неподдерживаемая инструкция" } else { "некорректные операнды или состояние стека" }));
            m = Machine::new();
            recovering = true;
            i += 1;
            continue;
        }
        if m.exceeds_limit(instr) {
            warnings.push(format!("[ERROR PAR-LIMIT] строка {}: превышен лимит сложности условия ({} инструкций) или вложенности стека ({})", instr.line, MAX_CONDITION_INSTRS, MAX_STACK_DEPTH));
            m = Machine::new();
            recovering = true;
            i += 1;
            continue;
        }
        if m.buf.is_empty() {
            m.rung_line = instr.line;
        }
        m.buf.push(instr.clone());

        // GSTR + GOUT — это ОДИН блок GRP (руководство YRC1000, 12.2.14):
        // группа из 8 бит пересылается с #XXXXX0 на #XXXXX0.
        if op == "GSTR" {
            let gout = &instrs[i + 1];
            m.buf.push(gout.clone());
            let out = Out::Func {
                op: "GRP".to_string(),
                args: vec![instr.args[0].clone(), gout.args[0].clone()],
                line: instr.line,
            };
            rungs.push(finish(&mut m, out, section, instr.line, notes));
            i += 2;
            continue;
        }

        if CONTACT_OPS.contains(&op) {
            let negated = op.ends_with("-NOT");
            m.push_contact(instr, negated);
            i += 1;
            continue;
        }

        // Каскад выходов: `TMR M021,20` + `OUT #40065` — у второй выходной
        // инструкции нет своего условия, она работает от условия предыдущей.
        let is_output = matches!(op, "OUT" | "OUT-NOT" | "SET" | "RST")
            || !CONTACT_OPS.contains(&op)
                && !matches!(op, "AND-STR" | "OR-STR" | "GSTR" | "GOUT");
        if is_output
            && !matches!(op, "CNT" | "TMR")
            && m.cascadable
            && m.acc.is_none()
            && m.stack.is_empty()
            && !rungs.is_empty()
        {
            let out = if matches!(op, "OUT" | "OUT-NOT" | "SET" | "RST") {
                if instr.args.is_empty() {
                    warnings.push(format!("строка {}: {} без адреса", instr.line, op));
                    m = Machine::new();
                    recovering = true;
                    i += 1;
                    continue;
                }
                let kind = match op {
                    "SET" => CoilKind::Set,
                    "RST" => CoilKind::Reset,
                    _ => CoilKind::Out,
                };
                Out::Coil {
                    bit: bit_of(instr),
                    negated: op == "OUT-NOT",
                    kind,
                }
            } else {
                Out::Func {
                    op: instr.op.clone(),
                    args: instr.args.clone(),
                    line: instr.line,
                }
            };
            let last = rungs.last_mut().unwrap();
            let is_box = matches!(&last.extra.last(), Some(Out::Func { .. }));
            last.extra.push(out);
            last.instrs.extend(m.buf.drain(..));
            m.cascadable = is_box;
            i += 1;
            continue;
        }

        // YRC1000 Concurrent I/O §12.2.13: the preceding two completed
        // conditions are Count (stack) and Reset (accumulator). CNT consumes
        // BOTH, so the following OUT is driven by the counter result.
        if op == "CNT" {
            if m.stack.len() != 1 || m.acc.is_none() {
                warnings.push(format!("[ERROR PAR-CNT] строка {}: CNT требует два независимых условия C и R", instr.line));
                m = Machine::new();
                recovering = true;
                i += 1;
                continue;
            }
            let reset = m.acc.take().unwrap();
            m.acc = m.stack.pop();
            let out = Out::Func { op: instr.op.clone(), args: instr.args.clone(), line: instr.line };
            let mut rung = finish(&mut m, out, section, instr.line, notes);
            rung.counter_reset = Some(CounterReset { condition: reset.expr, instructions: reset.source });
            rungs.push(rung);
            i += 1;
            continue;
        }

        // No ordinary output is allowed to silently leave a pending branch
        // for the next network. An unfinished branch is a structural error.
        if op == "TMR" && m.acc.is_none() {
            warnings.push(format!("[ERROR PAR-TMR] строка {}: TMR требует входное условие", instr.line));
            m = Machine::new(); recovering = true; i += 1; continue;
        }
        if is_output && !m.stack.is_empty() {
            warnings.push(format!("[ERROR PAR-STACK] строка {}: выход при незакрытых ветвях", instr.line));
            m = Machine::new();
            recovering = true;
            i += 1;
            continue;
        }

        match op {
            "AND-STR" | "OR-STR" => {
                m.join(instr);
            }
            "OUT" | "OUT-NOT" | "SET" | "RST" => {
                let kind = match op {
                    "SET" => CoilKind::Set,
                    "RST" => CoilKind::Reset,
                    _ => CoilKind::Out,
                };
                let negated = op == "OUT-NOT";
                if instr.args.is_empty() {
                    warnings.push(format!("строка {}: {} без адреса", instr.line, op));
                    m = Machine::new();
                    recovering = true;
                    i += 1;
                    continue;
                }
                let out = Out::Coil {
                    bit: bit_of(instr),
                    negated,
                    kind,
                };
                rungs.push(finish(&mut m, out, section, instr.line, notes));
            }
            _ => {
                // Anything else (MOV, ADD, SHL, CNT, TMR, NOP, ...) is a
                // function box executed while the condition is true.
                let out = Out::Func {
                    op: instr.op.clone(),
                    args: instr.args.clone(),
                    line: instr.line,
                };
                rungs.push(finish(&mut m, out, section, instr.line, notes));
            }
        }
        i += 1;
    }

    if !m.buf.is_empty() {
        warnings.push(format!(
            "[ERROR PAR-STACK] строка {}: программа заканчивается без выходной инструкции",
            m.buf[0].line
        ));
    }
    if !m.stack.is_empty() {
        warnings.push(format!(
            "[ERROR PAR-STACK] строка {}: незакрытая параллельная ветка ({} блок(ов) STR)",
            m.stack.first().and_then(|c| c.source.first()).map_or(0, |i| i.line),
            m.stack.len()
        ));
    }

    for (i, r) in rungs.iter_mut().enumerate() {
        r.index = i + 1;
    }

    (rungs, warnings)
}

fn finish(
    m: &mut Machine,
    out: Out,
    section: usize,
    line: usize,
    notes: &HashMap<usize, Vec<String>>,
) -> Rung {
    let condition = m.acc.take().or_else(|| m.stack.pop());
    let (cond, condition_instrs) = match condition {
        Some(c) => (Some(c.expr), c.source),
        None => (None, Vec::new()),
    };
    let rung_line = if m.rung_line == 0 { line } else { m.rung_line };
    m.cascadable = matches!(out, Out::Func { .. });
    Rung {
        index: 0,
        line: rung_line,
        cond,
        condition_instrs,
        counter_reset: None,
        out,
        extra: Vec::new(),
        instrs: std::mem::take(&mut m.buf),
        notes: notes.get(&rung_line).cloned().unwrap_or_default(),
        section,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rungs_of(text: &str) -> Vec<Rung> {
        let program = crate::parser::parse(text);
        program.sections.iter().flat_map(|s| s.rungs.clone()).collect()
    }

    #[test]
    fn gstr_and_gout_become_one_grp_block() {
        let text = "/CIOPRG YAS\n//NAME T\n//KEY 0\nPART 1\nGSTR #20060\nGOUT #00040\nEND\n";
        let rungs = rungs_of(text);
        assert_eq!(rungs.len(), 1, "GSTR+GOUT — один блок, а не две строки");
        match &rungs[0].out {
            Out::Func { op, args, .. } => {
                assert_eq!(op, "GRP");
                assert_eq!(args, &vec!["#20060".to_string(), "#00040".to_string()]);
            }
            other => panic!("ожидался GRP, получено {:?}", other),
        }
        assert_eq!(rungs[0].instrs.len(), 2, "обе мнемоники сохраняются");
    }
}
