//! Independent, read-only baseline/candidate workspace. All coordinates are side-local.
use crate::{document::{Document, Network}, workspace::Options};
use cioprg_ladder::{
    compare::{self, Change, Comparison, Location, MatchKind},
    theme::Settings,
    trace::Profile,
};
use eframe::egui;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side { Before, After }
impl Side {
    fn index(self) -> usize { match self { Self::Before => 0, Self::After => 1 } }
    fn title(self) -> &'static str { match self { Self::Before => "ДО · Baseline", Self::After => "ПОСЛЕ · Candidate" } }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RowKey { Header, Section(usize), Network(usize, usize) }
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum Filter { #[default] Changes, All, Modified, Added, Removed, Reordered, Ambiguous, Notes }
impl Filter {
    const ALL: [(Self, &'static str); 8] = [
        (Self::Changes,"Все изменения"), (Self::All,"Все строки"), (Self::Modified,"Изменённые"),
        (Self::Added,"Добавленные"), (Self::Removed,"Удалённые"), (Self::Reordered,"Порядок"),
        (Self::Ambiguous,"Неоднозначные"), (Self::Notes,"Комментарии"),
    ];
    fn matches(self, row: &Row) -> bool {
        match self {
            Self::Changes => row.change != Change::Unchanged || row.reordered || row.notes,
            Self::All => true,
            Self::Modified => row.change == Change::Modified,
            Self::Added => row.change == Change::Added,
            Self::Removed => row.change == Change::Removed,
            Self::Reordered => row.reordered,
            Self::Ambiguous => row.change == Change::Ambiguous,
            Self::Notes => row.notes,
        }
    }
}
struct Row {
    key: RowKey, change: Change, reordered: bool, notes: bool,
    label: String, search: String,
}
fn status(c: Change) -> &'static str {
    match c { Change::Unchanged=>"Без изменений", Change::Modified=>"Изменено",
        Change::Added=>"Добавлено", Change::Removed=>"Удалено", Change::Ambiguous=>"Неоднозначно" }
}
fn location(n: Option<&compare::Network>) -> String {
    n.map_or_else(||"—".into(), |n| format!("сеть {} / L{}",n.location.network,n.location.line))
}
fn network_key(doc: &Document, loc: Location) -> Option<Network> {
    let section = doc.program.sections.get(loc.section)?;
    let offset = section.rungs.iter().position(|r| r.index == loc.network && r.line == loc.line)?;
    Some(Network { section: loc.section, offset })
}
fn rows(result: &Comparison, before: &Document, after: &Document) -> Vec<Row> {
    let mut rows = Vec::new();
    let header = if result.header_changed {Change::Modified} else {Change::Unchanged};
    rows.push(Row {key:RowKey::Header,change:header,reordered:false,notes:false,
        label:"Заголовок / allocation table".into(),
        search:format!("header заголовок {:?} {:?}",before.program.header,after.program.header).to_lowercase()});
    for (i,s) in result.sections.iter().enumerate() {
        let structural_change = if s.before.is_some() && s.after.is_some()
            && !s.messages_changed && !s.end_changed && !s.reordered { Change::Unchanged } else {s.change};
        let mut search = s.title.to_lowercase();
        for (doc, index) in [(before,s.before),(after,s.after)] {
            if let Some(index) = index {
                for m in &doc.program.sections[index].messages { search.push(' '); search.push_str(&m.to_lowercase()); }
            }
        }
        rows.push(Row {key:RowKey::Section(i),change:structural_change,reordered:s.reordered,notes:false,
            label:format!("{} · секция{}",s.title,if s.messages_changed {" · сообщения"} else {""}),search});
        for (j,n) in s.networks.iter().enumerate() {
            let label = format!("{} · {} → {}",s.title,location(n.before.as_ref()),location(n.after.as_ref()));
            let mut search = label.to_lowercase();
            for (net,doc) in [(n.before.as_ref(),before),(n.after.as_ref(),after)] {
                if let Some(net) = net {
                    search.push(' '); search.push_str(&net.text.to_lowercase());
                    if let Some(rung)=network_key(doc,net.location).and_then(|k|doc.rung(k)){
                        for note in &rung.notes { search.push(' ');search.push_str(&note.to_lowercase()); }
                    }
                    for addr in net.access.reads.iter().chain(&net.access.writes).chain(&net.access.implicit_writes) {
                        search.push(' '); search.push_str(&addr.to_lowercase());
                        if let Some(name) = doc.names.short(addr).or_else(||doc.names.long(addr)) {
                            search.push(' '); search.push_str(&name.to_lowercase());
                        }
                    }
                }
            }
            rows.push(Row {key:RowKey::Network(i,j),change:n.change,reordered:n.reordered,notes:n.notes_changed,label,search});
        }
    }
    rows
}

#[derive(Clone, Copy, Debug)]
pub struct Jump { pub side: Side, pub location: Location, pub line: usize }

pub struct Workspace {
    pub active: bool,
    docs: [Option<Document>; 2],
    result: Option<Comparison>,
    rows: Vec<Row>,
    visible: Vec<usize>,
    filter: Filter,
    query: String,
    selected: Option<RowKey>,
    lines: [Option<usize>; 2],
    zoom: f32,
    error: Option<String>,
    revision: u64,
    reset_scroll: bool,
    impact: crate::impact::View,
}
impl Default for Workspace {
    fn default() -> Self {
        Self { active:false,docs:[None,None],result:None,rows:vec![],visible:vec![],filter:Filter::Changes,
            query:String::new(),selected:None,lines:[None,None],zoom:1.0,error:None,revision:0,reset_scroll:true,impact:Default::default() }
    }
}
impl Workspace {
    pub fn document(&self, side: Side) -> Option<&Document> { self.docs[side.index()].as_ref() }
    pub fn set_error(&mut self, error: String) { self.error=Some(error); }
    fn rebuild(&mut self) {
        self.impact.reset();
        self.result=None; self.rows.clear(); self.visible.clear(); self.selected=None; self.lines=[None,None];self.reset_scroll=true;
        self.revision=self.revision.wrapping_add(1);
        if let [Some(a),Some(b)] = &self.docs {
            let result=compare::compare(&a.program,&b.program,Profile::Yrc1000);
            self.rows=rows(&result,a,b);
            self.result=Some(result);
        }
        self.refilter();
    }
    fn replace(&mut self, side: Side, path: &Path) {
        match Document::open(path) {
            Ok(doc)=>{ self.docs[side.index()]=Some(doc); self.error=None; self.rebuild(); },
            Err(e)=>self.set_error(format!("{}: не удалось открыть {}: {e}",side.title(),path.display())),
        }
    }
    /// Transactional pair selection from a project; failed load preserves both snapshots.
    #[cfg(test)]
    pub fn open_pair(&mut self,before:&Path,after:&Path)->Result<(),String>{
        self.open_pair_checked(before,None,after,None)
    }
    pub fn open_pair_checked(&mut self,before:&Path,before_fp:Option<cioprg_ladder::inventory::Fingerprint>,after:&Path,after_fp:Option<cioprg_ladder::inventory::Fingerprint>)->Result<(),String>{
        for p in [before,after]{
            if !std::fs::metadata(p).map_err(|e|format!("{}: {e}",p.display()))?.is_file(){return Err(format!("{}: не файл",p.display()));}
        }
        let b=Document::open_checked(before,before_fp).map_err(|e|format!("Baseline: {e}"))?;
        let a=Document::open_checked(after,after_fp).map_err(|e|format!("Candidate: {e}"))?;
        self.docs=[Some(b),Some(a)];self.error=None;self.rebuild();self.active=true;Ok(())
    }
    fn pick(&mut self, side: Side) {
        if let Some(path)=rfd::FileDialog::new().add_filter("CIOPRG.LST",&["lst","LST"]).pick_file() {
            self.replace(side,&path);
        }
    }
    fn reload(&mut self) {
        // Both reads must succeed before replacing either snapshot.
        let [Some(a),Some(b)]=&self.docs else {return};
        match Document::open(&a.path).and_then(|a|Document::open(&b.path).map(|b|[Some(a),Some(b)])) {
            Ok(docs)=>{ self.docs=docs;self.error=None;self.rebuild(); },
            Err(e)=>self.set_error(format!("Не удалось перечитать пару; прежние снимки сохранены: {e}")),
        }
    }
    fn swap(&mut self) { self.docs.swap(0,1);self.error=None;self.rebuild(); }
    fn refilter(&mut self) {
        let q=self.query.trim().to_lowercase();
        self.visible=self.rows.iter().enumerate().filter(|(_,r)|self.filter.matches(r)&&r.search.contains(&q))
            .map(|(i,_)|i).collect();
        if !self.visible.iter().any(|&i|Some(self.rows[i].key)==self.selected) {
            self.select(self.visible.first().map(|&i|self.rows[i].key));
        }
    }
    fn select(&mut self, key: Option<RowKey>) {
        if self.selected!=key {self.selected=key;self.lines=[None,None];self.reset_scroll=true;}
    }
    pub fn show(&mut self, ui:&mut egui::Ui, current:Option<PathBuf>, settings:Settings, options:Options) -> Option<Jump> {
        ui.heading("COMPARE · сравнение версий CIOPRG");
        ui.small("Снимки только для чтения · YRC1000 · статическое сравнение, не эмуляция контроллера");
        ui.columns(2,|cols| {
            for (i,side) in [Side::Before,Side::After].into_iter().enumerate() {
                let ui=&mut cols[i];
                ui.horizontal(|ui| {
                    ui.strong(side.title());
                    if ui.button("Открыть…").clicked(){self.pick(side);}
                    if i==0 && ui.add_enabled(current.is_some(),egui::Button::new("Текущий файл с диска")).clicked() {
                        if let Some(p)=&current {self.replace(side,p);}
                    }
                });
                if let Some(doc)=self.document(side) {
                    ui.label(format!("{} · {} сетей",doc.file_name(),doc.program.rung_count()))
                        .on_hover_text(doc.path.display().to_string());
                    ui.add(egui::Label::new(doc.path.display().to_string()).truncate());
                    if !doc.name_errors.is_empty() || doc.notes_error.is_some() {
                        ui.colored_label(ui.visuals().warn_fg_color,"Замечания к именам / комментариям")
                            .on_hover_text(doc.name_errors.iter().chain(doc.notes_error.iter()).cloned().collect::<Vec<_>>().join("\n"));
                    }
                } else {ui.weak("Файл не выбран");}
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(self.result.is_some(),egui::Button::new("⇄ Поменять местами")).clicked(){self.swap();}
            if ui.add_enabled(self.result.is_some(),egui::Button::new("Перечитать оба")).clicked(){self.reload();}
            if ui.button("Очистить пару").clicked(){
                self.docs=[None,None];self.error=None;self.rebuild();
            }
        });
        if let Some(e)=&self.error {ui.colored_label(ui.visuals().error_fg_color,e);}
        let Some(result)=&self.result else {ui.separator();ui.label("Выберите исходную и изменённую версии.");return None};
        if let [Some(before),Some(after)]=&self.docs {
            if self.impact.active {
                return self.impact.show(ui,result,before,after);
            }
            let selected_scope=match self.selected {Some(RowKey::Network(section,network))=>Some(cioprg_ladder::impact::Scope::Network{section,network}),_=>None};
            ui.horizontal_wrapped(|ui|{
                if ui.button("Impact · все изменения").clicked(){
                    self.impact.start(result,before,after,cioprg_ladder::impact::Scope::All);
                }
                if ui.add_enabled(selected_scope.is_some(),egui::Button::new("Impact · выбранная сеть")).clicked(){
                    if let Some(scope)=selected_scope{self.impact.start(result,before,after,scope);}
                }
            });
            if self.impact.active {return self.impact.show(ui,result,before,after);}
        }
        let counts=[Change::Modified,Change::Added,Change::Removed,Change::Ambiguous,Change::Unchanged]
            .map(|c|(c,result.networks().filter(|n|n.change==c).count()));
        ui.horizontal_wrapped(|ui| {
            for (c,n) in counts { ui.label(format!("{}: {n}",status(c))); }
            ui.label(format!("Порядок: {}",result.networks().filter(|n|n.reordered).count()));
        });
        if result.incomplete() {ui.colored_label(ui.visuals().warn_fg_color,"REVIEW REQUIRED · неполная семантика или неоднозначные совпадения");}
        else {ui.label("Сравнение завершено в пределах модели. Эквивалентность исполнения не доказана.");}
        let old=(self.filter,self.query.clone());
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("compare-filter")
                .selected_text(Filter::ALL.iter().find(|(f,_)|*f==self.filter).unwrap().1)
                .show_ui(ui,|ui|for (f,label) in Filter::ALL {ui.selectable_value(&mut self.filter,f,label);});
            ui.add(egui::TextEdit::singleline(&mut self.query).hint_text("Секция / адрес / инструкция / имя").desired_width(250.));
            if ui.small_button("×").on_hover_text("Очистить поиск").clicked(){self.query.clear();}
        });
        if old!=(self.filter,self.query.clone()){self.refilter();}
        ui.small(format!("Строк: {} / {} (включая заголовок и секции)",self.visible.len(),self.rows.len()));
        let row_height=ui.spacing().interact_size.y;
        let mut selected=self.selected;
        egui::ScrollArea::vertical().id_salt(("compare-list",self.revision)).max_height((ui.available_height()*0.28).clamp(58.,190.))
            .show_rows(ui,row_height,self.visible.len(),|ui,range| {
                for i in range {
                    let r=&self.rows[self.visible[i]];
                    let text=format!("{} · {}{}{}",status(r.change),r.label,
                        if r.reordered {" · порядок"}else{""}, if r.notes {" · комментарии"}else{""});
                    if ui.add(egui::Button::selectable(selected==Some(r.key),&text).truncate()).on_hover_text(text).clicked(){selected=Some(r.key);}
                }
            });
        self.select(selected);
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Ladder");
            if ui.small_button("−").clicked(){self.zoom=(self.zoom-0.1).max(0.5);}
            if ui.small_button(format!("{:.0}%",self.zoom*100.)).clicked(){self.zoom=1.;}
            if ui.small_button("+").clicked(){self.zoom=(self.zoom+0.1).min(2.);}
            ui.weak("Общий масштаб · независимая прокрутка");
        });
        let Some(result)=&self.result else {return None};
        let mut jump=None;
        let key=self.selected;
        let revision=self.revision;
        let reset_scroll=std::mem::take(&mut self.reset_scroll);
        let [Some(before),Some(after)]=&self.docs else {return None};
        let height=ui.available_height().max(48.);
        // Keep review details visible by side even when no change matches the current filter.
        ui.columns(2,|cols| {
            for (i,(side,doc,diagnostics)) in [(Side::Before,before,&result.before_diagnostics),(Side::After,after,&result.after_diagnostics)].into_iter().enumerate() {
                cols[i].strong(side.title());
                let mut scroll=egui::ScrollArea::both().id_salt(("compare-side",revision,i)).max_height((height-22.).max(24.))
                    .auto_shrink([false,false]);
                if reset_scroll {scroll=scroll.scroll_offset(egui::Vec2::ZERO);}
                scroll.show(&mut cols[i],|ui| {
                        if !diagnostics.is_empty() {
                            egui::CollapsingHeader::new(format!("Диагностика: {}",diagnostics.len()))
                                .id_salt(("compare-diag",i)).show(ui,|ui| {
                                    for d in diagnostics {
                                        let loc=d.source.map(|s|Location{section:s.section,network:s.network,
                                            line:doc.program.sections.get(s.section).and_then(|sec|sec.rungs.iter().find(|r|r.index==s.network)).map_or(s.line,|r|r.line)});
                                        ui.horizontal(|ui| {
                                            if let Some(loc)=loc.filter(|loc|network_key(doc,*loc).is_some()) {
                                                if ui.small_button("↗").clicked(){jump=Some(Jump{side,location:loc,line:d.source.unwrap().line});}
                                            }
                                            ui.label(format!("{:?}: {}",d.source,d.message));
                                        });
                                    }
                                });
                        }
                        match key {
                            Some(RowKey::Header)=>{
                                let h=&doc.program.header;
                                ui.heading("Заголовок");
                                for (name,value) in [("Magic",&h.magic),("NAME",&h.name),("ATTR",&h.attr),("CIOAP",&h.cioap),("KEY",&h.key)]{
                                    ui.monospace(format!("{name}: {value}"));
                                }
                                ui.strong("Allocation / прочие строки");
                                for line in h.preamble.iter().chain(&h.extra) {ui.monospace(line);}
                            }
                            Some(RowKey::Section(s))=>{
                                let s=&result.sections[s];
                                let section=if i==0 {s.before}else{s.after};
                                if let Some(section)=section.and_then(|s|doc.program.sections.get(s)) {
                                    ui.heading(&section.title);
                                    ui.label(format!("LST {} · END {:?} · {} сетей",section.line,section.end_line,section.rungs.len()));
                                    for m in &section.messages {ui.monospace(m);}
                                }else{ui.weak("Секция отсутствует на этой стороне");}
                            }
                            Some(RowKey::Network(s,n))=>{
                                let n=&result.sections[s].networks[n];
                                let net=if i==0 {n.before.as_ref()}else{n.after.as_ref()};
                                if let Some(net)=net {
                                    let match_label=match n.matched_by {
                                        Some(MatchKind::Exact)=>"Точное совпадение последовательности",
                                        Some(MatchKind::IdenticalSequence)=>"Одинаковая последовательность секции",
                                        Some(MatchKind::Destination)=>"Кандидат: одинаковые явные назначения",
                                        None=>"Без сопоставления",
                                    };
                                    ui.label(format!("{} · {match_label}",location(Some(net))));
                                    if let Some(k)=network_key(doc,net.location) {
                                        if ui.button("↗ Открыть сеть в просмотрщике").clicked(){
                                            jump=Some(Jump{side,location:net.location,line:self.lines[i].unwrap_or(net.location.line)});
                                        }
                                        crate::ladder::compare_network(ui,doc,k,settings,options,self.zoom,&mut self.lines[i]);
                                        ui.separator();
                                        ui.strong("Исходные инструкции");
                                        let rung=doc.rung(k).unwrap();
                                        for row in crate::document::source_rows(rung) {
                                            let text=format!("{:>6}  {}",row.line,row.raw);
                                            if ui.selectable_label(self.lines[i]==Some(row.line),egui::RichText::new(text).monospace()).clicked(){self.lines[i]=Some(row.line);}
                                        }
                                        if !rung.notes.is_empty(){ui.strong("Комментарии LST");for note in &rung.notes {ui.label(note);}}
                                    } else {ui.colored_label(ui.visuals().error_fg_color,"Сеть не разрешена в снимке");}
                                    ui.separator();
                                    for (label,addrs) in [("Чтение",&net.access.reads),("Запись",&net.access.writes),("Неявная запись",&net.access.implicit_writes)] {
                                        ui.label(format!("{label}: {}",addrs.iter().cloned().collect::<Vec<_>>().join(", ")));
                                    }
                                    if net.access.potential {ui.colored_label(ui.visuals().warn_fg_color,"Есть потенциальные связи");}
                                } else {ui.weak("Сеть отсутствует на этой стороне (нет сопоставленной сети)");}
                            }
                            None=>{ui.weak("Нет строк по текущему фильтру");}
                        }
                    });
            }
        });
        jump
    }
}

