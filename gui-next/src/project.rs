//! Local project manager. LST and adjacent name/note files remain external.
use cioprg_ladder::project::{File, EXTENSION};
use eframe::egui;
use std::{collections::BTreeMap,path::PathBuf};

pub enum Action { Open(PathBuf), Compare(PathBuf,PathBuf) }
#[derive(Default)]
pub struct View{
    pub active:bool,
    file:Option<File>,
    robot:Option<u64>,
    revision:Option<u64>,
    before:Option<u64>,
    after:Option<u64>,
    title:String,
    robot_name:String,
    controller:String,
    version:String,
    note:String,
    query:String,
    message:Option<String>,
    status:BTreeMap<u64,String>,
    discard:bool,
}
impl View{
    pub fn dirty(&self)->bool{self.file.as_ref().is_some_and(File::dirty)}
    pub fn error(&mut self,e:String){self.message=Some(e);}
    fn reset_selection(&mut self){
        self.robot=self.file.as_ref().and_then(|f|f.project.robots.first()).map(|r|r.id);
        self.revision=None;self.before=None;self.after=None;self.query.clear();self.discard=false;self.refresh();
    }
    fn refresh(&mut self){
        self.status.clear();
        if let Some(f)=&self.file{
            for r in &f.project.revisions{
                let s=match f.resolve(r.id).and_then(|p|std::fs::metadata(p)){
                    Ok(m) if m.is_file()=>"Файл доступен".into(),
                    Ok(_)=>"Не файл".into(),Err(e)=>format!("Недоступен: {e}"),
                };
                self.status.insert(r.id,s);
            }
        }
    }
    fn open(&mut self,path:PathBuf){
        if self.dirty(){self.error("Сначала сохраните проект или отмените изменения".into());return;}
        match File::open(&path){
            Ok(f)=>{self.file=Some(f);self.message=None;self.reset_selection();}
            Err(e)=>self.error(format!("Проект не открыт: {e}")),
        }
    }
    fn create(&mut self,path:PathBuf){
        if self.dirty(){self.error("Сначала сохраните проект или отмените изменения".into());return;}
        let mut path=path;
        if path.extension().is_none(){path.set_extension(EXTENSION);}
        match File::new(&path,self.title.trim().to_owned()).and_then(|mut f|{f.save()?;Ok(f)}){
            Ok(f)=>{self.file=Some(f);self.message=None;self.reset_selection();}
            Err(e)=>self.error(format!("Проект не создан: {e}")),
        }
    }
    fn save(&mut self){
        if let Some(f)=&mut self.file{
            self.message=Some(match f.save(){Ok(())=>"Проект сохранён".into(),Err(e)=>format!("Сохранение не выполнено: {e}")});
        }
        self.discard=false;
    }
    fn add_robot(&mut self){
        if let Some(f)=&mut self.file{
            match f.project.add_robot(self.robot_name.trim().into(),self.controller.trim().into()){
                Ok(id)=>{self.robot=Some(id);self.revision=None;self.before=None;self.after=None;self.robot_name.clear();self.controller.clear();self.message=None;}
                Err(e)=>self.error(e.to_string()),
            }
        }
    }
    fn add_revision(&mut self,path:PathBuf){
        let Some(robot)=self.robot else{return};
        if let Some(f)=&mut self.file{
            match f.add_revision(robot,self.version.trim().into(),self.note.clone(),&path){
                Ok(id)=>{self.revision=Some(id);self.version.clear();self.note.clear();self.message=None;self.refresh();}
                Err(e)=>self.error(e.to_string()),
            }
        }
    }
    fn pair(&self)->Option<(PathBuf,PathBuf)>{
        let f=self.file.as_ref()?;let b=self.before?;let a=self.after?;
        let rb=f.project.revision(b)?;let ra=f.project.revision(a)?;
        if b==a||rb.robot!=ra.robot{return None;}
        Some((f.resolve(b).ok()?,f.resolve(a).ok()?))
    }
    fn select_robot(&mut self,id:u64){
        if self.robot!=Some(id){self.robot=Some(id);self.revision=None;self.before=None;self.after=None;}
    }
    fn remove_selected(&mut self){
        if let (Some(f),Some(id))=(&mut self.file,self.revision){
            f.project.remove_revision(id);
            if self.before==Some(id){self.before=None;}if self.after==Some(id){self.after=None;}
            self.revision=None;self.refresh();
        }
    }
    pub fn show(&mut self,ui:&mut egui::Ui)->Option<Action>{
        let mut action=None;
        ui.heading("WORKSPACE · инженерные проекты");
        ui.small("Локальный каталог ссылок на резервные копии. Исходные LST и sidecar не изменяются менеджером.");
        ui.horizontal_wrapped(|ui|{
            ui.add(egui::TextEdit::singleline(&mut self.title).hint_text("Название нового проекта").desired_width(200.));
            if ui.add_enabled(!self.dirty()&&!self.title.trim().is_empty(),egui::Button::new("Новый проект…")).clicked(){
                if let Some(p)=rfd::FileDialog::new().add_filter("CIO workspace",&[EXTENSION]).set_file_name("project.cioworkspace").save_file(){self.create(p);}
            }
            if ui.add_enabled(!self.dirty(),egui::Button::new("Открыть проект…")).clicked(){
                if let Some(p)=rfd::FileDialog::new().add_filter("CIO workspace",&[EXTENSION]).pick_file(){self.open(p);}
            }
            if ui.add_enabled(self.dirty(),egui::Button::new("Сохранить")).clicked(){self.save();}
            if ui.add_enabled(self.file.is_some()&&!self.dirty(),egui::Button::new("Закрыть")).clicked(){self.file=None;self.reset_selection();}
            if self.dirty(){
                if ui.button(if self.discard{"Подтвердить закрытие без сохранения"}else{"Закрыть без сохранения…"}).clicked(){
                    if self.discard{self.file=None;self.reset_selection();}else{self.discard=true;}
                }
                if self.discard&&ui.small_button("Отмена").clicked(){self.discard=false;}
            }
        });
        if let Some(m)=&self.message{ui.label(m);}
        if let Some(f)=&self.file{
            ui.strong(format!("{}{}",f.project.title,if f.dirty(){" *"}else{""}));
            ui.add(egui::Label::new(f.path().display().to_string()).truncate());
        }else{ui.label("Создайте или откройте проект.");return None;}
        ui.separator();
        ui.horizontal_wrapped(|ui|{
            if ui.button("Проверить ссылки").clicked(){self.refresh();}
            ui.label("Проверка доступности файла; семантика проверяется при открытии.");
        });
        let height=ui.available_height().max(30.);
        ui.columns(2,|cols|{
            egui::ScrollArea::vertical().id_salt("project-robots").max_height(height).show(&mut cols[0],|ui|{
                ui.heading("Роботы");
                let robots=self.file.as_ref().unwrap().project.robots.iter().map(|r|(r.id,format!("{} · {}",r.name,r.controller))).collect::<Vec<_>>();
                for (id,label) in robots{
                    if ui.selectable_label(self.robot==Some(id),label).clicked(){self.select_robot(id);}
                }
                ui.separator();ui.strong("Добавить робот");
                ui.add(egui::TextEdit::singleline(&mut self.robot_name).hint_text("Тег / имя"));
                ui.add(egui::TextEdit::singleline(&mut self.controller).hint_text("Модель контроллера (метаданные)"));
                if ui.add_enabled(!self.robot_name.trim().is_empty(),egui::Button::new("Добавить")).clicked(){self.add_robot();}
            });
            egui::ScrollArea::vertical().id_salt("project-versions").max_height(height).show(&mut cols[1],|ui|{
                ui.heading("Резервные копии");
                let Some(robot)=self.robot else{ui.weak("Добавьте или выберите робот");return};
                ui.add(egui::TextEdit::singleline(&mut self.query).hint_text("Версия / путь / примечание"));
                let query=self.query.to_lowercase();
                let revisions=self.file.as_ref().unwrap().project.revisions.iter().filter(|r|r.robot==robot)
                    .filter(|r|format!("{} {} {}",r.label,r.listing.display(),r.note).to_lowercase().contains(&query)).cloned().collect::<Vec<_>>();
                if self.revision.is_some_and(|id|!revisions.iter().any(|r|r.id==id)){self.revision=None;}
                for r in revisions{
                    let text=format!("{}{}{} · {}",r.label,if self.before==Some(r.id){" [ДО]"}else{""},if self.after==Some(r.id){" [ПОСЛЕ]"}else{""},if r.listing.portable(){"relative"}else{"absolute"});
                    if ui.selectable_label(self.revision==Some(r.id),text).on_hover_text(r.listing.display()).clicked(){self.revision=Some(r.id);}
                }
                let mut remove=false;
                if let Some(id)=self.revision{
                    if let Some(r)=self.file.as_ref().unwrap().project.revision(id){
                        ui.separator();ui.strong(&r.label);
                        ui.label(r.listing.display());ui.label(&r.note);
                        ui.small(self.status.get(&id).map_or("Не проверено",String::as_str));
                        ui.horizontal_wrapped(|ui|{
                            if ui.button("Открыть Ladder").clicked(){
                                match self.file.as_ref().unwrap().available_path(id){Ok(p)=>action=Some(Action::Open(p)),Err(e)=>self.message=Some(e.to_string())}
                            }
                            if ui.button("Назначить ДО").clicked(){self.before=Some(id);if self.after==Some(id){self.after=None;}}
                            if ui.button("Назначить ПОСЛЕ").clicked(){self.after=Some(id);if self.before==Some(id){self.before=None;}}
                            if ui.button("Убрать ссылку").on_hover_text("Удаляется только запись из проекта; файл остаётся. Сохраните проект для фиксации.").clicked(){remove=true;}
                        });
                    }
                }
                if remove{self.remove_selected();}
                let pair=self.pair();
                if ui.add_enabled(pair.is_some(),egui::Button::new("COMPARE · ДО / ПОСЛЕ")).clicked(){
                    if let Some((b,a))=pair{action=Some(Action::Compare(b,a));}
                }
                ui.separator();ui.strong("Добавить резервную копию");
                ui.add(egui::TextEdit::singleline(&mut self.version).hint_text("Название / дата версии"));
                ui.add(egui::TextEdit::multiline(&mut self.note).hint_text("Примечание").desired_rows(2));
                if ui.add_enabled(!self.version.trim().is_empty(),egui::Button::new("Выбрать CIOPRG.LST…")).clicked(){
                    if let Some(p)=rfd::FileDialog::new().add_filter("CIOPRG.LST",&["lst","LST"]).pick_file(){self.add_revision(p);}
                }
            });
        });
        action
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use std::{fs,sync::atomic::{AtomicU64,Ordering}};
    struct Fixture(PathBuf);
    impl Fixture{
        fn new()->Self{
            static ID:AtomicU64=AtomicU64::new(0);
            let dir=std::env::temp_dir().join(format!("cioworkspace-gui-{}-{}",std::process::id(),ID.fetch_add(1,Ordering::Relaxed)));
            fs::create_dir(&dir).unwrap();Self(dir)
        }
        fn lst(&self,name:&str)->PathBuf{let p=self.0.join(name);fs::write(&p,b"/CIOPRG YAS\nPART 1\nSTR #10010\nOUT #20010\nEND\n").unwrap();p}
    }
    impl Drop for Fixture{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    fn view(f:&Fixture)->View{
        let mut v=View::default();v.title="Test".into();v.create(f.0.join("test.cioworkspace"));v.robot_name="Robot 1".into();v.add_robot();
        v.version="v1".into();v.add_revision(f.lst("a.lst"));
        v.version="v2".into();v.add_revision(f.lst("b.lst"));v
    }
    #[test]
    fn we_w01_selection_pair_and_unsaved_guard(){
        let f=Fixture::new();let mut v=view(&f);
        let revisions=&v.file.as_ref().unwrap().project.revisions;
        v.before=Some(revisions[0].id);v.after=Some(revisions[1].id);
        assert!(v.pair().is_some());assert!(v.dirty());
        v.open(f.0.join("test.cioworkspace"));assert!(v.dirty());
        v.robot_name="Robot 2".into();v.add_robot();assert!(v.pair().is_none());
        v.save();assert!(!v.dirty());
        v.open(f.0.join("test.cioworkspace"));assert_eq!(v.file.as_ref().unwrap().project.robots.len(),2);
    }
    #[test]
    fn we_w02_remove_link_and_headless_render(){
        let f=Fixture::new();let mut v=view(&f);
        let id=v.revision.unwrap();let path=v.file.as_ref().unwrap().resolve(id).unwrap();
        v.before=Some(id);v.remove_selected();assert!(path.is_file());assert_eq!(v.before,None);
        let ctx=egui::Context::default();
        for size in [egui::vec2(800.,480.),egui::vec2(1180.,760.)]{
            let input=egui::RawInput{screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,size)),..Default::default()};
            let out=ctx.run_ui(input,|ui|{egui::CentralPanel::default().show(ui,|ui|{assert!(v.show(ui).is_none());});});
            assert!(!out.shapes.is_empty());out.drop_without_applying_deltas();
        }
    }
}
