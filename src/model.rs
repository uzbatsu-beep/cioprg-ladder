//! Domain model of a YASKAWA CIOPRG ladder listing.
//!
//! The `.LST` file is not a picture: it is the ladder program written as a
//! linear instruction list, exactly like the controller stores it.  Roughly
//! one rung looks like this:
//!
//! ```text
//! STR   #70025      ; start a condition with a normally-open contact
//! AND   #87014      ; ... in series with another one
//! OR-NOT #70025     ; ... in parallel with a normally-closed contact
//! OUT   #40057      ; coil that the condition drives
//! ```
//!
//! This module models the parsed result; [`crate::builder`] turns the flat
//! instruction stream into rungs with an expression tree.

use std::fmt;

/// A CIO bit reference such as `#70025`.
///
/// `raw` keeps the text exactly as written in the listing (useful for search
/// and for a byte-exact round trip), `addr` is the numeric part.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BitRef {
    pub raw: String,
    pub addr: String,
}

impl BitRef {
    pub fn new(text: &str) -> BitRef {
        let raw = text.trim().to_string();
        let addr = raw.trim_start_matches('#').to_string();
        BitRef { raw, addr }
    }

    /// Address without the leading `#`, e.g. `70025`.
    pub fn addr(&self) -> &str {
        &self.addr
    }

    /// Text as shown on the diagram, e.g. `#70025`.
    pub fn label(&self) -> &str {
        &self.raw
    }
}

impl fmt::Display for BitRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.raw)
    }
}

/// Boolean condition of one rung, already resolved into a tree.
///
/// Contacts are leaves; `And` is a series chain, `Or` is a set of parallel
/// branches.  The builder keeps the trees as flat as it can so that long
/// series chains render on one horizontal line.
#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    /// A contact. `true` means normally closed (negated).
    Bit(BitRef, bool),
    And(Vec<Expr>),
    Or(Vec<Expr>),
}

impl Expr {
    pub fn bit(r: BitRef, negated: bool) -> Expr {
        Expr::Bit(r, negated)
    }

    pub fn and(a: Expr, b: Expr) -> Expr {
        match (a, b) {
            (Expr::And(mut v), Expr::And(w)) => {
                v.extend(w);
                Expr::And(v)
            }
            (Expr::And(mut v), b) => {
                v.push(b);
                Expr::And(v)
            }
            (a, Expr::And(mut v)) => {
                v.insert(0, a);
                Expr::And(v)
            }
            (a, b) => Expr::And(vec![a, b]),
        }
    }

    pub fn or(a: Expr, b: Expr) -> Expr {
        match (a, b) {
            (Expr::Or(mut v), Expr::Or(w)) => {
                v.extend(w);
                Expr::Or(v)
            }
            (Expr::Or(mut v), b) => {
                v.push(b);
                Expr::Or(v)
            }
            (a, Expr::Or(mut v)) => {
                v.insert(0, a);
                Expr::Or(v)
            }
            (a, b) => Expr::Or(vec![a, b]),
        }
    }

    /// Evaluate the tree. `f` answers the state of a single contact.
    pub fn eval(&self, f: &mut dyn FnMut(&BitRef) -> bool) -> bool {
        match self {
            Expr::Bit(r, neg) => {
                let v = f(r);
                if *neg {
                    !v
                } else {
                    v
                }
            }
            Expr::And(v) => v.iter().all(|e| e.eval(f)),
            Expr::Or(v) => v.iter().any(|e| e.eval(f)),
        }
    }

    /// Collect every contact with its polarity, in reading order.
    pub fn contacts(&self, out: &mut Vec<(BitRef, bool)>) {
        match self {
            Expr::Bit(r, neg) => out.push((r.clone(), *neg)),
            Expr::And(v) | Expr::Or(v) => {
                for e in v {
                    e.contacts(out);
                }
            }
        }
    }

    pub fn count_contacts(&self) -> usize {
        match self {
            Expr::Bit(..) => 1,
            Expr::And(v) | Expr::Or(v) => v.iter().map(|e| e.count_contacts()).sum(),
        }
    }

