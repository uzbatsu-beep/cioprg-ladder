use cioprg_ladder::{parser, signals::{FlagEffect, Index}, trace::*};

fn parse(body: &str) -> cioprg_ladder::Program {
    parser::parse(&format!("/CIOPRG YAS\n//NAME TRACE\nPART 1\n{body}\nEND\n"))
}
fn graph(body: &str) -> Graph { Graph::build(&parse(body), Profile::Yrc1000) }
fn limits() -> Limits { Limits { depth: 12, nodes: 2000 } }
fn contains(g: &Graph, r: &TraceResult, a: &str) -> bool {
    g.signal(a).is_some_and(|id| r.nodes.contains(&id))
}
fn found(g: &Graph, a: &str, b: &str) -> bool {
    matches!(g.path(a, b, limits()).path, PathStatus::Found { .. })
}
#[test]
fn te_a01_directed_traces_and_path() {
    let g = graph("STR #10010\nOUT #70010\nSTR #70010\nOUT #20010\nSTR #10010\nOUT #20020");
    let r = g.trace("#70010", Direction::Both, limits());
    assert!(contains(&g, &r, "#10010") && contains(&g, &r, "#20010"));
    assert!(!contains(&g, &r, "#20020"), "Both must not become undirected traversal");
    assert!(found(&g, "#10010", "#20010"));
    assert!(!found(&g, "#20010", "#10010"));
    assert_eq!(g.trace("#10010", Direction::Forward, Limits::default()).forward_depth[&g.signal("#20010").unwrap()], 2);
    assert_eq!(g.signal("70010"), g.signal("#70010"));
}
#[test]
fn te_a02_logic_tree_and_inverted_output() {
    let g = graph("STR #10010\nSTR #10011\nAND-NOT #10012\nOR-STR\nOUT-NOT #20010");
    let r = g.trace("#20010", Direction::Backward, limits());
    for logic in [Logic::Or, Logic::And, Logic::Not] {
        assert!(r.nodes.iter().any(|&id| matches!(&g.nodes()[id].kind, NodeKind::Expression{logic: l,..} if *l == logic)));
    }
    assert_eq!(g.writers("#20010")[0].relation, Relation::InvertedWrite);
    assert_eq!(g.writers("#20010")[0].source.line, 8);
    assert!(g.edges().iter().any(|e| e.from == g.signal("#10012").unwrap() && e.source.line == 6));
}
#[test]
fn te_a03_control_data_and_latch_are_distinct() {
    let g = graph("STR #10010\nMOV M001,M002\nSTR #10011\nSET #70010\nSTR #10012\nRST #70010");
    let w = g.writers("m002")[0];
    assert!(g.edges().iter().any(|e| e.to == w.from && e.relation == Relation::Control));
    assert!(g.edges().iter().any(|e| e.to == w.from && e.relation == Relation::Data && Some(e.from) == g.signal("M1")));
    assert!(g.edges().iter().any(|e| e.to == w.from && e.relation == Relation::Retained));
    let writes = g.writers("#70010");
    assert_eq!(writes.iter().map(|e| e.relation).collect::<Vec<_>>(), vec![Relation::Set, Relation::ResetLatch]);
    assert!(writes.iter().all(|e| e.certainty == Certainty::Potential));
}
#[test]
fn te_a04_group_block_and_move_lanes() {
    let g = graph("GSTR #10310\nGOUT #20310\nSTR #70000\nBMOV #10010,2,#20010\nSTR #70001\nBMOV M010,4,M020\nSTR #70002\nMOV W#30010,W#40010\nSTR #70003\nMOV #50010,#60010");
    for (a,b) in [("#10313","#20313"),("#10023","#20023"),("M11","M21"),("#30023","#40023"),("#50014","#60014")] {
        assert!(found(&g,a,b), "{a} -> {b}");
    }
    for (a,b) in [("#10313","#20314"),("#10023","#20024"),("M11","M20"),("#30023","#40024"),("#50014","#60015")] {
        assert!(!found(&g,a,b), "false lane path {a} -> {b}");
    }
    let w = g.writers("#20313")[0];
    assert_eq!(w.source.line, 5);
    assert_eq!(w.source.lane, Some(3));
    assert!(g.edges().iter().any(|e| e.to == w.from && e.relation == Relation::Data && e.source.line == 4));
    assert_eq!(g.signal_roots("W#40010").len(),16);
}
#[test]
fn te_a05_stateful_inputs_and_q() {
    let g = graph("STR #10010\nSTR #10011\nCNT M479,250\nOUT #70010\nSTR #10012\nTMR M021,M022\nOUT #70020");
    let cnt = g.nodes().iter().position(|n| matches!(&n.kind, NodeKind::Instruction{opcode,..} if opcode == "CNT")).unwrap();
    let count = g.edges().iter().find(|e| e.to == cnt && e.relation == Relation::Count).unwrap();
    let reset = g.edges().iter().find(|e| e.to == cnt && e.relation == Relation::Reset).unwrap();
    assert_ne!(count.from,reset.from);
    assert!(g.edges().iter().any(|e| e.from == g.signal("#10010").unwrap() && e.to == count.from));
    assert!(g.edges().iter().any(|e| e.from == g.signal("#10011").unwrap() && e.to == reset.from));
    for (a,state) in [("#70010",State::CounterZero),("#70020",State::TimerElapsed)] {
        let w = g.writers(a)[0];
        let gate = g.edges().iter().find(|e| e.to == w.from && e.relation == Relation::Control).unwrap();
        assert!(matches!(&g.nodes()[gate.from].kind,NodeKind::State(s) if *s == state));
    }
    assert!(found(&g,"M22","#70020"));
    assert!(found(&g,"#10011","#70010"));
}
#[test]
fn te_a06_flags_and_arithmetic() {
    let g = graph("STR #10010\nADD M001,M002,M003\nSTR #10011\nMUL M004,M005,M006");
    assert!(found(&g,"M1","M3"));
    assert!(found(&g,"M4","M7"));
    let carry = g.writers("#51400");
    assert_eq!(carry.len(),2);
    assert_eq!(carry[0].relation,Relation::Implicit(FlagEffect::Calculated));
    assert_eq!(carry[1].relation,Relation::Implicit(FlagEffect::Cleared));
    assert!(!found(&g,"M4","#51400"), "cleared flag is not arithmetic output data");
    assert!(found(&g,"M1","#51400"));
    let u = Graph::build(&parse("STR #10010\nADD M001,M002,M003"), Profile::Unspecified);
    assert!(u.writers("#51400").is_empty());
    assert!(u.trace("M3",Direction::Backward,limits()).incomplete());
}
#[test]
fn te_a07_multiple_writers_in_source_order() {
    let g = graph("STR #10010\nOUT #70010\nSTR #70010\nOUT #20010\nSTR #10011\nOUT #70010");
    let w = g.writers("#70010");
    assert_eq!(w.iter().map(|e| e.source.line).collect::<Vec<_>>(),vec![5,9]);
    let r = g.trace("#20010",Direction::Backward,limits());
    assert!(contains(&g,&r,"#10010") && contains(&g,&r,"#10011"));
}
#[test]
fn te_a08_cycles_and_self_hold() {
    let g = graph("STR #70010\nOUT #70011\nSTR #70011\nOUT #70010\nSTR #70020\nOUT #70020");
    let r = g.trace("#70010",Direction::Both,limits());
    assert_eq!(r.cycles.len(),1);
    assert!(r.cycles[0].contains(&g.signal("#70011").unwrap()));
    assert_eq!(g.trace("#70020",Direction::Forward,limits()).cycles.len(),1);
    assert!(g.diagnostics().is_empty());
}
#[test]
fn te_a09_exact_provenance_and_determinism() {
    let p = parse("STR #10010\nAND #10010\nOUT #70010\nGSTR #10310\nGOUT #20310");
    let g = Graph::build(&p,Profile::Yrc1000);
    for e in g.edges() {
        let r = p.sections[e.source.section].rungs.iter().find(|r|r.index == e.source.network).unwrap();
        assert!(r.instrs.iter().any(|i|i.line == e.source.line),"{e:?}");
    }
    let leaf_lines: Vec<_> = g.edges().iter().filter(|e|Some(e.from)==g.signal("#10010")).map(|e|e.source.line).collect();
    assert_eq!(leaf_lines,vec![4,5]);
    let h=Graph::build(&p,Profile::Yrc1000);
    assert_eq!(g.nodes(),h.nodes()); assert_eq!(g.edges(),h.edges());
}
#[test]
fn te_a10_unknown_and_potential_boundaries() {
    let g = graph("STR #10010\nOUT #70010\nSTR #10011\nUNKNOWN M001\nSTR #10012\nOUT #70020");
    assert!(!g.diagnostics().is_empty());
    assert!(g.trace("#70010",Direction::Backward,limits()).boundaries.contains(&Boundary::IncompleteModel));
    assert!(matches!(g.path("#10010","#70020",limits()).path,PathStatus::Indeterminate));
    let mixed = graph("STR #10010\nBMOV M001,3,#20010");
    assert!(matches!(mixed.path("M1","#20010",limits()).path,PathStatus::Found{potential:true,..}));
    assert!(mixed.trace("#20010",Direction::Backward,limits()).incomplete());
    assert!(g.trace("#99990",Direction::Both,limits()).boundaries.contains(&Boundary::MissingRoot("#99990".into())));
}
#[test]
fn te_a11_budgets_and_word_roots() {
    let g=graph("STR #10010\nOUT #70010\nSTR #70010\nOUT #70020\nSTR #70020\nOUT #20010");
    let r=g.trace("#10010",Direction::Forward,Limits{depth:1,nodes:100});
    assert!(r.boundaries.contains(&Boundary::DepthLimit));
    assert!(!contains(&g,&r,"#20010"));
    let r=g.trace("#10010",Direction::Both,Limits{depth:10,nodes:1});
    assert_eq!(r.nodes.len(),1); assert!(r.boundaries.contains(&Boundary::NodeLimit));
    assert!(matches!(g.path("#10010","#20010",Limits{depth:1,nodes:100}).path,PathStatus::Indeterminate));
    let r=g.trace("W#10010",Direction::Backward,limits());
    assert!(r.boundaries.contains(&Boundary::PartialWord("W#10010".into())));
}
#[test]
fn te_a12_read_only_demo_and_explicit_xref() {
    let p=parser::parse(include_str!("../samples/demo.lst"));
    let before=p.clone();
    let before_index=Index::build(&p);
    let g=Graph::build(&p,Profile::Yrc1000);
    assert_eq!(p,before);
    assert_eq!(Index::build(&p).len(),before_index.len());
    assert!(cioprg_ladder::check::roundtrip(&p).ok());
    assert_eq!(g.writers("#51400").len(),cioprg_ladder::signals::implicit_arithmetic_writes(&p).iter().filter(|e|e.addr=="#51400").count());
    assert_eq!(p.rung_count(),15);
}

