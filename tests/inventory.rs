use cioprg_ladder::{inventory::{scan, Fingerprint, Limits, MAX_FILE_BYTES}, project::{File, FingerprintOrigin, Project, Verification}};
use std::{fs, path::PathBuf, sync::atomic::{AtomicU64,Ordering}};
struct Fixture(PathBuf);
impl Fixture {
    fn new()->Self {
        static ID:AtomicU64=AtomicU64::new(0);
        loop {
            let p=std::env::temp_dir().join(format!("cio-inventory-{}-{}",std::process::id(),ID.fetch_add(1,Ordering::Relaxed)));
            match fs::create_dir(&p){Ok(())=>return Self(p),Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>continue,Err(e)=>panic!("{e}")}
        }
    }
    fn file(&self,name:&str,bytes:&[u8])->PathBuf {
        let p=self.0.join(name); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(&p,bytes).unwrap();p
    }
    fn project(&self)->(File,u64){
        let mut p=File::new(&self.0.join("p.cioworkspace"),"Project".into()).unwrap();
        let r=p.project.add_robot("R1".into(),"YRC1000".into()).unwrap();(p,r)
    }
}
impl Drop for Fixture{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}

#[test]
fn wi_a01_stable_fingerprint_vectors_and_raw_bytes(){
    let f=Fixture::new();
    assert_eq!(Fingerprint::read(&f.file("empty.lst",b"")).unwrap(),Fingerprint{bytes:0,fnv1a64:0xcbf29ce484222325});
    assert_eq!(Fingerprint::read(&f.file("hello.lst",b"hello")).unwrap(),Fingerprint{bytes:5,fnv1a64:0xa430d84680aabd0b});
    assert_ne!(Fingerprint::read(&f.file("a.lst",b"x\n")).unwrap(),Fingerprint::read(&f.file("b.lst",b"x\r\n")).unwrap());
}
#[test]
fn wi_a02_nested_case_insensitive_and_multiple_matches(){
    let f=Fixture::new();
    let a=f.file("A/CIOPRG.LST",b"same");f.file("B/cioprg.lst",b"same");
    f.file("C/CioPrg.Lst",b"different");f.file("D/other.lst",b"same");
    let result=scan(&f.0,Limits::default()).unwrap();
    assert_eq!(result.candidates.len(),3);assert_eq!(result.matching(Fingerprint::read(&a).unwrap()).count(),2);
    assert!(!result.truncated);assert_eq!(result.errors,0);
    assert!(result.candidates.windows(2).all(|w|w[0].path<w[1].path));
    assert_eq!(fs::read(&a).unwrap(),b"same");
}
#[test]
fn wi_a03_scan_limits_and_errors_visible(){
    let f=Fixture::new();f.file("A/CIOPRG.LST",b"1234");f.file("B/CIOPRG.LST",b"5678");
    let r=scan(&f.0,Limits{depth:0,..Limits::default()}).unwrap();assert!(r.truncated);assert!(r.candidates.is_empty());
    let r=scan(&f.0,Limits{entries:1,..Limits::default()}).unwrap();assert!(r.truncated);assert_eq!(r.visited,1);
    let r=scan(&f.0,Limits{candidates:1,..Limits::default()}).unwrap();assert!(r.truncated);assert_eq!(r.candidates.len(),1);
    let r=scan(&f.0,Limits{bytes:3,..Limits::default()}).unwrap();assert!(r.truncated);assert_eq!(r.errors,2);assert_eq!(r.bytes,0);assert!(r.candidates.iter().all(|c|c.fingerprint.is_none()&&c.error.is_some()));
    assert!(scan(&f.0.join("missing"),Limits::default()).is_err());
}
#[test]
fn wi_a04_large_and_non_regular_file_rejected(){
    let f=Fixture::new();let p=f.file("CIOPRG.LST",b"");fs::OpenOptions::new().write(true).open(&p).unwrap().set_len(MAX_FILE_BYTES+1).unwrap();
    assert!(Fingerprint::read(&p).is_err());assert!(Fingerprint::read(&f.0).is_err());
    let r=scan(&f.0,Limits::default()).unwrap();assert_eq!(r.errors,1);assert!(r.candidates[0].fingerprint.is_none());
}
#[test]
fn wi_a05_migration_without_imaginary_provenance(){
    let f=Fixture::new();f.file("a.lst",b"a");
    let path=f.file("p.cioworkspace",b"# cioprg-workspace v1\nproject\t3\tx\nrobot\t1\tr\tYRC1000\nrevision\t2\t1\tv\tnote\trelative\ta.lst\n");
    let original=fs::read(&path).unwrap();let mut p=File::open(&path).unwrap();
    assert!(!p.dirty());assert_eq!(p.project.revision(2).unwrap().fingerprint,None);
    assert!(matches!(p.verify(2).unwrap(),Verification::Unrecorded(_)));
    assert_eq!(fs::read(&path).unwrap(),original);
    p.capture_fingerprint(2).unwrap();assert!(p.dirty());assert!(p.capture_fingerprint(2).is_err());p.save().unwrap();
    let p=File::open(&path).unwrap();assert_eq!(p.project.revision(2).unwrap().fingerprint_origin,Some(FingerprintOrigin::LegacyCapture));assert!(matches!(p.verify(2).unwrap(),Verification::Match(_)));
}
#[test]
fn wi_a06_registered_content_change_blocks_open(){
    let f=Fixture::new();let a=f.file("a.lst",b"old");let (mut p,r)=f.project();
    let id=p.add_revision(r,"v".into(),"note".into(),&a).unwrap();p.save().unwrap();
    let fp=p.project.revision(id).unwrap().fingerprint.unwrap();
    assert_eq!(p.project.revision(id).unwrap().fingerprint_origin,Some(FingerprintOrigin::Registered));
    fs::write(&a,b"new").unwrap();
    assert!(matches!(p.verify(id).unwrap(),Verification::Changed(_)));assert!(p.verified_path(id).is_err());assert!(!p.dirty());
    assert_eq!(p.project.revision(id).unwrap().fingerprint,Some(fp));
    fs::write(&a,b"old").unwrap();assert!(p.verified_path(id).is_ok());
}
#[test]
fn wi_a07_relink_preserves_identity_and_rechecks_stale_candidate(){
    let f=Fixture::new();let a=f.file("A/CIOPRG.LST",b"old");let b=f.file("B/CIOPRG.LST",b"old");
    let (mut p,r)=f.project();let id=p.add_revision(r,"baseline".into(),"note".into(),&a).unwrap();p.save().unwrap();
    let previous=p.project.revision(id).unwrap().clone();fs::remove_file(&a).unwrap();
    let scanned=scan(&f.0,Limits::default()).unwrap();assert_eq!(scanned.matching(previous.fingerprint.unwrap()).count(),1);
    fs::write(&b,b"new").unwrap();assert!(p.relink(id,&b,false).is_err());assert_eq!(p.project.revision(id),Some(&previous));assert!(!p.dirty());
    fs::write(&b,b"old").unwrap();p.relink(id,&b,false).unwrap();let new=p.project.revision(id).unwrap();
    assert_eq!((new.id,new.robot,&new.label,&new.note,new.fingerprint,new.fingerprint_origin),(previous.id,previous.robot,&previous.label,&previous.note,previous.fingerprint,previous.fingerprint_origin));
    assert!(p.dirty());p.save().unwrap();assert!(File::open(p.path()).unwrap().verified_path(id).is_ok());assert_eq!(fs::read(&b).unwrap(),b"old");
}
#[test]
fn wi_a08_unknown_relink_requires_explicit_confirmation(){
    let f=Fixture::new();let target=f.file("B/CIOPRG.LST",b"actual");
    let path=f.file("p.cioworkspace",b"# cioprg-workspace v1\nproject\t3\tx\nrobot\t1\tr\t\nrevision\t2\t1\tv\t\trelative\tmissing.lst\n");
    let mut p=File::open(&path).unwrap();assert!(p.relink(2,&target,false).is_err());assert!(!p.dirty());
    p.relink(2,&target,true).unwrap();assert_eq!(p.project.revision(2).unwrap().fingerprint_origin,Some(FingerprintOrigin::LegacyRelink));p.save().unwrap();assert_eq!(File::open(&path).unwrap().project,p.project);
}
#[test]
fn wi_a09_duplicate_path_relink_rejected(){
    let f=Fixture::new();let a=f.file("a.lst",b"same");let b=f.file("b.lst",b"same");
    let (mut p,r)=f.project();let id=p.add_revision(r,"a".into(),"".into(),&a).unwrap();p.add_revision(r,"b".into(),"".into(),&b).unwrap();
    let previous=p.project.clone();assert!(p.relink(id,&b,false).is_err());assert_eq!(p.project,previous);
}
#[test]
fn wi_a10_malformed_v2_provenance_rejected(){
    let h="# cioprg-workspace v2\nproject\t3\tx\nrobot\t1\tr\t\nrevision\t2\t1\tv\t\trelative\ta.lst\t";
    for tail in ["-\t-\tregistered","1\tbad\tregistered","1\t0000000000000000\tunknown","999999999\t0000000000000000\tregistered","-\t0000000000000000\tregistered","1\t0000000000000000\t-"]{
        assert!(Project::decode(format!("{h}{tail}\n").as_bytes()).is_err(),"{tail}");
    }
}
#[cfg(unix)]
#[test]
fn wi_a11_symlink_not_followed(){
    use std::os::unix::fs::symlink;
    let f=Fixture::new();let other=Fixture::new();let outside=other.file("CIOPRG.LST",b"outside");
    symlink(&other.0,f.0.join("external")).unwrap();symlink(&f.0,f.0.join("loop")).unwrap();symlink(outside,f.0.join("CIOPRG.LST")).unwrap();
    let r=scan(&f.0,Limits::default()).unwrap();assert!(r.candidates.is_empty());assert_eq!(r.skipped_links,3);assert!(!r.truncated);
}
#[cfg(windows)]
#[test]
fn wi_a11_junction_not_followed(){
    use std::process::Command;
    let f=Fixture::new();let other=Fixture::new();other.file("CIOPRG.LST",b"outside");
    let junction=f.0.join("external");
    let status=Command::new("cmd.exe").args(["/C","mklink","/J"]).arg(&junction).arg(&other.0).status().unwrap();
    assert!(status.success(),"Cannot create test junction");
    let r=scan(&f.0,Limits::default()).unwrap();assert!(r.candidates.is_empty());assert_eq!(r.skipped_links,1);assert!(!r.truncated);
    fs::remove_dir(junction).unwrap();assert!(other.0.join("CIOPRG.LST").is_file());
}
#[test]
fn wi_a12_stale_inventory_rejected_during_registration_and_legacy_relink(){
    let f=Fixture::new();let a=f.file("CIOPRG.LST",b"old");let expected=Fingerprint::read(&a).unwrap();fs::write(&a,b"new").unwrap();
    let (mut p,r)=f.project();let prev=p.project.clone();
    assert!(p.add_revision_checked(r,"v".into(),"".into(),&a,Some(expected)).is_err());assert_eq!(p.project,prev);
    let id=p.project.add_revision(r,"legacy".into(),"".into(),cioprg_ladder::project::Link::Relative("missing.lst".into())).unwrap();
    let prev=p.project.clone();assert!(p.relink_checked(id,&a,true,Some(expected)).is_err());assert_eq!(p.project,prev);
}
