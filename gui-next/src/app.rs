use crate::{document::{Document,Network},panels::{self,Tab},theme,engineering::{self,Action,Target,Editor,History,Location}};
use cioprg_ladder::{search::Hit,theme::{Mode,Settings}};
use eframe::egui::{self,Key,Layout,Align};
use std::path::PathBuf;

pub struct App {
    document:Option<Document>,
    selected:Option<Network>,
    trace:crate::trace::Workspace,
    compare:crate::compare::Workspace,
    project:crate::project::View,
    source:Option<usize>,
    filter:String,
    query:String,
    hits:Vec<Hit>,
    tab:Tab,
    settings:Settings,
    error:Option<String>,
    workspace:crate::workspace::Options,
    saved_workspace:crate::workspace::Options,
    show_library:bool,
    ladder:crate::ladder::View,
    library_only:bool,
    editor:Option<Editor>,history:History,signal:Option<String>,hit_pos:Option<usize>,signal_filter:String,signal_sort:usize,signal_kind:usize,help:crate::help::Help,search_focused:bool,focus_search:bool,
}
impl App{
    pub fn new(cc:&eframe::CreationContext<'_>, initial:Option<PathBuf>,library:bool)->Self{
        let(settings,error)=theme::load();
        let(workspace,workspace_error)=crate::workspace::Options::load();
        let error=error.or(workspace_error);
        theme::install_fonts(&cc.egui_ctx);
        theme::apply(&cc.egui_ctx,settings);
        let mut app=Self{document:None,trace:Default::default(),compare:Default::default(),project:Default::default(),selected:None,source:None,filter:String::new(),query:String::new(),hits:Vec::new(),
            tab:Tab::Signals,settings,error,workspace,saved_workspace:workspace,show_library:library,library_only:library,ladder:crate::ladder::View::default(),editor:None,history:History::default(),signal:None,hit_pos:None,signal_filter:String::new(),signal_sort:0,signal_kind:0,help:crate::help::Help::default(),search_focused:false,focus_search:false};
        if let Some(path)=initial {app.open(path);}
        app
    }
    fn open(&mut self,path:PathBuf){
        if self.editor.is_some(){self.error=Some("Сначала сохраните или отмените редактирование комментария".into());return;}
        match Document::open(&path){
            Ok(doc)=>self.install_document(doc),
            Err(e)=>self.error=Some(format!("Не удалось открыть {}: {e}",path.display())),
        }
    }
    fn install_document(&mut self,doc:Document){
        self.selected=doc.first();
        self.document=Some(doc);
        self.trace=Default::default();
        self.ladder.reset_document();
        self.source=None;
        self.filter.clear();
        self.query.clear();
        self.hits.clear();
        self.tab=Tab::Signals;self.history=History::default();self.signal=None;self.hit_pos=None;self.signal_filter.clear();self.record();
    }
    fn compare_jump(&mut self,jump:crate::compare::Jump){
        let Some(snapshot)=self.compare.document(jump.side) else{return};
        match crate::compare::resolve_jump(snapshot,jump){
            Ok((doc,key,line))=>{
                self.install_document(doc);
                self.compare.active=false;
                self.workspace.source=true;
                self.jump(key,Some(line));self.record();
            }
            Err(e)=>self.compare.set_error(e),
        }
    }
    fn pick(&mut self){
        if let Some(path)=rfd::FileDialog::new().add_filter("CIOPRG.LST",&["lst","LST"]).pick_file(){self.open(path);}
    }
    fn reload(&mut self){
        if let Some(path)=self.document.as_ref().map(|d|d.path.clone()){self.open(path);}
    }
    fn close_document(&mut self){
        if self.editor.is_some(){self.error=Some("Сначала закройте редактор комментария".into());return;}
        self.trace=Default::default();self.document=None;self.selected=None;self.source=None;self.ladder.reset_document();
        self.filter.clear();self.query.clear();self.hits.clear();self.history=History::default();self.signal=None;self.hit_pos=None;
    }
    fn find(&mut self){
        self.hits=self.document.as_ref().map_or_else(Vec::new,|doc|doc.search(&self.query));
        self.tab=Tab::Search;self.workspace.bottom=true;self.hit_pos=None;
        if !self.hits.is_empty(){self.step_hit(true);}
    }
    fn record(&mut self){
        if let Some(network)=self.selected{self.history.record(Location{network,line:self.source});}
    }
    fn jump(&mut self,key:Network,line:Option<usize>){
        if let Some(doc)=&self.document{
            if doc.rung(key).is_none(){return;}
            self.selected=Some(key);self.source=line;
            if let Some(line)=line{self.ladder.select_line(doc,key,line);}else{self.ladder.navigate();}
        }
    }
    fn history_step(&mut self,forward:bool){
        if let Some(loc)=self.history.step(forward){self.signal=None;self.jump(loc.network,loc.line);}
    }
    fn step_hit(&mut self,forward:bool){
        if self.hits.is_empty(){return;}
        let len=self.hits.len();
        let pos=match self.hit_pos{Some(i) if forward=>(i+1)%len,Some(i)=>(i+len-1)%len,None if forward=>0,None=>len-1};
        self.select_hit(pos);
    }
    fn select_hit(&mut self,pos:usize){
        let Some(hit)=self.hits.get(pos) else{return;};
        let Some(doc)=&self.document else{return;};
        let Some(key)=doc.hit_network(hit) else{return;};
        let line=hit.line;
        let addr=if matches!(hit.kind,cioprg_ladder::search::HitKind::Read|cioprg_ladder::search::HitKind::Write|cioprg_ladder::search::HitKind::ReadWrite){
            hit.what.split_once(" · ").and_then(|(addr,_)|doc.index.get(addr)).map(|s|engineering::display_address(&s.addr,s.kind))
        }else{None};
        self.hit_pos=Some(pos);self.signal=addr;self.jump(key,Some(line));self.record();
    }
    fn action(&mut self,action:Action){
        match action{
            Action::Trace(addr, direction, source)=>self.trace.start(addr,direction,source),
            Action::Help(page,param)=>{self.help.open(page,param);self.show_library=true;}
            Action::Jump(key,line)=>{self.jump(key,Some(line));self.record();}
            Action::Source(key,line)=>{self.signal=None;self.jump(key,Some(line));self.ladder.keep_viewport();self.record();}
            Action::SearchHit(i)=>self.select_hit(i),
            Action::SelectSignal(addr)=>{self.signal=Some(addr);self.workspace.inspector=true;}
            Action::Search(query)=>{self.query=query;self.find();}
            Action::Edit(target)=>if self.editor.is_none(){if let Some(doc)=&self.document{self.editor=Some(Editor::new(doc,target));}},
        }
    }
    fn import_names(&mut self){
        if self.document.is_none(){return;}
        if let Some(path)=rfd::FileDialog::new().add_filter("Имена YASKAWA",&["dat","nam","DAT","NAM"]).pick_file(){
            let result=self.document.as_mut().unwrap().import_names(&path);
            self.error=Some(match result{Ok(n)=>format!("Импортировано имён: {n}"),Err(e)=>format!("Импорт: {e}")});
        }
    }
    fn export(&mut self,ext:&str){
        let Some(doc)=&self.document else{return;};
        let text=match ext{
            "csv"=>engineering::csv(doc,&self.signal_filter,self.signal_kind,self.signal_sort),
            "html"=>cioprg_ladder::html::render(&doc.program,&doc.file_name()),
            "svg"=>{let Some(r)=self.selected.and_then(|k|doc.rung(k)) else{return;};engineering::standalone_svg(r)},
            _=>return,
        };
        if let Some(path)=rfd::FileDialog::new().add_filter(ext,&[ext]).set_file_name(format!("ladder.{ext}")).save_file(){
            self.error=Some(match engineering::write_new(&path,ext,&text){Ok(p)=>format!("Экспорт: {}",p.display()),Err(e)=>format!("Экспорт не выполнен: {e}")});
        }
    }
    fn audit(&mut self){
        let Some(doc)=&self.document else{return;};
        let report=match crate::acceptance::inspect(&doc.path){Ok(r)=>r,Err(e)=>{self.error=Some(format!("Диагностика: {e}"));return;}};
        if let Some(path)=rfd::FileDialog::new().add_filter("Отчёт",&["txt"]).set_file_name("CIOPRG-acceptance.txt").save_file(){
            self.error=Some(match engineering::write_new(&path,"txt",&report.text){
                Ok(p)=>format!("{} · {}",if report.passed{"Инварианты PASS"}else{"Требуется проверка"},p.display()),
                Err(e)=>format!("Отчёт не сохранён: {e}"),
            });
        }
    }
    fn save_theme(&mut self,ctx:&egui::Context){
        theme::apply(ctx,self.settings);
        if let Err(e)=theme::save(self.settings){self.error=Some(format!("Настройки не сохранены: {e}"));}
    }
    fn top(&mut self,ui:&mut egui::Ui){
        let old=self.settings;
        ui.horizontal(|ui|{
            ui.menu_button("Файл",|ui|{
                if ui.button("Открыть…  Ctrl+O").clicked(){ui.close();self.pick();}
                if ui.add_enabled(self.document.is_some(),egui::Button::new("Перечитать  F5")).clicked(){ui.close();self.reload();}
                if ui.add_enabled(self.document.is_some(),egui::Button::new("Закрыть файл")).clicked(){ui.close();self.close_document();}
                ui.separator();
                if ui.add_enabled(self.document.is_some(),egui::Button::new("Отчёт приёмки STAB-01F…")).clicked(){ui.close();self.audit();}
                if ui.add_enabled(self.document.is_some(),egui::Button::new("Импорт имён…")).clicked(){ui.close();self.import_names();}
                for (title,ext) in [("Экспорт сигналов CSV…","csv"),("Экспорт программы HTML…","html"),("Экспорт выбранной сети SVG…","svg")]{
                    if ui.add_enabled(self.document.is_some(),egui::Button::new(title)).clicked(){ui.close();self.export(ext);}
                }
                if ui.add_enabled(self.editor.is_none(),egui::Button::new("Выход")).clicked(){ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);}
            });
            if ui.add_enabled(self.editor.is_none()&&!self.library_only,egui::Button::new("COMPARE")).on_hover_text("Сравнение двух версий CIOPRG").clicked(){self.compare.active=true;}
            if ui.add_enabled(self.editor.is_none()&&!self.library_only,egui::Button::new("WORKSPACE")).clicked(){self.project.active=true;}
            ui.menu_button("Поиск",|ui|{
                if ui.button("Найти  Ctrl+F").clicked(){self.tab=Tab::Search;self.workspace.bottom=true;self.focus_search=true;ui.close();}
                if ui.add_enabled(!self.hits.is_empty(),egui::Button::new("Следующее  F3")).clicked(){self.step_hit(true);ui.close();}
                if ui.add_enabled(!self.hits.is_empty(),egui::Button::new("Предыдущее  Shift+F3")).clicked(){self.step_hit(false);ui.close();}
            });
            if ui.add_enabled(self.history.can_back(),egui::Button::new("←")).on_hover_text("Назад").clicked(){self.history_step(false);}
            if ui.add_enabled(self.history.can_forward(),egui::Button::new("→")).on_hover_text("Вперёд").clicked(){self.history_step(true);}
            ui.menu_button("Вид",|ui|{
                if ui.button("Крупнее").clicked(){self.ladder.zoom_by(0.15);ui.close();}
                if ui.button("Мельче").clicked(){self.ladder.zoom_by(-0.15);ui.close();}
                if ui.button("Масштаб 100%").clicked(){self.ladder.zoom_reset();ui.close();}
                ui.separator();
                ui.checkbox(&mut self.workspace.navigator,"Навигатор");
                ui.checkbox(&mut self.workspace.inspector,"Инспектор");
                ui.checkbox(&mut self.workspace.source,"Исходный код");
                ui.menu_button("Выравнивание Ladder",|ui|{
                    for (alignment,_,label) in crate::workspace::LadderAlignment::ALL{
                        if ui.selectable_value(&mut self.workspace.alignment,alignment,label).clicked(){ui.close();}
                    }
                });
                ui.separator();
                ui.checkbox(&mut self.workspace.names,"Имена сигналов");
                ui.checkbox(&mut self.workspace.signal_notes,"Сигнальные комментарии");
                ui.checkbox(&mut self.workspace.network_notes,"Сетевые комментарии");
                ui.checkbox(&mut self.workspace.bottom,"Нижняя панель");
            });
            ui.menu_button("Справка",|ui|{
                if ui.button("Engineering Help Center").clicked(){self.help.open(crate::help::catalog::Page::Topic("home"),None);self.show_library=true;ui.close();}
                ui.small(concat!("HELP.01 · ", env!("CARGO_PKG_VERSION")));
            });
            ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                if theme::toolbar(ui,self.settings,"book",false).on_hover_text("Engineering Help Center (F1)").clicked(){self.show_library=true;}
                let icon=if self.settings.mode==Mode::Dark{"sun"}else{"moon"};
                if theme::toolbar(ui,self.settings,icon,false).on_hover_text("Светлая / тёмная тема").clicked(){
                    self.settings.mode=if self.settings.mode==Mode::Dark{Mode::Light}else{Mode::Dark};
                }
                theme::palette_button(ui,&mut self.settings);
                for (key,label,state) in [("source","Исходный код",&mut self.workspace.source),("right","Инспектор",&mut self.workspace.inspector),("bottom","Нижняя панель",&mut self.workspace.bottom),("left","Навигатор",&mut self.workspace.navigator)]{
                    if theme::toolbar(ui,self.settings,key,*state).on_hover_text(label).clicked(){*state=!*state;}
                }
                if let Some(doc)=&self.document{
                    ui.label(format!("{} · {} сетей · {} инструкций",doc.file_name(),doc.program.rung_count(),doc.program.instr_count())).on_hover_text(engineering::name_summary(&doc.names));
                }
            });
        });
        if self.settings!=old {self.save_theme(ui.ctx());}
    }
}
impl eframe::App for App{
    fn ui(&mut self, ui:&mut egui::Ui, _frame:&mut eframe::Frame){
        let ctx=ui.ctx().clone();
        if self.editor.is_some()&&ctx.input(|i|i.viewport().close_requested()){
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.error=Some("Сначала сохраните или отмените комментарий".into());
        }
        if self.editor.is_none()&&self.project.dirty()&&ctx.input(|i|i.viewport().close_requested()){
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.compare.active=false;self.project.active=true;self.project.return_to_catalog();
            self.project.error("Сначала сохраните проект или закройте его без сохранения.".into());
        }
        if self.project.active {
            egui::Panel::top("project-top").show(ui,|ui|{
                ui.horizontal(|ui|{
                    if ui.button("← Просмотрщик").clicked(){self.project.active=false;}
                    if ui.button("Справка F1").clicked()||ctx.input(|i|i.key_pressed(Key::F1)){
                        self.help.open(crate::help::catalog::Page::Topic("project"),None);self.show_library=true;
                    }
                });
            });
            let mut action=None;
            egui::CentralPanel::default().show(ui,|ui|{action=self.project.show(ui);});
            match action{
                Some(crate::project::Action::Open(path,fp))=>{
                    match Document::open_checked(&path,fp){
                        Ok(doc)=>{self.install_document(doc);self.project.active=false;self.compare.active=false;}
                        Err(e)=>self.project.error(format!("Не удалось открыть {}: {e}",path.display())),
                    }
                }
                Some(crate::project::Action::Compare(b,bfp,a,afp))=>{
                    match self.compare.open_pair_checked(&b,bfp,&a,afp){
                        Ok(())=>self.project.active=false,
                        Err(e)=>self.project.error(e),
                    }
                }
                None=>{}
            }
            if self.show_library{self.help.show(&ctx,&mut self.show_library,self.settings);}
            return;
        }
        if self.compare.active {
            egui::Panel::top("compare-top").show(ui,|ui|{
                ui.horizontal(|ui|{
                    if ui.button("← Просмотрщик").clicked(){self.compare.active=false;}
                    if ui.button("Справка F1").clicked()||ctx.input(|i|i.key_pressed(Key::F1)){
                        self.help.open(crate::help::catalog::Page::Topic("compare"),None);self.show_library=true;
                    }
                });
            });
            let mut jump=None;
            egui::CentralPanel::default().show(ui,|ui|{
                jump=self.compare.show(ui,self.document.as_ref().map(|d|d.path.clone()),self.settings,self.workspace);
            });
            if let Some(jump)=jump{self.compare_jump(jump);}
            if self.show_library{self.help.show(&ctx,&mut self.show_library,self.settings);}
            return;
        }
        if ctx.input(|i|i.modifiers.command&&i.key_pressed(Key::O)){self.pick();}
        if ctx.input(|i|i.key_pressed(Key::F5)){self.reload();}
        if ctx.input(|i|i.key_pressed(Key::F1)){
            if !self.show_library{
                let(page,param)=if self.trace.active() {
                    (crate::help::catalog::Page::Topic("trace"),None)
                } else {
                    crate::help::context::resolve(self.document.as_ref(),self.selected,self.source,self.ladder.picked.as_ref(),self.signal.is_some(),self.search_focused)
                };
                self.help.open(page,param);
            }
            self.show_library=true;
        }
        if self.editor.is_none(){
            if ctx.input(|i|i.modifiers.command&&i.key_pressed(Key::F)){self.tab=Tab::Search;self.workspace.bottom=true;self.focus_search=true;}
            if ctx.input(|i|i.key_pressed(Key::F3)){self.step_hit(!ctx.input(|i|i.modifiers.shift));}
            if ctx.input(|i|i.key_pressed(Key::F7)){self.workspace.source=true;}
            for (key,tab) in [(Key::F8,Tab::Signals),(Key::F9,Tab::Search)]{if ctx.input(|i|i.key_pressed(key)){self.tab=tab;self.workspace.bottom=true;}}
            if ctx.input(|i|i.modifiers.alt&&i.key_pressed(Key::ArrowLeft)){self.history_step(false);}
            if ctx.input(|i|i.modifiers.alt&&i.key_pressed(Key::ArrowRight)){self.history_step(true);}
            if ctx.input(|i|i.modifiers.command&&i.key_pressed(Key::Plus)){self.ladder.zoom_by(0.15);}
            if ctx.input(|i|i.modifiers.command&&i.key_pressed(Key::Minus)){self.ladder.zoom_by(-0.15);}
            if ctx.input(|i|i.modifiers.command&&i.key_pressed(Key::M)){
                if ctx.input(|i|i.modifiers.shift){
                    if let Some(addr)=self.signal.clone().or_else(||self.ladder.picked.as_ref().and_then(|p|p.address.clone())){self.action(Action::Edit(Target::Signal(addr)));}
                }else if let Some(k)=self.selected{self.action(Action::Edit(Target::Network(k)));}
            }
        }
        let mut action=None;
        egui::Panel::top("top").show(ui,|ui| self.top(ui));
        egui::Panel::bottom("status").show(ui,|ui|{
            ui.horizontal(|ui|{
                ui.small("Offline · HELP.01 · UTF-8");
                if let Some(error)=&self.error{
                    ui.colored_label(egui::Color32::from_rgb(210,78,70),error);
                    if ui.small_button("×").clicked(){self.error=None;}
                }
            });
        });
        if self.workspace.navigator{egui::Panel::left("navigator").default_size(235.0).size_range(150.0..=420.0).resizable(true).show(ui,|ui|{
            ui.strong("НАВИГАТОР");
            ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("Фильтр сетей…").desired_width(f32::INFINITY));
            if let Some(doc)=&self.document{
                let old=self.selected;
                panels::navigator(ui,doc,&self.filter,&mut self.selected,&mut action);
                if self.selected!=old{self.source=None;self.signal=None;self.ladder.navigate();self.record();}
            }else{ui.weak("Файл не открыт");}
        });}
        if self.workspace.inspector{
            egui::Panel::right("inspector").default_size(265.0).size_range(180.0..=420.0).resizable(true).show(ui,|ui|{
                if let Some(doc)=&self.document{panels::inspector(ui,doc,self.selected,self.ladder.picked.as_ref(),self.signal.as_deref(),&mut action);}
            });
        }
        if self.tab!=Tab::Search||!self.workspace.bottom{self.search_focused=false;}
        if self.workspace.source&&self.tab==Tab::Mnemonics{self.tab=Tab::Signals;}
        if self.workspace.bottom{
            egui::Panel::bottom("dock").default_size(172.0).size_range(100.0..=380.0).resizable(true).show(ui,|ui|{
                ui.horizontal(|ui|{
                    for(tab,label)in Tab::all(){if tab!=Tab::Mnemonics||!self.workspace.source{ui.selectable_value(&mut self.tab,tab,label);}}
                    ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                        if ui.small_button("×").on_hover_text("Скрыть панель").clicked(){self.workspace.bottom=false;}
                    });
                });
                ui.separator();
                if self.tab==Tab::Search{
                    let mut submit=false;
                    ui.horizontal(|ui|{
                        let response=ui.add(egui::TextEdit::singleline(&mut self.query).hint_text("addr: / read: / write: / op: / text: / name: / note:").desired_width(280.0));
                        if self.focus_search{response.request_focus();self.focus_search=false;}
                        self.search_focused=response.has_focus();
                        submit=ui.button("Найти").clicked() || response.lost_focus()&&ctx.input(|i|i.key_pressed(Key::Enter));
                    });
                    if submit{self.find();}
                }
                if self.tab==Tab::Signals{
                    ui.horizontal(|ui|{
                        ui.add(egui::TextEdit::singleline(&mut self.signal_filter).hint_text("Адрес / имя / комментарий").desired_width(180.0));
                        egui::ComboBox::from_id_salt("signal-kind").selected_text(["Все","Биты","Регистры","Слова"][self.signal_kind]).show_ui(ui,|ui|{
                            for(i,label)in ["Все","Биты","Регистры","Слова"].into_iter().enumerate(){ui.selectable_value(&mut self.signal_kind,i,label);}
                        });
                        egui::ComboBox::from_id_salt("signal-sort").selected_text(["Адрес","Чтения","Записи","Использования"][self.signal_sort]).show_ui(ui,|ui|{
                            for (i,label) in ["Адрес","Чтения","Записи","Использования"].into_iter().enumerate(){ui.selectable_value(&mut self.signal_sort,i,label);}
                        });
                    });
                }
                if let Some(doc)=&self.document{
                    if let Some((key,line))=panels::dock(ui,doc,self.tab,self.selected,&self.hits,self.source,self.hit_pos,&self.signal_filter,self.signal_sort,self.signal_kind,&mut action){
                        action=Some(Action::Jump(key,line));
                    }
                }
            });
        }
        egui::CentralPanel::default().show(ui,|ui|{
            if let Some(doc)=&self.document{
                let (ladder, source) = self.trace.show(ui, doc);
                if let Some(s) = source {
                    if let Some(offset) = doc.program.sections[s.section].rungs.iter().position(|r| r.index == s.network) {
                        let key = Network { section: s.section, offset };
                        self.selected = Some(key);
                        self.source = Some(s.line);
                        self.ladder.select_trace_source(doc, key, s);
                        self.history.record(Location { network:key, line:Some(s.line) });
                    }
                }
                if !ladder { return; }
                let previous=self.ladder.picked.clone();
                let changed=self.ladder.show(ui,doc,&mut self.selected,self.settings,&mut self.workspace,self.source,&mut action);
                if changed||self.ladder.picked!=previous{
                    self.trace.ladder_selection(doc,self.ladder.picked.as_ref());
                    self.source=self.ladder.picked.as_ref().and_then(|p|p.line);
                    self.signal=None;self.record();
                }
            }
            else{
                ui.heading("Открыть CIOPRG.LST");
                if ui.button("Открыть файл…").clicked(){self.pick();}
            }
        });
        if let Some(action)=action{self.action(action);}
        if let Some(editor)=&mut self.editor{if let Some(doc)=&mut self.document{if editor.show(&ctx,doc){self.editor=None;}}}
        if self.show_library{self.help.show(&ctx,&mut self.show_library,self.settings);}
        if self.workspace!=self.saved_workspace&&!ctx.input(|i|i.pointer.any_down()){
            if let Err(e)=self.workspace.save(){self.error=Some(format!("Настройки workspace: {e}"));}
            self.saved_workspace=self.workspace;
        }
        if self.library_only&&!self.show_library{ctx.send_viewport_cmd(egui::ViewportCommand::Close);}
    }
}