    pub fn depth(&self) -> usize {
        match self {
            Expr::Bit(..) => 1,
            Expr::And(v) | Expr::Or(v) => 1 + v.iter().map(|e| e.depth()).max().unwrap_or(0),
        }
    }
}

/// Which kind of coil an output instruction writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoilKind {
    Out,
    Set,
    Reset,
}

/// What a rung drives.
#[derive(Debug, Clone, PartialEq)]
pub enum Out {
    /// `OUT #40057` / `OUT-NOT`, or `SET` / `RST`.
    Coil {
        bit: BitRef,
        negated: bool,
        kind: CoilKind,
    },
    /// Functional instruction (`MOV`, `ADD`, `CNT`, `TMR`, `GSTR`, ...).
    ///
    /// It executes while the rung condition is true; the operands keep their
    /// original text.
    Func {
        op: String,
        args: Vec<String>,
        line: usize,
    },
}

impl Out {
    /// Bit references written by this rung (empty for arithmetic boxes).
    pub fn writes(&self) -> Vec<BitRef> {
        match self {
            Out::Coil { bit, .. } => vec![bit.clone()],
            Out::Func { args, .. } => args
                .iter()
                .filter(|a| a.starts_with('#'))
                .map(|a| BitRef::new(a))
                .collect(),
        }
    }

    /// Доступное человеку имя действия: `OUT`, `MOV`, ...
    pub fn op(&self) -> &str {
        match self {
            Out::Coil { kind, negated, .. } => match kind {
                CoilKind::Out if *negated => "OUT-NOT",
                CoilKind::Out => "OUT",
                CoilKind::Set => "SET",
                CoilKind::Reset => "RST",
            },
            Out::Func { op, .. } => op,
        }
    }
}

/// One source line of the program body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instr {
    pub line: usize,
    pub op: String,
    pub args: Vec<String>,
    pub raw: String,
}

impl Instr {
    /// Split `"AND-NOT #70034"` into opcode and operands.
    pub fn parse(line: usize, text: &str) -> Instr {
        let raw = text.trim().to_string();
        let (op, rest) = match raw.split_once(char::is_whitespace) {
            Some((op, rest)) => (op.to_string(), rest.trim()),
            None => (raw.clone(), ""),
        };
        let args = if rest.is_empty() {
            Vec::new()
        } else {
            rest.split(',')
                .map(|a| a.trim().to_string())
                .collect()
        };
        Instr {
            line,
            op,
            args,
            raw,
        }
    }
}

/// Independent reset input of a CNT (the first condition is Count).
#[derive(Debug, Clone, PartialEq)]
pub struct CounterReset {
    pub condition: Expr,
    pub instructions: Vec<Instr>,
}

/// A stateful completion output, not a direct Boolean pass-through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatefulResult {
    TimerElapsed,
    CounterZero,
}

/// One ladder rung: a condition plus the instruction it drives.
#[derive(Debug, Clone, PartialEq)]
pub struct Rung {
    /// 1-based position inside its section.
    pub index: usize,
    /// 1-based source line of the first instruction.
    pub line: usize,
    /// `None` means the rung is unconditional (a wire straight to the box).
    pub cond: Option<Expr>,
    /// Original instructions of the condition, including a restored STR branch.
    /// Kept separate from instrs to preserve the original listing order.
    pub condition_instrs: Vec<Instr>,
    pub counter_reset: Option<CounterReset>,
    pub out: Out,
    /// Дополнительные выходные инструкции той же цепи: `TMR M021,20` + `OUT #40065`
    /// рисуются подряд после общего условия (каскад выходов).
    pub extra: Vec<Out>,
    pub instrs: Vec<Instr>,
    /// Comments or `//` lines found directly above the rung.
    pub notes: Vec<String>,
    pub section: usize,
}

