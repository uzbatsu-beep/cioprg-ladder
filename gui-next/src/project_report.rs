//! Project reports are explicit point-in-time snapshots, produced off the UI thread.
use cioprg_ladder::{project::File, project_report::{self, Report, Request, Selection, Status}, trace::Limits};
use eframe::egui;
use std::sync::mpsc;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Mode { #[default] Overview, Trace, Pair }
#[derive(Default)]
pub struct View {
    pub active: bool,
    mode: Mode,
    signal: String,
    limits: Limits,
    report: Option<Report>,
    generated: Option<(Selection,Limits)>,
    job: Option<mpsc::Receiver<Result<Report,String>>>,
    message: Option<String>,
    review_only: bool,
    query: String,
}
impl View {
    pub fn enter(&mut self, pair: bool) {
        self.active=true;self.mode=if pair{Mode::Pair}else{Mode::Overview};
        self.report=None;self.generated=None;self.message=None;self.signal.clear();self.query.clear();self.review_only=false;
    }
    pub fn leave(&mut self) {
        self.active=false;self.report=None;self.generated=None;self.message=None;
        // Keep any running receiver until completion; do not spawn unbounded
        // abandoned workers if the user repeatedly leaves and re-enters.
    }
    pub fn poll(&mut self,ctx:&egui::Context) {
        if let Some(rx)=&self.job {
            match rx.try_recv(){
                Ok(Ok(report))=>{if self.active&&self.generated.is_some(){self.report=Some(report);}self.job=None;}
                Ok(Err(e))=>{if self.active&&self.generated.is_some(){self.message=Some(e);}self.job=None;}
                Err(mpsc::TryRecvError::Disconnected)=>{if self.active&&self.generated.is_some(){self.message=Some("Формирование отчёта прервано".into());}self.job=None;}
                Err(mpsc::TryRecvError::Empty)=>ctx.request_repaint_after(std::time::Duration::from_millis(100)),
            }
        }
    }
    fn selection(&self, revision:Option<u64>, pair:Option<(u64,u64)>)->Option<Selection>{
        let signal=self.signal.trim();
        match self.mode{
            Mode::Overview=>Some(Selection::Overview),
            Mode::Trace if !signal.is_empty()=>Some(Selection::Revision{id:revision?,signal:signal.into()}),
            Mode::Pair=>{let (before,after)=pair?;Some(Selection::Pair{before,after,signal:(!signal.is_empty()).then(||signal.into())})}
            _=>None,
        }
    }
    fn start(&mut self,file:&File,selection:Selection){
        if self.job.is_some(){return;}
        let request=Request{selection:selection.clone(),limits:self.limits,unsaved:file.dirty()};
        let project=file.project.clone();
        let path=file.path().to_owned();
        let (tx,rx)=mpsc::channel();
        self.report=None;self.message=None;self.generated=Some((selection,self.limits));self.job=Some(rx);
        std::thread::spawn(move||{let _=tx.send(project_report::build(&project,&path,&request));});
    }
    fn fresh(&self, selection:Option<&Selection>)->bool{
        self.generated.as_ref().is_some_and(|(s,l)|Some(s)==selection&&*l==self.limits)
    }
    pub fn show(&mut self,ui:&mut egui::Ui,file:&File,revision:Option<u64>,pair:Option<(u64,u64)>){
        ui.horizontal_wrapped(|ui|{
            if ui.button("← Каталог проекта").clicked(){self.leave();}
            ui.heading("WORKSPACE · обзор и отчёт");
        });
        if !self.active{return;}
        ui.label(format!("Проект: {}{}",file.project.title,if file.dirty(){" * (несохранённое состояние будет указано в отчёте)"}else{""}));
        ui.small("Явный снимок проекта и прочитанных LST. Не онлайн-мониторинг, не проверка безопасности.");
        ui.horizontal_wrapped(|ui|{
            ui.radio_value(&mut self.mode,Mode::Overview,"Обзор всего проекта");
            ui.add_enabled_ui(revision.is_some(),|ui|{ui.radio_value(&mut self.mode,Mode::Trace,"TRACE выбранной версии");});
            ui.add_enabled_ui(pair.is_some(),|ui|{ui.radio_value(&mut self.mode,Mode::Pair,"COMPARE / Impact выбранной пары");});
        });
        if let Some(id)=revision{if let Some(r)=file.project.revision(id){ui.small(format!("Выбранная версия #{}: {}",id,r.label));}}
        if let Some((b,a))=pair{
            let label=|id|file.project.revision(id).map_or("?",|r|r.label.as_str());
            ui.small(format!("ДО #{} {} → ПОСЛЕ #{} {}",b,label(b),a,label(a)));
        }
        if self.mode!=Mode::Overview{
            ui.horizontal_wrapped(|ui|{
                ui.label(if self.mode==Mode::Pair{"TRACE сигнал (необязательно)"}else{"TRACE сигнал"});
                ui.add(egui::TextEdit::singleline(&mut self.signal).hint_text("#20010 / M001 / W#…").char_limit(128).desired_width(175.));
                ui.label("Глубина");ui.add(egui::DragValue::new(&mut self.limits.depth).range(0..=20));
                ui.label("Узлы");ui.add(egui::DragValue::new(&mut self.limits.nodes).range(1..=5000));
            });
        }
        let selected=self.selection(revision,pair);
        let mut stale=!self.fresh(selected.as_ref());
        ui.horizontal_wrapped(|ui|{
            if ui.add_enabled(selected.is_some()&&self.job.is_none(),egui::Button::new("Сформировать отчёт")).clicked(){
                if let Some(s)=selected.clone(){self.start(file,s);stale=false;}
            }
            if self.job.is_some(){ui.spinner();ui.label("Чтение копий и анализ…");}
            if ui.add_enabled(self.report.is_some()&&!stale,egui::Button::new("Экспорт TXT…")).clicked(){
                if let Some(path)=rfd::FileDialog::new().add_filter("Workspace report",&["txt"]).set_file_name("CIOPRG-workspace-report.txt").save_file(){
                    let r=self.report.as_ref().unwrap();
                    self.message=Some(match crate::engineering::write_new(&path,"txt",&r.text){
                        Ok(p)=>format!("Отчёт сохранён: {}",p.display()),Err(e)=>format!("Отчёт не записан: {e}")});
                }
            }
        });
        if let Some(m)=&self.message{ui.label(m);}
        let Some(r)=&self.report else{ui.weak("Сформируйте отчёт для просмотра текущего состояния.");return;};
        if stale{ui.colored_label(ui.visuals().warn_fg_color,"Параметры изменены — сформируйте новый отчёт перед экспортом.");}
        ui.separator();
        ui.horizontal_wrapped(|ui|{
            ui.strong(format!("Роботы: {} · версии: {} · группы совпадающих отпечатков: {}",r.robot_count,r.rows.len(),r.duplicate_groups));
        });
        ui.horizontal_wrapped(|ui|{
            for status in [Status::Match,Status::Changed,Status::Unrecorded,Status::Missing,Status::Unreadable,Status::Skipped]{
                let text=format!("{}: {}",status.label(),r.counts.get(&status).copied().unwrap_or(0));
                if status.needs_review(){ui.label(text);}else{ui.strong(text);}
            }
        });
        if r.legacy_provenance>0{ui.label(format!("Исторический источник не подтверждён: {} версий legacy-capture/relink",r.legacy_provenance));}
        if r.review_required{ui.colored_label(ui.visuals().warn_fg_color,"REVIEW REQUIRED · требуется проверка");}
        else{ui.label("Наблюдения в пределах проверок; не подтверждение корректности контроллера.");}
        ui.label(format!("Анализ: {}",r.analysis_status));
        for summary in &r.analysis_summary{ui.small(summary);}
        ui.horizontal_wrapped(|ui|{
            ui.checkbox(&mut self.review_only,"Только требующие проверки");
            ui.add(egui::TextEdit::singleline(&mut self.query).hint_text("Робот / версия / путь").desired_width(220.));
        });
        let q=self.query.trim().to_lowercase();
        let names:std::collections::BTreeMap<_,_>=file.project.robots.iter().map(|r|(r.id,r.name.as_str())).collect();
        let visible:Vec<_>=r.rows.iter().filter(|row|{
            (!self.review_only||row.status.needs_review()||row.origin.is_some_and(|o|o!=cioprg_ladder::project::FingerprintOrigin::Registered))&&format!("{} {} {}",names.get(&row.robot).copied().unwrap_or(""),row.label,row.path).to_lowercase().contains(&q)
        }).collect();
        ui.small("ID · робот · версия · результат проверки; подробности при наведении. Экспорт содержит все строки.");
        egui::ScrollArea::vertical().id_salt("project-report-rows").max_height(ui.available_height().max(40.))
            .show_rows(ui,ui.spacing().interact_size.y,visible.len(),|ui,range|{
                for i in range{
                    let row=visible[i];
                    let text=format!("#{} · {} · {} · {}",row.id,names.get(&row.robot).copied().unwrap_or("?"),row.label,format!("{}{}",row.status.label(),if row.origin.is_some_and(|o|o!=cioprg_ladder::project::FingerprintOrigin::Registered){" · legacy"}else{""}));
                    ui.add(egui::Label::new(text).truncate()).on_hover_text(format!("{}\n{}\n{}",row.path,row.observed.map_or("-".into(),|f|f.display()),row.detail));
                }
            });
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn wr_w01_selection_and_stale_export_guard(){
        let mut v=View::default();v.enter(true);assert!(v.selection(None,None).is_none());
        let s=v.selection(None,Some((2,3))).unwrap();
        v.generated=Some((s.clone(),v.limits));assert!(v.fresh(Some(&s)));
        v.signal="#10010".into();let changed=v.selection(None,Some((2,3))).unwrap();assert!(!v.fresh(Some(&changed)));
        v.leave();assert!(v.generated.is_none());assert!(!v.active);
    }
    #[test]
    fn wr_w03_headless_review_render(){
        let ctx=egui::Context::default();
        let path=std::env::temp_dir().join("wr-w03.cioworkspace");
        let f=File::new(&path,"Test".into()).unwrap();
        let mut v=View::default();v.enter(false);
        v.generated=Some((Selection::Overview,v.limits));
        v.report=Some(project_report::build(&f.project,f.path(),&Request::default()).unwrap());
        let input=egui::RawInput{screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,egui::vec2(980.,640.))),..Default::default()};
        let out=ctx.run_ui(input,|ui|{egui::CentralPanel::default().show(ui,|ui|v.show(ui,&f,None,None));});
        assert!(!out.shapes.is_empty());out.drop_without_applying_deltas();
    }
    #[test]
    fn wr_w02_stale_worker_result_discarded(){
        let mut v=View::default();v.enter(false);
        let (tx,rx)=mpsc::channel();v.job=Some(rx);v.generated=Some((Selection::Overview,v.limits));
        v.leave();v.enter(false);tx.send(Err("old report".into())).unwrap();
        v.poll(&egui::Context::default());assert!(v.message.is_none());assert!(v.job.is_none());
    }
}
