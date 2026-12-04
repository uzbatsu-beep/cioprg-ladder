//! NEXT-only compact workspace preferences, independent from legacy appearance.
use std::{fs,io::{self,Write},path::PathBuf,sync::atomic::{AtomicU64,Ordering}};
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub enum LadderAlignment{#[default] Left,Center,Right}
impl LadderAlignment{
    pub const ALL:[(Self,&'static str,&'static str);3]=[
        (Self::Left,"align-left","По левому краю"),
        (Self::Center,"align-center","По центру"),
        (Self::Right,"align-right","По правому краю"),
    ];
    fn name(self)->&'static str{match self{Self::Left=>"left",Self::Center=>"center",Self::Right=>"right"}}
    fn parse(s:&str)->Option<Self>{match s{"left"=>Some(Self::Left),"center"=>Some(Self::Center),"right"=>Some(Self::Right),_=>None}}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Options{
    pub navigator:bool,pub inspector:bool,pub bottom:bool,pub source:bool,
    pub names:bool,pub signal_notes:bool,pub network_notes:bool,pub ratio:u8,pub alignment:LadderAlignment,
}
impl Default for Options{fn default()->Self{Self{navigator:true,inspector:true,bottom:true,source:true,names:true,signal_notes:true,network_notes:true,ratio:75,alignment:LadderAlignment::Left}}}
impl Options{
    fn path()->Option<PathBuf>{crate::theme::path().map(|p|p.with_file_name("workspace-next.conf"))}
    fn parse(text:&str)->io::Result<Self>{
        let mut v=Self::default();
        let bad=||io::Error::new(io::ErrorKind::InvalidData,"Некорректные настройки рабочей области");
        let mut keys=std::collections::BTreeSet::new();
        for line in text.lines().map(str::trim).filter(|s|!s.is_empty()&&!s.starts_with('#')){
            let(k,s)=line.split_once('=').ok_or_else(bad)?;
            if !keys.insert(k){return Err(bad());}
            if k=="alignment"{v.alignment=LadderAlignment::parse(s).ok_or_else(bad)?;continue;}
            if k=="ratio"{v.ratio=s.parse().ok().filter(|n|(50..=85).contains(n)).ok_or_else(bad)?;continue;}
            let value=match s{"true"=>true,"false"=>false,_=>return Err(bad())};
            match k{"navigator"=>v.navigator=value,"inspector"=>v.inspector=value,"bottom"=>v.bottom=value,"source"=>v.source=value,"names"=>v.names=value,"signal_notes"=>v.signal_notes=value,"network_notes"=>v.network_notes=value,_=>return Err(bad())}
        }
        Ok(v)
    }
    fn text(self)->String{format!("# NEXT workspace v1\nnavigator={}\ninspector={}\nbottom={}\nsource={}\nnames={}\nsignal_notes={}\nnetwork_notes={}\nratio={}\nalignment={}\n",self.navigator,self.inspector,self.bottom,self.source,self.names,self.signal_notes,self.network_notes,self.ratio,self.alignment.name())}
    pub fn load()->(Self,Option<String>){
        let Some(p)=Self::path()else{return(Self::default(),None)};
        match fs::read_to_string(p).and_then(|s|Self::parse(&s)){Ok(v)=>(v,None),Err(e) if e.kind()==io::ErrorKind::NotFound=>(Self::default(),None),Err(e)=>(Self::default(),Some(e.to_string()))}
    }
    pub fn save(self)->io::Result<()>{
        let path=Self::path().ok_or_else(||io::Error::new(io::ErrorKind::NotFound,"LOCALAPPDATA отсутствует"))?;
        if let Some(parent)=path.parent(){fs::create_dir_all(parent)?;}
        static NEXT:AtomicU64=AtomicU64::new(0);
        let temp=path.with_extension(format!("tmp-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));
        let mut file=fs::OpenOptions::new().write(true).create_new(true).open(&temp)?;
        let res=file.write_all(self.text().as_bytes()).and_then(|_|file.sync_all());drop(file);
        let res=res.and_then(|_|fs::rename(&temp,path));if res.is_err(){let _=fs::remove_file(temp);}res
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn alignment_preferences_compatible(){
        assert_eq!(Options::parse("ratio=75\nsource=true\n").unwrap().alignment,LadderAlignment::Left);
        for (alignment,_,_) in LadderAlignment::ALL{
            let v=Options{alignment,..Default::default()};
            assert_eq!(Options::parse(&v.text()).unwrap(),v);
        }
        assert!(Options::parse("alignment=invalid").is_err());
        assert!(Options::parse("alignment=left\nalignment=right").is_err());
    }
    #[test]fn preferences_roundtrip(){let v=Options{ratio:65,source:false,names:false,..Default::default()};assert_eq!(Options::parse(&v.text()).unwrap(),v);assert!(Options::parse("ratio=0").is_err());assert!(Options::parse("source=true\nsource=false").is_err());}
}
