use cioprg_ladder::{project::{File,Link},project_report::{build,Request,Selection,Status},trace::Limits};
use std::{fs,path::PathBuf,sync::atomic::{AtomicU64,Ordering}};
const B:&[u8]=b"/CIOPRG YAS\nPART 1\nSTR #10010\nOUT #20010\nSTR #20010\nOUT #30010\nEND\n";
const A:&[u8]=b"/CIOPRG YAS\nPART 1\nSTR #10011\nOUT #20010\nSTR #20010\nOUT #30010\nEND\n";
struct Fixture(PathBuf);
impl Fixture{
    fn new()->Self{
        static ID:AtomicU64=AtomicU64::new(0);
        loop{
            let p=std::env::temp_dir().join(format!("cio-report-{}-{}",std::process::id(),ID.fetch_add(1,Ordering::Relaxed)));
            match fs::create_dir(&p){Ok(())=>return Self(p),Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>continue,Err(e)=>panic!("{e}")}
        }
    }
    fn listing(&self,name:&str,bytes:&[u8])->PathBuf{let p=self.0.join(name);fs::write(&p,bytes).unwrap();p}
    fn pair(&self)->(File,u64,u64,u64){
        let mut f=File::new(&self.0.join("project.cioworkspace"),"Участок 1".into()).unwrap();
        let r=f.project.add_robot("GP180".into(),"YRC1000".into()).unwrap();
        let b=f.add_revision(r,"Baseline".into(),"До".into(),&self.listing("before.lst",B)).unwrap();
        let a=f.add_revision(r,"Candidate".into(),"После".into(),&self.listing("after.lst",A)).unwrap();
        f.save().unwrap();(f,r,b,a)
    }
}
impl Drop for Fixture{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
fn report(f:&File,selection:Selection)->cioprg_ladder::project_report::Report{
    build(&f.project,f.path(),&Request{selection,unsaved:f.dirty(),..Request::default()}).unwrap()
}
#[test]
fn wr_a01_overview_readonly_counts_and_duplicates(){
    let t=Fixture::new();let (mut f,r,b,_)=t.pair();
    let copy=t.listing("copy.lst",B);f.add_revision(r,"Copy".into(),"".into(),&copy).unwrap();f.save().unwrap();
    let manifest=fs::read(f.path()).unwrap();let out=report(&f,Selection::Overview);
    assert_eq!(out.robot_count,1);assert_eq!(out.counts[&Status::Match],3);assert_eq!(out.duplicate_groups,1);assert!(!out.review_required);
    assert_eq!(out.analysis_status,"NOT REQUESTED");assert!(out.text.contains("Участок 1"));assert!(out.text.contains(&format!("Revision #{b}")));
    assert_eq!(fs::read(f.path()).unwrap(),manifest);assert_eq!(fs::read(copy).unwrap(),B);
}
#[test]
fn wr_a02_changed_missing_unrecorded_unreadable_distinct(){
    let t=Fixture::new();let (mut f,r,b,a)=t.pair();
    fs::write(f.available_path(b).unwrap(),A).unwrap();fs::remove_file(f.available_path(a).unwrap()).unwrap();
    f.project.add_revision(r,"old".into(),"".into(),Link::Relative("legacy.lst".into())).unwrap();t.listing("legacy.lst",A);
    f.project.add_revision(r,"dir".into(),"".into(),Link::Relative("dir.lst".into())).unwrap();fs::create_dir(t.0.join("dir.lst")).unwrap();
    let out=report(&f,Selection::Overview);
    for s in [Status::Changed,Status::Missing,Status::Unrecorded,Status::Unreadable]{assert_eq!(out.counts[&s],1);}
    assert!(out.review_required);assert!(out.text.contains("Unsaved manifest snapshot: true"));
}
#[test]
fn wr_a03_selected_pair_report_and_trace_provenance(){
    let t=Fixture::new();let(f,_,b,a)=t.pair();
    let out=report(&f,Selection::Pair{before:b,after:a,signal:Some("#20010".into())});
    assert!(out.text.contains("COMPARE: unchanged=1 modified=1"));
    assert!(out.text.contains("COMPARE IMPACT"));assert!(out.text.contains("TRACE BEFORE"));assert!(out.text.contains("TRACE AFTER"));
    assert!(out.text.contains("#10010"));assert!(out.text.contains("#10011"));assert!(out.text.contains("#30010"));
    assert!(out.text.contains("section=1 network=1 L"));assert!(out.text.contains(&format!("baseline #{b}; candidate #{a}")));
    assert!(!out.analysis_status.starts_with("NOT AVAILABLE"));
}
#[test]
fn wr_a04_changed_pair_blocked_and_other_rows_preserved(){
    let t=Fixture::new();let(f,_,b,a)=t.pair();fs::write(f.available_path(a).unwrap(),B).unwrap();
    let out=report(&f,Selection::Pair{before:b,after:a,signal:None});
    assert_eq!(out.rows.len(),2);assert_eq!(out.counts[&Status::Changed],1);
    assert!(out.analysis_status.starts_with("NOT AVAILABLE"));assert!(!out.text.contains("COMPARE IMPACT"));assert!(out.review_required);
}
#[test]
fn wr_a05_invalid_cross_robot_pair_and_limits_rejected(){
    let t=Fixture::new();let(mut f,_,b,_)=t.pair();let r=f.project.add_robot("R2".into(),"".into()).unwrap();
    let a=f.add_revision(r,"copy".into(),"".into(),&t.listing("x.lst",B)).unwrap();
    for (before,after) in [(b,a),(b,b),(b,999)]{
        assert!(build(&f.project,f.path(),&Request{selection:Selection::Pair{before,after,signal:None},..Request::default()}).is_err());
    }
    assert!(build(&f.project,f.path(),&Request{limits:Limits{depth:21,nodes:250},..Request::default()}).is_err());
}
#[test]
fn wr_a06_trace_missing_signal_and_node_limit_visible(){
    let t=Fixture::new();let(f,_,b,_)=t.pair();
    let out=report(&f,Selection::Revision{id:b,signal:"#77777".into()});
    assert!(out.text.contains("MissingRoot"));assert!(out.review_required);
    let out=build(&f.project,f.path(),&Request{selection:Selection::Revision{id:b,signal:"#20010".into()},limits:Limits{depth:2,nodes:1},unsaved:false}).unwrap();
    assert!(out.text.contains("NodeLimit"));assert!(out.review_required);
}
#[test]
fn wr_a07_legacy_capture_not_historical_validation(){
    let t=Fixture::new();let(mut f,r,_,_)=t.pair();t.listing("legacy.lst",B);
    let id=f.project.add_revision(r,"old".into(),"".into(),Link::Relative("legacy.lst".into())).unwrap();f.capture_fingerprint(id).unwrap();f.save().unwrap();
    let out=report(&f,Selection::Revision{id,signal:"#20010".into()});
    assert_eq!(out.legacy_provenance,1);assert!(out.review_required);assert!(out.text.contains("origin=legacy-capture"));assert_eq!(out.analysis_status,"REVIEW REQUIRED");
}
#[test]
fn wr_a08_analysis_size_limit_and_empty_project(){
    let t=Fixture::new();let(mut f,r,_,_)=t.pair();
    let p=t.listing("large.lst",b"");fs::OpenOptions::new().write(true).open(&p).unwrap().set_len(8*1024*1024+1).unwrap();
    let id=f.add_revision(r,"large".into(),"".into(),&p).unwrap();
    let out=report(&f,Selection::Revision{id,signal:"#20010".into()});
    assert!(out.analysis_status.contains("size limit"));assert!(out.review_required);
    let empty=File::new(&t.0.join("empty.cioworkspace"),"Empty".into()).unwrap();let out=report(&empty,Selection::Overview);
    assert!(out.review_required);assert!(out.text.contains("No registered revisions"));
}
#[test]
fn wr_a09_report_snapshot_does_not_relabel_file_changes(){
    let t=Fixture::new();let(f,_,b,_)=t.pair();let out=report(&f,Selection::Overview);
    fs::write(f.available_path(b).unwrap(),A).unwrap();let next=report(&f,Selection::Overview);
    assert_eq!(out.counts[&Status::Match],2);assert_eq!(next.counts[&Status::Changed],1);
    assert!(out.text.contains("Point-in-time observations"));assert!(next.review_required);
}
#[test]
fn wr_a10_overview_count_bound_prioritizes_selected_revision(){
    let t=Fixture::new();let(mut f,r,_,_)=t.pair();
    for i in 0..1001{f.project.add_revision(r,format!("missing {i}"),"".into(),Link::Relative(format!("missing-{i}.lst"))).unwrap();}
    let id=f.add_revision(r,"selected".into(),"".into(),&t.listing("selected.lst",B)).unwrap();
    let out=report(&f,Selection::Revision{id,signal:"#20010".into()});
    assert_eq!(out.rows.len(),1004);assert_eq!(out.counts[&Status::Skipped],4);assert_eq!(out.counts[&Status::Match],3);
    assert!(out.text.contains(&format!("TRACE revision #{id}")));assert!(out.review_required);
}

#[test]
fn fa_01_verified_empty_pair_requires_review_on_either_side() {
    let t=Fixture::new();let(mut f,r,b,a)=t.pair();
    let empty=b"/CIOPRG YAS\nPART 1\nEND\n";
    let e1=f.add_revision(r,"Empty 1".into(),"".into(),&t.listing("empty1.lst",empty)).unwrap();
    let e2=f.add_revision(r,"Empty 2".into(),"".into(),&t.listing("empty2.lst",empty)).unwrap();
    f.save().unwrap();
    for (before,after) in [(e1,e2),(e1,a),(b,e2)] {
        let out=report(&f,Selection::Pair{before,after,signal:None});
        assert!(out.review_required);
        assert_eq!(out.analysis_status,"REVIEW REQUIRED");
        assert!(out.text.contains("No Ladder instructions (empty listing)"));
        assert!(out.text.contains("Status: REVIEW REQUIRED"));
        assert_eq!(out.counts[&Status::Match],4);
    }
}
