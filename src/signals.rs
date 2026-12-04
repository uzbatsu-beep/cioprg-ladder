//! Индекс использования сигналов: кто читает, кто пишет, где именно.
//!
//! Роли операндов берутся из [`crate::instr`] (по руководству Yaskawa), а не
//! угадываются: для `MOV S, D` первый операнд — источник, второй — приёмник,
//! для катушки `OUT` — запись, для контактов условия — чтение.

use std::collections::BTreeMap;

use crate::instr::{self, Role};
use crate::model::{BitRef, Out, Program, Rung};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// Битовый сигнал `#nnnnn`.
    Bit,
    /// Регистр `Mnnn` / `Tnnn`.
    Register,
    /// Слово `W#nnnnn`.
    Word,
    /// Число (константа), не сигнал.
    Constant,
}

impl Kind {
    pub fn ru(self) -> &'static str {
        match self {
            Kind::Bit => "бит",
            Kind::Register => "регистр",
            Kind::Word => "слово",
            Kind::Constant => "константа",
        }
    }
}

/// Ширина операнда: сколько сигналов он покрывает.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Width {
    Bit,
    /// Байт — 8 бит (`#XXXX0`).
    Byte,
    /// Слово — 16 бит (`W#XXXX0`).
    Word,
    /// Регистр — 2 байта (16 бит).
    Register,
    Constant,
}

