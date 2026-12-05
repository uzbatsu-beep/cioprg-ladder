//! Engineering actions and file operations. No controller write path.
use crate::document::{Document,Network};
use cioprg_ladder::{names::Names,notes::Notes,search::{self,Hit,HitKind},signals::Kind};
use eframe::egui;
use std::{io::{self,Write},path::{Path,PathBuf}};

#[derive(Clone,Debug,PartialEq,Eq)]
pub enum Target { Network(Network), Signal(String) }
#[derive(Clone,Debug)]
pub enum Action { Trace(String,cioprg_ladder::trace::Direction,Option<cioprg_ladder::trace::Source>), Help(crate::help::catalog::Page,Option<usize>), Jump(Network,usize), Source(Network,usize), SearchHit(usize), SelectSignal(String), Search(String), Edit(Target) }

pub fn menu(ui:&mut egui::Ui, target:Target, action:&mut Option<Action>) {
    if ui.button("Комментарий…").clicked(){*action=Some(Action::Edit(target.clone()));ui.close();}
    if let Target::Signal(addr)=target{
        ui.separator();
        use cioprg_ladder::trace::Direction;
        for (title, direction) in [("Что влияет на сигнал?", Direction::Backward), ("На что влияет сигнал?", Direction::Forward)] {
            if ui.button(title).clicked() { *action = Some(Action::Trace(addr.clone(), direction, None)); ui.close(); }
        }
        for (title,prefix) in [("Найти использования","addr:"),("Найти чтения","read:"),("Найти записи","write:")]{
            if ui.button(title).clicked(){*action=Some(Action::Search(format!("{prefix}{addr}")));ui.close();}
        }
        if ui.button("Копировать адрес").clicked(){ui.ctx().copy_text(addr);ui.close();}
        if ui.button("Справка по адресации").clicked(){*action=Some(Action::Help(crate::help::catalog::Page::Topic("addresses"),None));ui.close();}
    }
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Location {pub network:Network,pub line:Option<usize>}
#[derive(Default)]
pub struct History {items:Vec<Location>,pos:usize}
impl History{
    pub fn record(&mut self,loc:Location){
        if self.items.get(self.pos)==Some(&loc){return;}
        if !self.items.is_empty(){self.items.truncate(self.pos+1);}
        self.items.push(loc);
        if self.items.len()>256{self.items.remove(0);}
        self.pos=self.items.len()-1;
    }
    pub fn can_back(&self)->bool{self.pos>0}
    pub fn can_forward(&self)->bool{self.pos+1<self.items.len()}
    pub fn step(&mut self,forward:bool)->Option<Location>{
        if forward&&self.can_forward(){self.pos+=1;}
        else if !forward&&self.can_back(){self.pos-=1;}
        else{return None;}
        self.items.get(self.pos).copied()
    }
}
pub struct Editor {pub target:Target,pub text:String,pub unbound:bool,pub confirm_binding:bool,pub confirm_delete:bool,pub error:Option<String>}
impl Editor {
    pub fn new(doc:&Document,target:Target)->Self{
        let old=doc.stored_note(&target).unwrap_or("");
        let unbound=match &target{Target::Network(k)=>!old.is_empty()&&doc.bound_note(*k).is_none(),_=>false};
        Self{target:target.clone(),text:old.to_owned(),unbound,confirm_binding:false,confirm_delete:false,error:None}
    }
    pub fn show(&mut self,ctx:&egui::Context,doc:&mut Document)->bool{
        let mut finished=false;
        egui::Window::new("Комментарий").collapsible(false).default_width(480.0).show(ctx,|ui|{
            ui.strong(doc.target_title(&self.target));
            if self.unbound{
                ui.colored_label(egui::Color32::from_rgb(210,148,36),"Старая привязка не подтверждена. Проверьте исходную сеть.");
                ui.checkbox(&mut self.confirm_binding,"Подтверждаю привязку к текущей сети");
            }
            if let Some(error)=&doc.notes_error{ui.label(error);}
            ui.add(egui::TextEdit::multiline(&mut self.text).desired_width(f32::INFINITY).desired_rows(8));
            let deleting=self.text.trim().is_empty()&&doc.stored_note(&self.target).is_some();
            if deleting{ui.checkbox(&mut self.confirm_delete,"Подтверждаю удаление комментария");}
            else{self.confirm_delete=false;}
            if let Some(e)=&self.error{ui.colored_label(egui::Color32::from_rgb(210,78,70),e);}
            ui.horizontal(|ui|{
                let allowed=doc.notes_error.is_none()&&(!self.unbound||self.confirm_binding)&&(!deleting||self.confirm_delete);
                if ui.add_enabled(allowed,egui::Button::new("Сохранить")).clicked(){
                    match doc.save_note(&self.target,&self.text,self.confirm_binding,self.confirm_delete){
                        Ok(())=>finished=true,Err(e)=>self.error=Some(e.to_string()),
                    }
                }
                if ui.button("Очистить").clicked(){self.text.clear();self.confirm_delete=false;}
                if ui.button("Отмена").clicked(){finished=true;}
            });
        });
        finished
    }
}

pub fn auto_names(path:&Path)->(Names,Vec<String>){
    let mut names=Names::default();let mut errors=Vec::new();
    let dir=path.parent().unwrap_or_else(||Path::new("."));
    let dir=if dir.as_os_str().is_empty(){Path::new(".")}else{dir};
    let nam=path.file_stem().map(|s|{let mut n=s.to_os_string();n.push(".nam");n}).unwrap_or_default();
    // On Windows exists() accepts a differently cased path. Enumerate once
    // to retain the actual filename for provenance on every filesystem.
    let entries=match std::fs::read_dir(dir).and_then(|it|it.map(|e|e.map(|v|v.path())).collect::<io::Result<Vec<_>>>()){
        Ok(v)=>v,
        Err(e)=>{errors.push(format!("{}: {e}",dir.display()));return(names,errors);}
    };
    for (file,priority) in [(std::ffi::OsString::from("IONAME.DAT"),1),(std::ffi::OsString::from("IOMNAME.DAT"),2),(nam,3)]{
        let candidate=match resolve_name_file(&entries,&file){
            Ok(Some(p))=>p,
            Ok(None)=>continue,
            Err(e)=>{errors.push(e);continue;}
        };
        match std::fs::metadata(candidate){
            Ok(m) if m.is_file()=>match load_names(candidate,priority){
                Ok(n)=>names.merge(&n),Err(e)=>errors.push(format!("{}: {e}",candidate.display())),
            },
            Ok(_)=>errors.push(format!("{}: не файл",candidate.display())),
            Err(e) if e.kind()==io::ErrorKind::NotFound=>{},
            Err(e)=>errors.push(format!("{}: {e}",candidate.display())),
        }
    }
    (names,errors)
}
fn resolve_name_file<'a>(entries:&'a [PathBuf],file:&std::ffi::OsStr)->Result<Option<&'a Path>,String>{
    // Prefer a true exact spelling. Ambiguous case variants without an exact
    // match are not silently selected. Paths come from read_dir, not guesses.
    if let Some(p)=entries.iter().find(|p|p.file_name()==Some(file)){return Ok(Some(p.as_path()));}
    let mut matches=entries.iter().filter(|p|p.file_name().is_some_and(|n|n.to_string_lossy().eq_ignore_ascii_case(&file.to_string_lossy())));
    let first=matches.next();
    if matches.next().is_some(){return Err(format!("Несколько вариантов имени файла: {}",file.to_string_lossy()));}
    Ok(first.map(PathBuf::as_path))
}
pub fn name_summary(names:&Names)->String{
    let mut sources=std::collections::BTreeMap::new();
    for (_,entry) in names.iter(){*sources.entry(entry.source.as_str()).or_insert(0usize)+=1;}
    sources.into_iter().map(|(s,n)|format!("{s}: {n}")).collect::<Vec<_>>().join(" · ")
}
pub fn load_names(path:&Path,priority:u8)->io::Result<Names>{
    let n=Names::load_with(path,priority)?;
    if n.is_empty(){return Err(io::Error::new(io::ErrorKind::InvalidData,"Нет распознанных имён; проверьте формат/кодировку (UTF-8)"));}
    Ok(n)
}
pub fn display_address(addr:&str,kind:Kind)->String{
    if kind==Kind::Bit&&!addr.starts_with('#'){format!("#{addr}")}else{addr.to_owned()}
}
pub fn extra_search(doc:&Document,query:&str)->Option<Vec<Hit>>{
    let (mode,needle)=query.split_once(':')?;
    let mode=mode.trim().to_ascii_lowercase();
    if !matches!(mode.as_str(),"name"|"note"){return None;}
    let needle=needle.trim().to_lowercase();let mut hits=Vec::new();
    if needle.is_empty(){return Some(hits);}
    for s in doc.index.iter(){
        let addr=display_address(&s.addr,s.kind);
        let matched=if mode=="name"{doc.names.get(&addr).is_some_and(|e|e.short.to_lowercase().contains(&needle)||e.long.to_lowercase().contains(&needle))}
            else{doc.notes.signal(&addr).is_some_and(|n|n.to_lowercase().contains(&needle))};
        if matched{hits.extend(search::run(&doc.program,&doc.index,&format!("addr:{addr}")));}
    }
    if mode=="note"{
        let mut global=0;
        for (section,sec) in doc.program.sections.iter().enumerate(){
            for (offset,rung) in sec.rungs.iter().enumerate(){
                global+=1;
                if let Some(note)=doc.bound_note(Network{section,offset}).filter(|n|n.to_lowercase().contains(&needle)){
                    hits.push(Hit{rung:global,section,rung_index:rung.index,line:rung.line,kind:HitKind::Text,what:format!("Комментарий: {}",note.lines().next().unwrap_or(""))});
                }
            }
        }
    }
    hits.sort_by_key(|h|(h.rung,h.line));Some(hits)
}
fn csv_field(v:&str)->String{
    // Keep a CSV opened in a spreadsheet from interpreting arbitrary names/comments as formulas.
    let unsafe_start=v.trim_start().starts_with(['=','+','-','@'])||v.starts_with(['\t','\r','\n']);
    let v=if unsafe_start{format!("'{v}")}else{v.to_owned()};
    format!("\"{}\"",v.replace('"',"\"\""))
}
pub fn signal_rows<'a>(doc:&'a Document,filter:&str,kind:usize,sort:usize)->Vec<&'a cioprg_ladder::signals::Signal>{
    let needle=filter.trim().to_lowercase();
    let mut rows:Vec<_>=doc.index.iter().filter(|s|{
        let type_ok=match kind{1=>s.kind==Kind::Bit,2=>s.kind==Kind::Register,3=>s.kind==Kind::Word,_=>true};
        type_ok&&(needle.is_empty()||display_address(&s.addr,s.kind).to_lowercase().contains(&needle)
            ||doc.names.get(&s.addr).is_some_and(|n|n.short.to_lowercase().contains(&needle)||n.long.to_lowercase().contains(&needle))
            ||doc.notes.signal(&s.addr).is_some_and(|n|n.to_lowercase().contains(&needle)))
    }).collect();
    match sort{1=>rows.sort_by_key(|s|std::cmp::Reverse(s.reads())),2=>rows.sort_by_key(|s|std::cmp::Reverse(s.writes())),3=>rows.sort_by_key(|s|std::cmp::Reverse(s.uses.len())),_=>{}}
    rows
}
pub fn csv(doc:&Document,filter:&str,kind:usize,sort:usize)->String{
    let mut text=String::from("\u{feff}Address;Type;Short Name;Long Name;Source;Comment;Reads;Writes;Total Uses;Lines\n");
    for s in signal_rows(doc,filter,kind,sort){
        let addr=display_address(&s.addr,s.kind);
        let lines=s.uses.iter().map(|u|u.line.to_string()).collect::<Vec<_>>().join(", ");
        let fields=[addr.clone(),s.kind.ru().to_owned(),doc.names.short(&addr).unwrap_or("").into(),
            doc.names.long(&addr).unwrap_or("").into(),doc.names.source_of(&addr).unwrap_or("").into(),
            doc.notes.signal(&addr).unwrap_or("").into(),s.reads().to_string(),s.writes().to_string(),s.uses.len().to_string(),lines];
        text.push_str(&fields.iter().map(|s|csv_field(s)).collect::<Vec<_>>().join(";"));text.push('\n');
    }
    text
}
pub fn standalone_svg(rung:&cioprg_ladder::Rung)->String{
    // The core emits inline SVG with class names. Add XML namespace and the
    // required presentation rules, without relying on an HTML document.
    let inline=cioprg_ladder::svg::rung_svg(rung).replacen("<svg ","<svg xmlns=\"http://www.w3.org/2000/svg\" ",1);
    let (head,body)=inline.split_once('>').expect("core SVG root");
    format!("{head}><style>.ld{{font-family:Consolas,monospace}} .wire{{stroke:#1f2937;stroke-width:1.6}} .rail{{stroke:#0f172a;stroke-width:3}} .bar{{stroke:#1f2937;stroke-width:2.2}} .nc{{stroke:#1f2937;stroke-width:2.2;fill:none}} .paren{{fill:none;stroke:#1d4ed8;stroke-width:2}} .bx{{fill:#f8fafc;stroke:#1d4ed8;stroke-width:1.4}} text{{fill:#111827;font-size:11px}} .bt{{font-weight:700;font-size:10.5px;fill:#1e3a8a}} .bd{{font-size:10px;fill:#334155}} .mk{{font-size:9px;fill:#1d4ed8;font-weight:700}} .hit{{fill:transparent;stroke:none}}</style><rect width=\"100%\" height=\"100%\" fill=\"white\"/>{body}")
}
pub fn write_new(path:&Path,extension:&str,text:&str)->io::Result<PathBuf>{
    let mut path=path.to_owned();
    match path.extension().and_then(|x|x.to_str()){
        None=>{path.set_extension(extension);}
        Some(x) if x.eq_ignore_ascii_case(extension)=>{},
        _=>return Err(io::Error::new(io::ErrorKind::InvalidInput,format!("Ожидается расширение .{extension}"))),
    }
    let mut file=std::fs::OpenOptions::new().write(true).create_new(true).open(&path)?;
    let result=file.write_all(text.as_bytes()).and_then(|_|file.sync_all());drop(file);
    if let Err(e)=result{let _=std::fs::remove_file(&path);return Err(e);}
    Ok(path)
}
pub fn note_read(path:&Path)->(Notes,Option<String>){
    match Notes::load(&Notes::path_for(path)){
        Ok(n)=>(n,None),Err(e)=>(Notes::default(),Some(format!("Ошибка чтения комментариев. Запись заблокирована до перечитывания: {e}"))),
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn automatically_loads_case_variants_and_preserves_priorities(){
        let dir=std::env::temp_dir().join(format!("ladder-next-autonames-{}",std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let path=dir.join("CIOPRG.LST");
        std::fs::write(dir.join("ioname.dat"),"/IONAME\n//IN\nFirst,B,C,D\n").unwrap();
        std::fs::write(dir.join("iomname.dat"),"/IOMNAME\n//NAME\nRegister zero\n").unwrap();
        std::fs::write(dir.join("CIOPRG.NAM"),"///00010\nOverride,Long name\n").unwrap();
        let (names,errors)=auto_names(&path);
        assert!(errors.is_empty(),"{errors:?}");
        assert_eq!(names.short("#00010"),Some("Override"));
        assert_eq!(names.short("#00011"),Some("B"));
        assert_eq!(names.short("M0"),Some("Register zero"));
        assert_eq!(names.source_of("#00010"),Some("CIOPRG.NAM"));
        assert_eq!(names.source_of("#00011"),Some("ioname.dat"));
        assert_eq!(names.source_of("M0"),Some("iomname.dat"));
        assert_eq!(name_summary(&names),"CIOPRG.NAM: 1 · iomname.dat: 1 · ioname.dat: 3");
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn filename_resolution_exact_fallback_and_ambiguity(){
        use std::ffi::OsStr;
        let entries=vec![PathBuf::from("CIOPRG.NAM"),PathBuf::from("Cioprg.Nam")];
        assert_eq!(resolve_name_file(&entries,OsStr::new("CIOPRG.NAM")).unwrap(),Some(entries[0].as_path()));
        assert!(resolve_name_file(&entries,OsStr::new("cioprg.nam")).is_err());
        assert_eq!(resolve_name_file(&entries[..1],OsStr::new("cioprg.nam")).unwrap(),Some(entries[0].as_path()));
        assert_eq!(resolve_name_file(&entries,OsStr::new("IONAME.DAT")).unwrap(),None);
    }
    #[test]
    fn history_discards_forward_branch(){
        let a=Location{network:Network{section:0,offset:0},line:Some(10)};
        let b=Location{network:Network{section:0,offset:1},line:Some(20)};
        let c=Location{network:Network{section:1,offset:0},line:None};
        let mut h=History::default();h.record(a);h.record(a);h.record(b);
        assert_eq!(h.step(false),Some(a));h.record(c);assert!(!h.can_forward());assert_eq!(h.step(false),Some(a));
    }
    #[test]
    fn csv_uses_same_filter_as_signal_table(){
        let doc=Document::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/demo.lst")).unwrap();
        let rows=signal_rows(&doc,"#20010",1,2);
        assert_eq!(rows.len(),1);
        let text=csv(&doc,"#20010",1,2);
        assert_eq!(text.lines().count(),2);
        assert!(text.contains("#20010"));
        assert!(signal_rows(&doc,"#20010",2,2).is_empty());
    }
    #[test]
    fn export_quotes_and_neutralizes_formulas(){
        assert_eq!(csv_field("a;\"b\nc"),"\"a;\"\"b\nc\"");
        assert_eq!(csv_field("=1+2"),"\"'=1+2\"");
    }
    #[test]
    fn standalone_svg_has_namespace_and_strokes(){
        let p=cioprg_ladder::parser::parse("/CIOPRG YAS\n//NAME TEST\nPART 1\nSTR #10010\nOUT #20010\nEND\n");
        let s=standalone_svg(&p.sections[0].rungs[0]);
        assert!(s.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
        assert!(s.contains(".wire{stroke:"));
        assert!(s.ends_with("</svg>"));
    }
    #[test]
    fn safe_export_does_not_replace_existing_file(){
        let dir=std::env::temp_dir().join(format!("ladder-next-export-{}",std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let path=dir.join("test.csv");
        write_new(&path,"csv","first").unwrap();
        assert!(write_new(&path,"csv","second").is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(),"first");
        assert!(write_new(&dir.join("test.lst"),"csv","bad").is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
