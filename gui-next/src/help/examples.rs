use cioprg_ladder::theme::Settings;
use eframe::egui::{self,Align2,FontId,Stroke,pos2,vec2};
pub fn sample(op:&str)->Option<String>{
    let s=match op{
        "STR"|"STR-NOT"=>format!("{op} #70020\nOUT #70200"),
        "AND"|"AND-NOT"|"OR"|"OR-NOT"=>format!("STR #70020\n{op} #70021\nOUT #70200"),
        "AND-STR"=> "STR #70020\nOR #70021\nSTR #70022\nOR #70023\nAND-STR\nOUT #70200".into(),
        "OR-STR"=> "STR #70020\nAND #70021\nSTR #70022\nAND #70023\nOR-STR\nOUT #70200".into(),
        "OUT"|"OUT-NOT"|"PLS"|"PLF"=>format!("STR #70020\n{op} #70200"),
        "TMR"=>"STR #70020\nTMR M021,20\nOUT #70200".into(),
        "CNT"=>"STR #70020\nSTR #70021\nCNT M021,3\nOUT #70200".into(),
        "GSTR"|"GOUT"|"GRP"=>"GSTR #70020\nGOUT #70200".into(),
        "ADD"|"SUB"|"MUL"|"DIV"|"MOD"|"WAND"|"WOR"|"WXOR"=>format!("STR #70020\n{op} M001,M002,M010"),
        "BIN"|"BCD"|"MOV"|"WNOT"=>format!("STR #70020\n{op} M001,M010"),
        "SHL"|"SHR"|"ROL"|"ROR"|"BMOV"=>format!("STR #70020\n{op} M001,2,M010"),
        "CMP"=>"STR #70020\nCMP M001,M002".into(),
        "PART"|"END"=>return None,
        _=>return None,
    };Some(s)
}
pub fn program(s:&str)->cioprg_ladder::Program{cioprg_ladder::parser::parse(&format!("/CIOPRG YAS\n//NAME HELP\nPART 1\n{s}\nEND\n"))}
pub fn show(ui:&mut egui::Ui,s:&str,settings:Settings,en:bool){
    ui.horizontal(|ui|{ui.strong(if en{"Illustrative example"}else{"Учебный пример"});if ui.small_button(if en{"Copy"}else{"Копировать"}).clicked(){ui.ctx().copy_text(s.to_owned());}});
    super::code_block(ui,s);
    let p=program(s);
    if s.lines().any(|line|line.starts_with("CNT ")){
        // CNT has distinct count/reset inputs. Do not present the generic
        // renderer as a faithful two-input controller model.
        counter_symbol(ui,settings,en);
    }else if p.warnings.is_empty(){
        for r in p.rungs(){crate::ladder::help_example(ui,r,settings);}
    }else{ui.weak(if en{"Example renderer reported diagnostics; source only."}else{"Рендер примера выдал диагностику; показан только исходник."});}
    ui.small(if en{"Illustrative source, not a controller-ready program."}else{"Учебный фрагмент, не готовая программа контроллера."});
}
fn counter_symbol(ui:&mut egui::Ui,s:Settings,en:bool){
    ui.small(if en{"Functional sketch, not a reproduced pendant symbol."}else{"Функциональная схема, не копия символа пульта."});
    let c=crate::theme::colors(s);let fg=crate::theme::color(c.text);let accent=crate::theme::color(c.accent);
    let (r,_)=ui.allocate_exact_size(vec2(ui.available_width().clamp(1.0,470.0),112.0),egui::Sense::hover());
    let p=ui.painter_at(r);let x=r.left();let y=r.top();
    let block=egui::Rect::from_min_max(pos2(x+r.width()*0.38,y+10.0),pos2(x+r.width()*0.76,y+102.0));
    let st=Stroke::new(1.4,fg);let font=FontId::monospace(11.0);
    p.rect_stroke(block,3.0,Stroke::new(1.4,accent),egui::StrokeKind::Inside);
    p.text(block.center_top()+vec2(0.0,5.0),Align2::CENTER_TOP,"CNT",FontId::proportional(14.0),accent);
    p.text(block.center()+vec2(8.0,0.0),Align2::CENTER_CENTER,"S=3",font.clone(),fg);
    p.text(block.center_bottom()-vec2(0.0,7.0),Align2::CENTER_BOTTOM,"D=M021",font.clone(),fg);
    for (yy,label,port) in [(y+41.0,"#70020","C"),(y+76.0,"#70021","R")]{
        let a=x+12.0;let b=x+24.0;
        p.line_segment([pos2(x,yy),pos2(a,yy)],st);
        p.line_segment([pos2(a,yy-8.0),pos2(a,yy+8.0)],st);
        p.line_segment([pos2(b,yy-8.0),pos2(b,yy+8.0)],st);
        p.line_segment([pos2(b,yy),pos2(block.left(),yy)],st);
        p.text(pos2(x+3.0,yy-12.0),Align2::LEFT_BOTTOM,label,font.clone(),fg);
        p.text(pos2(block.left()+4.0,yy),Align2::LEFT_CENTER,port,font.clone(),fg);
    }
    let yy=block.center().y;
    p.line_segment([pos2(block.right(),yy),pos2(r.right()-8.0,yy)],st);
    p.text(pos2(r.right()-3.0,yy-9.0),Align2::RIGHT_BOTTOM,"Q",font,fg);
    ui.small(if en{"C = count; R = reset (priority); Q = counter contact. Source example uses two STR instructions."}else{"C — счёт; R — сброс с приоритетом; Q — контакт счётчика. В исходнике два STR."});
}
pub fn eval(op:usize,a:bool,b:bool)->bool{match op{0=>a&&b,1=>a||b,_=>a&&!b}}
pub fn interactive(ui:&mut egui::Ui,op:&mut usize,a:&mut bool,b:&mut bool,settings:Settings,en:bool){
    ui.horizontal_wrapped(|ui|{for (i,s) in ["AND","OR","AND-NOT"].iter().enumerate(){ui.selectable_value(op,i,*s);}ui.checkbox(a,"A");ui.checkbox(b,"B");});
    let s=format!("STR #70020\n{} #70021\nOUT #70200",["AND","OR","AND-NOT"][(*op).min(2)]);
    let result=eval(*op,*a,*b);
    ui.strong(format!("A={} B={} → Q={}",u8::from(*a),u8::from(*b),u8::from(result)));
    ui.add(egui::ProgressBar::new(if result{1.0}else{0.0}).text(if result{"Q = 1 · ON"}else{"Q = 0 · OFF"}));
    show(ui,&s,settings,en);
    ui.small(if en{"Boolean teaching example only; no live I/O."}else{"Только учебная булева модель; не онлайн-сигналы."});
}
/// Independent, deterministic teaching model; no controller I/O or scan clock.
#[derive(Default)]
pub struct Steps{value:u8,previous:bool}
impl Steps{
    fn tick(&mut self,op:&str,input:bool,reset:bool)->bool{
        let edge=input&&!self.previous;
        let falling=!input&&self.previous;
        self.previous=input;
        match op{
            "TMR"=>{self.value=if input{self.value.saturating_add(1).min(3)}else{0};self.value==3},
            "CNT"=>{if reset{self.value=0;}else if edge{self.value=self.value.saturating_add(1).min(3);}self.value==3},
            "PLS"=>edge,
            "PLF"=>falling,
            _=>false,
        }
    }
}
pub fn step_demo(ui:&mut egui::Ui,op:&str,model:&mut Steps,input:&mut bool,reset:&mut bool,out:&mut bool,en:bool){
    if !matches!(op,"TMR"|"CNT"|"PLS"|"PLF"){return;}
    ui.strong(if en{"Interactive discrete teaching model"}else{"Интерактивная пошаговая модель"});
    ui.label(if en{"Set the virtual input, then advance one step. Three steps/edges reach the illustrative preset. This is not controller scan simulation."}else{"Задайте виртуальный вход, затем выполните один шаг. Три шага/фронта достигают условной уставки. Это не симуляция скана контроллера."});
    ui.horizontal_wrapped(|ui|{
        ui.checkbox(input,if op=="CNT"{"Count"}else{"Input"});
        if op=="CNT"{ui.checkbox(reset,"Reset");}
        if ui.button(if en{"Step"}else{"Шаг"}).clicked(){*out=model.tick(op,*input,*reset);}
        if ui.button(if en{"Clear demo"}else{"Сброс примера"}).clicked(){*model=Steps::default();*input=false;*reset=false;*out=false;}
    });
    if matches!(op,"TMR"|"CNT"){
        ui.add(egui::ProgressBar::new(model.value as f32/3.0).text(format!("{} / 3",3-model.value)));
    }
    ui.strong(if *out{"Q = 1 · ON"}else{"Q = 0 · OFF"});
}
pub fn timing(ui:&mut egui::Ui,op:&str,s:Settings,en:bool){
    // Discrete conceptual timing, not scan simulation. Explicit pulse width = one sample.
    let (labels,series): (Vec<&str>,Vec<Vec<f32>>)=match op{
        "TMR"=>(vec!["Start","Curr Value","TMR"],vec![vec![0.,1.,1.,1.,1.,1.,0.,0.],vec![1.,1.,0.67,0.33,0.,0.,1.,1.],vec![0.,0.,0.,0.,1.,1.,0.,0.]]),
        "CNT"=>(vec!["Reset","Count","Curr Value","CNT"],vec![vec![1.,0.,0.,0.,0.,0.,0.,0.,1.,0.],vec![0.,0.,1.,0.,1.,0.,1.,0.,0.,0.],vec![1.,1.,0.67,0.67,0.33,0.33,0.,0.,1.,1.],vec![0.,0.,0.,0.,0.,0.,1.,1.,0.,0.]]),
        "PLS"=>(vec!["Condition","PLS"],vec![vec![0.,1.,1.,0.,0.,1.,1.,0.],vec![0.,1.,0.,0.,0.,1.,0.,0.]]),
        "PLF"=>(vec!["Condition","PLF"],vec![vec![0.,1.,1.,0.,0.,1.,1.,0.],vec![0.,0.,0.,1.,0.,0.,0.,1.]]),
        _=>return,
    };
    let c=crate::theme::colors(s);let fg=crate::theme::color(c.text);let grid=crate::theme::color(c.line);
    ui.strong(if en{"Timing diagram (conceptual)"}else{"Временная диаграмма (условная)"});
    let (r,_)=ui.allocate_exact_size(vec2(ui.available_width().max(1.0),labels.len() as f32*42.0+22.0),egui::Sense::hover());
    let p=ui.painter_at(r);let x=r.left()+78.0;let dx=((r.right()-x-8.0)/series[0].len() as f32).max(1.0);
    for (n,(label,values)) in labels.iter().zip(&series).enumerate(){
        let y=r.top()+n as f32*42.0+32.0;
        p.text(pos2(r.left()+3.0,y-12.0),Align2::LEFT_CENTER,*label,FontId::proportional(11.0),fg);
        for j in 0..=values.len(){let xx=x+j as f32*dx;p.line_segment([pos2(xx,y-24.0),pos2(xx,y+3.0)],Stroke::new(0.5,grid));}
        let color=if *label=="Curr Value"{crate::theme::color(c.text)}else{crate::theme::color(c.accent)};
        let mut points=Vec::new();
        for(j,v)in values.iter().enumerate(){let xx=x+j as f32*dx;let yy=y-*v*24.0;points.push(pos2(xx,yy));points.push(pos2(xx+dx,yy));}
        p.add(egui::Shape::line(points,Stroke::new(1.7,color)));
    }
    ui.small(match (op,en){
        ("TMR",true)=>"Illustrative 3-tick countdown; tick 0.1 s. Source example S=20 sets 2 s. Not scan-accurate.",
        ("TMR",false)=>"Условный отсчёт трёх тактов по 0,1 с; в исходном примере S=20 задаёт 2 с. Не модель скана.",
        ("CNT",true)=>"Three count edges, then reset; reset has priority.",
        ("CNT",false)=>"Три фронта счёта, затем сброс; сброс имеет приоритет.",
        (_,true)=>"Each step illustrates one scan; output pulse lasts one scan.",
        (_,false)=>"Один шаг условно соответствует скану; импульс длится один скан.",
    });
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn discrete_models_reset_and_edges(){
        let mut t=Steps::default();
        assert!(!t.tick("TMR",true,false));assert!(!t.tick("TMR",true,false));assert!(t.tick("TMR",true,false));assert!(!t.tick("TMR",false,false));
        let mut c=Steps::default();
        for n in 0..3{assert_eq!(c.tick("CNT",true,false),n==2);assert_eq!(c.tick("CNT",true,false),n==2);c.tick("CNT",false,false);}
        assert!(!c.tick("CNT",true,true));
        let mut p=Steps::default();assert!(p.tick("PLS",true,false));assert!(!p.tick("PLS",true,false));
        let mut f=Steps::default();assert!(!f.tick("PLF",true,false));assert!(f.tick("PLF",false,false));assert!(!f.tick("PLF",false,false));
    }
    #[test]fn boolean_truth_table(){for a in [false,true]{for b in [false,true]{assert_eq!(eval(0,a,b),a&&b);assert_eq!(eval(1,a,b),a||b);assert_eq!(eval(2,a,b),a&&!b);}}}
    #[test]fn samples_cover_catalog(){for i in cioprg_ladder::instr::all(){if matches!(i.op,"PART"|"END"){continue;}let s=sample(i.op).unwrap();let p=program(&s);assert!(p.rung_count()>0,"{}",i.op);}}
}