pub fn resolve_jump(snapshot:&Document, jump:Jump) -> Result<(Document, Network, usize),String> {
    let fresh=Document::open(&snapshot.path).map_err(|e|format!("Не удалось открыть источник: {e}"))?;
    if !snapshot.same_source(&fresh) {
        return Err("Исходный LST изменён на диске. Перечитайте пару перед переходом.".into());
    }
    let key=network_key(&fresh,jump.location).ok_or("Сеть не найдена в источнике")?;
    if !crate::document::source_rows(fresh.rung(key).unwrap()).iter().any(|r|r.line==jump.line) {
        return Err("Строка не принадлежит выбранной сети".into());
    }
    Ok((fresh,key,jump.line))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs,sync::atomic::{AtomicU64,Ordering}};
    struct Fixture { dir: PathBuf }
    impl Fixture {
        fn new()->Self {
            static ID:AtomicU64=AtomicU64::new(0);
            let dir=std::env::temp_dir().join(format!("cioprg-compare-{}-{}",std::process::id(),ID.fetch_add(1,Ordering::Relaxed)));
            fs::create_dir(&dir).unwrap();
            Self{dir}
        }
        fn listing(&self,name:&str,body:&str)->PathBuf {
            let p=self.dir.join(name);
            fs::write(&p,format!("/CIOPRG YAS\n//NAME TEST\nPART 1\n{body}\nEND\n")).unwrap();p
        }
    }
    impl Drop for Fixture {fn drop(&mut self){let _=fs::remove_dir_all(&self.dir);}}
    fn pair(f:&Fixture)->Workspace {
        let a=f.listing("before.lst","STR #10010\nOUT #20010\nSTR #10011\nOUT #20011");
        let b=f.listing("after.lst","STR-NOT #10010\nOUT #20010\nSTR #10012\nOUT #20012");
        let mut w=Workspace::default();w.replace(Side::Before,&a);w.replace(Side::After,&b);w
    }
    #[test]
    fn fa_01_empty_pair_has_side_local_diagnostics_and_rebuild_recovers() {
        let f=Fixture::new();
        let empty=f.listing("empty.lst","");
        let valid=f.listing("valid.lst","STR #10010\nOUT #20010");
        let mut w=Workspace::default();
        for (b,a,bad_b,bad_a) in [
            (&empty,&empty,true,true),(&empty,&valid,true,false),
            (&valid,&empty,false,true),(&valid,&valid,false,false),
        ] {
            w.open_pair(b,a).unwrap();
            let c=w.result.as_ref().unwrap();
            assert_eq!(c.incomplete(),bad_b||bad_a);
            let diagnostic="No Ladder instructions (empty listing)";
            assert_eq!(c.before_diagnostics.iter().any(|d|d.message==diagnostic),bad_b);
            assert_eq!(c.after_diagnostics.iter().any(|d|d.message==diagnostic),bad_a);
            let [Some(b),Some(a)]=&w.docs else{panic!("missing pair")};
            w.impact.start(c,b,a,cioprg_ladder::impact::Scope::All);
            assert!(w.impact.active);
            let impact=w.impact.test_result().unwrap();
            assert_eq!(impact.incomplete(),bad_b||bad_a);
            assert_eq!(impact.before.diagnostics.iter().any(|d|d.message==diagnostic),bad_b);
            assert_eq!(impact.after.diagnostics.iter().any(|d|d.message==diagnostic),bad_a);
        }
    }
    #[test]
    fn cw_a01_independent_pair_and_default_filter() {
        let f=Fixture::new();let w=pair(&f);
        assert_eq!(w.visible.len(),3);
        assert_eq!(w.selected,Some(RowKey::Network(0,0)));
        assert_ne!(w.document(Side::Before).unwrap().path,w.document(Side::After).unwrap().path);
        assert_eq!(w.result.as_ref().unwrap().networks().count(),3);
    }
    #[test]
    fn cw_a02_filters_and_selection_reset() {
        let f=Fixture::new();let mut w=pair(&f);
        w.lines=[Some(4),Some(4)];
        w.filter=Filter::Added;w.refilter();
        assert_eq!(w.visible.len(),1);
        assert_eq!(w.lines,[None,None]);
        w.query="#20011".into();w.refilter();assert!(w.visible.is_empty());assert_eq!(w.selected,None);
        w.filter=Filter::Removed;w.refilter();assert_eq!(w.visible.len(),1);
    }
    #[test]
    fn cw_a03_swap_and_rebuild() {
        let f=Fixture::new();let mut w=pair(&f);
        let before=w.document(Side::Before).unwrap().path.clone();
        let old=w.revision;w.swap();
        assert_eq!(w.document(Side::After).unwrap().path,before);
        assert_ne!(w.revision,old);
        let added=w.result.as_ref().unwrap().networks().find(|n|n.change==Change::Added).unwrap();
        assert!(added.after.as_ref().unwrap().access.writes.contains("#20011"));
    }
    #[test]
    fn cw_a04_failed_replacement_and_atomic_reload() {
        let f=Fixture::new();let mut w=pair(&f);
        let old=w.revision;
        let a=w.document(Side::Before).unwrap().path.clone();
        let b=w.document(Side::After).unwrap().path.clone();
        w.replace(Side::Before,&f.dir.join("missing.lst"));
        assert_eq!(w.revision,old);assert!(w.error.is_some());assert_eq!(w.document(Side::Before).unwrap().path,a);
        fs::write(&a,b"changed").unwrap();fs::remove_file(b).unwrap();w.reload();
        assert_eq!(w.revision,old);assert_eq!(w.document(Side::Before).unwrap().program.rung_count(),2);
    }
    #[test]
    fn cw_a05_side_local_source_and_stale_rejection() {
        let f=Fixture::new();let w=pair(&f);
        let n=w.result.as_ref().unwrap().networks().find(|n|n.change==Change::Modified).unwrap();
        let loc=n.after.as_ref().unwrap().location;
        let doc=w.document(Side::After).unwrap();
        let jump=Jump{side:Side::After,location:loc,line:loc.line+1};
        let (fresh,k,line)=resolve_jump(doc,jump).unwrap();assert_eq!(line,loc.line+1);
        assert_eq!(fresh.rung(k).unwrap().instrs[0].op,"STR-NOT");
        assert!(resolve_jump(doc,Jump{line:999,..jump}).is_err());
        fs::write(&doc.path,b"changed").unwrap();
        assert!(resolve_jump(doc,jump).is_err());
    }
    #[test]
    fn cw_a06_identical_and_metadata_rows() {
        let f=Fixture::new();
        let a=f.listing("a.lst","STR #10010\nOUT #20010");
        let mut w=Workspace::default();w.replace(Side::Before,&a);w.replace(Side::After,&a);
        assert!(w.visible.is_empty());assert!(w.selected.is_none());
        w.filter=Filter::All;w.refilter();assert_eq!(w.visible.len(),3);
        assert_eq!(w.selected,Some(RowKey::Header));
    }
    #[test]
    fn cw_a07_ambiguous_and_notes_filters() {
        let f=Fixture::new();
        let a=f.listing("a.lst","STR #10010\nOUT #20010\nSTR #10011\nOUT #20010\n// old\nSTR #10012\nOUT #20012");
        let b=f.listing("b.lst","STR #10013\nOUT #20010\nSTR #10014\nOUT #20010\n// new\nSTR #10012\nOUT #20012");
        let mut w=Workspace::default();w.replace(Side::Before,&a);w.replace(Side::After,&b);
        assert!(w.result.as_ref().unwrap().incomplete());
        w.filter=Filter::Ambiguous;w.refilter();assert_eq!(w.visible.len(),4);
        w.filter=Filter::Notes;w.query="new".into();w.refilter();assert_eq!(w.visible.len(),1);
    }
    #[test]
    fn cw_a08_read_only_files_and_successful_reload() {
        let f=Fixture::new();let mut w=pair(&f);
        let a=w.document(Side::Before).unwrap().path.clone();
        let b=w.document(Side::After).unwrap().path.clone();
        let bytes=fs::read(&a).unwrap();let bytes_b=fs::read(&b).unwrap();
        w.swap();w.reload();assert_eq!(fs::read(&a).unwrap(),bytes);assert_eq!(fs::read(&b).unwrap(),bytes_b);
        assert_eq!(fs::read_dir(&f.dir).unwrap().count(),2);
    }
    #[test]
    fn cw_a09_headless_render_for_two_window_sizes() {
        let f=Fixture::new();let mut w=pair(&f);
        let ctx=egui::Context::default();
        for (size,mode) in [(egui::vec2(800.,480.),cioprg_ladder::theme::Mode::Dark),
            (egui::vec2(1180.,760.),cioprg_ladder::theme::Mode::Light)] {
            let settings=Settings{mode,palette:cioprg_ladder::theme::Palette::Blue};
            crate::theme::apply(&ctx,settings);
            let input=egui::RawInput{screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,size)),..Default::default()};
            let output=ctx.run_ui(input,|ui|{
                egui::CentralPanel::default().show(ui,|ui|{
                    assert!(w.show(ui,None,settings,Options::default()).is_none());
                });
            });
            assert!(!output.shapes.is_empty());
            output.drop_without_applying_deltas();
        }
    }

    #[test]
    fn ci_w01_impact_resets_on_pair_revision(){
        let f=Fixture::new();let mut w=pair(&f);
        let [Some(b),Some(a)]=&w.docs else{panic!("missing pair")};
        w.impact.start(w.result.as_ref().unwrap(),b,a,cioprg_ladder::impact::Scope::All);
        assert!(w.impact.active);
        w.replace(Side::Before,&f.dir.join("missing.lst"));
        assert!(w.impact.active);
        w.swap();
        assert!(!w.impact.active);
    }
    #[test]
    fn ci_w02_headless_impact_render_and_return(){
        let f=Fixture::new();let mut w=pair(&f);
        let [Some(b),Some(a)]=&w.docs else{panic!("missing pair")};
        w.impact.start(w.result.as_ref().unwrap(),b,a,cioprg_ladder::impact::Scope::All);
        let ctx=egui::Context::default();
        let settings=Settings{mode:cioprg_ladder::theme::Mode::Dark,palette:cioprg_ladder::theme::Palette::Blue};
        let input=egui::RawInput{screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,egui::vec2(1180.,760.))),..Default::default()};
        let output=ctx.run_ui(input,|ui|{
            egui::CentralPanel::default().show(ui,|ui|{
                assert!(w.show(ui,None,settings,Options::default()).is_none());
            });
        });
        assert!(!output.shapes.is_empty());
        output.drop_without_applying_deltas();
        assert!(w.impact.active);
    }
    #[test]
    fn we_w03_project_pair_atomic_open(){
        let f=Fixture::new();let mut w=pair(&f);
        let old=w.revision;
        let a=w.document(Side::Before).unwrap().path.clone();
        let b=w.document(Side::After).unwrap().path.clone();
        assert!(w.open_pair(&a,&f.dir.join("missing.lst")).is_err());assert_eq!(w.revision,old);
        let wrong=cioprg_ladder::inventory::Fingerprint::from_bytes(b"wrong");
        assert!(w.open_pair_checked(&a,None,&b,Some(wrong)).is_err());assert_eq!(w.revision,old);
        w.open_pair(&b,&a).unwrap();assert!(w.active);assert_ne!(w.revision,old);
        assert_eq!(w.document(Side::Before).unwrap().path,b);
    }

}
