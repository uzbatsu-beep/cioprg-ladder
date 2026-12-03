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