impl Rung {
    /// The two independent CNT inputs are never joined as Boolean OR/AND.
    pub fn conditions(&self) -> impl Iterator<Item = (&Expr, &[Instr])> {
        self.cond.iter().map(|c| (c, self.condition_instrs.as_slice()))
            .chain(self.counter_reset.iter().map(|r| (&r.condition, r.instructions.as_slice())))
    }

    pub fn all_condition_instrs(&self) -> impl Iterator<Item = &Instr> {
        self.condition_instrs.iter().chain(self.counter_reset.iter().flat_map(|r| r.instructions.iter()))
    }

    /// The output(s) following a timer/counter consume its completion state.
    pub fn stateful_result(&self) -> Option<StatefulResult> {
        match self.out.op() {
            "TMR" => Some(StatefulResult::TimerElapsed),
            "CNT" => Some(StatefulResult::CounterZero),
            _ => None,
        }
    }

    /// Все выходные инструкции цепи: основной выход и каскад за ним.
    pub fn outputs(&self) -> impl Iterator<Item = &Out> {
        std::iter::once(&self.out).chain(self.extra.iter())
    }

    /// Original listing text of the rung, one instruction per line.
    pub fn text(&self) -> String {
        self.instrs
            .iter()
            .map(|i| i.raw.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Lower-case text used by the search field.
    pub fn search_text(&self) -> String {
        self.text().to_lowercase()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectionKind {
    Part,
    Alarm,
    Message,
    Other,
}

/// A `PART n`, `//ALARM1`, `//MESSAGE1`, ... block.
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    pub kind: SectionKind,
    /// Text shown in the UI, e.g. `PART 1` or `ALARM1`.
    pub title: String,
    pub line: usize,
    pub end_line: Option<usize>,
    pub rungs: Vec<Rung>,
    /// Текст сообщений/аварий из секций `//ALARM*` и `//MESSAGE*`.
    /// Это не Ladder: строки не становятся инструкциями.
    pub messages: Vec<String>,
}

impl Section {
    pub fn new(kind: SectionKind, title: String, line: usize) -> Section {
        Section {
            kind,
            title,
            line,
            end_line: None,
            rungs: Vec::new(),
            messages: Vec::new(),
        }
    }
}

/// File header (the `//NAME`, `//ATTR`, `//KEY`, ... lines).
#[derive(Debug, Clone, PartialEq)]
pub struct Header {
    /// `/CIOPRG YAS`
    pub magic: String,
    /// `//NAME STANDARD`
    pub name: String,
    /// `//ATTR SC`
    pub attr: String,
    /// `//CIOAP GENERAL`
    pub cioap: String,
    /// `//KEY 0`
    pub key: String,
    /// Numeric rows that follow `//$M` (CIO allocation table), kept verbatim.
    pub preamble: Vec<String>,
    /// Any other `//KEY VALUE` lines we do not interpret.
    pub extra: Vec<String>,
}

impl Default for Header {
    fn default() -> Self {
        Header {
            magic: String::new(),
            name: String::new(),
            attr: String::new(),
            cioap: String::new(),
            key: String::new(),
            preamble: Vec::new(),
            extra: Vec::new(),
        }
    }
}

/// Whole parsed file.
#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub header: Header,
    pub sections: Vec<Section>,
    pub warnings: Vec<String>,
    /// Every body line in source order, used for the round-trip check.
    pub source_lines: Vec<(usize, String)>,
}

impl Program {
    pub fn rung_count(&self) -> usize {
        self.sections.iter().map(|s| s.rungs.len()).sum()
    }

    pub fn instr_count(&self) -> usize {
        self.sections
            .iter()
            .flat_map(|s| s.rungs.iter())
            .map(|r| r.instrs.len())
            .sum()
    }

    pub fn section(&self, i: usize) -> Option<&Section> {
        self.sections.get(i)
    }

    /// All rungs in document order.
    pub fn rungs(&self) -> impl Iterator<Item = &Rung> {
        self.sections.iter().flat_map(|s| s.rungs.iter())
    }
}
