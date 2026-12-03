use crate::{document::{Document, Network, source_rows}, ladder::Selection};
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
pub fn navigator(ui:&mut egui::Ui, doc:&Document, filter:&str, selected:&mut Option<Network>) {
    let filter=filter.trim().to_lowercase();
    ScrollArea::vertical().id_salt("navigator").show(ui, |ui| {
        for (section, rows) in doc.rows.iter().enumerate() {
            if rows.is_empty(){continue;}
            let filtered:Vec<_> = rows.iter().filter(|(_,label)|filter.is_empty() || label.to_lowercase().contains(&filter)).collect();
            if filtered.is_empty(){continue;}
            egui::CollapsingHeader::new(format!("{} · {}",doc.program.sections[section].title,filtered.len()))
                .id_salt(section).default_open(true).show(ui,|ui|{
                    for (key,label) in filtered {
                        if ui.selectable_label(*selected==Some(*key),RichText::new(label).monospace()).clicked() {
                            *selected=Some(*key);
                        }
                    }
                });
        }
    });
}
pub fn inspector(ui:&mut egui::Ui, doc:&Document, selected:Option<Network>, picked:Option<&Selection>) {
    ui.strong("ИНСПЕКТОР");
    ui.separator();
    ScrollArea::vertical().id_salt("inspector").show(ui,|ui|{
        if let Some((key,rung))=selected.and_then(|k|doc.rung(k).map(|r|(k,r))){
            ui.strong(format!("{} · сеть {}",doc.program.sections[key.section].title,rung.index));
            ui.label(format!("Строка LST: {}",rung.line));
            ui.label(format!("Инструкций: {}",rung.instrs.len()));
            ui.label(format!("Выход: {}",rung.out.op()));
            ui.separator();
        }
        if let Some(p)=picked.filter(|p|Some(p.network)==selected){
            if let Some(op)=&p.op{
                ui.strong(op);
                if let Some(info)=cioprg_ladder::instr::info(op){
                    ui.label(info.title);
                    if let Some(param)=p.parameter.and_then(|n|info.params.get(n)){
                        ui.label(format!("{}: {}",param.name,param.types));
                    }
                }
            }
            if let Some(addr)=&p.address{
                ui.separator();ui.monospace(addr);
                if let Some(s)=doc.index.get(addr){
                    ui.label(format!("Чтений: {} · записей: {}",s.reads(),s.writes()));
                }else{ui.weak("Нет подтверждённых ссылок в индексе");}
            }
            ui.separator();
        }
        ui.label(format!("Сигналов: {}",doc.index.len()));
        if doc.warning_count()!=0 {
            ui.colored_label(egui::Color32::from_rgb(220,155,35),"Анализ содержит предупреждения");
            for warning in doc.program.warnings.iter().chain(doc.index.warnings.iter()) {
                ui.label(warning);
            }
        }
    });
}
pub fn dock(ui:&mut egui::Ui,doc:&Document,tab:Tab,selected:Option<Network>,hits:&[Hit],source:Option<usize>)->Option<(Network,usize)> {
    let mut jump=None;
    match tab {
        Tab::Mnemonics=>{
            ScrollArea::both().id_salt("mnemonics").show(ui,|ui|{
                if let Some(rung)=selected.and_then(|k|doc.rung(k)){
                    for row in source_rows(rung){
                        let _=ui.selectable_label(source==Some(row.line),RichText::new(format!("{:>5}  {}",row.line,row.raw)).monospace());
                    }
                }
            });
        }
        Tab::Signals=>{
            let signals:Vec<_>=doc.index.iter().collect();
            TableBuilder::new(ui).striped(true).resizable(true)
                .column(Column::remainder()).column(Column::auto()).column(Column::auto())
                .header(21.0,|mut header|{
                    for label in ["Адрес","Чтений","Записей"]{header.col(|ui|{ui.strong(label);});}
                }).body(|body|{
                    body.rows(20.0,signals.len(),|mut row|{
                        let signal=signals[row.index()];
                        row.col(|ui|{ui.monospace(&signal.addr);});
                        row.col(|ui|{ui.label(signal.reads().to_string());});
                        row.col(|ui|{ui.label(signal.writes().to_string());});
                    });
                });
        }
        Tab::Search=>{
            ui.small(format!("{} совпадений",hits.len()));
            ScrollArea::vertical().id_salt("hits").show_rows(ui,20.0,hits.len(),|ui,range|{
                for i in range {
                    let h=&hits[i];
                    let label=format!("{} / {} · LST {} · {} · {}",doc.program.sections[h.section].title,h.rung_index,h.line,h.kind.ru(),h.what);
                    if ui.selectable_label(false,label).clicked(){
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
