//! Консервативные семантические регрессии, без допущений о модели контроллера.
use cioprg_ladder::{parser, signals::{Index, Kind}, search};

fn parse(body: &str) -> cioprg_ladder::model::Program {
    parser::parse(&format!("/CIOPRG YAS\n//NAME TEST\nPART 1\n{body}\nEND\n"))
}
#[test]
fn malformed_group_cannot_bypass_validation() {
    for body in [
        "GSTR #10010\nGOUT #20010,#20020",
        "GSTR #10010\nGOUT #20010,",
        "GSTR #10010\nGOUT #20011",
        "GSTR #10011\nGOUT #20010",
        "GSTR #10010",
        "GOUT #20010",
    ] {
        let p = parse(&format!("{body}\nSTR #10020\nOUT #20030"));
        assert!(p.warnings.iter().any(|w| w.contains("PAR-GRP")), "{body}: {:?}", p.warnings);
        assert_eq!(p.rung_count(), 1, "{body}");
        let i = Index::build(&p);
        assert!(i.get("#20010").is_none(), "{body}");
        assert!(i.get("#20030").is_some());
    }
}
#[test]
fn valid_group_is_unchanged() {
    let p = parse("GSTR #10010\nGOUT #20010");
    assert!(p.warnings.is_empty());
    let i = Index::build(&p);
    assert_eq!(i.len(), 16);
    assert_eq!(i.get("#10017").unwrap().reads(), 1);
    assert_eq!(i.get("#20017").unwrap().writes(), 1);
}
#[test]
fn invalid_bmov_has_no_partial_or_guessed_range() {
    for body in [
        "BMOV #10010,3,#20011",
        "BMOV #10011,3,#20010",
        "BMOV #10010,3,10",
        "BMOV W#10010,3,#20010",
        "BMOV M010,3,T001",
        "BMOV #18446744073709551610,3,#20010",
    ] {
        let p = parse(&format!("STR #70010\n{body}"));
        let i = Index::build(&p);
        assert!(i.warnings.iter().any(|w| w.contains("SIG-BMOV")), "{body}: {:?}",i.warnings);
        assert_eq!(i.len(), 1, "{body}");
        assert!(i.get("#70010").is_some());
    }
}
#[test]
fn bmov_shared_address_preserves_read_and_write() {
    let p = parse("STR #70010\nBMOV #10010,3,#10010");
    let i = Index::build(&p);
    assert!(i.warnings.is_empty());
    assert_eq!(i.len(), 25);
    for base in [10010,10020,10030] {
        for bit in 0..8 {
            let s = i.get(&format!("#{}",base+bit)).unwrap();
            assert_eq!(s.kind,Kind::Bit);
            assert_eq!((s.reads(),s.writes()),(1,1));
        }
    }
}
#[test]
fn word_and_bit_alias_search_uses_index() {
    let p = parse("STR #10010\nMOV W#30010,M001\nSTR #10011\nMOV 10010,M002\nSTR #10012\nOUT #20010");
    let i=Index::build(&p);
    for (a,b) in [("#10010","10010"),("W#30010","W30010"),("w#30010","w30010")] {
        let x=search::run(&p,&i,a);
        let y=search::run(&p,&i,b);
        assert_eq!(x.len(),1);
        assert_eq!(y.len(),x.len());
        assert_eq!(y[0].rung,x[0].rung);
        assert_eq!(y[0].kind,x[0].kind);
    }
}
#[test]
fn invalid_word_does_not_create_word_usage() {
    let p=parse("STR #70010\nMOV W#30035,M010");
    let i=Index::build(&p);
    assert!(!i.warnings.is_empty());
    assert!(i.get("W#30035").is_none());
}
#[test]
fn overflow_mul_destination_not_indexed() {
    let p=parse("STR #70010\nMUL M001,M002,M18446744073709551615");
    let i=Index::build(&p);
    assert!(i.warnings.iter().any(|w|w.contains("SIG-OFFSET")));
    assert!(i.get("M18446744073709551615").is_none());
}

