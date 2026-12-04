//! Plain-text rendering, handy for terminals, diffs and code review.

use std::fmt::Write;

use crate::model::{CoilKind, Expr, Out, Program, Rung};

/// `|#70025|` for a normally open contact, `|/#70025|` for a closed one.
pub fn contact(bit: &str, negated: bool) -> String {
    if negated {
        format!("|/{}|", bit)
    } else {
        format!("|{}|", bit)
    }
}

pub fn expr_ascii(e: &Expr) -> String {
    match e {
        Expr::Bit(bit, negated) => contact(bit.label(), *negated),
        Expr::And(children) => children
            .iter()
            .map(expr_ascii)
            .collect::<Vec<_>>()
            .join("-"),
        Expr::Or(children) => format!(
            "({})",
            children
                .iter()
                .map(expr_ascii)
                .collect::<Vec<_>>()
                .join(" | ")
        ),
    }
}

pub fn out_ascii(out: &Out) -> String {
    match out {
        Out::Coil {
            bit,
            negated,
            kind,
        } => {
            let marker = match kind {
                CoilKind::Out => "",
                CoilKind::Set => "S ",
                CoilKind::Reset => "R ",
            };
            if *negated {
                format!("-( /{}{} )", marker, bit.label())
            } else {
                format!("-( {}{} )", marker, bit.label())
            }
        }
        Out::Func { op, args, .. } => {
            let body = if args.is_empty() {
                op.clone()
            } else {
                format!("{} {}", op, args.join(", "))
            };
            format!("[ {} ]", body)
        }
    }
}

/// One rung as a single line.
pub fn rung_ascii(r: &Rung) -> String {
    let cond = match &r.cond {
        Some(e) => expr_ascii(e),
        None => String::new(),
    };
    let cond = if let Some(reset) = &r.counter_reset {
        format!("C: {} | R: {} => ", cond, expr_ascii(&reset.condition))
    } else { cond };
    format!("{}{}", cond, r.outputs().map(out_ascii).collect::<Vec<_>>().join(" -> "))
}

/// The whole program in ladder-ish text form.
pub fn program_ascii(p: &Program) -> String {
    let mut s = String::new();
    let _ = writeln!(
        s,
        "CIOPRG {} | attr {} | key {} | {} цепей",
        if p.header.name.is_empty() {
            "(без имени)"
        } else {
            &p.header.name
        },
        p.header.attr,
        p.header.key,
        p.rung_count()
    );
    let index = crate::signals::Index::build(p);
    if !p.warnings.is_empty() || !index.warnings.is_empty() {
        let _ = writeln!(s, "НЕПОДТВЕРЖДЁННЫЙ АНАЛИЗ");
        for w in p.warnings.iter().chain(index.warnings.iter()) {
            let _ = writeln!(s, "  {}", w);
        }
    }
    for sec in &p.sections {
        if sec.rungs.is_empty() {
            continue;
        }
        let _ = writeln!(s, "\n== {} ({} цепей) ==", sec.title, sec.rungs.len());
        for r in &sec.rungs {
            let _ = writeln!(s, "{:>4}  {}", r.index, rung_ascii(r));
        }
    }
    s
}
