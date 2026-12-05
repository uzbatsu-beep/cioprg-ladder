pub mod catalog;
pub mod context;
mod examples;
mod search;
use catalog::Page;
use cioprg_ladder::{instr,theme::Settings};
use eframe::egui;
pub struct Help{
    current:Page,param:Option<usize>,history:Vec<(Page,Option<usize>)>,pos:usize,
    query:String,en:bool,rows:Vec<search::Item>,width:f32,op:usize,a:bool,b:bool,scroll_reset:bool,steps:examples::Steps,step_input:bool,step_reset:bool,step_out:bool,
}
impl Default for Help{
    fn default()->Self{Self{current:Page::Topic("home"),param:None,history:vec![(Page::Topic("home"),None)],pos:0,query:String::new(),en:false,rows:search::items(false),width:235.0,op:0,a:true,b:false,scroll_reset:true,steps:examples::Steps::default(),step_input:false,step_reset:false,step_out:false}}
}
impl Help{
    pub fn open(&mut self,page:Page,param:Option<usize>){
        if self.current!=page||self.param!=param{
            self.history.truncate(self.pos+1);self.history.push((page.clone(),param));
            if self.history.len()>128{self.history.remove(0);}
            self.pos=self.history.len()-1;self.current=page;self.param=param;self.reset_article();
        }
    }
    fn step(&mut self,forward:bool){if forward&&self.pos+1<self.history.len(){self.pos+=1;}else if !forward&&self.pos>0{self.pos-=1;}else{return;}let(p,n)=self.history[self.pos].clone();self.current=p;self.param=n;self.reset_article();}
    fn reset_article(&mut self){self.scroll_reset=true;self.steps=examples::Steps::default();self.step_input=false;self.step_reset=false;self.step_out=false;}
    pub fn show(&mut self,ctx:&egui::Context,visible:&mut bool,settings:Settings){
        let mut next=None;
        egui::Window::new("Engineering Help Center").open(visible).default_size([880.0,620.0]).resizable(true).show(ctx,|ui|{
            ui.horizontal_wrapped(|ui|{
                if ui.add_enabled(self.pos>0,egui::Button::new("←")).clicked(){self.step(false);}
                if ui.add_enabled(self.pos+1<self.history.len(),egui::Button::new("→")).clicked(){self.step(true);}
                if ui.button(if self.en{"Home"}else{"Главная"}).clicked(){next=Some(Page::Topic("home"));}
                let old=self.en;ui.selectable_value(&mut self.en,false,"RU");ui.selectable_value(&mut self.en,true,"EN");if old!=self.en{self.rows=search::items(self.en);self.scroll_reset=true;}
                ui.add(egui::TextEdit::singleline(&mut self.query).hint_text(if self.en{"Search help…"}else{"Поиск по справке…"}).desired_width(220.0));
                if ui.small_button("×").clicked(){self.query.clear();}
            });
            ui.separator();
            let size=ui.available_size();
            let width=self.width.min((size.x-220.0).max(80.0));
            ui.horizontal_top(|ui|{
                ui.allocate_ui_with_layout(egui::vec2(width,size.y.max(1.0)),egui::Layout::top_down(egui::Align::Min),|ui|{
                    ui.set_width(width);
                    ui.style_mut().wrap_mode=Some(egui::TextWrapMode::Wrap);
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
                let (rect,response)=ui.allocate_exact_size(egui::vec2(5.0,size.y.max(1.0)),egui::Sense::drag());
                ui.painter().rect_filled(rect,0.0,crate::theme::color(crate::theme::colors(settings).line));
                if response.on_hover_cursor(egui::CursorIcon::ResizeHorizontal).dragged(){self.width=(self.width+ctx.input(|i|i.pointer.delta().x)).clamp(150.0,420.0);}
                // Apply tree/toolbar navigation before drawing the article.
                if let Some(p)=next.take(){self.open(p,None);ctx.request_repaint();}
                let remaining=ui.available_size();
                let article_size=egui::vec2(remaining.x.max(1.0),remaining.y.max(1.0));
                ui.allocate_ui_with_layout(article_size,egui::Layout::top_down(egui::Align::Min),|ui|{
                    ui.set_width(article_size.x);
                    ui.style_mut().wrap_mode=Some(egui::TextWrapMode::Wrap);
                    let mut scroll=egui::ScrollArea::vertical().id_salt("help-article").auto_shrink([false,false]);
                    if self.scroll_reset{scroll=scroll.vertical_scroll_offset(0.0);self.scroll_reset=false;}
                    scroll.show(ui,|ui|{
                        ui.set_width(ui.available_width().max(1.0));
                        ui.spacing_mut().item_spacing.y=8.0;
                        self.article(ui,settings,&mut next);
                    });
                });
            });
        });
        if let Some(p)=next{self.open(p,None);ctx.request_repaint();}
    }
    fn article(&mut self,ui:&mut egui::Ui,settings:Settings,next:&mut Option<Page>){
        match self.current.clone(){
            Page::Topic(id)=>{
                if let Some(a)=catalog::topic(id){
                    ui.heading(if self.en{a.en}else{a.ru});
                    ui.separator();
                    guide_body(ui,id,if self.en{a.body_en}else{a.body_ru},self.en);
                    if id=="home"||id=="contacts"{
                        ui.separator();
                        if let Some(s)=examples::sample(if id=="home"{"STR"}else{"AND-STR"}){examples::show(ui,&s,settings,self.en);}
                    }
                    if id=="examples"{examples::interactive(ui,&mut self.op,&mut self.a,&mut self.b,settings,self.en);}
                    if id=="compat"||id=="addresses"{external_link(ui,"YASKAWA Concurrent I/O Overview",catalog::OVERVIEW,self.en);external_link(ui,"YRC1000 Concurrent I/O R12",catalog::MANUAL,self.en);
                        external_link(ui,"DX100 Concurrent I/O · 155491-1CD (PDF, Rev. 0)",DX100_PDF,self.en);
                        ui.small(if self.en{"Third-party manual text copies (not authenticated PDFs)"}else{"Текстовые копии руководств на сторонних ресурсах (не проверенные PDF)"});
                        for (name,url) in [("YRC1000",catalog::YRC_COPY),("DX200",catalog::DX200_COPY),("DX100 Rev2",catalog::DX100_COPY)]{external_link(ui,name,url,self.en);}
                    }
                    if id=="home"{for (id,ru,en) in [("workspace","Рабочая область","Workspace"),("project","WORKSPACE: проекты","WORKSPACE: projects"),("search","Поиск","Search"),("trace","TRACE","TRACE"),("compare","COMPARE","COMPARE"),("examples","Учебные примеры","Examples"),("compat","Источники","Sources")]{if ui.link(if self.en{en}else{ru}).clicked(){*next=Some(Page::Topic(id));}}}
                }
            }
            Page::Diagnostic(code)=>{
                ui.heading(&code);
                ui.separator();
                ui.strong(if self.en{"Meaning / checks"}else{"Описание / проверки"});
                if let Some((_,ru,en))=catalog::diagnostic(&code){ui.label(if self.en{*en}else{*ru});}
                ui.separator();ui.label(if self.en{"Impact: analysis may be incomplete. Compare the original source and inspect other diagnostics before drawing conclusions."}else{"Влияние: анализ может быть неполным. Сверьте исходный LST и соседние диагностические сообщения."});
                if ui.link(if self.en{"Diagnostics overview"}else{"Общие сведения о диагностике"}).clicked(){*next=Some(Page::Topic("diagnostics"));}
            }
            Page::Instruction(op)=>{
                let Some(i)=instr::info(&op)else{return;};
                ui.heading(if self.en{i.title_en}else{i.title});
                ui.small(catalog::group(i,self.en));
                ui.separator();
                ui.strong(if self.en{"Syntax"}else{"Синтаксис"});
                code_block(ui,i.format);
                ui.strong(if self.en{"Purpose"}else{"Назначение"});
                ui.label(if self.en{i.func_en}else{i.func});
                ui.separator();ui.strong(if self.en{"Parameters"}else{"Параметры"});
                for (n,p) in i.params.iter().enumerate(){
                    let name=format!("{} · {:?}",p.name,p.role);
                    ui.group(|ui|{
                        if self.param==Some(n){ui.strong(name);}else{ui.label(name);}
                        ui.label(p.types);
                    });
                }
                if !i.notes.is_empty(){ui.strong(if self.en{"Notes"}else{"Примечания"});}
                for n in i.notes{ui.label(*n);}
                if self.en{ui.small("Parameter types and detailed notes may retain the original Russian wording.");}
                if matches!(op.as_str(),"BMOV"|"CMP"){ui.weak(if self.en{"Not listed in the consulted DX100 Rev2 chapter 12 contents; do not assume availability."}else{"Не перечислены в главе 12 изученной редакции DX100 Rev2; доступность не считать подтверждённой."});}
                if op=="OUT-NOT"{ui.weak(if self.en{"Catalog entry; independent manual confirmation pending."}else{"Запись текущего справочника; независимое подтверждение руководством ожидается."});}
                if matches!(op.as_str(),"GSTR"|"GOUT"|"GRP"){ui.small(if self.en{"Paired instructions; graphical representation GRP. Byte base ends in 0."}else{"Парные инструкции; графически GRP. Начало байта заканчивается на 0."});}
                if let Some(s)=examples::sample(&op){examples::show(ui,&s,settings,self.en);}else{
                    ui.label(if self.en{"Section marker: no standalone Ladder symbol."}else{"Маркер секции: отдельного графического символа Ladder нет."});
                    if matches!(op.as_str(),"PART"|"END"){code_block(ui,"PART 1\n... System Ladder ...\nPART 2\n... User Ladder ...\nEND");}
                }
                examples::timing(ui,&op,settings,self.en);
                examples::step_demo(ui,&op,&mut self.steps,&mut self.step_input,&mut self.step_reset,&mut self.step_out,self.en);
                ui.separator();ui.strong(if self.en{"Sources and evidence"}else{"Источники и достоверность"});ui.small(i.source);
                ui.small(if self.en{"Existing YRC1000 catalog; R12 contents cross-checked, full parameter/revision review pending."}else{"Существующий справочник YRC1000; сверено оглавление R12, полная сверка параметров и редакций ожидается."});
                external_link(ui,"YRC1000 Concurrent I/O R12",catalog::MANUAL,self.en);
                if matches!(op.as_str(),"PART"|"END"|"TMR"|"CNT"){
                    ui.small(if self.en{"Selected semantic details cross-checked against available manual copies."}else{"Отдельные положения сверены с доступными копиями руководств."});
                    external_link(ui,"YRC1000 · §12.2 (copy)",catalog::YRC_COPY,self.en);
                }
                ui.strong(if self.en{"Related articles"}else{"Связанные статьи"});
                ui.horizontal_wrapped(|ui|{
                    for id in ["addresses","compat","examples"]{if let Some(a)=catalog::topic(id){if ui.link(if self.en{a.en}else{a.ru}).clicked(){*next=Some(Page::Topic(id));}}}
                    for other in instr::all().iter().filter(|v|v.category==i.category&&v.op!=i.op){if ui.link(other.op).clicked(){*next=Some(Page::Instruction(other.op.into()));}}
                });
            }
        }
    }
}

const DX100_PDF:&str="https://gab.wallawalla.edu/~ralph.stirling/classes/engr480/docs/Motoman/dx100_concurrent_io_155491-1CD.0.pdf";

fn valid_external_url(url:&str)->bool{
    url.strip_prefix("https://").is_some_and(|rest|!rest.is_empty()&&!rest.starts_with('/')&&!rest.chars().any(|c|c.is_control()||c.is_whitespace()))
}
fn external_link(ui:&mut egui::Ui,name:&str,url:&str,en:bool){
    let id=ui.make_persistent_id(("help-external-url",url));
    ui.horizontal_wrapped(|ui|{
        if ui.link(name).on_hover_text(url).clicked(){
            let status=match open_external_url(url){
                Ok(())=>if en{"Browser launch requested.".to_owned()}else{"Запрос передан системному браузеру.".to_owned()},
                Err(err)=>if en{format!("Cannot open browser: {err}. Copy the URL and open it manually.")}else{format!("Не удалось открыть браузер: {err}. Скопируйте адрес и откройте вручную.")},
            };
            ui.data_mut(|data|data.insert_temp(id,status));
        }
        if ui.small_button(if en{"Copy URL"}else{"Копировать URL"}).on_hover_text(url).clicked(){
            ui.ctx().copy_text(url.to_owned());
            ui.data_mut(|data|data.insert_temp(id,if en{"URL copied.".to_owned()}else{"Адрес скопирован.".to_owned()}));
        }
    });
    if let Some(status)=ui.data(|data|data.get_temp::<String>(id)){ui.small(status);}
}
fn open_external_url(url:&str)->Result<(),String>{
    if !valid_external_url(url){return Err("invalid HTTPS URL".into());}
    launch_browser(url)
}
#[cfg(windows)]
fn launch_browser(url:&str)->Result<(),String>{
    use windows_sys::Win32::UI::{Shell::ShellExecuteW,WindowsAndMessaging::SW_SHOWNORMAL};
    let verb:Vec<u16>="open".encode_utf16().chain(std::iter::once(0)).collect();
    let target:Vec<u16>=url.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: both UTF-16 strings are NUL terminated, valid for the duration
    // of the call; optional HWND, parameters and directory are null.
    // No command shell is used and callers supply built-in HTTPS references.
    let code=unsafe{ShellExecuteW(std::ptr::null_mut(),verb.as_ptr(),target.as_ptr(),std::ptr::null(),std::ptr::null(),SW_SHOWNORMAL)} as isize;
    if code>32{Ok(())}else{Err(format!("ShellExecuteW: {code}"))}
}
#[cfg(not(windows))]
fn launch_browser(_url:&str)->Result<(),String>{
    Err("native browser launch is supported on Windows only".into())
}

fn code_block(ui:&mut egui::Ui,code:&str){
    ui.group(|ui|{ui.set_width(ui.available_width().max(1.0));ui.add(egui::Label::new(egui::RichText::new(code).monospace()).wrap());});
}
fn guide_body(ui:&mut egui::Ui,id:&str,body:&str,en:bool){
    if id=="cli"{
        ui.strong(if en{"Commands"}else{"Команды"});
        let (commands,notes)=body.rsplit_once('\n').unwrap_or((body,""));
        code_block(ui,commands);
        ui.label(notes);
    }else if id=="keys"{
        for item in body.split(';'){
            let item=item.trim();
            ui.horizontal_wrapped(|ui|{
                let pair=if en{item.split_once(' ')}else{item.split_once(" — ")};
                if let Some((key,desc))=pair{ui.strong(key);ui.label(desc);}
                else{ui.label(item);}
            });
        }
    }else{
        // Preserve source wording; separate sentences without splitting file extensions.
        let parts:Vec<_>=body.split(". ").collect();
        for (n,part) in parts.iter().enumerate(){
            let value=if n+1<parts.len(){format!("{part}.")}else{part.to_string()};
            ui.label(value);
        }
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn external_sources_are_https_and_local_paths_are_rejected(){
        for url in [catalog::OVERVIEW,catalog::MANUAL,catalog::YRC_COPY,catalog::DX200_COPY,catalog::DX100_COPY,DX100_PDF]{assert!(valid_external_url(url),"{url}");}
        for url in ["http://example.com","file:///C:/test.pdf","javascript:alert(1)","https://","https:///bad","https://a\n.invalid"]{assert!(!valid_external_url(url),"{url}");}
    }
    #[test]
    fn navigation_history_tracks_page_and_parameter(){
        let mut h=Help::default();
        h.open(Page::Diagnostic("SIG-BMOV".into()),None);
        h.open(Page::Instruction("AND-STR".into()),Some(0));
        assert_eq!(h.current,Page::Instruction("AND-STR".into()));
        assert_eq!(h.param,Some(0));
        h.step(false);
        assert_eq!(h.current,Page::Diagnostic("SIG-BMOV".into()));
        h.step(true);
        assert_eq!(h.param,Some(0));
        h.step(false);
        h.open(Page::Topic("workspace"),None);
        assert_eq!(h.current,Page::Topic("workspace"));
        assert!(h.scroll_reset);
        assert_eq!(h.pos+1,h.history.len());
    }
}
