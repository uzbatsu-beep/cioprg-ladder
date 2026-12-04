pub mod catalog;
pub mod context;
mod examples;
mod search;
use catalog::Page;
use cioprg_ladder::{instr,theme::Settings};
use eframe::egui;
pub struct Help{
    current:Page,param:Option<usize>,history:Vec<(Page,Option<usize>)>,pos:usize,
    query:String,en:bool,rows:Vec<search::Item>,width:f32,op:usize,a:bool,b:bool,scroll_reset:bool,
}
impl Default for Help{
    fn default()->Self{Self{current:Page::Topic("home"),param:None,history:vec![(Page::Topic("home"),None)],pos:0,query:String::new(),en:false,rows:search::items(false),width:235.0,op:0,a:true,b:false,scroll_reset:true}}
}
impl Help{
    pub fn open(&mut self,page:Page,param:Option<usize>){
        if self.current!=page||self.param!=param{
            self.history.truncate(self.pos+1);self.history.push((page.clone(),param));
            if self.history.len()>128{self.history.remove(0);}
            self.pos=self.history.len()-1;self.current=page;self.param=param;self.scroll_reset=true;
        }
    }
    fn step(&mut self,forward:bool){if forward&&self.pos+1<self.history.len(){self.pos+=1;}else if !forward&&self.pos>0{self.pos-=1;}else{return;}let(p,n)=self.history[self.pos].clone();self.current=p;self.param=n;self.scroll_reset=true;}
    pub fn show(&mut self,ctx:&egui::Context,visible:&mut bool,settings:Settings){
        let mut next=None;
        egui::Window::new("Engineering Help Center").open(visible).default_size([880.0,620.0]).resizable(true).show(ctx,|ui|{
            ui.horizontal(|ui|{
                if ui.add_enabled(self.pos>0,egui::Button::new("←")).clicked(){self.step(false);}
                if ui.add_enabled(self.pos+1<self.history.len(),egui::Button::new("→")).clicked(){self.step(true);}
                if ui.button(if self.en{"Home"}else{"Главная"}).clicked(){next=Some(Page::Topic("home"));}
                let old=self.en;ui.selectable_value(&mut self.en,false,"RU");ui.selectable_value(&mut self.en,true,"EN");if old!=self.en{self.rows=search::items(self.en);}
                ui.add(egui::TextEdit::singleline(&mut self.query).hint_text(if self.en{"Search help…"}else{"Поиск по справке…"}).desired_width(220.0));
                if ui.small_button("×").clicked(){self.query.clear();}
            });
            ui.separator();
            let size=ui.available_size();
            let width=self.width.min((size.x-160.0).max(90.0));
            ui.horizontal_top(|ui|{
                ui.allocate_ui_with_layout(egui::vec2(width,size.y.max(200.0)),egui::Layout::top_down(egui::Align::Min),|ui|{
                    ui.set_width(width);
                    egui::ScrollArea::vertical().id_salt("help-tree").show(ui,|ui|{
                        let found=search::find(&self.rows,&self.query);
                        if found.is_empty(){ui.weak(if self.en{"No results"}else{"Нет совпадений"});}
                        if self.query.trim().is_empty(){
                            let mut groups=Vec::new();
                            for item in &found{if !groups.contains(&item.group.as_str()){groups.push(item.group.as_str());}}
                            for g in groups{
                                egui::CollapsingHeader::new(g).id_salt(g).default_open(true).show(ui,|ui|{
                                    for item in found.iter().filter(|i|i.group==g){if ui.selectable_label(self.current==item.page,&item.title).clicked(){next=Some(item.page.clone());}}
                                });
                            }
                        }else{
                            for item in found{if ui.selectable_label(self.current==item.page,&item.title).clicked(){next=Some(item.page.clone());}}
                        }
                    });
                });
                let (rect,response)=ui.allocate_exact_size(egui::vec2(5.0,size.y.max(200.0)),egui::Sense::drag());
                ui.painter().rect_filled(rect,0.0,crate::theme::color(crate::theme::colors(settings).line));
                if response.on_hover_cursor(egui::CursorIcon::ResizeHorizontal).dragged(){self.width=(self.width+ctx.input(|i|i.pointer.delta().x)).clamp(150.0,420.0);}
                let mut scroll=egui::ScrollArea::both().id_salt("help-article").auto_shrink([false,false]);
                if self.scroll_reset{scroll=scroll.vertical_scroll_offset(0.0).horizontal_scroll_offset(0.0);self.scroll_reset=false;}
                scroll.show(ui,|ui|{ui.set_min_width((size.x-width-24.0).max(100.0));self.article(ui,settings,&mut next);});
            });
        });
        if let Some(p)=next{self.open(p,None);}
    }
    fn article(&mut self,ui:&mut egui::Ui,settings:Settings,next:&mut Option<Page>){
        match self.current.clone(){
            Page::Topic(id)=>{
                if let Some(a)=catalog::topic(id){
                    ui.heading(if self.en{a.en}else{a.ru});ui.label(if self.en{a.body_en}else{a.body_ru});
                    if id=="examples"{examples::interactive(ui,&mut self.op,&mut self.a,&mut self.b,settings,self.en);}
                    if id=="compat"||id=="addresses"{ui.hyperlink_to("YASKAWA Concurrent I/O Overview",catalog::OVERVIEW);ui.hyperlink_to("YRC1000 Concurrent I/O R12",catalog::MANUAL);
                        ui.small(if self.en{"Third-party manual text copies (not authenticated PDFs)"}else{"Текстовые копии руководств на сторонних ресурсах (не проверенные PDF)"});
                        for (name,url) in [("YRC1000",catalog::YRC_COPY),("DX200",catalog::DX200_COPY),("DX100 Rev2",catalog::DX100_COPY)]{ui.hyperlink_to(name,url);}
                    }
                    if id=="home"{for (id,ru,en) in [("workspace","Рабочая область","Workspace"),("search","Поиск","Search"),("examples","Учебные примеры","Examples"),("compat","Источники","Sources")]{if ui.link(if self.en{en}else{ru}).clicked(){*next=Some(Page::Topic(id));}}}
                }
            }
            Page::Diagnostic(code)=>{
                ui.heading(&code);
                if let Some((_,ru,en))=catalog::diagnostic(&code){ui.label(if self.en{*en}else{*ru});}
                ui.separator();ui.label(if self.en{"Impact: analysis may be incomplete. Compare the original source and inspect other diagnostics before drawing conclusions."}else{"Влияние: анализ может быть неполным. Сверьте исходный LST и соседние диагностические сообщения."});
                if ui.link(if self.en{"Diagnostics overview"}else{"Общие сведения о диагностике"}).clicked(){*next=Some(Page::Topic("diagnostics"));}
            }
            Page::Instruction(op)=>{
                let Some(i)=instr::info(&op)else{return;};
                ui.heading(if self.en{i.title_en}else{i.title});
                ui.small(catalog::group(i,self.en));ui.monospace(i.format);
                ui.label(if self.en{i.func_en}else{i.func});
                ui.separator();ui.strong(if self.en{"Parameters"}else{"Параметры"});
                for (n,p) in i.params.iter().enumerate(){
                    let name=format!("{} · {:?}",p.name,p.role);
                    if self.param==Some(n){ui.strong(name);}else{ui.label(name);}
                    ui.small(p.types);
                }
                for n in i.notes{ui.label(*n);}
                if self.en{ui.small("Parameter types and detailed notes may retain the original Russian wording.");}
                if matches!(op.as_str(),"BMOV"|"CMP"){ui.weak(if self.en{"Not listed in the consulted DX100 Rev2 chapter 12 contents; do not assume availability."}else{"Не перечислены в главе 12 изученной редакции DX100 Rev2; доступность не считать подтверждённой."});}
                if op=="OUT-NOT"{ui.weak(if self.en{"Catalog entry; independent manual confirmation pending."}else{"Запись текущего справочника; независимое подтверждение руководством ожидается."});}
                if matches!(op.as_str(),"GSTR"|"GOUT"|"GRP"){ui.small(if self.en{"Paired instructions; graphical representation GRP. Byte base ends in 0."}else{"Парные инструкции; графически GRP. Начало байта заканчивается на 0."});}
                if let Some(s)=examples::sample(&op){examples::show(ui,&s,settings,self.en);}else{
                    ui.label(if self.en{"Section marker: no standalone Ladder symbol."}else{"Маркер секции: отдельного графического символа Ladder нет."});
                    if matches!(op.as_str(),"PART"|"END"){ui.monospace("PART 1\n... System Ladder ...\nPART 2\n... User Ladder ...\nEND");}
                }
                examples::timing(ui,&op,settings,self.en);
                ui.separator();ui.small(i.source);
                ui.small(if self.en{"Existing YRC1000 catalog; R12 contents cross-checked, full parameter/revision review pending."}else{"Существующий справочник YRC1000; сверено оглавление R12, полная сверка параметров и редакций ожидается."});
                ui.hyperlink_to("YRC1000 Concurrent I/O R12",catalog::MANUAL);
                if matches!(op.as_str(),"PART"|"END"|"TMR"|"CNT"){
                    ui.small(if self.en{"Selected semantic details cross-checked against available manual copies."}else{"Отдельные положения сверены с доступными копиями руководств."});
                    ui.hyperlink_to("YRC1000 · §12.2 (copy)",catalog::YRC_COPY);
                }
                ui.horizontal_wrapped(|ui|{
                    for id in ["addresses","compat","examples"]{if let Some(a)=catalog::topic(id){if ui.link(if self.en{a.en}else{a.ru}).clicked(){*next=Some(Page::Topic(id));}}}
                    for other in instr::all().iter().filter(|v|v.category==i.category&&v.op!=i.op){if ui.link(other.op).clicked(){*next=Some(Page::Instruction(other.op.into()));}}
                });
            }
        }
    }
}
