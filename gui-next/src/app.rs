use crate::{document::{Document,Network},panels::{self,Tab},theme};
use cioprg_ladder::{search::Hit,theme::{Mode,Settings}};
use eframe::egui::{self,Key,Layout,Align};
use std::path::PathBuf;

pub struct App {
    document:Option<Document>,
    selected:Option<Network>,
    source:Option<usize>,
    filter:String,
    query:String,
    hits:Vec<Hit>,
    tab:Tab,
    settings:Settings,
    error:Option<String>,
    show_bottom:bool,
    show_inspector:bool,
    show_library:bool,
    ladder:crate::ladder::View,
}
impl App{
    pub fn new(cc:&eframe::CreationContext<'_>, initial:Option<PathBuf>)->Self{
        let(settings,error)=theme::load();
        theme::install_fonts(&cc.egui_ctx);
        theme::apply(&cc.egui_ctx,settings);
        let mut app=Self{document:None,selected:None,source:None,filter:String::new(),query:String::new(),hits:Vec::new(),
            tab:Tab::Mnemonics,settings,error,show_bottom:true,show_inspector:true,show_library:false,ladder:crate::ladder::View::default()};
        if let Some(path)=initial {app.open(path);}
        app
    }
    fn open(&mut self,path:PathBuf){
        match Document::open(&path){
            Ok(doc)=>{
                self.selected=doc.first();
                self.document=Some(doc);
                self.ladder.reset_document();
                self.source=None;
                self.filter.clear();
                self.query.clear();
                self.hits.clear();
                self.tab=Tab::Mnemonics;
            }
            Err(e)=>self.error=Some(format!("Не удалось открыть {}: {e}",path.display())),
        }
    }
    fn pick(&mut self){
        if let Some(path)=rfd::FileDialog::new().add_filter("CIOPRG.LST",&["lst","LST"]).pick_file(){self.open(path);}
    }
    fn reload(&mut self){
        if let Some(path)=self.document.as_ref().map(|d|d.path.clone()){self.open(path);}
    }
    fn close_document(&mut self){
        self.document=None;self.selected=None;self.source=None;self.ladder.reset_document();
        self.filter.clear();self.query.clear();self.hits.clear();
    }
    fn find(&mut self){
        self.hits=self.document.as_ref().map_or_else(Vec::new,|doc|doc.search(&self.query));
        self.tab=Tab::Search;self.show_bottom=true;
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
                if ui.button("Выход").clicked(){ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);}
            });
            ui.menu_button("Вид",|ui|{
                ui.checkbox(&mut self.show_inspector,"Инспектор");
                ui.checkbox(&mut self.show_bottom,"Нижняя панель");
            });
            ui.menu_button("Справка",|ui|{
                if ui.button("Библиотека инструкций").clicked(){self.show_library=true;ui.close();}
                ui.small("GUI-NEXT.B · 0.16.0-alpha.2");
            });
            ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                if ui.button("▤").on_hover_text("Библиотека инструкций (F1)").clicked(){self.show_library=true;}
                let icon=if self.settings.mode==Mode::Dark{"☀"}else{"☾"};
                if ui.button(icon).on_hover_text("Светлая / тёмная тема").clicked(){
                    self.settings.mode=if self.settings.mode==Mode::Dark{Mode::Light}else{Mode::Dark};
                }
                theme::palette_button(ui,&mut self.settings);
                if let Some(doc)=&self.document{
                    ui.label(format!("{} · {} сетей · {} инструкций",doc.file_name(),doc.program.rung_count(),doc.program.instr_count()));
                }
            });
        });
        if self.settings!=old {self.save_theme(ui.ctx());}
    }
}
impl eframe::App for App{
    fn ui(&mut self, ui:&mut egui::Ui, _frame:&mut eframe::Frame){
        let ctx=ui.ctx().clone();
        if ctx.input(|i|i.modifiers.command&&i.key_pressed(Key::O)){self.pick();}
        if ctx.input(|i|i.key_pressed(Key::F5)){self.reload();}
        if ctx.input(|i|i.key_pressed(Key::F1)){self.show_library=true;}
        egui::Panel::top("top").show(ui,|ui| self.top(ui));
        egui::Panel::bottom("status").show(ui,|ui|{
            ui.horizontal(|ui|{
                ui.small("Offline · GUI-NEXT.B · UTF-8");
                if let Some(error)=&self.error{
                    ui.colored_label(egui::Color32::from_rgb(210,78,70),error);
                    if ui.small_button("×").clicked(){self.error=None;}
                }
            });
        });
        egui::Panel::left("navigator").default_size(235.0).size_range(150.0..=420.0).resizable(true).show(ui,|ui|{
            ui.strong("НАВИГАТОР");
            ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("Фильтр сетей…").desired_width(f32::INFINITY));
            if let Some(doc)=&self.document{
                let old=self.selected;
                panels::navigator(ui,doc,&self.filter,&mut self.selected);
                if self.selected!=old{self.source=None;self.ladder.navigate();}
            }else{ui.weak("Файл не открыт");}
        });
        if self.show_inspector{
            egui::Panel::right("inspector").default_size(265.0).size_range(180.0..=420.0).resizable(true).show(ui,|ui|{
                if let Some(doc)=&self.document{panels::inspector(ui,doc,self.selected,self.ladder.picked.as_ref());}
            });
        }
        if self.show_bottom{
            egui::Panel::bottom("dock").default_size(172.0).size_range(100.0..=380.0).resizable(true).show(ui,|ui|{
                ui.horizontal(|ui|{
                    for(tab,label)in Tab::all(){ui.selectable_value(&mut self.tab,tab,label);}
                    ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                        if ui.small_button("×").on_hover_text("Скрыть панель").clicked(){self.show_bottom=false;}
                    });
                });
                ui.separator();
                if self.tab==Tab::Search{
                    let mut submit=false;
                    ui.horizontal(|ui|{
                        let response=ui.add(egui::TextEdit::singleline(&mut self.query).hint_text("addr: / read: / write: / op: / text:").desired_width(280.0));
                        if ctx.input(|i|i.modifiers.command&&i.key_pressed(Key::F)){response.request_focus();}
                        submit=ui.button("Найти").clicked() || response.lost_focus()&&ctx.input(|i|i.key_pressed(Key::Enter));
                    });
                    if submit{self.find();}
                }
                if let Some(doc)=&self.document{
                    if let Some((key,line))=panels::dock(ui,doc,self.tab,self.selected,&self.hits,self.source){
                        self.selected=Some(key);self.source=Some(line);self.ladder.navigate();
                    }
                }
            });
        }
        if ctx.input(|i|i.modifiers.command&&i.key_pressed(Key::F)){self.tab=Tab::Search;self.show_bottom=true;}
        egui::CentralPanel::default().show(ui,|ui|{
            if let Some(doc)=&self.document{
                if self.ladder.show(ui,doc,&mut self.selected,self.settings){self.source=None;}
            }
            else{
                ui.heading("Открыть CIOPRG.LST");
                if ui.button("Открыть файл…").clicked(){self.pick();}
            }
        });
        if self.show_library{
            egui::Window::new("Библиотека инструкций").open(&mut self.show_library).default_size([560.0,420.0]).show(&ctx,|ui|{
                egui::ScrollArea::vertical().show(ui,|ui|{
                    for i in cioprg_ladder::instr::all(){
                        egui::CollapsingHeader::new(format!("{} — {}",i.op,i.title)).show(ui,|ui|{
                            ui.monospace(i.format);ui.label(i.func);ui.small(i.source);
                        });
                    }
                });
            });
        }
    }
}
