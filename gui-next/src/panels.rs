use crate::{document::{Document, Network, source_rows}, ladder::Selection, engineering::{self,Action,Target}};
use cioprg_ladder::search::Hit;
use eframe::egui::{self, RichText, ScrollArea};
use egui_extras::{Column, TableBuilder};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab { Mnemonics, Signals, Search, Messages }
impl Tab {
    pub fn all() -> [(Self,&'static str);4] {
        [(Self::Mnemonics,"Мнемоники"),(Self::Signals,"Сигналы"),(Self::Search,"Поиск"),(Self::Messages,"Alarm / Message")]
    }
}
pub fn navigator(ui:&mut egui::Ui, doc:&Document, filter:&str, selected:&mut Option<Network>,action:&mut Option<Action>) {
    let filter=filter.trim().to_lowercase();
    ScrollArea::vertical().id_salt("navigator").show(ui, |ui| {
        for (section, rows) in doc.rows.iter().enumerate() {
            if rows.is_empty(){continue;}
            let filtered:Vec<_> = rows.iter().filter(|(_,label)|filter.is_empty() || label.to_lowercase().contains(&filter)).collect();
            if filtered.is_empty(){continue;}
            egui::CollapsingHeader::new(format!("{} · {}",doc.program.sections[section].title,filtered.len()))
                .id_salt(section).default_open(true).show(ui,|ui|{
                    for (key,label) in filtered {
                        let target=Target::Network(*key);
                        let mark=if doc.bound_note(*key).is_some(){" [*]"}else if doc.stored_note(&target).is_some(){" [?]"}else{""};
                        let response=ui.selectable_label(*selected==Some(*key),RichText::new(format!("{label}{mark}")).monospace());
                        if response.clicked(){*selected=Some(*key);}
                        response.context_menu(|ui|engineering::menu(ui,target,action));
                    }
                });
        }
    });
}
pub fn inspector(ui:&mut egui::Ui, doc:&Document, selected:Option<Network>, picked:Option<&Selection>,signal:Option<&str>,action:&mut Option<Action>) {
    ui.strong("ИНСПЕКТОР");ui.separator();
    ScrollArea::vertical().id_salt("inspector").show(ui,|ui|{
        if let Some((key,rung))=selected.and_then(|k|doc.rung(k).map(|r|(k,r))){
            ui.strong(format!("{} · сеть {}",doc.program.sections[key.section].title,rung.index));
            ui.label(format!("LST: {} · {} инструкций · {}",rung.line,rung.instrs.len(),rung.out.op()));
            if let Some(note)=doc.bound_note(key){ui.label(note);}
            else if doc.stored_note(&Target::Network(key)).is_some(){ui.weak("[?] Привязка комментария не подтверждена");}
            if ui.small_button("Комментарий к сети…").clicked(){*action=Some(Action::Edit(Target::Network(key)));}
            ui.separator();
        }
        if let Some(p)=picked.filter(|p|Some(p.network)==selected){
            if let Some(op)=&p.op{
                ui.strong(op);
                if let Some(info)=cioprg_ladder::instr::info(op){
                    ui.label(info.title);
                    if let Some(param)=p.parameter.and_then(|n|info.params.get(n)){ui.label(format!("{}: {}",param.name,param.types));}
                }
            }
        }
        if let Some(addr)=signal.or_else(||picked.and_then(|p|p.address.as_deref())){
            ui.strong(egui::RichText::new(addr).monospace());
            if let Some(n)=doc.names.get(addr){ui.label(&n.short);ui.label(&n.long);ui.small(format!("Источник: {}",n.source));}
            if let Some(n)=doc.notes.signal(addr){ui.label(n);}
            if ui.small_button("Комментарий к сигналу…").clicked(){*action=Some(Action::Edit(Target::Signal(addr.into())));}
            ui.horizontal_wrapped(|ui|{
                for (title,prefix) in [("Все","addr:"),("Чтения","read:"),("Записи","write:")]{
                    if ui.small_button(title).clicked(){*action=Some(Action::Search(format!("{prefix}{addr}")));}
                }
                if ui.small_button("Копировать").clicked(){ui.ctx().copy_text(addr.to_owned());}
            });
            if let Some(s)=doc.index.get(addr){
                ui.strong(format!("CROSS REFERENCE · {}",s.uses.len()));
                ui.small(format!("Чтений: {} · записей: {}",s.reads(),s.writes()));
                for u in &s.uses{
                    let role=match u.role{cioprg_ladder::instr::Role::Read=>"R",cioprg_ladder::instr::Role::Write=>"W",cioprg_ladder::instr::Role::ReadWrite=>"R/W"};
                    let title=format!("{role} · {} / {} · LST {} · {}{}",doc.program.sections[u.section].title,u.rung_index,u.line,u.op,if u.covered{" (диапазон)"}else{""});
                    if ui.link(title).clicked(){
                        if let Some(offset)=doc.program.sections[u.section].rungs.iter().position(|r|r.index==u.rung_index){
                            *action=Some(Action::Jump(Network{section:u.section,offset},u.line));
                        }
                    }
                }
            }else{ui.weak("Нет подтверждённых ссылок в индексе");}
            ui.separator();
        }
        ui.small(format!("Сигналов: {} · имён: {} · комментариев: {}",doc.index.len(),doc.names.len(),doc.notes.len()));
        if let Some(e)=&doc.notes_error{ui.colored_label(egui::Color32::from_rgb(210,78,70),e);}
        for e in &doc.name_errors{ui.colored_label(egui::Color32::from_rgb(210,155,35),e);}
        if doc.warning_count()!=0{
            egui::CollapsingHeader::new(format!("Диагностика ({})",doc.warning_count())).show(ui,|ui|{
                for warning in doc.program.warnings.iter().chain(doc.index.warnings.iter()){ui.label(warning);}
            });
        }
    });
}
pub fn dock(ui:&mut egui::Ui,doc:&Document,tab:Tab,selected:Option<Network>,hits:&[Hit],source:Option<usize>,hit_pos:Option<usize>,signal_filter:&str,signal_sort:usize,action:&mut Option<Action>)->Option<(Network,usize)> {
    let mut jump=None;
    match tab {
        Tab::Mnemonics=>{
            ScrollArea::both().id_salt("mnemonics").show(ui,|ui|{
                if let Some(rung)=selected.and_then(|k|doc.rung(k)){
                    for row in source_rows(rung){
                        if ui.selectable_label(source==Some(row.line),RichText::new(format!("{:>5}  {}",row.line,row.raw)).monospace()).clicked(){if let Some(k)=selected{jump=Some((k,row.line));}}
                    }
                }
            });
        }
        Tab::Signals=>{
            let needle=signal_filter.trim().to_lowercase();
            let mut signals:Vec<_>=doc.index.iter().filter(|s|{
                needle.is_empty()||s.addr.to_lowercase().contains(&needle)||doc.names.get(&s.addr).is_some_and(|n|n.short.to_lowercase().contains(&needle)||n.long.to_lowercase().contains(&needle))
                    ||doc.notes.signal(&s.addr).is_some_and(|n|n.to_lowercase().contains(&needle))
            }).collect();
            match signal_sort{
                1=>signals.sort_by_key(|s|std::cmp::Reverse(s.reads())),
                2=>signals.sort_by_key(|s|std::cmp::Reverse(s.writes())),
                3=>signals.sort_by_key(|s|std::cmp::Reverse(s.uses.len())),
                _=>{}
            }
            TableBuilder::new(ui).striped(true).resizable(true)
                .column(Column::initial(90.0)).column(Column::remainder()).column(Column::auto()).column(Column::auto())
                .header(21.0,|mut header|{
                    for label in ["Адрес","Имя / комментарий","R","W"]{header.col(|ui|{ui.strong(label);});}
                }).body(|body|{
                    body.rows(20.0,signals.len(),|mut row|{
                        let s=signals[row.index()];let addr=engineering::display_address(&s.addr,s.kind);
                        row.col(|ui|{
                            let response=ui.selectable_label(false,RichText::new(&addr).monospace());
                            if response.clicked(){*action=Some(Action::SelectSignal(addr.clone()));}
                            response.context_menu(|ui|engineering::menu(ui,Target::Signal(addr.clone()),action));
                        });
                        row.col(|ui|{
                            let name=doc.names.short(&addr).or_else(||doc.names.long(&addr)).unwrap_or("");
                            let note=doc.notes.signal(&addr).unwrap_or("");
                            ui.label(format!("{name} {}",note.lines().next().unwrap_or("")));
                        });
                        row.col(|ui|{ui.label(s.reads().to_string());});
                        row.col(|ui|{ui.label(s.writes().to_string());});
                    });
                });
        }
        Tab::Search=>{
            ui.small(format!("{} совпадений",hits.len()));
            ScrollArea::vertical().id_salt("hits").show_rows(ui,20.0,hits.len(),|ui,range|{
                for i in range {
                    let h=&hits[i];
                    let label=format!("{} / {} · LST {} · {} · {}",doc.program.sections[h.section].title,h.rung_index,h.line,h.kind.ru(),h.what);
                    if ui.selectable_label(hit_pos==Some(i),label).clicked(){
                        if let Some(key)=doc.hit_network(h){jump=Some((key,h.line));}
                    }
                }
            });
        }
        Tab::Messages=>{
            ScrollArea::vertical().id_salt("messages").show(ui,|ui|{
                for section in &doc.program.sections{
                    if section.messages.is_empty(){continue;}
                    ui.strong(&section.title);
                    for text in &section.messages{ui.label(text);}
                }
                if !doc.program.sections.iter().any(|s|!s.messages.is_empty()){ui.weak("Нет Alarm / Message");}
            });
        }
    }
    jump
}
