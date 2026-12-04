//! Behaviour of the parser and the rung builder on a small, hand-written listing.

use cioprg_ladder::model::{Expr, Out};
use cioprg_ladder::{check, parser, selftest};

const DEMO: &str = include_str!("../samples/demo.lst");

fn program() -> cioprg_ladder::Program {
    parser::parse(DEMO)
}

#[test]
fn header_is_read() {
    let p = program();
    assert_eq!(p.header.magic, "/CIOPRG YAS");
    assert_eq!(p.header.name, "DEMO");
    assert_eq!(p.header.attr, "SC");
    assert_eq!(p.header.key, "0");
    assert_eq!(p.header.preamble.len(), 2);
}

#[test]
fn sections_and_rung_counts() {
    let p = program();
    assert_eq!(p.sections.len(), 2);
    assert_eq!(p.sections[0].title, "PART 1");
    assert_eq!(p.sections[0].rungs.len(), 10);
    // PART 2: CNT, CNT + OUT, TMR + OUT, GRP + MOV, OUT-NOT.
    assert_eq!(p.sections[1].rungs.len(), 5);
    assert!(p.warnings.is_empty(), "{:?}", p.warnings);
}

#[test]
fn simple_rung() {
    let p = program();
    let r = &p.sections[0].rungs[0];
    assert_eq!(r.cond, Some(Expr::Bit(cioprg_ladder::BitRef::new("#10010"), false)));
    match &r.out {
        Out::Coil { bit, negated, .. } => {
            assert_eq!(bit.addr, "20010");
            assert!(!negated);
        }
        other => panic!("ожидалась катушка, получено {:?}", other),
    }
}

#[test]
fn negated_contact_and_coil() {
    let p = program();
    assert_eq!(
        p.sections[0].rungs[1].cond,
        Some(Expr::Bit(cioprg_ladder::BitRef::new("#10011"), true))
    );
    let last = p.sections[1].rungs.last().unwrap();
    match &last.out {
        Out::Coil { negated, .. } => assert!(negated),
        other => panic!("ожидалась катушка, получено {:?}", other),
    }
}

#[test]
fn parallel_group_is_one_or() {
    let p = program();
    let r = &p.sections[0].rungs[3];
    // (10010 AND 10011) OR (10020 AND-NOT 10021), THEN AND 10030
    match r.cond.as_ref().unwrap() {
        Expr::And(parts) => {
            assert_eq!(parts.len(), 2);
            match &parts[0] {
                Expr::Or(branches) => assert_eq!(branches.len(), 2),
                other => panic!("ожидалась параллельная ветка, получено {:?}", other),
            }
        }
        other => panic!("ожидался последовательный блок, получено {:?}", other),
    }
}

#[test]
fn counter_then_coil_uses_completion_in_one_network() {
    let p = program();
    let counter = &p.sections[1].rungs[1];
    assert_eq!(counter.out.op(), "CNT");
    assert_eq!(
        counter.cond,
        Some(Expr::Bit(cioprg_ladder::BitRef::new("#10040"), false))
    );
    assert_eq!(
        counter.counter_reset.as_ref().unwrap().condition,
        Expr::Bit(cioprg_ladder::BitRef::new("#10041"), false)
    );
    assert_eq!(counter.stateful_result(), Some(cioprg_ladder::model::StatefulResult::CounterZero));
    assert_eq!(counter.outputs().map(|o|o.op()).collect::<Vec<_>>(), vec!["CNT", "OUT"]);
    assert!(matches!(&counter.extra[0], Out::Coil { bit, .. } if bit.addr == "20041"));
    assert_eq!(p.sections[1].rungs[2].out.op(), "TMR");
    assert!(check::stateful_boundaries(&p).findings.is_empty());
}

#[test]
fn unconditional_function_has_no_condition() {
    let p = program();
    // GSTR + GOUT сворачиваются в один блок GRP без условия
    let grp = p
        .sections
        .iter()
        .flat_map(|s| s.rungs.iter())
        .find(|r| r.out.op() == "GRP")
        .unwrap();
    assert!(grp.cond.is_none());
}

#[test]
fn roundtrip_and_selftest_pass() {
    let p = program();
    assert!(p.warnings.is_empty(), "{:?}", p.warnings);
    assert!(check::roundtrip(&p).ok());
    let checked = selftest::run(&p, 64).expect("дерево должно совпадать со списком");
    assert!(checked > 0);
}

#[test]
fn ascii_and_svg_are_produced() {
    let p = program();
    let text = cioprg_ladder::ascii::program_ascii(&p);
    assert!(text.contains("|#10010|"));
    assert!(text.contains("-( #20010 )"));
    let svg = cioprg_ladder::svg::rung_svg(&p.sections[0].rungs[3]);
    assert!(svg.starts_with("<svg"));
    assert!(svg.contains("data-sig=\"10020\""));
}

#[test]
fn search_finds_by_address_and_by_instruction() {
    let p = program();
    let hit = |q: &str| {
        p.rungs()
            .filter(|r| r.search_text().contains(q))
            .count()
    };
    assert_eq!(hit("#10010"), 4);
    assert_eq!(hit("mov"), 4);
}