#[test]
fn bytewise_operations_preserve_corresponding_lanes() {
    for op in ["WAND", "WOR", "WXOR", "WNOT"] {
        let args = if op == "WNOT" { "#10010,#30010" } else { "#10010,#20010,#30010" };
        let g = graph(&format!("STR #70010\n{op} {args}"));
        assert!(matches!(g.path("#10013", "#30013", limits()).path, PathStatus::Found { potential:false, .. }));
        assert!(!found(&g, "#10013", "#30014"));
        assert!(found(&g, "#70010", "#30014"));
        let w = g.writers("#30013")[0];
        assert_eq!(w.source.lane, Some(3));
        if op != "WNOT" {
            assert!(found(&g, "#20013", "#30013"));
            assert!(!found(&g, "#20013", "#30014"));
        }
    }
    let mixed = graph("STR #70010\nWAND M001,#20010,#30010");
    assert!(matches!(mixed.path("M001","#30013",limits()).path, PathStatus::Found { potential:true, .. }));
}

#[test]
#[ignore = "local production input; set TRACE_CIO_FILE, never commit the listing"]
fn trace_local_listing_coverage() {
    use cioprg_ladder::{instr::Role, signals::Kind};
    use std::collections::BTreeSet;
    let file = std::env::var_os("TRACE_CIO_FILE").expect("TRACE_CIO_FILE must name a local listing");
    let text = std::fs::read_to_string(file).unwrap();
    let p = parser::parse(&text);
    let index = Index::build(&p);
    let g = Graph::build(&p, Profile::Yrc1000);
    assert!(p.warnings.is_empty(), "{:?}", p.warnings);
    assert!(index.warnings.is_empty(), "{:?}", index.warnings);
    assert!(cioprg_ladder::check::roundtrip(&p).ok());
    assert!(cioprg_ladder::check::stateful_boundaries(&p).findings.is_empty());

    let mut reads = BTreeSet::new();
    let mut writes = BTreeSet::new();
    for edge in g.edges() {
        let rung = p.sections[edge.source.section].rungs.iter()
            .find(|r| r.index == edge.source.network).unwrap();
        assert!(rung.instrs.iter().any(|i| i.line == edge.source.line), "{edge:?}");
        reads.insert((edge.from, edge.source.line));
        writes.insert((edge.to, edge.source.line));
    }
    let mut checked = 0;
    for signal in index.iter() {
        // Word aliases have separate bit roots. Check constituent indexed bits.
        if signal.kind == Kind::Word { continue; }
        let node = g.signal(&signal.addr).expect("indexed signal missing from TRACE");
        for use_ in &signal.uses {
            let key = (node, use_.line);
            if use_.role != Role::Write {
                assert!(reads.contains(&key), "missing read {} line {}", signal.addr, use_.line);
                checked += 1;
            }
            if use_.role != Role::Read {
                assert!(writes.contains(&key), "missing write {} line {}", signal.addr, use_.line);
                checked += 1;
            }
        }
    }
    println!("{} networks, {} instructions, {} nodes, {} edges, {} indexed uses checked, {} semantic diagnostics",
             p.rung_count(), p.instr_count(), g.nodes().len(), g.edges().len(), checked, g.diagnostics().len());
}