#[test]
fn exact_contact_and_coil_positions() {
    let p = parse("STR #10010\nAND #10010\nOR-NOT #10010\nOUT-NOT #20010");
    let i = Index::build(&p);
    let uses = &i.get("#10010").unwrap().uses;
    assert_eq!(uses.iter().map(|u| (u.line,u.op.as_str())).collect::<Vec<_>>(),
        vec![(4,"STR"),(5,"AND"),(6,"OR-NOT")]);
    let out=&i.get("#20010").unwrap().uses[0];
    assert_eq!((out.line,out.op.as_str()),(7,"OUT-NOT"));
    let hits=search::run(&p,&i,"#10010");
    assert_eq!(hits.iter().map(|h|h.line).collect::<Vec<_>>(),vec![4,5,6]);
    assert_eq!(search::run(&p,&i,"OUT-NOT")[0].line,7);
}
#[test]
fn counter_inputs_retain_original_source_in_one_network() {
    let p=parse("STR #10010\nSTR #10011\nCNT M001,20\nOUT #20010");
    assert!(p.warnings.is_empty(),"{:?}",p.warnings);
    let i=Index::build(&p);
    let a=&i.get("#10010").unwrap().uses[0];
    let b=&i.get("#10011").unwrap().uses[0];
    assert_eq!((a.rung,a.line,a.op.as_str()),(1,4,"STR"));
    assert_eq!((b.rung,b.line,b.op.as_str()),(1,5,"STR"));
    assert_eq!(p.rung_count(),1);
    let r=&p.sections[0].rungs[0];
    assert_eq!(r.line,4);
    assert_eq!(r.stateful_result(),Some(cioprg_ladder::model::StatefulResult::CounterZero));
    assert_eq!(r.extra.len(),1);
    assert_eq!(i.get("#20010").unwrap().uses[0].rung,1);
    assert!(cioprg_ladder::check::stateful_boundaries(&p).findings.is_empty());
    assert!(cioprg_ladder::check::roundtrip(&p).ok());
    assert_eq!(cioprg_ladder::selftest::run(&p,16).unwrap(),32);
}
#[test]
fn group_and_cascade_have_distinct_output_lines() {
    let p=parse("GSTR #10010\nGOUT #20010\nSTR #10020\nTMR M021,20\nOUT #20020");
    let i=Index::build(&p);
    let a=&i.get("#10017").unwrap().uses[0];
    let b=&i.get("#20017").unwrap().uses[0];
    assert_eq!((a.line,a.op.as_str()),(4,"GSTR"));
    assert_eq!((b.line,b.op.as_str()),(5,"GOUT"));
    let out=&i.get("#20020").unwrap().uses[0];
    assert_eq!((out.line,out.op.as_str()),(8,"OUT"));
    assert_eq!(search::run(&p,&i,"GRP")[0].line,4);
    assert_eq!(search::run(&p,&i,"GOUT")[0].line,5);
}
#[test]
fn joined_branches_and_selftest_cover_every_contact() {
    let p=parse("STR #10010\nAND-NOT #10011\nSTR #10012\nOR #10013\nOR-STR\nOUT #20010");
    let i=Index::build(&p);
    for (addr,line,op) in [("#10010",4,"STR"),("#10011",5,"AND-NOT"),("#10012",6,"STR"),("#10013",7,"OR")] {
        let u=&i.get(addr).unwrap().uses[0];
        assert_eq!((u.line,u.op.as_str()),(line,op));
    }
    assert_eq!(cioprg_ladder::selftest::run(&p,64).unwrap(),64);
}
#[test]
fn incomplete_stack_is_explicit_error() {
    for body in ["STR #10010","STR #10010\nSTR #10011\nOUT #20011"] {
        let p=parse(body);
        assert!(p.warnings.iter().any(|w|w.contains("PAR-STACK")),"{:?}",p.warnings);
    }
}
#[test]
fn complexity_limit_recovers_without_invented_output() {
    for body in [
        (0..130).map(|_|"STR #10010").collect::<Vec<_>>().join("\n"),
        format!("STR #10010\n{}",(0..512).map(|_|"AND #10011").collect::<Vec<_>>().join("\n"))
    ] {
        let p=parse(&format!("{body}\nOUT #20010\nSTR #10020\nOUT #20020"));
        let i=Index::build(&p);
        assert!(p.warnings.iter().any(|w|w.contains("PAR-LIMIT")));
        assert!(i.get("#20010").is_none());
        assert!(i.get("#20020").is_some());
    }
}

