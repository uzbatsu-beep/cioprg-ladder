use cioprg_ladder::{compare, impact::{self, Scope, Impact}, parser, trace::{Graph, Limits, Profile}};
fn parse(body:&str)->cioprg_ladder::Program{
    parser::parse(&format!("/CIOPRG YAS\n//NAME TEST\nPART 1\n{body}\nEND\n"))
}
fn run(a:&str,b:&str,scope:Scope,limits:Limits)->Impact{
    let a=parse(a);let b=parse(b);
    let c=compare::compare(&a,&b,Profile::Yrc1000);
    impact::analyze(&c,&Graph::build(&a,Profile::Yrc1000),&Graph::build(&b,Profile::Yrc1000),scope,limits).unwrap()
}
fn limits()->Limits{Limits{depth:6,nodes:250}}
#[test]
fn ci_a01_modified_writer_transitive_and_context_not_seed(){
    let a="STR #10010\nOUT #70010\nSTR #70010\nOUT #20010\nSTR #20010\nOUT #20011\nSTR #10010\nOUT #20012";
    let b=a.replacen("STR #10010","STR-NOT #10010",1);
    let r=run(a,&b,Scope::All,limits());
    assert_eq!(r.roots.iter().cloned().collect::<Vec<_>>(),vec!["#70010"]);
    for side in [&r.before,&r.after]{
        assert!(side.reads.contains_key("#10010"));
        assert!(!side.reached.contains_key("#10010"));
        assert!(!side.reached.contains_key("#20012"));
        assert_eq!(side.reached["#20011"].depth,2);
        assert_eq!(side.reached["#20011"].signals,vec!["#70010","#20010","#20011"]);
        assert_eq!(side.reached["#20011"].last_source().unwrap().line,9);
    }
}
#[test]
fn ci_a02_removed_writer_still_read_in_candidate(){
    let a="STR #10010\nOUT #70010\nSTR #70010\nOUT #20010";
    let b="STR #70010\nOUT #20010";
    let r=run(a,b,Scope::All,limits());
    assert!(r.before.writes.contains_key("#70010"));
    assert!(!r.after.writes.contains_key("#70010"));
    assert_eq!(r.after.reached["#20010"].depth,1);
    assert!(!r.after.absent_roots.contains("#70010"));
}
#[test]
fn ci_a03_added_root_absence_not_limit(){
    let r=run("STR #10010\nOUT #20010","STR #10010\nOUT #20010\nSTR #10011\nOUT #20011",Scope::All,limits());
    assert!(r.before.absent_roots.contains("#20011"));
    assert!(!r.before.excluded_roots.contains("#20011"));
    assert!(!r.incomplete());
}
#[test]
fn ci_a04_graphs_do_not_mix(){
    let a="STR #10010\nOUT #70010\nSTR #70010\nOUT #70011";
    let b="STR-NOT #10010\nOUT #70010\nSTR #70020\nOUT #20010";
    let r=run(a,b,Scope::Network{section:0,network:0},limits());
    assert!(r.before.reached.contains_key("#70011"));
    assert!(!r.after.reached.contains_key("#70011"));
    assert!(!r.after.reached.contains_key("#20010"));
}
#[test]
fn ci_a05_depth_and_shared_budget(){
    let a="STR #10010\nOUT #70010\nSTR #70010\nOUT #20010\nSTR #20010\nOUT #20011";
    let b=a.replacen("STR #10010","STR-NOT #10010",1);
    let r=run(a,&b,Scope::All,Limits{depth:1,nodes:250});
    assert!(r.before.boundaries.contains("DepthLimit"));
    assert!(r.before.reached.contains_key("#20010"));
    assert!(!r.before.reached.contains_key("#20011"));
    let r=run(a,&b,Scope::All,Limits{depth:6,nodes:1});
    assert_eq!(r.before.visited_nodes,1);
    assert!(r.before.boundaries.contains("NodeLimit"));
    assert!(r.incomplete());
    let r=run("STR #10010\nOUT #20010","STR #10010\nOUT #20011",Scope::All,Limits{depth:2,nodes:1});
    assert_eq!(r.roots.len(),2);
    // Roots occur on different sides, not falsely charged to both.
    assert!(r.before.excluded_roots.is_empty());
    assert!(r.after.excluded_roots.is_empty());
}
#[test]
fn ci_a06_many_roots_hard_node_limit(){
    let a="STR #10010\nOUT #20010\nSTR #10011\nOUT #20011";
    let b="STR-NOT #10010\nOUT #20010\nSTR-NOT #10011\nOUT #20011";
    let r=run(a,b,Scope::All,Limits{depth:5,nodes:1});
    for side in [&r.before,&r.after]{
        assert_eq!(side.visited_nodes,1);
        assert_eq!(side.excluded_roots.len(),1);
        assert!(side.incomplete);
        assert_eq!(side.writes.len(),2); // origin evidence is never discarded
    }
}
#[test]
fn ci_a07_feedback_and_stateful_potential(){
    let a="STR #10010\nSET #70010\nSTR #70010\nSET #70011\nSTR #70011\nOUT #70010";
    let b=a.replacen("STR #10010","STR-NOT #10010",1);
    let r=run(a,&b,Scope::All,limits());
    assert!(r.before.cycles>0);
    assert!(r.before.reached["#70011"].potential());
}
#[test]
fn ci_a08_implicit_flag_roots_and_lane_precision(){
    let a="STR #10010\nADD M001,M002,M003\nSTR #51400\nOUT #20010";
    let b=a.replacen("M001","M004",1);
    let r=run(a,&b,Scope::All,limits());
    assert!(r.before.writes["#51400"].iter().any(|o|o.implicit));
    assert!(r.before.reached.contains_key("#20010"));
    let a="STR #10010\nOUT #10310\nGSTR #10310\nGOUT #20310";
    let b=a.replacen("STR #10010","STR-NOT #10010",1);
    let r=run(a,&b,Scope::All,limits());
    assert!(r.before.reached.contains_key("#20310"));
    assert!(!r.before.reached.contains_key("#20311"));
}
#[test]
fn ci_a09_identical_notes_only_and_reorder(){
    let a="// old\nSTR #10010\nOUT #20010";
    let b=a.replace("old","new");
    let r=run(a,&b,Scope::All,limits());assert!(r.roots.is_empty());assert!(!r.incomplete());
    let a="STR #10010\nOUT #20010\nSTR #10011\nOUT #20011";
    let b="STR #10011\nOUT #20011\nSTR #10010\nOUT #20010";
    let r=run(a,b,Scope::All,limits());assert_eq!(r.roots.len(),2);
    assert!(r.before.writes.values().flatten().all(|o|o.reordered));
}
#[test]
fn ci_a10_metadata_and_unknown_and_ambiguity(){
    let a=parse("STR #10010\nOUT #20010");
    let mut b=a.clone();b.header.name="NEW".into();
    let c=compare::compare(&a,&b,Profile::Yrc1000);
    let r=impact::analyze(&c,&Graph::build(&a,Profile::Yrc1000),&Graph::build(&b,Profile::Yrc1000),Scope::All,limits()).unwrap();
    assert!(r.incomplete());assert!(r.roots.is_empty());
    let r=run("STR #10010\nBOGUS M001","STR #10010\nBOGUS M002",Scope::All,limits());
    assert!(r.incomplete());assert!(!r.before.diagnostics.is_empty());
    let a="STR #10010\nOUT #20010\nSTR #10011\nOUT #20010";
    let b="STR #10012\nOUT #20010\nSTR #10013\nOUT #20010";
    let r=run(a,b,Scope::All,limits());
    assert!(r.incomplete());assert_eq!(r.before.writes["#20010"].len(),2);
}
#[test]
fn ci_a11_report_deterministic_and_scope(){
    let a="STR #10010\nOUT #70010\nSTR #70010\nOUT #20010";
    let b=a.replacen("STR #10010","STR-NOT #10010",1);
    let r=run(a,&b,Scope::All,limits());
    let text=impact::report(&r,"baseline","candidate");
    assert!(text.contains("Changed write #70010"));
    assert!(text.contains("Reached #20010: depth=1 witness=#70010 -> #20010"));
    assert!(text.contains("Read context #10010"));
    assert_eq!(text,impact::report(&run(a,&b,Scope::All,limits()),"baseline","candidate"));
    let r=run(a,&b,Scope::Network{section:0,network:1},limits());
    assert!(r.roots.is_empty());
}
#[test]
fn ci_a12_cli_exit_codes_and_validation(){
    let root=std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let a=root.join("samples/timer.lst");
    let b=root.join("samples/demo.lst");
    let cmd=env!("CARGO_BIN_EXE_ladder");
    let output=std::process::Command::new(cmd).arg("impact").arg(&a).arg(&a).output().unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("roots=0"));
    let output=std::process::Command::new(cmd).arg("impact").arg(&a).arg(&b).output().unwrap();
    assert_eq!(output.status.code(),Some(1));
    assert!(String::from_utf8_lossy(&output.stdout).contains("REVIEW REQUIRED"));
    let output=std::process::Command::new(cmd).arg("impact").arg(&a).arg(&a).args(["--nodes","0"]).output().unwrap();
    assert_eq!(output.status.code(),Some(2));
}
#[test]
fn ci_a13_reordered_section_and_source_order(){
    let a=parser::parse("/CIOPRG YAS\nPART 1\nSTR #10010\nOUT #20010\nSTR #10011\nOUT #20010\nEND\nPART 2\nSTR #10012\nOUT #20012\nEND\n");
    let b=parser::parse("/CIOPRG YAS\nPART 2\nSTR #10012\nOUT #20012\nEND\nPART 1\nSTR #10011\nOUT #20010\nSTR #10010\nOUT #20010\nEND\n");
    let c=compare::compare(&a,&b,Profile::Yrc1000);
    let r=impact::analyze(&c,&Graph::build(&a,Profile::Yrc1000),&Graph::build(&b,Profile::Yrc1000),Scope::All,limits()).unwrap();
    assert_eq!(r.roots.len(),2);
    assert!(r.after.writes["#20010"].windows(2).all(|v|v[0].location<v[1].location));
    assert!(r.after.writes["#20012"][0].reordered);
}
#[test]
fn ci_a14_invalid_scope_and_profile(){
    let a=parse("STR #10010\nOUT #20010");
    let c=compare::compare(&a,&a,Profile::Yrc1000);
    let g=Graph::build(&a,Profile::Yrc1000);
    let unknown=Graph::build(&a,Profile::Unspecified);
    assert!(impact::analyze(&c,&g,&g,Scope::Network{section:0,network:99},limits()).is_err());
    assert!(impact::analyze(&c,&g,&unknown,Scope::All,limits()).is_err());
}
