use cioprg_ladder::project::{File, Link, Project};
use std::{fs,path::PathBuf,sync::atomic::{AtomicU64,Ordering}};
struct Fixture(PathBuf);
impl Fixture {
    fn new()->Self{
        static ID:AtomicU64=AtomicU64::new(0);
        loop{
            let p=std::env::temp_dir().join(format!("cioworkspace-{}-{}",std::process::id(),ID.fetch_add(1,Ordering::Relaxed)));
            match fs::create_dir(&p){Ok(())=>return Self(p),Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>continue,Err(e)=>panic!("{e}")}
        }
    }
    fn listing(&self,name:&str)->PathBuf{let p=self.0.join(name);fs::write(&p,b"/CIOPRG YAS\nPART 1\nSTR #10010\nOUT #20010\nEND\n").unwrap();p}
    fn manifest(&self)->PathBuf{self.0.join("project.cioworkspace")}
}
impl Drop for Fixture{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
#[test]
fn we_a01_roundtrip_unicode_and_escape(){
    let mut p=Project::new("Участок\t1".into()).unwrap();
    let r=p.add_robot("Робот \\ 1".into(),"YRC1000".into()).unwrap();
    let b=p.add_revision(r,"2026-12-05".into(),"Строка\n2\t\\end".into(),Link::Relative("backup/СIOPRG.LST".into())).unwrap();
    let s=p.encode().unwrap();assert_eq!(Project::decode(s.as_bytes()).unwrap(),p);
    let crlf=format!("\u{feff}{}",s.replace('\n',"\r\n"));
    assert_eq!(Project::decode(crlf.as_bytes()).unwrap().revision(b).unwrap().note,"Строка\n2\t\\end");
}
#[test]
fn we_a02_invalid_headers_and_records(){
    for s in ["# cioprg-workspace v3\nproject\t1\tx\n","# cioprg-workspace v1\nproject\t1\tx\nunknown\ta\n","# cioprg-workspace v1\nproject\t1\t\\z\n","# cioprg-workspace v1\nproject\t1\t\0\n"]{
        assert!(Project::decode(s.as_bytes()).is_err());
    }
    assert!(Project::decode(&[0xff]).is_err());
}
#[test]
fn we_a03_duplicate_and_dangling_ids(){
    let h="# cioprg-workspace v1\nproject\t4\tx\n";
    for body in ["robot\t1\ta\tm\nrobot\t1\tb\tm\n","revision\t2\t1\tb\t\trelative\ta.lst\n","robot\t4\ta\tm\n","robot\t1\ta\tm\nrevision\t1\t1\tb\t\trelative\ta.lst\n"]{
        assert!(Project::decode(format!("{h}{body}").as_bytes()).is_err());
    }
}
#[test]
fn we_a04_relative_path_guards_and_foreign_absolute(){
    let mut p=Project::new("x".into()).unwrap();let r=p.add_robot("r".into(),"".into()).unwrap();
    for s in ["../a.lst","/a.lst","C:/a.lst","a\\b.lst","x/../a.lst","x//a.lst","x/.. /a.lst","CON.lst","a.txt"]{
        assert!(p.add_revision(r,"b".into(),"".into(),Link::Relative(s.into())).is_err(),"{s}");
    }
    assert!(p.add_revision(r,"b".into(),"".into(),Link::Absolute("C:relative.lst".into())).is_err());
    let id=p.add_revision(r,"b".into(),"".into(),Link::Absolute("C:\\backup\\a.lst".into())).unwrap();
    assert_eq!(Project::decode(p.encode().unwrap().as_bytes()).unwrap().revision(id).unwrap().listing,p.revision(id).unwrap().listing);
}
#[test]
fn we_a05_relative_relocation_and_missing_preservation(){
    let f=Fixture::new();let src=f.listing("a.lst");
    let mut p=File::new(&f.manifest(),"x".into()).unwrap();
    let r=p.project.add_robot("r".into(),"".into()).unwrap();
    let id=p.add_revision(r,"v".into(),"".into(),&src).unwrap();
    assert!(p.project.revision(id).unwrap().listing.portable());p.save().unwrap();
    let other=Fixture::new();fs::copy(f.manifest(),other.manifest()).unwrap();
    let moved=File::open(&other.manifest()).unwrap();
    assert_eq!(moved.resolve(id).unwrap(),other.0.join("a.lst"));
    assert!(moved.available_path(id).is_err());
    fs::copy(src,other.0.join("a.lst")).unwrap();assert!(moved.available_path(id).is_ok());
}
#[test]
fn we_a06_external_link_and_no_source_writes(){
    let f=Fixture::new();let other=Fixture::new();let src=other.listing("a.lst");
    let bytes=fs::read(&src).unwrap();
    let mut p=File::new(&f.manifest(),"x".into()).unwrap();let r=p.project.add_robot("r".into(),"".into()).unwrap();
    let id=p.add_revision(r,"v".into(),"".into(),&src).unwrap();
    assert!(!p.project.revision(id).unwrap().listing.portable());p.save().unwrap();
    assert_eq!(fs::canonicalize(p.available_path(id).unwrap()).unwrap(),fs::canonicalize(&src).unwrap());
    assert!(p.project.remove_revision(id));p.save().unwrap();assert_eq!(fs::read(&src).unwrap(),bytes);
    assert_eq!(fs::read_dir(&other.0).unwrap().count(),1);
}
#[test]
fn we_a07_no_overwrite_and_optimistic_conflict(){
    let f=Fixture::new();let path=f.manifest();let mut a=File::new(&path,"a".into()).unwrap();a.save().unwrap();
    let original=fs::read(&path).unwrap();
    assert!(File::new(&path,"b".into()).unwrap().save().is_err());assert_eq!(fs::read(&path).unwrap(),original);
    let mut b=File::open(&path).unwrap();a.project.add_robot("a".into(),"".into()).unwrap();a.save().unwrap();
    let current=fs::read(&path).unwrap();b.project.add_robot("b".into(),"".into()).unwrap();
    assert!(b.save().is_err());assert!(b.dirty());assert_eq!(fs::read(&path).unwrap(),current);
}
#[test]
fn we_a08_ids_never_reused_and_dirty_tracking(){
    let f=Fixture::new();let src=f.listing("a.lst");
    let mut p=File::new(&f.manifest(),"x".into()).unwrap();assert!(p.dirty());p.save().unwrap();assert!(!p.dirty());
    let r=p.project.add_robot("r".into(),"".into()).unwrap();let id=p.add_revision(r,"a".into(),"".into(),&src).unwrap();
    assert!(p.add_revision(r,"dup".into(),"".into(),&src).is_err());p.project.remove_revision(id);p.save().unwrap();
    let mut p=File::open(&f.manifest()).unwrap();assert!(!p.dirty());
    let new=p.add_revision(r,"b".into(),"".into(),&src).unwrap();assert!(new>id);
}
#[test]
fn we_a09_reject_non_manifest_target_and_large_payload(){
    let f=Fixture::new();let src=f.listing("a.lst");assert!(File::new(&src,"x".into()).is_err());assert!(File::open(&src).is_err());
    assert!(Project::decode(&vec![b'x';4*1024*1024+1]).is_err());
}
