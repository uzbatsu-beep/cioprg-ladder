use cioprg_ladder::{model::{Out, Program, Rung}, search, signals::Index, names::Names, notes::Notes};
use crate::engineering::{self,Target};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Network {
    pub section: usize,
    pub offset: usize,
}
pub struct Document {
    pub path: PathBuf,
    pub program: Program,
    pub index: Index,
    trace: std::cell::OnceCell<cioprg_ladder::trace::Graph>,
    pub rows: Vec<Vec<(Network, String)>>,
    pub geometry: crate::ladder::Cache,
    pub names:Names,
    pub notes:Notes,
    pub notes_error:Option<String>,
    pub name_errors:Vec<String>,
    source_bytes:Vec<u8>,
    pub revision:u64,
}
impl Document {
    pub fn open(path: &Path) -> std::io::Result<Self> {
        Self::open_checked(path,None)
    }
    /// Validate the very bytes that will be parsed, not a separate pre-read.
    pub fn open_checked(path:&Path, expected:Option<cioprg_ladder::inventory::Fingerprint>)->std::io::Result<Self>{
        use std::io::{Read,Error,ErrorKind};
        use cioprg_ladder::inventory::{Fingerprint,MAX_FILE_BYTES};
        let source_bytes=if let Some(expected)=expected{
            let file=std::fs::File::open(path)?;
            if !file.metadata()?.is_file(){return Err(Error::new(ErrorKind::InvalidData,"Expected regular LST"));}
            let mut bytes=Vec::new();file.take(MAX_FILE_BYTES+1).read_to_end(&mut bytes)?;
            if bytes.len() as u64>MAX_FILE_BYTES||Fingerprint::from_bytes(&bytes)!=expected{
                return Err(Error::new(ErrorKind::InvalidData,"LST отличается от записанного отпечатка; восстановите копию или зарегистрируйте другую"));
            }
            bytes
        }else{std::fs::read(path)?};
        let source=std::str::from_utf8(&source_bytes).map_err(|e|std::io::Error::new(std::io::ErrorKind::InvalidData,e))?;
        let program=cioprg_ladder::parser::parse(source);
        let index = Index::build(&program);
        let rows = program.sections.iter().enumerate().map(|(section, s)| {
            s.rungs.iter().enumerate().map(|(offset, rung)| {
                let suffix = match &rung.out {
                    Out::Coil { bit, .. } => bit.raw.clone(),
                    Out::Func { args, .. } => args.join(", "),
                };
                (Network {section, offset}, format!("{:>3}  {:<8} {}", rung.index, rung.out.op(), suffix))
            }).collect()
        }).collect();
        let geometry = crate::ladder::Cache::new(&program);
        let (names,name_errors)=engineering::auto_names(path);
        let (notes,notes_error)=engineering::note_read(path);
        Ok(Self {path: path.to_owned(), program, index, trace: Default::default(), rows, geometry,names,notes,notes_error,name_errors,source_bytes,revision:0})
    }
    pub fn same_source(&self,other:&Self)->bool { self.source_bytes==other.source_bytes }
    pub fn trace(&self) -> &cioprg_ladder::trace::Graph {
        self.trace.get_or_init(|| cioprg_ladder::trace::Graph::build(&self.program, cioprg_ladder::trace::Profile::Yrc1000))
    }
    pub fn first(&self) -> Option<Network> {
        self.rows.iter().find_map(|r| r.first().map(|v| v.0))
    }
    pub fn rung(&self, key: Network) -> Option<&Rung> {
        self.program.sections.get(key.section)?.rungs.get(key.offset)
    }
    pub fn hit_network(&self, h: &search::Hit) -> Option<Network> {
        self.program.sections.get(h.section)?.rungs.iter().position(|r| r.index == h.rung_index)
            .map(|offset| Network {section: h.section, offset})
    }
    pub fn search(&self, query: &str) -> Vec<search::Hit> {
        engineering::extra_search(self,query).unwrap_or_else(||search::run(&self.program, &self.index, query))
    }
    pub fn binding(&self,key:Network)->Option<String>{
        let r=self.rung(key)?;
        Some(format!("{}\n{}\n{}",self.program.sections[key.section].title,r.line,r.text()))
    }
    pub fn bound_note(&self,key:Network)->Option<&str>{
        self.notes.network_for(key.section,self.rung(key)?.index,&self.binding(key)?)
    }
    pub fn stored_note(&self,target:&Target)->Option<&str>{
        match target{
            Target::Network(k)=>self.notes.network(k.section,self.rung(*k)?.index),
            Target::Signal(a)=>self.notes.signal(a),
        }
    }
    pub fn target_title(&self,target:&Target)->String{
        match target{Target::Network(k)=>self.rung(*k).map_or_else(||"Сеть недоступна".into(),|r|format!("{} · сеть {} · LST {}",self.program.sections[k.section].title,r.index,r.line)),
            Target::Signal(a)=>format!("Сигнал {a}")}
    }
    pub fn save_note(&mut self,target:&Target,text:&str,confirm_binding:bool,confirm_delete:bool)->std::io::Result<()>{
        use std::io::{Error,ErrorKind};
        if std::fs::read(&self.path)?!=self.source_bytes{return Err(Error::new(ErrorKind::InvalidData,"CIOPRG.LST изменён после открытия. Перечитайте файл перед записью комментария."));}
        if self.notes_error.is_some(){return Err(Error::new(ErrorKind::PermissionDenied,"Запись комментариев заблокирована"));}
        if text.contains('\0'){return Err(Error::new(ErrorKind::InvalidInput,"Нулевой символ не допускается"));}
        if text.trim().is_empty()&&self.stored_note(target).is_some()&&!confirm_delete{return Err(Error::new(ErrorKind::InvalidInput,"Подтвердите удаление"));}
        let mut next=self.notes.clone();
        match target{
            Target::Network(k)=>{
                let r=self.rung(*k).ok_or_else(||Error::new(ErrorKind::NotFound,"Сеть отсутствует"))?;
                let binding=self.binding(*k).unwrap();
                if self.stored_note(target).is_some()&&self.bound_note(*k).is_none()&&!confirm_binding{return Err(Error::new(ErrorKind::InvalidInput,"Подтвердите привязку"));}
                next.set_bound_network(k.section,r.index,&binding,text);
            }
            Target::Signal(a)=>{
                if self.index.get(a).is_none(){return Err(Error::new(ErrorKind::InvalidInput,"Адрес отсутствует в индексе"));}
                next.set_signal(a,text);
            }
        }
        next.save(&Notes::path_for(&self.path))?;
        self.notes=next;self.revision=self.revision.wrapping_add(1);Ok(())
    }
    pub fn import_names(&mut self,path:&Path)->std::io::Result<usize>{
        let n=engineering::load_names(path,4)?;let len=n.len();self.names.merge(&n);self.revision=self.revision.wrapping_add(1);Ok(len)
    }
    pub fn file_name(&self) -> String {
        self.path.file_name().unwrap_or(self.path.as_os_str()).to_string_lossy().into_owned()
    }
    pub fn warning_count(&self) -> usize {
        self.program.warnings.len() + self.index.warnings.len()
    }
}
pub fn source_rows(rung: &Rung) -> Vec<&cioprg_ladder::model::Instr> {
    let mut rows: Vec<_> = rung.instrs.iter().chain(rung.all_condition_instrs()).collect();
    rows.sort_by_key(|r| r.line);
    rows.dedup_by_key(|r| r.line);
    rows
}
#[cfg(test)]
mod tests {
    use super::*;
    fn demo() -> Document {
        Document::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/demo.lst")).unwrap()
    }
    #[test]
    fn load_and_navigate_demo() {
        let d = demo();
        assert_eq!(d.program.rung_count(), 15);
        assert_eq!(d.program.instr_count(), 42);
        assert!(d.program.warnings.is_empty());
        assert!(cioprg_ladder::check::roundtrip(&d.program).ok());
        assert!(cioprg_ladder::check::stateful_boundaries(&d.program).findings.is_empty());
        let key = d.first().unwrap();
        assert_eq!(d.rung(key).unwrap().index, 1);
        assert!(d.rung(Network{section:usize::MAX,offset:0}).is_none());
        for h in d.search("addr:#20010") {
            let r = d.rung(d.hit_network(&h).unwrap()).unwrap();
            assert!(source_rows(r).iter().any(|i|i.line == h.line));
        }
    }
    #[test]
    fn nonexistent_file_is_an_error() {
        assert!(Document::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("missing-fixture.lst")).is_err());
    }
}

