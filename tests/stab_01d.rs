use cioprg_ladder::{parser,search::{self,HitKind},signals::Index,html};
fn p()->cioprg_ladder::model::Program{
 parser::parse("/CIOPRG YAS\n//NAME TEST\nPART 1\nSTR #10010\nAND #10010\nMOV 10010,M001\nSTR #10011\nBMOV #10010,2,#20010\nSTR #10012\nMOV M001,M002\nEND\n")
}
#[test]
fn exact_modes_and_covered_address(){
 let p=p();let i=Index::build(&p);
 assert_eq!(search::run(&p,&i,"addr:10010").len(),3);
 assert_eq!(search::run(&p,&i,"read:#10010").len(),3);
 assert!(search::run(&p,&i,"write:#10010").is_empty());
 let h=search::run(&p,&i,"write:#20027");
 assert_eq!(h.len(),1);assert_eq!(h[0].line,8);assert_eq!(h[0].kind,HitKind::Write);
 assert!(search::run(&p,&i,"addr:#10018").is_empty());
 assert!(search::run(&p,&i,"#10018").is_empty());
 assert_eq!(search::run(&p,&i,"op:MOV").len(),2);
 assert_eq!(search::run(&p,&i,"text:10010").len(),4);
}
#[test]
fn cli_terms_intersect_by_rung(){
 let p=p();let i=Index::build(&p);
 let h=search::run_all(&p,&i,&["op:MOV".into(),"write:M001".into()]);
 assert_eq!(h.len(),2);assert!(h.iter().all(|h|h.rung==1&&h.line==6));
}
#[test]
fn html_exports_semantic_index_not_substring(){
 let p=p();let h=html::render(&p,"test.lst");
 assert!(h.contains("data-write=\"20010 20011 20012 20013 20014 20015 20016 20017 20020 20021 20022 20023 20024 20025 20026 20027\""));
 assert!(h.contains("data-addr=\"10010 M1\""));
 assert!(h.contains("data-known="));
 assert!(h.contains("data-op=\"STR AND MOV\""));
}
#[test]
fn cli_uses_exact_index(){
 let p=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("samples/demo.lst");
 let result=std::process::Command::new(env!("CARGO_BIN_EXE_ladder")).arg("find").arg(p).arg("write:M010").output().unwrap();
 assert!(result.status.success());let s=String::from_utf8(result.stdout).unwrap();
 assert!(s.contains("совпадений: 1 · сетей: 1"),"{s}");
 assert!(s.contains("запись"));
}

#[test]
fn cli_help_contains_quoted_search_example() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_ladder"))
        .arg("--help").output().unwrap();
    assert!(output.status.success());
    let help = String::from_utf8(output.stdout).unwrap();
    assert!(help.contains("ladder find CIOPRG.LST \"text:65535\""));
}

#[test]
fn html_exports_canonical_keys_for_all_address_modes() {
    // Leading zero aliases, word/bit separation and covered bits.
    let p = parser::parse("/CIOPRG YAS\n//NAME TEST\nPART 1\nSTR #00100\nMOV W#30010,M001\nSTR #10010\nMOV M1,M002\nEND\n");
    let index = Index::build(&p);
    assert!(p.warnings.is_empty(), "{:?}", p.warnings);
    assert!(index.warnings.is_empty(), "{:?}", index.warnings);
    let page = html::render(&p, "canonical.lst");
    // data-text may contain newlines; inspect complete opening tags, not lines.
    let cards: Vec<_> = page.split("<article class=\"rung\"").skip(1)
        .map(|part| part.split_once('>').unwrap().0).collect();
    assert_eq!(cards.len(), 2);
    for (query, attr, key) in [
        ("addr:#00100", "data-addr", "00100"),
        ("addr:100", "data-addr", "00100"),
        ("read:W#30010", "data-read", "W30010"),
        ("read:W30010", "data-read", "W30010"),
        ("read:#30027", "data-read", "30027"),
        ("write:M001", "data-write", "M1"),
        ("write:M1", "data-write", "M1"),
        ("read:M001", "data-read", "M1"),
        ("write:M002", "data-write", "M2"),
        ("addr:M003", "data-addr", "M3"),
    ] {
        let expected: std::collections::BTreeSet<_> = search::run(&p, &index, query)
            .iter().map(|hit| hit.rung).collect();
        let prefix = format!("{attr}=\"");
        let actual: std::collections::BTreeSet<_> = cards.iter().enumerate()
            .filter(|(_, card)| card.split_once(prefix.as_str()).unwrap().1
                .split_once('"').unwrap().0.split_whitespace().any(|v| v == key))
            .map(|(n, _)| n + 1).collect();
        assert_eq!(actual, expected, "{query}: {cards:?}");
    }
    assert!(cards[0].contains("data-write=\"M1\""));
    assert!(cards[1].contains("data-write=\"M2\""));
}