impl Width {
    pub fn ru(self) -> &'static str {
        match self {
            Width::Bit => "бит",
            Width::Byte => "байт",
            Width::Word => "слово",
            Width::Register => "регистр",
            Width::Constant => "константа",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Where {
    /// Контакт в условии цепи.
    Contact { negated: bool },
    /// Катушка/выходная инструкция.
    Output,
    /// Операнд функционального блока.
    Operand { index: usize },
}

#[derive(Debug, Clone)]
pub struct Use {
    /// Глобальный номер цепи (по всему файлу, с 1).
    pub rung: usize,
    /// Номер секции (индекс).
    pub section: usize,
    /// Номер цепи внутри секции.
    pub rung_index: usize,
    /// Строка исходного файла.
    pub line: usize,
    pub op: String,
    pub role: Role,
    pub place: Where,
    /// Ширина операнда, к которому относится использование.
    pub width: Width,
    /// true — адрес входит в диапазон операнда (байт/слово/BMOV), а не указан явно.
    pub covered: bool,
}

#[derive(Debug, Clone)]
pub struct Signal {
    pub addr: String,
    pub kind: Kind,
    pub uses: Vec<Use>,
}

impl Signal {
    pub fn reads(&self) -> usize {
        self.uses.iter().filter(|u| u.role == Role::Read || u.role == Role::ReadWrite).count()
    }

    pub fn writes(&self) -> usize {
        self.uses.iter().filter(|u| u.role == Role::Write || u.role == Role::ReadWrite).count()
    }

    /// Номера цепей, где сигнал используется (без повторов, по порядку).
    pub fn rungs(&self) -> Vec<usize> {
        let mut v: Vec<usize> = self.uses.iter().map(|u| u.rung).collect();
        v.dedup();
        v
    }
}

#[derive(Debug, Default)]
pub struct Index {
    signals: BTreeMap<String, Signal>,
    /// Замечания анализа: неизвестные инструкции, нечисловые счётчики и т.п.
    pub warnings: Vec<String>,
}

impl Index {
    pub fn build(program: &Program) -> Index {
        let mut index = Index::default();
        index.warnings.extend(program.warnings.iter().filter(|w| w.contains("PAR-UNSUPPORTED")).cloned());
        let mut global = 0usize;
        for (section, sec) in program.sections.iter().enumerate() {
            for rung in &sec.rungs {
                global += 1;
                index.add_rung(program, section, global, rung);
            }
        }
        index
    }

    fn add_rung(&mut self, _program: &Program, section: usize, global: usize, rung: &Rung) {
        // Source opcodes and positions follow the actual condition.
        for source in rung.all_condition_instrs() {
            if !matches!(source.op.as_str(), "STR" | "STR-NOT" | "AND" | "AND-NOT" | "OR" | "OR-NOT") {
                continue;
            }
            let Some(raw) = source.args.first() else { continue; };
            self.push(&BitRef::new(raw), Use {
                rung: global,
                section,
                rung_index: rung.index,
                line: source.line,
                op: source.op.clone(),
                role: Role::Read,
                place: Where::Contact { negated: source.op.ends_with("-NOT") },
                width: Width::Bit,
                covered: false,
            });
        }
        let mut coils = rung.instrs.iter().filter(|i| matches!(i.op.as_str(), "OUT" | "OUT-NOT" | "SET" | "RST"));
        for out in rung.outputs() {
            match out {
                Out::Coil { bit, .. } => {
                    let Some(source) = coils.next() else {
                        self.warnings.push(format!("[ERROR SIG-SOURCE] строка {}: не найдена мнемоника катушки {}", rung.line, bit.raw));
                        continue;
                    };
                    if source.op != out.op() || source.args.first() != Some(&bit.raw) {
                        self.warnings.push(format!("[ERROR SIG-SOURCE] строка {}: несоответствие катушки исходной инструкции", source.line));
                        continue;
                    }
                    self.push(
                        bit,
                        Use {
                            rung: global,
                            section,
                            rung_index: rung.index,
                            line: source.line,
                            op: source.op.clone(),
                            role: Role::Write,
                            place: Where::Output,
                            width: Width::Bit,
                            covered: false,
                        },
                    );
                }
                Out::Func { op, args, line } => {
                    if op == "GRP" {
                        let pair = rung.instrs.windows(2).find(|p| p[0].line == *line && p[0].op == "GSTR" && p[1].op == "GOUT");
                        if let Some(pair) = pair {
                            for (param, source) in pair.iter().enumerate() {
                                if let Some(arg) = source.args.first() {
                                    for k in 0..8u64 {
                                        if let Some(addr) = offset_addr(arg, k) {
                                            self.push(&BitRef::new(&addr), Use {
                                                rung: global, section, rung_index: rung.index,
                                                line: source.line, op: source.op.clone(),
                                                role: if param == 0 { Role::Read } else { Role::Write },
                                                place: Where::Operand { index: param },
                                                width: Width::Bit, covered: k > 0,
                                            });
                                        }
                                    }
                                }
                            }
                            continue;
                        }
                        // Explicit GRP mnemonic, if present in a listing, retains its own line.
                    }
                    self.add_function(section, global, rung, op, args, *line);
                }
            }
        }
    }

    fn add_function(
        &mut self,
        section: usize,
        global: usize,
        rung: &Rung,
        op: &str,
        args: &[String],
        line: usize,
    ) {
        if instr::info(op).is_none() {
            self.warnings.push(format!("[ERROR SIG-UNKNOWN] строка {}: инструкция {} отсутствует в базе — роли неизвестны", line, op));
            return;
        }
        for arg in args {
            if looks_like_address(arg) && classify(arg) == Kind::Constant {
                self.warnings.push(format!("[ERROR SIG-ADDRESS] строка {}: некорректный адрес {}", line, arg));
                return;
            }
        }

        // BMOV S, n, D — передача n БАЙТ, а не n адресов.
        if op == "BMOV" && args.len() == 3 {
            let n = match args[1].trim().parse::<u64>() {
                Ok(n) if (1..=999).contains(&n) => n,
                _ => {
                    self.warnings.push(format!(
                        "строка {}: BMOV с некорректным количеством байтов «{}» (нужно 1-999)",
                        line, args[1]
                    ));
                    return;
                }
            };
            // Транзакция на уровне индекса: либо оба диапазона достоверны,
            // либо ни один не выдаётся за подтверждённый.
            let mut staged = Index::default();
            for (param, arg) in [(0usize, &args[0]), (2usize, &args[2])] {
                let role = instr::role_of(op, param);
                if let Err(e) = staged.expand_bmov(section, global, rung, op, arg, n, param, role, line) {
                    self.warnings.push(format!("[ERROR SIG-BMOV] строка {}: {}", line, e));
                    return;
                }
            }
            self.warnings.extend(staged.warnings);
            for (_, signal) in staged.signals {
                for usage in signal.uses {
                    self.push(&BitRef::new(match signal.kind {
                        Kind::Bit => format!("#{}", signal.addr),
                        _ => signal.addr.clone(),
                    }.as_str()), usage);
                }
            }
            return;
        }

        for (i, arg) in args.iter().enumerate() {
            let kind = classify(arg);
            if kind == Kind::Constant && as_signal(arg).is_none() {
                continue;
            }
            let role = instr::role_of(op, i);
            let base = BitRef::new(arg);
            let push = |this: &mut Index, addr: &str, width: Width, covered: bool| {
                this.push(
                    &BitRef::new(addr),
                    Use {
                        rung: global,
                        section,
                        rung_index: rung.index,
                        line,
                        op: op.to_string(),
                        role,
                        place: Where::Operand { index: i },
                        width,
                        covered,
                    },
                );
            };

            match (op, i) {
                // GRP: группа из 8 бит — источник и приёмник
                ("GRP", 0) | ("GRP", 1) => {
                    if !base.raw.starts_with('#') || !base.raw.ends_with('0') || offset_addr(&base.raw, 7).is_none() {
                        self.warnings.push(format!("[ERROR SIG-GRP] строка {}: неверный начальный адрес {}", line, base.raw));
                        continue;
                    }
                    for k in 0..8u64 {
                        if let Some(a) = offset_addr(&base.raw, k) {
                            push(self, &a, Width::Bit, k > 0);
                        }
                    }
                }
                // MUL: произведение занимает два регистра D и D+1
                ("MUL", 2) => {
                    if kind != Kind::Register || !base.raw.to_ascii_uppercase().starts_with('M') {
                        self.warnings.push(format!("[ERROR SIG-MUL] строка {}: неподтверждённый регистр результата {}", line, base.raw));
                        continue;
                    }
                    if let Some(a) = offset_addr(&base.raw, 1) {
                        push(self, &base.raw, Width::Register, false);
                        push(self, &a, Width::Register, true);
                    } else {
                        self.warnings.push(format!("[ERROR SIG-OFFSET] строка {}: невозможно вычислить следующий регистр {}", line, base.raw));
                    }
                }
                _ => match kind {
                    // слово W#XXXX0 — 16 бит: байт #XXXX0-7 и #XXXX+10-17
                    Kind::Word => {
                        if let Some(bits) = bits_of_word(&base.raw) {
                            push(self, &base.raw, Width::Word, false);
                            for b in bits {
                                push(self, &b, Width::Bit, true);
                            }
                        } else {
                            self.warnings.push(format!(
                                "строка {}: словный адрес {} должен начинаться с байта, оканчивающегося на 0",
                                line, base.raw
                            ));
                        }
                    }
                    Kind::Register => push(self, &base.raw, Width::Register, false),
                    _ => push(self, &base.raw, Width::Bit, false),
                },
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn expand_bmov(
        &mut self,
        section: usize,
        global: usize,
        rung: &Rung,
        op: &str,
        arg: &str,
        bytes: u64,
        param: usize,
        role: Role,
        line: usize,
    ) -> Result<(), String> {
        let push = |this: &mut Index, addr: &str, width: Width, covered: bool| {
            this.push(
                &BitRef::new(addr),
                Use {
                    rung: global,
                    section,
                    rung_index: rung.index,
                    line,
                    op: op.to_string(),
                    role,
                    place: Where::Operand { index: param },
                    width,
                    covered,
                },
            );
        };

        match classify(arg) {
            // регистры: 1 регистр = 2 байта
            Kind::Register => {
                if !arg.trim().to_ascii_uppercase().starts_with('M') {
                    return Err(format!("BMOV: тип регистра {} не подтверждён справочником", arg));
                }
                let count = bytes.div_ceil(2);
                offset_addr(arg, count - 1).ok_or_else(|| format!("BMOV: переполнение или неверный регистр {}", arg))?;
                for k in 0..count {
                    let addr = offset_addr(arg, k)
                        .ok_or_else(|| format!("BMOV: некорректный регистр {}", arg))?;
                    push(self, &addr, Width::Register, k > 0);
                }
                if bytes % 2 == 1 {
                    self.warnings.push(format!(
                        "строка {}: BMOV — в последнем регистре используется только 1 байт из 2",
                        line
                    ));
                }
                Ok(())
            }
            // байтовые реле: байт = 8 бит, следующий байт через +10
            Kind::Bit => {
                let digits: u64 = arg
                    .trim()
                    .trim_start_matches('#')
                    .parse()
                    .map_err(|_| format!("BMOV: некорректный адрес {}", arg))?;
                if digits % 10 != 0 {
                    return Err(format!(
                        "BMOV: адрес {} не является началом байта (должен заканчиваться на 0)",
                        arg
                    ));
                }
                digits.checked_add((bytes - 1) * 10 + 7)
                    .ok_or_else(|| format!("BMOV: переполнение адреса {}", arg))?;
                for k in 0..bytes {
                    let byte = digits + k * 10;
                    for b in 0..8 {
                        push(self, &format!("#{:05}", byte + b), if b == 0 { Width::Byte } else { Width::Bit }, k != 0 || b != 0);
                    }
                }
                Ok(())
            }
            // В текущем справочнике BMOV допускает M и байтовые #.
            // Не выдаём неподтверждённый W# диапазон за достоверный.
            Kind::Word => Err(format!("BMOV: словный операнд {} не подтверждён справочником", arg)),
            Kind::Constant => Err(format!("BMOV: операнд {} — константа", arg)),
        }
    }

    fn push(&mut self, bit: &BitRef, usage: Use) {
        let kind = classify(&bit.raw);
        let entry = self
            .signals
            .entry(normalize(&bit.raw))
            .or_insert_with(|| Signal {
                addr: bit.addr.clone(),
                kind,
                uses: Vec::new(),
            });
        entry.uses.push(usage);
    }

    pub fn get(&self, addr: &str) -> Option<&Signal> {
        self.signals.get(&normalize(addr))
    }

    /// Где сигнал формируется (запись) и где используется (чтение).
    pub fn formulas(&self, addr: &str) -> Vec<&Use> {
        self.get(addr)
            .map(|s| s.uses.iter().filter(|u| u.role == Role::Write || u.role == Role::ReadWrite).collect())
            .unwrap_or_default()
    }

    pub fn usages(&self, addr: &str) -> Vec<&Use> {
        self.get(addr)
            .map(|s| s.uses.iter().filter(|u| u.role == Role::Read || u.role == Role::ReadWrite).collect())
            .unwrap_or_default()
    }

    pub fn len(&self) -> usize {
        self.signals.len()
    }

    pub fn is_empty(&self) -> bool {
        self.signals.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Signal> {
        self.signals.values()
    }
}

/// Единая нормализация адреса: `#70025` → `70025`, `W#30010` → `W30010`,
/// `M010` / `m10` → `M10`. Тип адреса сохраняется, поэтому словный `W#…`
/// не смешивается с битовым `#…`.
pub fn normalize(addr: &str) -> String {
    let upper = addr.trim().to_ascii_uppercase();
    let (prefix, digits) = if let Some(rest) = upper.strip_prefix("W#").or_else(|| upper.strip_prefix('W')) {
        ("W", rest)
    } else if let Some(rest) = upper.strip_prefix('#') {
        ("", rest)
    } else if upper.starts_with('M') {
        ("M", &upper[1..])
    } else {
        ("", upper.as_str())
    };
    if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
        if let Ok(n) = digits.parse::<u64>() {
            return if prefix == "M" { format!("M{}", n) } else { format!("{}{:05}", prefix, n) };
        }
    }
    upper
}

fn looks_like_address(raw: &str) -> bool {
    let upper = raw.trim().to_ascii_uppercase();
    upper.starts_with('#') || upper.starts_with("W#") ||
        upper.chars().next().is_some_and(|c| matches!(c, 'M' | 'T' | 'C' | 'D' | 'B' | 'I'))
}

/// Классификация операнда, без предположений о диапазонах конкретной модели контроллера.
pub fn classify(raw: &str) -> Kind {
    let upper = raw.trim().to_ascii_uppercase();
    let valid = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) && s.parse::<u64>().is_ok();
    if let Some(rest) = upper.strip_prefix("W#") {
        if valid(rest) { return Kind::Word; }
    }
    if let Some(rest) = upper.strip_prefix('#') {
        if valid(rest) && rest.as_bytes().last().is_some_and(|b| *b <= b'7') { return Kind::Bit; }
    }
    let mut chars = upper.chars();
    if let Some(first) = chars.next() {
        if matches!(first, 'M' | 'T' | 'C' | 'D' | 'B' | 'I') && valid(chars.as_str()) { return Kind::Register; }
    }
    Kind::Constant
}

/// Биты слова `W#XXXX0`: #XXXX0-#XXXX7 и #XXXX+10-#XXXX+17.
pub fn bits_of_word(addr: &str) -> Option<Vec<String>> {
    let upper = addr.trim().to_ascii_uppercase();
    let base = upper.strip_prefix("W#")?;
    let digits: u64 = base.parse().ok()?;
    if digits % 10 != 0 {
        return None;
    }
    digits.checked_add(17)?;
    let mut out = Vec::with_capacity(16);
    for b in 0..8 {
        out.push(format!("#{}", digits + b));
    }
    for b in 0..8 {
        out.push(format!("#{}", digits + 10 + b));
    }
    Some(out)
}

/// Адрес со смещением: `#70010`+2 → `#70012`, `M010`+1 → `M011`, `W#30010`+1 → `W#30011`.
pub fn offset_addr(addr: &str, delta: u64) -> Option<String> {
    let t = addr.trim();
    let upper = t.to_ascii_uppercase();
    let (prefix, digits) = if let Some(rest) = upper.strip_prefix("W#") {
        ("W#", rest)
    } else if let Some(rest) = upper.strip_prefix('#') {
        ("#", rest)
    } else if let Some(rest) = upper.strip_prefix('M') {
        ("M", rest)
    } else {
        return None;
    };
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let n: u64 = digits.parse().ok()?;
    // сохраняем исходную ширину записи: M012 + 1 → M013, #70025 + 1 → #70026
    let width = digits.len();
    Some(format!("{}{:0width$}", prefix, n.checked_add(delta)?, width = width))
}

/// Операнд -> ссылка на сигнал (или `None`, если это число).
pub fn as_signal(arg: &str) -> Option<BitRef> {
    match classify(arg) {
        Kind::Constant => None,
        _ => Some(BitRef::new(arg)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser;

    const DEMO: &str = include_str!("../samples/demo.lst");

    #[test]
    fn classifies_addresses() {
        assert_eq!(classify("#70025"), Kind::Bit);
        assert_eq!(classify("M010"), Kind::Register);
        assert_eq!(classify("W#30010"), Kind::Word);
        assert_eq!(classify("65535"), Kind::Constant);
    }

    #[test]
    fn move_marks_source_and_destination() {
        let p = parser::parse(DEMO);
        let idx = Index::build(&p);
        let m010 = idx.get("M010").expect("M010");
        let rung = &p.sections[0].rungs[4];
        assert_eq!(rung.out.op(), "MOV");
        // MOV 65535, M010 — приёмник, значит запись.
        let dst = m010
            .uses
            .iter()
            .find(|u| u.op == "MOV" && u.rung == 5)
            .expect("MOV в пятой цепи");
        assert_eq!(dst.role, Role::Write);
        // В следующей цепи M010 — источник.
        let src = m010
            .uses
            .iter()
            .find(|u| u.op == "MOV" && u.rung == 6)
            .expect("MOV в шестой цепи");
        assert_eq!(src.role, Role::Read);
        assert_eq!(m010.reads(), 2, "M010 читается в MOV и ADD");
        assert_eq!(m010.writes(), 1);
    }

    #[test]
    fn coil_is_a_write_and_contact_is_a_read() {
        let p = parser::parse(DEMO);
        let idx = Index::build(&p);
        let out = idx.get("20010").expect("20010");
        assert_eq!(out.writes(), 1);
        assert_eq!(out.reads(), 0);

        let input = idx.get("10010").expect("10010");
        assert!(input.reads() > 0);
        assert_eq!(input.writes(), 0);
    }

    #[test]
    fn timer_current_value_is_written() {
        let p = parser::parse(DEMO);
        let idx = Index::build(&p);
        let t = idx.get("T001").expect("T001");
        assert_eq!(t.writes(), 1, "TMR пишет текущее значение");
    }
}

/// YRC1000 Concurrent I/O §§12.1, 12.2.17–24, 12.2.29–32, 12.2.34, 12.3.
/// These are effects, not explicit operands. A flag-influencing instruction
/// clears its flags if the execution condition is false; scan start clears
/// all three flags. This table is not a runtime or a reaching-definition solver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlagEffect { Calculated, Cleared }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImplicitFlagWrite {
    pub addr: &'static str,
    pub line: usize,
    pub rung: usize,
    pub section: usize,
    pub op: String,
    pub effect: FlagEffect,
}

pub fn yrc1000_flag_effects(op: &str) -> &'static [(&'static str, FlagEffect)] {
    use FlagEffect::{Calculated as C, Cleared as Z};
    match op {
        "ADD" | "SUB" | "CMP" => &[("#51400", C), ("#51401", C), ("#51402", Z)],
        "MUL" => &[("#51400", Z), ("#51401", Z), ("#51402", Z)],
        "DIV" | "MOD" => &[("#51400", Z), ("#51401", Z), ("#51402", C)],
        "BIN" | "BCD" => &[("#51400", C), ("#51401", Z), ("#51402", C)],
        "SHL" | "SHR" | "ROL" | "ROR" => &[("#51400", C), ("#51401", Z), ("#51402", Z)],
        // §12.2.24 explicitly describes carry; do not infer additional MOV
        // writes from silence about unused flags.
        "MOV" => &[("#51400", C)],
        _ => &[],
    }
}

/// Keep explicit XREF stable; consumers of semantic dependencies must opt
/// into the model-specific effect list. Preserve source order and provenance.
pub fn implicit_arithmetic_writes(p: &crate::model::Program) -> Vec<ImplicitFlagWrite> {
    let mut writes=Vec::new();
    for (n,rung) in p.rungs().enumerate() {
        for ins in &rung.instrs {
            for &(addr,effect) in yrc1000_flag_effects(&ins.op) {
                writes.push(ImplicitFlagWrite{addr,line:ins.line,rung:n+1,section:rung.section,op:ins.op.clone(),effect});
            }
        }
    }
    writes
}
