//! Local engineering project manifest. References only: never copies or writes LST/sidecars.
use std::{collections::BTreeSet, fs, io::{self, Read, Write}, path::{Path, PathBuf}, sync::atomic::{AtomicU64, Ordering}};

pub const EXTENSION: &str = "cioworkspace";
const HEADER: &str = "# cioprg-workspace v1";
const MAX_BYTES: usize = 4 * 1024 * 1024;
const MAX_ROWS: usize = 10_000;
fn invalid(message: impl Into<String>) -> io::Error { io::Error::new(io::ErrorKind::InvalidData,message.into()) }
fn text(s:&str)->bool { !s.trim().is_empty() && !s.contains('\0') }
fn escape(s:&str)->String { s.replace('\\',"\\\\").replace('\t',"\\t").replace('\r',"\\r").replace('\n',"\\n") }
fn unescape(s:&str)->io::Result<String>{
    let mut out=String::new();let mut chars=s.chars();
    while let Some(c)=chars.next(){
        if c!='\\'{out.push(c);continue;}
        out.push(match chars.next(){Some('\\')=>'\\',Some('t')=>'\t',Some('r')=>'\r',Some('n')=>'\n',_=>return Err(invalid("Invalid escape"))});
    }
    if out.contains('\0'){return Err(invalid("NUL in field"));} Ok(out)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Link { Relative(String), Absolute(String) }
impl Link {
    fn validate(&self)->io::Result<()>{
        let s=match self{Self::Relative(s)|Self::Absolute(s)=>s};
        if !text(s)||s.chars().any(char::is_control)||!s.to_ascii_lowercase().ends_with(".lst"){
            return Err(invalid("Expected a UTF-8 LST path"));
        }
        match self {
            Self::Relative(s) if s.split('/').all(portable_component)=>Ok(()),
            Self::Absolute(s) if Path::new(s).is_absolute()||windows_absolute(s)=>Ok(()),
            _=>Err(invalid("Invalid relative/absolute path")),
        }
    }
    /// Portable relative paths resolve against the manifest directory.
    /// Foreign-platform absolute paths are retained but cannot be opened.
    pub fn resolve(&self, base:&Path)->io::Result<PathBuf>{
        self.validate()?;
        match self{
            Self::Relative(s)=>Ok(base.join(s)),
            Self::Absolute(s) if Path::new(s).is_absolute()=>Ok(PathBuf::from(s)),
            _=>Err(invalid("Absolute path is not usable on this platform")),
        }
    }
    pub fn from_existing(base:&Path,path:&Path)->io::Result<Self>{
        if !fs::metadata(path)?.is_file(){return Err(invalid("Expected an LST file"));}
        let parent=fs::canonicalize(base)?;
        let target=fs::canonicalize(path)?;
        let link=if let Ok(relative)=target.strip_prefix(&parent){
            let parts=relative.iter().map(|p|p.to_str().ok_or_else(||invalid("Non-UTF-8 path"))).collect::<io::Result<Vec<_>>>()?;
            Self::Relative(parts.join("/"))
        }else{Self::Absolute(target.to_str().ok_or_else(||invalid("Non-UTF-8 path"))?.to_owned())};
        link.validate()?; Ok(link)
    }
    pub fn display(&self)->&str{match self{Self::Relative(s)|Self::Absolute(s)=>s}}
    pub fn portable(&self)->bool{matches!(self,Self::Relative(_))}
}
fn portable_component(s:&str)->bool{
    if s.is_empty()||s=="."||s==".."||s.ends_with(['.',' '])||s.contains(['\\',':','*','?','"','<','>','|']){return false;}
    let stem=s.split('.').next().unwrap_or("").to_ascii_uppercase();
    !matches!(stem.as_str(),"CON"|"PRN"|"AUX"|"NUL")
        && !(stem.len()==4&&(stem.starts_with("COM")||stem.starts_with("LPT"))&&stem.as_bytes()[3].is_ascii_digit())
}
fn windows_absolute(s:&str)->bool{
    let b=s.as_bytes();
    (b.len()>=3&&b[0].is_ascii_alphabetic()&&b[1]==b':'&&matches!(b[2],b'/'|b'\\'))
        || (s.starts_with("\\\\")&&s[2..].split(['\\','/']).filter(|p|!p.is_empty()).count()>=3)
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Robot { pub id:u64, pub name:String, pub controller:String }
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Revision { pub id:u64, pub robot:u64, pub label:String, pub note:String, pub listing:Link }
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Project { pub title:String, pub robots:Vec<Robot>, pub revisions:Vec<Revision>, next_id:u64 }
impl Project{
    pub fn new(title:String)->io::Result<Self>{
        let p=Self{title,robots:vec![],revisions:vec![],next_id:1};p.validate()?;Ok(p)
    }
    pub fn robot(&self,id:u64)->Option<&Robot>{self.robots.iter().find(|r|r.id==id)}
    pub fn revision(&self,id:u64)->Option<&Revision>{self.revisions.iter().find(|r|r.id==id)}
    fn validate(&self)->io::Result<()>{
        if !text(&self.title)||self.next_id==0||self.robots.len()+self.revisions.len()>MAX_ROWS{return Err(invalid("Invalid project title, ID or record limit"));}
        let mut ids=BTreeSet::new();let mut robots=BTreeSet::new();
        for r in &self.robots{
            if r.id==0||r.id>=self.next_id||!ids.insert(r.id)||!text(&r.name)||r.controller.contains('\0'){return Err(invalid("Invalid or duplicate robot"));}
            robots.insert(r.id);
        }
        let mut paths=BTreeSet::new();
        for r in &self.revisions{
            if r.id==0||r.id>=self.next_id||!ids.insert(r.id)||!robots.contains(&r.robot)||!text(&r.label)||r.note.contains('\0'){
                return Err(invalid("Invalid or duplicate revision / missing robot"));
            }
            r.listing.validate()?;
            let path=(r.robot,r.listing.portable(),r.listing.display());
            if !paths.insert(path){return Err(invalid("Duplicate listing reference for robot"));}
        }
        Ok(())
    }
    fn allocate(&mut self)->io::Result<u64>{
        if self.robots.len()+self.revisions.len()>=MAX_ROWS{return Err(invalid("Record limit"));}
        let id=self.next_id;
        self.next_id=id.checked_add(1).ok_or_else(||invalid("ID limit"))?;Ok(id)
    }
    pub fn add_robot(&mut self,name:String,controller:String)->io::Result<u64>{
        if !text(&name)||controller.contains('\0'){return Err(invalid("Invalid robot metadata"));}
        let id=self.allocate()?;self.robots.push(Robot{id,name,controller});Ok(id)
    }
    pub fn add_revision(&mut self,robot:u64,label:String,note:String,listing:Link)->io::Result<u64>{
        listing.validate()?;
        if self.robot(robot).is_none()||!text(&label)||note.contains('\0'){return Err(invalid("Invalid revision metadata"));}
        if self.revisions.iter().any(|r|r.robot==robot&&r.listing==listing){return Err(invalid("Listing already registered for robot"));}
        let id=self.allocate()?;self.revisions.push(Revision{id,robot,label,note,listing});Ok(id)
    }
    /// Removes a manifest reference only, never a file.
    pub fn remove_revision(&mut self,id:u64)->bool{
        let old=self.revisions.len();self.revisions.retain(|r|r.id!=id);old!=self.revisions.len()
    }
    pub fn encode(&self)->io::Result<String>{
        self.validate()?;
        let mut s=format!("{HEADER}\nproject\t{}\t{}\n",self.next_id,escape(&self.title));
        for r in &self.robots{s.push_str(&format!("robot\t{}\t{}\t{}\n",r.id,escape(&r.name),escape(&r.controller)));}
        for r in &self.revisions{s.push_str(&format!("revision\t{}\t{}\t{}\t{}\t{}\t{}\n",r.id,r.robot,escape(&r.label),escape(&r.note),if r.listing.portable(){"relative"}else{"absolute"},escape(r.listing.display())));}
        if s.len()>MAX_BYTES{return Err(invalid("Manifest too large"));}Ok(s)
    }
    pub fn decode(bytes:&[u8])->io::Result<Self>{
        if bytes.len()>MAX_BYTES{return Err(invalid("Manifest too large"));}
        let s=std::str::from_utf8(bytes).map_err(|_|invalid("Manifest must be UTF-8"))?;
        let mut lines=s.trim_start_matches('\u{feff}').lines();
        if lines.next()!=Some(HEADER){return Err(invalid("Unsupported workspace format/version"));}
        let Some(meta)=lines.next() else{return Err(invalid("Missing project record"))};
        let f:Vec<_>=meta.split('\t').collect();
        let ["project",next,title]=f.as_slice() else{return Err(invalid("Invalid project record"))};
        let number=|s:&str|s.parse::<u64>().map_err(|_|invalid("Invalid ID"));
        let mut p=Self{title:unescape(title)?,next_id:number(next)?,robots:vec![],revisions:vec![]};
        for (i,line) in lines.enumerate(){
            if p.robots.len()+p.revisions.len()>=MAX_ROWS{return Err(invalid("Record limit"));}
            let f:Vec<_>=line.split('\t').collect();
            match f.as_slice(){
                ["robot",id,name,controller]=>p.robots.push(Robot{id:number(id)?,name:unescape(name)?,controller:unescape(controller)?}),
                ["revision",id,robot,label,note,kind,path]=>{
                    let path=unescape(path)?;
                    let listing=match *kind{"relative"=>Link::Relative(path),"absolute"=>Link::Absolute(path),_=>return Err(invalid("Invalid link kind"))};
                    p.revisions.push(Revision{id:number(id)?,robot:number(robot)?,label:unescape(label)?,note:unescape(note)?,listing});
                }
                _=>return Err(invalid(format!("Unknown or malformed record, line {}",i+3))),
            }
        }
        p.validate()?;Ok(p)
    }
}

pub struct File { pub project:Project, path:PathBuf, baseline:Option<Vec<u8>>, saved:Option<Project> }
fn manifest_path(path:&Path)->io::Result<PathBuf>{
    if !path.extension().and_then(|x|x.to_str()).is_some_and(|s|s.eq_ignore_ascii_case(EXTENSION)){return Err(invalid("Expected .cioworkspace extension"));}
    std::path::absolute(path)
}
fn read(path:&Path)->io::Result<Vec<u8>>{
    if !fs::metadata(path)?.is_file(){return Err(invalid("Manifest is not a regular file"));}
    let mut b=Vec::new();fs::File::open(path)?.take((MAX_BYTES+1) as u64).read_to_end(&mut b)?;
    if b.len()>MAX_BYTES{return Err(invalid("Manifest too large"));}Ok(b)
}
impl File{
    pub fn new(path:&Path,title:String)->io::Result<Self>{
        Ok(Self{project:Project::new(title)?,path:manifest_path(path)?,baseline:None,saved:None})
    }
    pub fn open(path:&Path)->io::Result<Self>{
        let path=manifest_path(path)?;let bytes=read(&path)?;let project=Project::decode(&bytes)?;
        Ok(Self{saved:Some(project.clone()),project,path,baseline:Some(bytes)})
    }
    pub fn path(&self)->&Path{&self.path}
    pub fn base(&self)->&Path{self.path.parent().expect("absolute manifest has parent")}
    pub fn dirty(&self)->bool{self.saved.as_ref()!=Some(&self.project)}
    pub fn resolve(&self,revision:u64)->io::Result<PathBuf>{
        self.project.revision(revision).ok_or_else(||invalid("Unknown revision"))?.listing.resolve(self.base())
    }
    pub fn available_path(&self,id:u64)->io::Result<PathBuf>{
        let path=self.resolve(id)?;
        if !fs::metadata(&path)?.is_file(){return Err(invalid("Listing is not a regular file"));}
        Ok(path)
    }
    pub fn add_revision(&mut self,robot:u64,label:String,note:String,path:&Path)->io::Result<u64>{
        let link=Link::from_existing(self.base(),path)?;
        self.project.add_revision(robot,label,note,link)
    }
    /// Existing manifest update uses a same-directory temp and optimistic byte check.
    /// Not a cross-process lock: do not edit the same project concurrently.
    pub fn save(&mut self)->io::Result<()>{
        let bytes=self.project.encode()?.into_bytes();
        if let Some(baseline)=&self.baseline{
            if read(&self.path)?!=*baseline{return Err(invalid("Manifest changed externally; reopen before saving"));}
            static NEXT:AtomicU64=AtomicU64::new(0);
            let (temp,mut f)=loop{
                let mut name=self.path.as_os_str().to_os_string();
                name.push(format!(".tmp-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));
                let temp=PathBuf::from(name);
                match fs::OpenOptions::new().create_new(true).write(true).open(&temp){
                    Ok(f)=>break(temp,f),Err(e) if e.kind()==io::ErrorKind::AlreadyExists=>continue,Err(e)=>return Err(e),
                }
            };
            let result=f.write_all(&bytes).and_then(|_|f.sync_all());drop(f);
            let result=result.and_then(|_|{
                if read(&self.path)?!=*baseline{return Err(invalid("Manifest changed externally; reopen before saving"));}
                fs::rename(&temp,&self.path)
            });
            if result.is_err(){let _=fs::remove_file(temp);}result?;
        }else{
            let mut f=fs::OpenOptions::new().create_new(true).write(true).open(&self.path)?;
            let result=f.write_all(&bytes).and_then(|_|f.sync_all());drop(f);
            if result.is_err(){let _=fs::remove_file(&self.path);}result?;
        }
        self.baseline=Some(bytes);self.saved=Some(self.project.clone());Ok(())
    }
}
