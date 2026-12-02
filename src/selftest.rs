//! Randomised equivalence check between the rung tree and the raw stack program.
//!
//! The builder is a compiler: instructions in, expression tree out.  This module
//! replays the original instruction machine directly (booleans only, no tree)
//! and compares the result with the tree for many random input assignments.

use std::collections::HashMap;

use crate::model::{Instr, Program};

/// Execute the flat instruction list of one rung and return its condition.
fn eval_flat(instrs: &[Instr], values: &HashMap<String, bool>) -> Option<bool> {
    let mut stack: Vec<bool> = Vec::new();
    let mut acc: Option<bool> = None;
    let val = |i: &Instr| -> bool {
        match i.args.first() {
            Some(a) => *values.get(a.trim_start_matches('#')).unwrap_or(&false),
            None => false,
        }
    };

    for i in &instrs[..instrs.len().saturating_sub(1)] {
        match i.op.as_str() {
            "STR" => {
                if let Some(a) = acc.take() {
                    stack.push(a);
                }
                acc = Some(val(i));
            }
            "STR-NOT" => {
                if let Some(a) = acc.take() {
                    stack.push(a);
                }
                acc = Some(!val(i));
            }
            "AND" => acc = Some(acc.unwrap_or(true) && val(i)),
            "AND-NOT" => acc = Some(acc.unwrap_or(true) && !val(i)),
            "OR" => acc = Some(acc.unwrap_or(false) || val(i)),
            "OR-NOT" => acc = Some(acc.unwrap_or(false) || !val(i)),
            "AND-STR" => {
                let prev = stack.pop().unwrap_or(true);
                acc = Some(prev && acc.unwrap_or(true));
            }
            "OR-STR" => {
                let prev = stack.pop().unwrap_or(false);
                acc = Some(prev || acc.unwrap_or(false));
            }
            _ => {}
        }
    }
    acc
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn coin(&mut self) -> bool {
        self.next() & 1 == 1
    }
}

/// Returns the number of rungs checked, or a list of failures.
pub fn run(p: &Program, trials: u64) -> Result<usize, Vec<String>> {
    let mut signals: Vec<String> = Vec::new();
    for r in p.rungs() {
        if let Some(c) = &r.cond {
            let mut list = Vec::new();
            c.contacts(&mut list);
            for (bit, _) in list {
                if !signals.contains(&bit.addr) {
                    signals.push(bit.addr.clone());
                }
            }
        }
    }

    let mut rng = Rng(0x9E3779B97F4A7C15);
    let mut checked = 0usize;
    let mut failures: Vec<String> = Vec::new();

    for trial in 0..trials {
        let mut values: HashMap<String, bool> = HashMap::with_capacity(signals.len());
        for s in &signals {
            values.insert(s.clone(), rng.coin());
        }
        for rung in p.rungs() {
            let Some(cond) = &rung.cond else { continue };
            // A rung that continues an earlier `STR` block has no condition of
            // its own in the instruction list, so only rungs whose instructions
            // spell out the condition can be compared here.
            let Some(flat) = eval_flat(&rung.instrs, &values) else {
                continue;
            };
            let tree = cond.eval(&mut |bit| *values.get(&bit.addr).unwrap_or(&false));
            checked += 1;
            if tree != flat && failures.len() < 10 {
                failures.push(format!(
                    "строка {}: дерево={} инструкции={} (проба {})",
                    rung.line, tree, flat, trial
                ));
            }
        }
    }

    if failures.is_empty() {
        Ok(checked)
    } else {
        Err(failures)
    }
}
