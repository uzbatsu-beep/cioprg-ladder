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
