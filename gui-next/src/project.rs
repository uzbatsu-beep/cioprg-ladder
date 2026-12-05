//! Local project manager. LST and adjacent name/note files remain external.
use cioprg_ladder::{inventory::{self, Fingerprint, Scan},project::{File, Verification, EXTENSION}};
use eframe::egui;
use std::{collections::BTreeMap,path::PathBuf,sync::mpsc};

pub enum Action { Open(PathBuf,Option<Fingerprint>), Compare(PathBuf,Option<Fingerprint>,PathBuf,Option<Fingerprint>) }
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
    scan:Option<Scan>,
    scan_root:Option<PathBuf>,
    scan_job:Option<mpsc::Receiver<Result<Scan,String>>>,
    candidate:Option<PathBuf>,
    matches_only:bool,
    legacy_confirm:bool,
    reports:crate::project_report::View,
}
impl View{
    pub fn dirty(&self)->bool{self.file.as_ref().is_some_and(File::dirty)}
    pub fn error(&mut self,e:String){self.message=Some(e);}
    pub fn return_to_catalog(&mut self){self.reports.leave();}
    fn reset_selection(&mut self){
        self.robot=self.file.as_ref().and_then(|f|f.project.robots.first()).map(|r|r.id);
        self.revision=None;self.before=None;self.after=None;self.query.clear();self.discard=false;self.scan=None;self.scan_root=None;self.candidate=None;self.matches_only=false;self.legacy_confirm=false;self.reports.leave();self.refresh();
    }
    fn refresh(&mut self){
        self.status.clear();
        if let Some(f)=&self.file{
            for r in &f.project.revisions{
                let s=match f.resolve(r.id).and_then(|p|std::fs::metadata(p)){
                    Ok(m) if m.is_file()=>"Файл доступен · содержимое не проверено".into(),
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
                Ok(id)=>{self.robot=Some(id);self.revision=None;self.before=None;self.after=None;self.robot_name.clear();self.controller.clear();self.message=None;self.legacy_confirm=false;}
                Err(e)=>self.error(e.to_string()),
            }
        }
    }
    fn add_revision(&mut self,path:PathBuf){
        let expected=self.scan.as_ref().and_then(|s|s.candidates.iter().find(|c|c.path==path)).and_then(|c|c.fingerprint);
        let Some(robot)=self.robot else{return};
        if let Some(f)=&mut self.file{
            match f.add_revision_checked(robot,self.version.trim().into(),self.note.clone(),&path,expected){
                Ok(id)=>{self.revision=Some(id);self.version.clear();self.note.clear();self.message=None;self.legacy_confirm=false;self.refresh();}
                Err(e)=>self.error(e.to_string()),
            }
        }
    }
    fn start_scan(&mut self,root:PathBuf){
        if self.scan_job.is_some(){return;}
        let (tx,rx)=mpsc::channel();
        self.scan=None;self.candidate=None;self.legacy_confirm=false;
        self.scan_root=Some(root.clone());
        self.scan_job=Some(rx);
        std::thread::spawn(move||{
            let result=inventory::scan(&root,inventory::Limits::default()).map_err(|e|e.to_string());
            let _=tx.send(result);
        });
    }
    fn poll_scan(&mut self,ctx:&egui::Context){
        if let Some(rx)=&self.scan_job{
            match rx.try_recv(){
                Ok(Ok(scan))=>{if self.scan_root.is_some(){self.scan=Some(scan);}self.scan_job=None;}
                Ok(Err(e))=>{if self.scan_root.is_some(){self.error(format!("Инвентаризация: {e}"));}self.scan_job=None;}
                Err(mpsc::TryRecvError::Disconnected)=>{if self.scan_root.is_some(){self.error("Инвентаризация прервана".into());}self.scan_job=None;}
                Err(mpsc::TryRecvError::Empty)=>ctx.request_repaint_after(std::time::Duration::from_millis(100)),
            }
        }
    }
    fn choose_candidate(&mut self,path:PathBuf){
        self.candidate=Some(path);self.legacy_confirm=false;
    }
    fn relink_selected(&mut self){
        let (Some(id),Some(path),Some(f))=(self.revision,self.candidate.clone(),&mut self.file)else{return;};
        let expected=self.scan.as_ref().and_then(|s|s.candidates.iter().find(|c|c.path==path)).and_then(|c|c.fingerprint);
        match f.relink_checked(id,&path,self.legacy_confirm,expected){
            Ok(())=>{self.message=Some("Ссылка восстановлена; сохраните проект.".into());self.legacy_confirm=false;self.refresh();self.verify_selected();}
            Err(e)=>self.error(format!("Ссылка не изменена: {e}")),
        }
    }
    fn verify_selected(&mut self){
        let (Some(id),Some(f))=(self.revision,&self.file)else{return;};
        let message=match f.verify(id){
            Ok(Verification::Match(_))=>"Совпадает с записанным отпечатком".into(),
            Ok(Verification::Changed(a))=>format!("ИЗМЕНЁН · {}",a.display()),
            Ok(Verification::Unrecorded(a))=>format!("Исторического отпечатка нет · текущее: {}",a.display()),
            Err(e)=>format!("Не проверено: {e}"),
        };
        self.status.insert(id,message);
    }
    fn capture_selected(&mut self){
        let (Some(id),Some(f))=(self.revision,&mut self.file)else{return;};
        match f.capture_fingerprint(id){
            Ok(_)=>{self.message=Some("Зафиксировано текущее содержимое, не историческое. Сохраните проект.".into());self.verify_selected();}
            Err(e)=>self.error(e.to_string()),
        }
    }
    fn pair(&self)->Option<(PathBuf,PathBuf)>{
        let f=self.file.as_ref()?;let b=self.before?;let a=self.after?;
        let rb=f.project.revision(b)?;let ra=f.project.revision(a)?;
        if b==a||rb.robot!=ra.robot{return None;}
        Some((f.resolve(b).ok()?,f.resolve(a).ok()?))
    }
    fn select_robot(&mut self,id:u64){
        if self.robot!=Some(id){self.robot=Some(id);self.revision=None;self.before=None;self.after=None;self.legacy_confirm=false;}
    }
    fn remove_selected(&mut self){
        if let (Some(f),Some(id))=(&mut self.file,self.revision){
            f.project.remove_revision(id);
            if self.before==Some(id){self.before=None;}if self.after==Some(id){self.after=None;}
            self.revision=None;self.legacy_confirm=false;self.refresh();
        }
    }
    pub fn show(&mut self,ui:&mut egui::Ui)->Option<Action>{
        self.poll_scan(ui.ctx());self.reports.poll(ui.ctx());
        if self.reports.active{
            if let Some(f)=&self.file{
                let pair=self.before.zip(self.after).filter(|(b,a)|b!=a&&f.project.revision(*b).zip(f.project.revision(*a)).is_some_and(|(b,a)|b.robot==a.robot));
                self.reports.show(ui,f,self.revision,pair);
                return None;
            }
            self.reports.leave();
        }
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
            if ui.button("Обзор и отчёт…").clicked(){self.reports.enter(self.before.zip(self.after).is_some());}
            ui.label("Проверка ссылок — доступность; отпечаток — отдельная проверка содержимого.");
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
                ui.separator();ui.heading("Инвентаризация");
                if ui.add_enabled(self.scan_job.is_none(),egui::Button::new("Сканировать каталог…")).clicked(){
                    if let Some(p)=rfd::FileDialog::new().pick_folder(){self.start_scan(p);}
                }
                if let Some(root)=&self.scan_root{ui.label(root.display().to_string());}
                if self.scan_job.is_some(){ui.spinner();ui.label("Поиск CIOPRG.LST…");}
                let target=self.revision.and_then(|id|self.file.as_ref()?.project.revision(id)?.fingerprint);
                if target.is_none(){self.matches_only=false;}
                ui.add_enabled(target.is_some(),egui::Checkbox::new(&mut self.matches_only,"Только совпадающие отпечатки"));
                let mut choose=None;
                if let Some(scan)=&self.scan{
                    ui.label(format!("Найдено: {} · совпадений: {} · пропущено ссылок: {} · ошибок: {}",scan.candidates.len(),target.map_or(0,|f|scan.matching(f).count()),scan.skipped_links,scan.errors));
                    if scan.truncated{ui.strong("Неполный результат: достигнут лимит поиска.");}
                    if scan.errors>0{ui.collapsing("Диагностика (до 20)",|ui|{for d in &scan.diagnostics{ui.label(d);}});}
                    for c in &scan.candidates{
                        let matched=target.is_some()&&target==c.fingerprint;
                        if self.matches_only&&!matched{continue;}
                        let label=format!("{}{}",if matched{"[=] "}else{""},c.path.display());
                        let details=c.fingerprint.map(|f|f.display()).or_else(||c.error.clone()).unwrap_or_default();
                        if ui.selectable_label(self.candidate.as_ref()==Some(&c.path),label).on_hover_text(details).clicked(){choose=Some(c.path.clone());}
                    }
                }
                if let Some(p)=choose{self.choose_candidate(p);}
                if let Some(p)=&self.candidate{ui.small(format!("Выбран: {}",p.display()));}
                if ui.button("Выбрать файл для восстановления…").clicked(){
                    if let Some(p)=rfd::FileDialog::new().add_filter("CIOPRG.LST",&["lst","LST"]).pick_file(){self.choose_candidate(p);}
                }
            });
            egui::ScrollArea::vertical().id_salt("project-versions").max_height(height).show(&mut cols[1],|ui|{
                ui.heading("Резервные копии");
                let Some(robot)=self.robot else{ui.weak("Добавьте или выберите робот");return};
                ui.add(egui::TextEdit::singleline(&mut self.query).hint_text("Версия / путь / примечание"));
                let query=self.query.to_lowercase();
                let revisions=self.file.as_ref().unwrap().project.revisions.iter().filter(|r|r.robot==robot)
                    .filter(|r|format!("{} {} {}",r.label,r.listing.display(),r.note).to_lowercase().contains(&query)).cloned().collect::<Vec<_>>();
                if self.revision.is_some_and(|id|!revisions.iter().any(|r|r.id==id)){self.revision=None;self.legacy_confirm=false;}
                for r in revisions{
                    let text=format!("{}{}{} · {}",r.label,if self.before==Some(r.id){" [ДО]"}else{""},if self.after==Some(r.id){" [ПОСЛЕ]"}else{""},if r.listing.portable(){"relative"}else{"absolute"});
                    if ui.selectable_label(self.revision==Some(r.id),text).on_hover_text(r.listing.display()).clicked(){self.revision=Some(r.id);self.legacy_confirm=false;}
                }
                let mut remove=false;let mut verify=false;let mut capture=false;let mut relink=false;
                if let Some(id)=self.revision{
                    if let Some(r)=self.file.as_ref().unwrap().project.revision(id){
                        ui.separator();ui.strong(&r.label);
                        ui.label(r.listing.display());ui.label(&r.note);
                        ui.small(format!("Последняя проверка: {}",self.status.get(&id).map_or("Не проверено",String::as_str)));
                        if let Some(fp)=r.fingerprint{
                            ui.small(format!("Записано: {} · {}",fp.display(),r.fingerprint_origin.map_or("?",|o|o.label())));
                        }else{ui.strong("Исторический отпечаток отсутствует");}
                        ui.horizontal_wrapped(|ui|{
                            if ui.button("Проверить содержимое").clicked(){verify=true;}
                            if r.fingerprint.is_none()&&ui.button("Зафиксировать текущее содержимое").clicked(){capture=true;}
                        });
                        if let Some(p)=&self.candidate{
                            ui.small(format!("Новая ссылка: {}",p.display()));
                            if r.fingerprint.is_none(){ui.checkbox(&mut self.legacy_confirm,"Подтверждаю: историческое совпадение неизвестно");}
                            if ui.add_enabled(r.fingerprint.is_some()||self.legacy_confirm,egui::Button::new("Восстановить ссылку")).clicked(){relink=true;}
                        }
                        ui.horizontal_wrapped(|ui|{
                            if ui.button("Открыть Ladder").clicked(){
                                match self.file.as_ref().unwrap().available_path(id){Ok(p)=>action=Some(Action::Open(p,r.fingerprint)),Err(e)=>self.message=Some(e.to_string())}
                            }
                            if ui.button("Назначить ДО").clicked(){self.before=Some(id);if self.after==Some(id){self.after=None;}}
                            if ui.button("Назначить ПОСЛЕ").clicked(){self.after=Some(id);if self.before==Some(id){self.before=None;}}
                            if ui.button("Убрать ссылку").on_hover_text("Удаляется только запись из проекта; файл остаётся. Сохраните проект для фиксации.").clicked(){remove=true;}
                        });
                    }
                }
                if remove{self.remove_selected();}else if relink{self.relink_selected();}else if capture{self.capture_selected();}else if verify{self.verify_selected();}
                let pair=self.pair();
                if ui.add_enabled(pair.is_some(),egui::Button::new("COMPARE · ДО / ПОСЛЕ")).clicked(){
                    if let (Some(b),Some(a),Some(f))=(self.before,self.after,&self.file){
                        let bfp=f.project.revision(b).and_then(|r|r.fingerprint);
                        let afp=f.project.revision(a).and_then(|r|r.fingerprint);
                        match f.available_path(b).and_then(|b|f.available_path(a).map(|a|(b,a))){
                            Ok((b,a))=>action=Some(Action::Compare(b,bfp,a,afp)),
                            Err(e)=>self.error(format!("COMPARE: {e}")),
                        }
                    }
                }
                ui.separator();ui.strong("Добавить резервную копию");
                ui.add(egui::TextEdit::singleline(&mut self.version).hint_text("Название / дата версии"));
                ui.add(egui::TextEdit::multiline(&mut self.note).hint_text("Примечание").desired_rows(2));
                if let Some(p)=self.candidate.clone(){
                    if ui.button("Добавить выбранный файл инвентаризации").clicked(){
                        if self.version.trim().is_empty(){
                            self.version=p.parent().and_then(|p|p.file_name()).map(|n|n.to_string_lossy().into_owned()).unwrap_or_else(||"Резервная копия".into());
                        }
                        self.add_revision(p);
                    }
                }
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
    fn wi_w01_inventory_relink_and_verify(){
        let f=Fixture::new();let mut v=view(&f);
        let id=v.revision.unwrap();let original=v.file.as_ref().unwrap().resolve(id).unwrap();
        let relocated=f.lst("CIOPRG.LST");fs::remove_file(original).unwrap();
        v.scan=Some(inventory::scan(&f.0,inventory::Limits::default()).unwrap());
        v.choose_candidate(v.scan.as_ref().unwrap().candidates[0].path.clone());v.relink_selected();
        assert!(v.file.as_ref().unwrap().verified_path(id).is_ok());
        assert_eq!(v.file.as_ref().unwrap().project.revision(id).unwrap().listing.display(),"CIOPRG.LST");
        fs::write(&relocated,b"changed").unwrap();v.verify_selected();
        assert!(v.status[&id].contains("ИЗМЕНЁН"));
        assert!(v.file.as_ref().unwrap().verified_path(id).is_err());
        v.legacy_confirm=true;v.choose_candidate(relocated);assert!(!v.legacy_confirm);
    }
    #[test]
    fn wi_w02_scan_headless_render_and_poll(){
        let f=Fixture::new();let mut v=view(&f);let p=f.lst("CIOPRG.LST");
        v.scan_root=Some(f.0.clone());
        let (tx,rx)=mpsc::channel();tx.send(Ok(inventory::scan(&f.0,inventory::Limits::default()).unwrap())).unwrap();v.scan_job=Some(rx);
        let ctx=egui::Context::default();v.poll_scan(&ctx);assert!(v.scan_job.is_none());assert_eq!(v.scan.as_ref().unwrap().candidates.len(),1);
        v.choose_candidate(p);
        let input=egui::RawInput{screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,egui::vec2(1180.,760.))),..Default::default()};
        let out=ctx.run_ui(input,|ui|{egui::CentralPanel::default().show(ui,|ui|{assert!(v.show(ui).is_none());});});
        assert!(!out.shapes.is_empty());out.drop_without_applying_deltas();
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
