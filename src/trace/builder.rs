//! Instruction-level graph construction, using AST for logic and explicit
//! per-operand roles for data. No dependency is inferred via Out::writes().
use super::*;
use crate::{instr::{self, Role}, model::{Expr, Instr, Out, Rung, CoilKind}};
use std::collections::BTreeSet;
use Certainty::{Modeled, Potential};

pub(super) fn build(p: &Program, profile: Profile) -> Graph {
    let mut g = Graph::empty(profile);
    if profile == Profile::Unspecified { g.issue(None, "TRACE: controller profile unspecified; model-specific semantics not certified"); }
    for w in &p.warnings { g.issue(None, w.clone()); }
    // Index warnings expose unsupported operand/range cases without changing XREF.
    for w in signals::Index::build(p).warnings { g.issue(None, w); }
    for r in p.rungs() { build_rung(&mut g, r); }
    g
}
fn source(r: &Rung, line: usize) -> Source {
    Source { section: r.section, network: r.index, line, operand: None, lane: None }
}
fn unresolved(g: &mut Graph, s: Source, message: impl Into<String>) -> NodeId {
    let msg = message.into();
    g.issue(Some(s), msg.clone());
    g.add(NodeKind::Unresolved(msg), Some(s))
}
fn expression(g: &mut Graph, r: &Rung, expr: &Expr, rows: &[Instr]) -> NodeId {
    let contacts: Vec<_> = rows.iter().filter(|i| matches!(i.op.as_str(),
        "STR" | "STR-NOT" | "AND" | "AND-NOT" | "OR" | "OR-NOT")).collect();
    let mut pos = 0;
    let lines: Vec<_> = rows.iter().map(|i| i.line).collect();
    let n = expression_node(g, r, expr, &contacts, &mut pos, &lines);
    if pos != contacts.len() { g.issue(Some(source(r, r.line)), "TRACE: contact coverage mismatch"); }
    n
}
fn expression_node(g: &mut Graph, r: &Rung, expr: &Expr, contacts: &[&Instr],
                   pos: &mut usize, lines: &[usize]) -> NodeId {
    match expr {
        Expr::Bit(bit, negated) => {
            let row = contacts.get(*pos).copied();
            *pos += 1;
            let s = source(r, row.map_or(r.line, |i| i.line)).operand(0, None);
            let exact = row.is_some_and(|i| i.args.first().is_some_and(|a| a == &bit.raw)
                && i.op.ends_with("-NOT") == *negated);
            if !exact { return unresolved(g, s, "TRACE: AST contact does not match source occurrence"); }
            let Some(sig) = g.intern(&bit.raw) else {
                return unresolved(g, s, "TRACE: invalid contact address");
            };
            let n = g.add(NodeKind::Expression { logic: if *negated { Logic::Not } else { Logic::Contact },
                lines: vec![s.line] }, Some(s));
            g.edge(sig, n, Relation::Condition, s, Modeled);
            n
        }
        Expr::And(children) | Expr::Or(children) => {
            // Composite AST nodes refer to the containing expression span,
            // not an invented single AND/OR source occurrence.
            let s = source(r, lines.first().copied().unwrap_or(r.line));
            let logic = if matches!(expr, Expr::And(_)) { Logic::And } else { Logic::Or };
            let n = g.add(NodeKind::Expression { logic, lines: lines.to_vec() }, Some(s));
            for child in children {
                let c = expression_node(g, r, child, contacts, pos, lines);
                let cs = g.nodes[c].source.unwrap_or(s);
                g.edge(c, n, Relation::Condition, cs, Modeled);
            }
            n
        }
    }
}
fn operation(g: &mut Graph, op: &str, s: Source, lane: Option<usize>) -> NodeId {
    g.add(NodeKind::Instruction { opcode: op.into(), lane }, Some(Source { lane, ..s }))
}
fn control(g: &mut Graph, guard: NodeId, op: NodeId, s: Source, relation: Relation) {
    g.edge(guard, op, relation, s, Modeled);
}
fn retained(g: &mut Graph, op: NodeId, s: Source, state: State, relation: Relation) {
    let n = g.add(NodeKind::State(state), Some(s));
    g.edge(n, op, relation, s, Modeled);
}
fn build_rung(g: &mut Graph, r: &Rung) {
    let mut guard = match &r.cond {
        Some(e) => expression(g, r, e, &r.condition_instrs),
        None => g.add(NodeKind::Expression { logic: Logic::True, lines: vec![] }, None),
    };
    let mut conditional = r.cond.is_some();
    let reset = r.counter_reset.as_ref().map(|c| expression(g, r, &c.condition, &c.instructions));
    let mut coils = r.instrs.iter().filter(|i| matches!(i.op.as_str(), "OUT" | "OUT-NOT" | "SET" | "RST"));
    for out in r.outputs() {
        match out {
            Out::Coil { bit, kind, negated } => {
                let Some(row) = coils.next() else {
                    g.issue(Some(source(r, r.line)), "TRACE: coil source missing"); continue;
                };
                let s = source(r, row.line);
                if row.op != out.op() || row.args.first() != Some(&bit.raw) {
                    g.issue(Some(s), "TRACE: coil source mismatch"); continue;
                }
                let n = operation(g, out.op(), s, None);
                control(g, guard, n, s, Relation::Control);
                let rel = match kind {
                    CoilKind::Set => Relation::Set,
                    CoilKind::Reset => Relation::ResetLatch,
                    CoilKind::Out if *negated => Relation::InvertedWrite,
                    _ => Relation::Write,
                };
                let certainty = if matches!(kind, CoilKind::Set | CoilKind::Reset) {
                    // These mnemonics are accepted by the parser, but are not
                    // in the verified YRC1000 instruction catalogue.
                    g.issue(Some(s), "TRACE: SET/RST latch semantics not controller-certified");
                    retained(g, n, s, State::PreviousValue, Relation::Retained);
                    Potential
                } else { Modeled };
                let dest = operand(g, &bit.raw, s.operand(0, None), false, false);
                for d in dest { g.edge(n, d, rel, s.operand(0, None), certainty); }
            }
            Out::Func { op, args, line } => {
                let s = source(r, *line);
                if op == "CNT" || op == "TMR" {
                    guard = stateful(g, guard, reset, op, args, s);
                    conditional = true;
                } else if op == "GRP" {
                    group(g, r, guard, conditional, args, s);
                } else if op == "BMOV" {
                    block_move(g, guard, conditional, args, s);
                } else if op == "MOV" {
                    move_data(g, guard, conditional, args, s);
                } else {
                    generic(g, guard, conditional, op, args, s);
                }
            }
        }
    }
}
fn data_addresses(raw: &str, byte: bool) -> Option<Vec<String>> {
    match signals::classify(raw) {
        Kind::Word => signals::bits_of_word(raw),
        Kind::Bit if byte => {
            if !raw.trim().ends_with('0') { return None; }
            (0..8).map(|k| signals::offset_addr(raw, k)).collect()
        }
        Kind::Bit | Kind::Register => Some(vec![raw.into()]),
        Kind::Constant => None,
    }
}
fn operand(g: &mut Graph, raw: &str, s: Source, read: bool, byte: bool) -> Vec<NodeId> {
    if let Some(addrs) = data_addresses(raw, byte) {
        return addrs.iter().map(|a| g.intern(a).unwrap_or_else(||
            unresolved(g, s, format!("TRACE: invalid operand {a}")))).collect();
    }
    if read && raw.trim().parse::<u16>().is_ok() {
        return vec![g.add(NodeKind::Constant(raw.into()), Some(s))];
    }
    vec![unresolved(g, s, format!("TRACE: unsupported operand {raw}"))]
}
fn stateful(g: &mut Graph, guard: NodeId, reset: Option<NodeId>, op: &str, args: &[String], s: Source) -> NodeId {
    let n = operation(g, op, s, None);
    let is_counter = op == "CNT";
    control(g, guard, n, s, if is_counter { Relation::Count } else { Relation::Control });
    if is_counter {
        let r = reset.unwrap_or_else(|| unresolved(g, s, "TRACE: CNT reset condition missing"));
        control(g, r, n, s, Relation::Reset);
    }
    retained(g, n, s, State::PreviousValue, Relation::History);
    let state = if is_counter { State::CounterZero } else { State::TimerElapsed };
    let q = g.add(NodeKind::State(state), Some(s));
    g.edge(n, q, Relation::Completion, s, Modeled);
    if args.len() != 2 {
        g.issue(Some(s), "TRACE: stateful operand count mismatch");
        return q;
    }
    // M-register is the documented current-value type. Keep non-M register
    // references (including existing T examples) but label them potential.
    let valid_dest = signals::classify(&args[0]) == Kind::Register
        && args[0].to_ascii_uppercase().starts_with('M');
    let certainty = if valid_dest { Modeled } else {
        g.issue(Some(s.operand(0, None)), "TRACE: stateful register type not confirmed for YRC1000");
        Potential
    };
    let dst = operand(g, &args[0], s.operand(0, None), false, false);
    let preset = operand(g, &args[1], s.operand(1, None), true, false);
    for v in preset { g.edge(v, n, Relation::Preset, s.operand(1, None), Modeled); }
    for d in dst { g.edge(n, d, Relation::CurrentValue, s.operand(0, None), certainty); }
    q
}
fn group(g: &mut Graph, r: &Rung, guard: NodeId, conditional: bool, args: &[String], s: Source) {
    let pair = r.instrs.windows(2).find(|p| p[0].line == s.line && p[0].op == "GSTR" && p[1].op == "GOUT");
    let Some(pair) = pair else {
        g.issue(Some(s), "TRACE: GRP without verified source pair"); return;
    };
    if args.len() != 2 || args.iter().any(|a| signals::classify(a) != Kind::Bit || !a.ends_with('0')) {
        g.issue(Some(s), "TRACE: invalid group operands"); return;
    }
    let write = source(r, pair[1].line);
    let src = operand(g, &args[0], s.operand(0, None), true, true);
    let dst = operand(g, &args[1], write.operand(0, None), false, true);
    if src.len() != 8 || dst.len() != 8 { g.issue(Some(s), "TRACE: invalid group width"); return; }
    // One operation node per corresponding bit: no false all-to-all paths.
    transfer(g, "GRP", guard, conditional, &src, &dst, s, write, 0, 0, Modeled, true);
}
#[allow(clippy::too_many_arguments)]
fn transfer(g: &mut Graph, op: &str, guard: NodeId, conditional: bool,
            src: &[NodeId], dst: &[NodeId], read: Source, write: Source,
            read_param: usize, write_param: usize, certainty: Certainty, paired: bool) {
    if paired && src.len() == dst.len() {
        for (lane, (&a, &b)) in src.iter().zip(dst).enumerate() {
            let rs = read.operand(read_param, Some(lane));
            let ws = write.operand(write_param, Some(lane));
            let n = operation(g, op, ws, Some(lane));
            control(g, guard, n, ws, Relation::Control);
            if conditional { retained(g, n, ws, State::PreviousValue, Relation::Retained); }
            g.edge(a, n, Relation::Data, rs, certainty);
            g.edge(n, b, Relation::Write, ws, certainty);
        }
    } else {
        let n = operation(g, op, write, None);
        control(g, guard, n, write, Relation::Control);
        if conditional { retained(g, n, write, State::PreviousValue, Relation::Retained); }
        for (i, &a) in src.iter().enumerate() {
            g.edge(a, n, Relation::Data, read.operand(read_param, Some(i)), certainty);
        }
        for (i, &b) in dst.iter().enumerate() {
            g.edge(n, b, Relation::Write, write.operand(write_param, Some(i)), certainty);
        }
    }
}
fn block_addresses(raw: &str, bytes: u64) -> Option<Vec<String>> {
    match signals::classify(raw) {
        Kind::Register if raw.to_ascii_uppercase().starts_with('M') =>
            (0..bytes.div_ceil(2)).map(|k| signals::offset_addr(raw, k)).collect(),
        Kind::Bit if raw.ends_with('0') => {
            let mut result = Vec::new();
            for k in 0..bytes {
                for b in 0..8 { result.push(signals::offset_addr(raw, k * 10 + b)?); }
            }
            Some(result)
        }
        _ => None,
    }
}
fn block_move(g: &mut Graph, guard: NodeId, conditional: bool, args: &[String], s: Source) {
    let parsed = (|| {
        if args.len() != 3 { return None; }
        let bytes = args[1].parse::<u64>().ok().filter(|n| (1..=999).contains(n))?;
        Some((bytes, block_addresses(&args[0], bytes)?, block_addresses(&args[2], bytes)?))
    })();
    let Some((bytes, src, dst)) = parsed else {
        let n = operation(g, "BMOV", s, None);
        control(g, guard, n, s, Relation::Control);
        let u = unresolved(g, s, "TRACE: unsupported BMOV range");
        g.edge(n, u, Relation::Unresolved, s, Potential);
        return;
    };
    let src: Vec<_> = src.iter().filter_map(|a| g.intern(a)).collect();
    let dst: Vec<_> = dst.iter().filter_map(|a| g.intern(a)).collect();
    let same_kind = signals::classify(&args[0]) == signals::classify(&args[2]);
    let odd_register = bytes % 2 != 0 && signals::classify(&args[0]) == Kind::Register;
    let source_set: BTreeSet<_> = src.iter().copied().collect();
    let overlap = dst.iter().any(|d| source_set.contains(d));
    let certainty = if !same_kind || odd_register || overlap {
        g.issue(Some(s), "TRACE: mixed, partial-register or overlapping BMOV is potential; byte order/retention not certified");
        Potential
    } else { Modeled };
    transfer(g, "BMOV", guard, conditional || odd_register, &src, &dst, s, s, 0, 2, certainty, same_kind && !overlap);
}
fn move_data(g: &mut Graph, guard: NodeId, conditional: bool, args: &[String], s: Source) {
    if args.len() != 2 { g.issue(Some(s), "TRACE: MOV operand count mismatch"); return; }
    let src = operand(g, &args[0], s.operand(0, None), true, true);
    let dst = operand(g, &args[1], s.operand(1, None), false, true);
    let same_kind = signals::classify(&args[0]) == signals::classify(&args[1]);
    let constant = matches!(&g.nodes[src[0]].kind, NodeKind::Constant(_));
    let valid = src.iter().chain(&dst).all(|&id| !matches!(&g.nodes[id].kind, NodeKind::Unresolved(_)));
    let precise = valid && same_kind && src.len() == dst.len();
    let certainty = if valid && (precise || constant) { Modeled } else {
        g.issue(Some(s), "TRACE: mixed-width MOV influence is potential; exact bit mapping not certified");
        Potential
    };
    transfer(g, "MOV", guard, conditional, &src, &dst, s, s, 0, 1, certainty, precise);
    flags(g, "MOV", guard, &[(0, src)], s, certainty);
}
fn flags(g: &mut Graph, op: &str, guard: NodeId, inputs: &[(usize, Vec<NodeId>)], s: Source, certainty: Certainty) {
    let effects = signals::yrc1000_flag_effects(op);
    if effects.is_empty() { return; }
    if g.profile != Profile::Yrc1000 {
        g.issue(Some(s), format!("TRACE: {op} arithmetic flag effects require explicit YRC1000 profile"));
        return;
    }
    for &(address, effect) in effects {
        let n = operation(g, op, s, None);
        if effect == FlagEffect::Calculated {
            control(g, guard, n, s, Relation::Control);
            for (param, ids) in inputs {
                for (lane, &id) in ids.iter().enumerate() {
                    g.edge(id, n, Relation::Data, s.operand(*param, Some(lane)), certainty);
                }
            }
        } else {
            // Documented clear is not a dependency on the arithmetic inputs.
            let zero = g.add(NodeKind::Constant("0".into()), Some(s));
            g.edge(zero, n, Relation::Data, s, Modeled);
        }
        if let Some(dest) = g.intern(address) {
            g.edge(n, dest, Relation::Implicit(effect), s, if effect == FlagEffect::Calculated { certainty } else { Modeled });
        }
    }
}
// For equal-width relay bytes the documented bitwise operations have no
// cross-lane data dependency. Mixed-width and register-to-bit transfers
// still use the conservative generic model.
fn bytewise(g: &mut Graph, guard: NodeId, conditional: bool, op: &str, args: &[String], s: Source) -> bool {
    let arity = match op {
        "WNOT" => 2,
        "WAND" | "WOR" | "WXOR" => 3,
        _ => return false,
    };
    if args.len() != arity || args.iter().any(|a| signals::classify(a) != Kind::Bit) {
        return false;
    }
    let Some(addresses) = args.iter().map(|a| data_addresses(a, true)).collect::<Option<Vec<_>>>() else {
        return false;
    };
    if addresses.iter().any(|a| a.len() != 8) { return false; }
    let operands: Vec<Vec<_>> = addresses.iter().map(|a| a.iter().map(|b| g.intern(b).unwrap()).collect()).collect();
    for lane in 0..8 {
        let n = operation(g, op, s, Some(lane));
        control(g, guard, n, s, Relation::Control);
        if conditional { retained(g, n, s, State::PreviousValue, Relation::Retained); }
        for (param, ids) in operands[..arity - 1].iter().enumerate() {
            g.edge(ids[lane], n, Relation::Data, s.operand(param, Some(lane)), Modeled);
        }
        g.edge(n, operands[arity - 1][lane], Relation::Write, s.operand(arity - 1, Some(lane)), Modeled);
    }
    true
}
fn generic(g: &mut Graph, guard: NodeId, conditional: bool, op: &str, args: &[String], s: Source) {
    if bytewise(g, guard, conditional, op, args, s) { return; }
    let n = operation(g, op, s, None);
    control(g, guard, n, s, Relation::Control);
    let Some(info) = instr::info(op) else {
        let u = unresolved(g, s, format!("TRACE: unsupported instruction {op}"));
        g.edge(n, u, Relation::Unresolved, s, Potential);
        return;
    };
    if info.params.len() != args.len() {
        g.issue(Some(s), "TRACE: instruction operand count mismatch"); return;
    }
    let pulse = matches!(op, "PLS" | "PLF");
    if pulse { retained(g, n, s, State::EdgeHistory, Relation::History); }
    let byte = matches!(op, "BIN" | "BCD" | "WAND" | "WOR" | "WXOR" | "WNOT" | "SHL" | "SHR" | "ROL" | "ROR" | "CMP");
    let mut inputs = vec![];
    let mut writes = vec![];
    let mut invalid_type = false;
    for (i, (param, arg)) in info.params.iter().zip(args).enumerate() {
        let read = matches!(param.role, Role::Read | Role::ReadWrite);
        let write = matches!(param.role, Role::Write | Role::ReadWrite);
        let ps = s.operand(i, None);
        let kind = signals::classify(arg);
        let allowed = match kind {
            Kind::Register => arg.to_ascii_uppercase().starts_with('M') && param.types.contains("M000"),
            Kind::Bit => param.types.contains("реле (байт)") || (pulse && write),
            Kind::Word => param.types.contains("реле (слово)"),
            Kind::Constant => read && arg.trim().parse::<u16>().is_ok(),
        };
        if !allowed {
            invalid_type = true;
            g.issue(Some(ps), format!("TRACE: {op} operand type not confirmed: {arg}"));
        }
        let ids = operand(g, arg, ps, read, byte);
        if read { inputs.push((i, ids.clone())); }
        if write {
            writes.push((i, ids));
            if op == "MUL" && i == 2 {
                if let Some(extra) = signals::offset_addr(arg, 1).filter(|_| arg.to_ascii_uppercase().starts_with('M')) {
                    if let Some(id) = g.intern(&extra) { writes.last_mut().unwrap().1.push(id); }
                } else { g.issue(Some(ps), "TRACE: MUL high-word destination unresolved"); }
            }
        }
    }
    // A bitwise/data conversion graph without a certified lane formula is a
    // conservative potential influence, never an exact Boolean bit relation.
    let potential = byte && args.iter().any(|a| matches!(signals::classify(a), Kind::Bit | Kind::Word));
    if potential { g.issue(Some(s), format!("TRACE: {op} bit/word influence not exact per lane")); }
    let certainty = if potential || invalid_type { Potential } else { Modeled };
    for (param, ids) in &inputs {
        for (lane, &id) in ids.iter().enumerate() {
            g.edge(id, n, Relation::Data, s.operand(*param, Some(lane)), certainty);
        }
    }
    if conditional && !pulse && !writes.is_empty() {
        retained(g, n, s, State::PreviousValue, Relation::Retained);
    }
    for (param, ids) in writes {
        for (lane, id) in ids.into_iter().enumerate() {
            g.edge(n, id, Relation::Write, s.operand(param, Some(lane)), certainty);
        }
    }
    flags(g, op, guard, &inputs, s, certainty);
}