#[cfg(test)]
mod engineering_tests{
    use super::*;
    #[test]
    fn notes_binding_names_search_and_conflict(){
        let dir=std::env::temp_dir().join(format!("ladder-next-doc-{}",std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let path=dir.join("test.lst");
        let raw="/CIOPRG YAS\n//NAME TEST\nPART 1\nSTR #10010\nOUT #20010\nEND\n";
        std::fs::write(&path,raw).unwrap();
        std::fs::write(path.with_extension("nam"),"///20010\nSTART,Пуск робота\n").unwrap();
        std::fs::write(Notes::path_for(&path),"net\t0:1\told\n").unwrap();
        let mut doc=Document::open(&path).unwrap();
        let target=Target::Network(doc.first().unwrap());
        assert!(doc.bound_note(doc.first().unwrap()).is_none());
        assert!(doc.save_note(&target,"Новый\nкомментарий",false,false).is_err());
        doc.save_note(&target,"Новый\nкомментарий",true,false).unwrap();
        assert_eq!(doc.search("name:пуск").len(),1);
        assert_eq!(doc.search("note:комментарий").len(),1);
        assert!(doc.save_note(&target,"",false,false).is_err());
        let before=doc.stored_note(&target).unwrap().to_string();
        std::fs::write(Notes::path_for(&path),"external").unwrap();
        assert!(doc.save_note(&target,"change",false,false).is_err());
        assert_eq!(doc.stored_note(&target),Some(before.as_str()));
        assert_eq!(std::fs::read_to_string(&path).unwrap(),raw);
        std::fs::write(&path,format!("{raw}\n")).unwrap();
        assert!(doc.save_note(&target,"source changed",true,false).unwrap_err().to_string().contains("CIOPRG.LST"));
        let reopened=Document::open(&path).unwrap();
        assert!(reopened.notes_error.is_some());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
