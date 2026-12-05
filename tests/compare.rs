use cioprg_ladder::{compare::{compare, Change, MatchKind, Comparison}, parser, trace::Profile};

fn listing(body: &str) -> String {
    format!("/CIOPRG YAS\n//NAME TEST\nPART 1\n{body}\nEND\n")
}
fn diff(a: &str,b: &str) -> Comparison {
    compare(&parser::parse(&listing(a)), &parser::parse(&listing(b)), Profile::Yrc1000)
}
fn count(c: &Comparison,k: Change) -> usize { c.networks().filter(|n| n.change == k).count() }

#[test]
fn ce_a01_identity_and_whitespace() {
    let a = "STR #10010\nOUT #20010";
    let c = diff(a,"STR  #10010\r\n\nOUT   #20010");
    assert_eq!(count(&c,Change::Unchanged),1);
    assert!(!c.incomplete());
    assert!(!c.networks().next().unwrap().reordered);
}
#[test]
fn ce_a02_insert_delete_and_source_coordinates() {
    let c = diff("STR #10010\nOUT #20010\nSTR #10011\nOUT #20011",
        "STR #10012\nOUT #20012\nSTR #10010\nOUT #20010");
    assert_eq!((count(&c,Change::Unchanged),count(&c,Change::Added),count(&c,Change::Removed)),(1,1,1));
    let n = c.networks().find(|n| n.change==Change::Unchanged).unwrap();
    assert_eq!(n.before.as_ref().unwrap().location.line,4);
    assert_eq!(n.after.as_ref().unwrap().location.line,6);
    assert!(!n.reordered);
}
#[test]
fn ce_a03_contact_polarity_and_output_anchor() {
    let c = diff("STR #10010\nOUT #20010","STR-NOT #10010\nOUT #20010");
    let n = c.networks().next().unwrap();
    assert_eq!(n.change,Change::Modified);
    assert_eq!(n.matched_by,Some(MatchKind::Destination));
    assert_eq!(n.before.as_ref().unwrap().access,n.after.as_ref().unwrap().access);
    assert!(n.after.as_ref().unwrap().text.contains("STR-NOT"));
}
#[test]
fn ce_a04_reorder_not_line_shift() {
    let c = diff("STR #10010\nOUT #20010\nSTR #10011\nOUT #20011\nSTR #10012\nOUT #20012",
        "STR #10011\nOUT #20011\nSTR #10010\nOUT #20010\nSTR #10012\nOUT #20012");
    assert_eq!(count(&c,Change::Unchanged),3);
    assert_eq!(c.networks().filter(|n| n.reordered).count(),2);
}
#[test]
fn ce_a05_many_writers_ambiguous() {
    let c = diff("STR #10010\nOUT #20010\nSTR #10011\nOUT #20010",
        "STR #10012\nOUT #20010\nSTR #10013\nOUT #20010");
    assert_eq!(count(&c,Change::Ambiguous),4);
    assert!(c.networks().all(|n| n.before.is_none() || n.after.is_none()));
    assert!(c.incomplete());
}
#[test]
fn ce_a06_identical_duplicate_vs_insert_duplicate() {
    let a = "STR #10010\nOUT #20010\nSTR #10010\nOUT #20010";
    let c = diff(a,a);
    assert_eq!(count(&c,Change::Unchanged),2);
    assert!(!c.incomplete());
    let c = diff(a,&format!("{a}\nSTR #10010\nOUT #20010"));
    assert_eq!(count(&c,Change::Ambiguous),5);
}
#[test]
fn ce_a07_no_implicit_flag_anchor() {
    let c = diff("STR #10010\nADD M001,M002,M003","STR #10010\nADD M001,M002,M004");
    assert_eq!(count(&c,Change::Added),1);
    assert_eq!(count(&c,Change::Removed),1);
    let n = c.networks().next().unwrap().before.as_ref().unwrap();
    assert!(n.access.implicit_writes.contains("#51400"));
    assert!(!n.access.writes.contains("#51400"));
}
#[test]
fn ce_a08_cnt_and_timer_operands() {
    let c = diff("STR #10010\nSTR #10011\nCNT M479,250\nOUT #20010",
        "STR #10010\nSTR-NOT #10011\nCNT M479,200\nOUT #20010");
    let n = c.networks().next().unwrap();
    assert_eq!(n.change,Change::Modified);
    let a = &n.after.as_ref().unwrap().access;
    assert!(a.reads.contains("#10011"));
    assert!(a.writes.contains("M479"));
    assert!(a.writes.contains("#20010"));
}
#[test]
fn ce_a09_group_data_lanes() {
    let c = diff("GSTR #10310\nGOUT #20310","GSTR #10320\nGOUT #20310");
    let n = c.networks().next().unwrap();
    assert_eq!(n.change,Change::Modified);
    let a = &n.after.as_ref().unwrap().access;
    assert!(a.reads.contains("#10327"));
    assert!(a.writes.contains("#20317"));
    assert!(!a.reads.contains("#10317"));
}
#[test]
fn ce_a10_messages_header_and_section_boundary() {
    let a = parser::parse("/CIOPRG YAS\n//NAME A\nPART 1\nSTR #10010\nOUT #20010\nEND\n//MESSAGE1\nold\n");
    let b = parser::parse("/CIOPRG YAS\n//NAME B\nPART 1\nSTR #10010\nOUT #20010\nEND\n//MESSAGE1\nnew\n");
    let c = compare(&a,&b,Profile::Yrc1000);
    assert!(c.header_changed);
    assert_eq!(count(&c,Change::Unchanged),1);
    assert!(c.sections.iter().any(|s| s.messages_changed));
}
#[test]
fn ce_a11_unknown_and_partial_are_not_complete() {
    let c = diff("STR #10010\nBOGUS M001","STR #10010\nBOGUS M002");
    assert!(c.incomplete());
    assert!(!c.after_diagnostics.is_empty());
    let c = diff("STR #10010\nCNT M479,250","STR #10010\nCNT M479,250");
    assert!(c.incomplete());
}
#[test]
fn ce_a12_notes_separate_and_no_mutation() {
    let a = parser::parse(&listing("// first\nSTR #10010\nOUT #20010"));
    let b = parser::parse(&listing("// second\nSTR #10010\nOUT #20010"));
    let a0=a.clone(); let b0=b.clone();
    let c=compare(&a,&b,Profile::Yrc1000);
    let n=c.networks().next().unwrap();
    assert_eq!(n.change,Change::Unchanged);
    assert!(n.notes_changed);
    assert_eq!(a,a0); assert_eq!(b,b0);
}
#[test]
fn ce_a13_section_identity_and_order() {
    let a=parser::parse("/CIOPRG YAS\nPART 1\nSTR #10010\nOUT #20010\nEND\nPART 2\nSTR #10011\nOUT #20011\nEND\n");
    let b=parser::parse("/CIOPRG YAS\nPART 2\nSTR #10011\nOUT #20011\nEND\nPART 1\nSTR #10010\nOUT #20010\nEND\n");
    let c=compare(&a,&b,Profile::Yrc1000);
    assert_eq!(c.sections.iter().filter(|s| s.reordered).count(),2);
    assert_eq!(count(&c,Change::Unchanged),2);
    assert!(!c.networks().any(|n| n.reordered));
}
#[test]
fn ce_a14_coverage_mismatch_is_explicit() {
    let a = parser::parse(&listing("STR #10010\nOUT #20010"));
    let mut b = a.clone();
    b.source_lines.push((999,"OUT #20011".to_string()));
    let c = compare(&a, &b, Profile::Yrc1000);
    assert!(c.incomplete());
    assert!(c.after_diagnostics.iter().any(|d| d.message.contains("coverage mismatch")));
}
#[test]
fn ce_a15_cli_demo_and_invalid_path() {
    let demo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("samples/demo.lst");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_ladder"))
        .arg("compare").arg(&demo).arg(&demo).output().unwrap();
    assert_eq!(output.status.code(),Some(1)); // demo has an explicitly unconfirmed TMR register type
    let report = String::from_utf8_lossy(&output.stdout);
    assert!(report.contains("Unchanged: 15"));
    assert!(report.contains("Modified: 0"));
    assert!(report.contains("stateful register type not confirmed"));
    assert!(String::from_utf8_lossy(&output.stderr).contains("REVIEW REQUIRED"));
    let positive = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("samples/timer.lst");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_ladder"))
        .arg("compare").arg(&positive).arg(&positive).output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stdout));
    assert!(String::from_utf8_lossy(&output.stdout).contains("COMPARE COMPLETE"));
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_ladder"))
        .arg("compare").arg(&demo).arg(demo.join("not-a-file")).output().unwrap();
    assert_eq!(output.status.code(),Some(2));
}
#[test]
fn ce_a16_duplicate_sections_and_conservation() {
    let a=parser::parse("/CIOPRG YAS\nPART 1\nSTR #10010\nOUT #20010\nEND\nPART 1\nSTR #10011\nOUT #20011\nEND\n");
    let b=parser::parse(&listing("STR #10010\nOUT #20010"));
    let c=compare(&a,&b,Profile::Yrc1000);
    assert!(c.incomplete());
    assert_eq!(c.sections.iter().filter(|s|s.change==Change::Ambiguous).count(),3);
    assert_eq!(c.networks().filter(|n|n.before.is_some()).count(),a.rung_count());
    assert_eq!(c.networks().filter(|n|n.after.is_some()).count(),b.rung_count());
}