#[test]
fn nested_counter_inputs_are_independent_and_followed_by_next_network(){
    let p=parse("STR #10010\nSTR #10011\nAND-NOT #10012\nOR-STR\nSTR #10013\nSTR-NOT #10014\nOR-STR\nCNT M001,3\nOUT #20010\nSTR #10015\nOUT #20011");
    assert!(p.warnings.is_empty(),"{:?}",p.warnings);
    assert_eq!(p.rung_count(),2);
    let r=&p.sections[0].rungs[0];
    let count=r.cond.as_ref().unwrap();
    let reset=&r.counter_reset.as_ref().unwrap().condition;
    for bits in 0..32 {
        let value=|a:&cioprg_ladder::BitRef|{let n=a.addr().parse::<usize>().unwrap()-10010; bits & (1<<n)!=0};
        let b=|n| bits & (1<<n)!=0;
        assert_eq!(count.eval(&mut |a|value(a)),b(0)||(b(1)&&!b(2)));
        assert_eq!(reset.eval(&mut |a|value(a)),b(3)||!b(4));
    }
    assert!(cioprg_ladder::check::roundtrip(&p).ok());
    assert!(cioprg_ladder::check::stateful_boundaries(&p).findings.is_empty());
    let layout=cioprg_ladder::layout::layout_rung(r);
    assert!(layout.prims.iter().any(|v|matches!(v,cioprg_ladder::layout::Prim::Box{reset_row:Some(y),..} if *y>=2.0)));
    assert_eq!(layout.prims.iter().filter(|v|matches!(v,cioprg_ladder::layout::Prim::Contact{..})).count(),5);
}
#[test]
fn malformed_counter_does_not_consume_or_invent_output(){
    for body in ["STR #10010\nCNT M001,3","STR #10010\nSTR #10011\nSTR #10012\nCNT M001,3"] {
        let p=parse(&format!("{body}\nOUT #20010\nSTR #10013\nOUT #20011"));
        assert!(p.warnings.iter().any(|w|w.contains("PAR-CNT")));
        let i=Index::build(&p);
        assert!(i.get("#20010").is_none());
        assert!(i.get("#20011").is_some());
        assert!(!cioprg_ladder::check::stateful_boundaries(&p).findings.is_empty());
    }
}
#[test]
fn implicit_flags_are_separate_from_explicit_operands(){
    use cioprg_ladder::signals::{implicit_arithmetic_writes,FlagEffect};
    let p=parse("STR #10010\nADD M001,M002,M003\nSTR #51400\nOUT #20010\nSTR #10011\nSHL M004,1,M005");
    let writes=implicit_arithmetic_writes(&p);
    assert_eq!(writes.len(),6);
    assert_eq!((writes[0].addr,writes[0].line,writes[0].effect),("#51400",5,FlagEffect::Calculated));
    assert_eq!(writes[2].effect,FlagEffect::Cleared);
    assert_eq!(writes[3].line,9);
    let index=Index::build(&p);
    assert_eq!((index.get("#51400").unwrap().reads(),index.get("#51400").unwrap().writes()),(1,0));
}
#[test]
fn independent_boundary_oracle_detects_wrong_model(){
    let mut p=parse("STR #10010\nSTR #10011\nCNT M001,3\nOUT #20010");
    p.sections[0].rungs[0].counter_reset=None;
    assert!(!cioprg_ladder::check::stateful_boundaries(&p).findings.is_empty());
}
