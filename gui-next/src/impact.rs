//! COMPARE impact view, independent of the regular TRACE workspace.
use crate::{compare::{Jump, Side}, document::Document};
use cioprg_ladder::{compare::{Comparison, Location}, impact::{self, Impact, Scope, SideImpact}, trace::{Limits, Source}};
use eframe::egui;

pub struct View {
    pub active: bool,
    scope: Scope,
    limits: Limits,
    result: Option<Impact>,
    addresses: Vec<String>,
    selected: Option<String>,
    query: String,
    message: Option<String>,
}
impl Default for View {
    fn default()->Self {Self{active:false,scope:Scope::All,limits:Limits::default(),result:None,
        addresses:vec![],selected:None,query:String::new(),message:None}}
}
impl View {
    #[cfg(test)]
    pub(crate) fn test_result(&self) -> Option<&Impact> { self.result.as_ref() }
    pub fn reset(&mut self){self.active=false;self.result=None;self.addresses.clear();self.selected=None;self.message=None;self.scope=Scope::All;}
    pub fn start(&mut self,c:&Comparison,b:&Document,a:&Document,scope:Scope){
        self.active=true;self.scope=scope;self.calculate(c,b,a);
    }
    fn calculate(&mut self,c:&Comparison,b:&Document,a:&Document){
        self.result=None;self.addresses.clear();self.selected=None;self.message=None;
        match impact::analyze(c,b.trace(),a.trace(),self.scope,self.limits){
            Ok(r)=>{
                self.addresses=r.addresses().into_iter().collect();
                self.selected=self.addresses.first().cloned();self.result=Some(r);
            }
            Err(e)=>self.message=Some(e.into()),
        }
    }
    pub fn show(&mut self,ui:&mut egui::Ui,c:&Comparison,b:&Document,a:&Document)->Option<Jump>{
        ui.horizontal_wrapped(|ui|{
            if ui.button("← Изменения").clicked(){self.active=false;}
            ui.strong(match self.scope {Scope::All=>"Impact · все изменения",Scope::Network{..}=>"Impact · выбранная сеть"});
            ui.label("Глубина");
            ui.add(egui::DragValue::new(&mut self.limits.depth).range(0..=20));
            ui.label("Узлы / сторона");
            ui.add(egui::DragValue::new(&mut self.limits.nodes).range(1..=5000));
            if ui.button("Рассчитать").clicked(){self.calculate(c,b,a);}
        });
        if let Some(m)=&self.message {ui.label(m);}
        let Some(r)=&self.result else{return None};
        let stale=r.limits!=self.limits;
        if stale {ui.colored_label(ui.visuals().warn_fg_color,"Параметры изменены; нажмите Рассчитать. Ниже предыдущий результат.");}
        ui.horizontal_wrapped(|ui|{
            ui.label(format!("Точки влияния: {} · наблюдаемых адресов: {}",r.roots.len(),self.addresses.len()));
            ui.label(format!("Глубина {} / лимит {} узлов на сторону",r.limits.depth,r.limits.nodes));
            if ui.add_enabled(!stale,egui::Button::new("Экспорт TXT…")).clicked(){
                if let Some(path)=rfd::FileDialog::new().add_filter("Impact report",&["txt"]).set_file_name("CIOPRG-impact.txt").save_file(){
                    let report=impact::report(r,&b.path.display().to_string(),&a.path.display().to_string());
                    self.message=Some(match crate::engineering::write_new(&path,"txt",&report){
                        Ok(p)=>format!("Отчёт: {}",p.display()),Err(e)=>format!("Экспорт не выполнен: {e}")});
                }
            }
        });
        if r.incomplete(){ui.colored_label(ui.visuals().warn_fg_color,"REVIEW REQUIRED · есть ограничения / неподтверждённая семантика");}
        else{ui.label("В пределах модели и лимитов. Влияние потенциальное, не доказательство исполнения.");}
        if !r.warnings.is_empty(){egui::CollapsingHeader::new(format!("Общие ограничения ({})",r.warnings.len())).show(ui,|ui|{
            for w in &r.warnings {ui.label(w);}
        });}
        ui.add(egui::TextEdit::singleline(&mut self.query).desired_width(250.).hint_text("Адрес / имя сигнала"));
        let query=self.query.trim().to_lowercase();
        let visible:Vec<_>=self.addresses.iter().filter(|addr|{
            addr.to_lowercase().contains(&query)||[b,a].iter().any(|doc|
                doc.names.short(addr).or_else(||doc.names.long(addr)).is_some_and(|n|n.to_lowercase().contains(&query)))
        }).collect();
        if !visible.iter().any(|a|Some(a.as_str())==self.selected.as_deref()){
            self.selected=visible.first().map(|a|(*a).clone());
        }
        ui.small("Адрес · ДО / ПОСЛЕ — D* = изменённая запись, D = корень другой версии, +N = N переходов, — = не наблюдался");
        egui::ScrollArea::vertical().id_salt("impact-list").max_height((ui.available_height()*0.32).clamp(44.,170.))
            .show_rows(ui,ui.spacing().interact_size.y,visible.len(),|ui,range|{
                for i in range {
                    let addr=visible[i];
                    let name=b.names.short(addr).or_else(||a.names.short(addr)).unwrap_or("");
                    let text=format!("{addr}  {name}  |  {} / {}",marker(&r.before,addr),marker(&r.after,addr));
                    if ui.add(egui::Button::selectable(self.selected.as_ref()==Some(addr),&text).truncate()).on_hover_text(text).clicked(){
                        self.selected=Some(addr.clone());
                    }
                }
            });
        let mut jump=None;
        let height=ui.available_height().max(30.);
        let selected=self.selected.as_deref();
        ui.columns(2,|cols|{
            for (i,(side,doc,model)) in [(Side::Before,b,&r.before),(Side::After,a,&r.after)].into_iter().enumerate(){
                cols[i].strong(if i==0{"ДО · Baseline"}else{"ПОСЛЕ · Candidate"});
                egui::ScrollArea::both().id_salt(("impact-detail",i)).max_height((height-20.).max(24.))
                    .auto_shrink([false,false]).show(&mut cols[i],|ui|{
                        ui.small(format!("Узлов: {} · циклов: {} · границ: {}",model.visited_nodes,model.cycles,model.boundaries.len()));
                        egui::CollapsingHeader::new(format!("Границы / диагностика ({})",model.boundaries.len()+model.diagnostics.len())).show(ui,|ui|{
                            for b in &model.boundaries{ui.label(b);}
                            for d in &model.diagnostics {
                                ui.horizontal(|ui|{
                                    if let Some(s)=d.source{jump_button(ui,doc,side,s,&mut jump);}
                                    ui.label(&d.message);
                                });
                            }
                        });
                        egui::CollapsingHeader::new(format!("Контекст чтения ({})",model.reads.len())).show(ui,|ui|{
                            for (addr,locs) in &model.reads{
                                ui.label(addr);
                                for loc in locs{location_button(ui,side,*loc,loc.line,&mut jump);}
                            }
                            ui.weak("Не распространяем влияние только на основании чтения.");
                        });
                        let Some(addr)=selected else{ui.weak("Нет наблюдаемых адресов");return};
                        ui.heading(addr);
                        if let Some(n)=doc.names.short(addr).or_else(||doc.names.long(addr)){ui.label(n);}
                        if let Some(origins)=model.writes.get(addr){
                            ui.strong("Запись в изменённых сетях");
                            for o in origins {
                                ui.horizontal(|ui|{
                                    location_button(ui,side,o.location,o.location.line,&mut jump);
                                    ui.label(format!("{:?}{}{}{}",o.change,if o.implicit{" · неявная"}else{""},if o.reordered{" · порядок"}else{""},if o.potential{" · potential сети"}else{""}));
                                });
                            }
                        }else if r.roots.contains(addr){ui.weak("Корень из другой версии");}
                        if model.absent_roots.contains(addr){ui.weak("Адрес отсутствует в графе этой версии.");}
                        else if model.excluded_roots.contains(addr){ui.colored_label(ui.visuals().warn_fg_color,"Корень вне лимита узлов.");}
                        else if let Some(reach)=model.reached.get(addr){
                            ui.strong(format!("Минимальная глубина: {}",reach.depth));
                            ui.label(reach.signals.join(" → "));
                            if reach.potential(){ui.colored_label(ui.visuals().warn_fg_color,"Свидетель содержит потенциальные связи");}
                            if let Some(src)=reach.last_source(){ui.horizontal(|ui|{ui.label("Последняя запись");jump_button(ui,doc,side,src,&mut jump);});}
                            egui::CollapsingHeader::new("Один путь TRACE").show(ui,|ui|{
                                for step in &reach.steps {
                                    ui.horizontal(|ui|{
                                        jump_button(ui,doc,side,step.source,&mut jump);
                                        ui.label(format!("{:?}{}",step.relation,if step.potential{" ?"}else{""}));
                                    });
                                }
                            });
                        }else{ui.weak("Не наблюдался в этом результате. Это не доказывает отсутствие влияния.");}
                    });
            }
        });
        jump
    }
}
fn marker(side:&SideImpact,addr:&str)->String {
    if side.absent_roots.contains(addr){"нет адреса".into()}
    else if side.excluded_roots.contains(addr){"лимит".into()}
    else if let Some(r)=side.reached.get(addr){if r.depth==0{if side.writes.contains_key(addr){"D*".into()}else{"D".into()}}else{format!("+{}",r.depth)}}
    else{"—".into()}
}
fn location_button(ui:&mut egui::Ui,side:Side,location:Location,line:usize,jump:&mut Option<Jump>){
    if ui.small_button(format!("↗ S{} N{} L{}",location.section+1,location.network,line)).clicked(){
        *jump=Some(Jump{side,location,line});
    }
}
fn jump_button(ui:&mut egui::Ui,doc:&Document,side:Side,s:Source,jump:&mut Option<Jump>){
    if let Some(r)=doc.program.sections.get(s.section).and_then(|sec|sec.rungs.iter().find(|r|r.index==s.network)){
        if crate::document::source_rows(r).iter().any(|i|i.line==s.line){
            location_button(ui,side,Location{section:s.section,network:s.network,line:r.line},s.line,jump);
        }else{ui.label(format!("L{} (нет привязки)",s.line));}
    }else{ui.label(format!("L{} (нет сети)",s.line));}
}
