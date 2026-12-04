use cioprg_ladder::theme::Settings;
use eframe::egui::{self,Align2,FontId,Stroke,pos2,vec2};
pub fn sample(op:&str)->Option<String>{
    let s=match op{
        "STR"|"STR-NOT"=>format!("{op} #10010\nOUT #20010"),
        "AND"|"AND-NOT"|"OR"|"OR-NOT"=>format!("STR #10010\n{op} #10011\nOUT #20010"),
        "AND-STR"|"OR-STR"=>format!("STR #10010\nSTR #10011\n{op}\nOUT #20010"),
        "OUT"|"OUT-NOT"|"PLS"|"PLF"=>format!("STR #10010\n{op} #20010"),
        "TMR"=>"STR #10010\nTMR M021,20\nOUT #20010".into(),
        "CNT"=>"STR #10010\nSTR #10011\nCNT M021,3\nOUT #20010".into(),
        "GSTR"|"GOUT"|"GRP"=>"GSTR #20010\nGOUT #00010".into(),
        "ADD"|"SUB"|"MUL"|"DIV"|"MOD"|"WAND"|"WOR"|"WXOR"=>format!("STR #10010\n{op} M001,M002,M010"),
        "BIN"|"BCD"|"MOV"|"WNOT"=>format!("STR #10010\n{op} M001,M010"),
        "SHL"|"SHR"|"ROL"|"ROR"|"BMOV"=>format!("STR #10010\n{op} M001,2,M010"),
        "CMP"=>"STR #10010\nCMP M001,M002".into(),
        "PART"|"END"=>return None,
        _=>return None,
    };Some(s)
}
pub fn program(s:&str)->cioprg_ladder::Program{cioprg_ladder::parser::parse(&format!("/CIOPRG YAS\n//NAME HELP\nPART 1\n{s}\nEND\n"))}
pub fn show(ui:&mut egui::Ui,s:&str,settings:Settings,en:bool){
    ui.horizontal(|ui|{ui.strong(if en{"Illustrative example"}else{"Учебный пример"});if ui.small_button(if en{"Copy"}else{"Копировать"}).clicked(){ui.ctx().copy_text(s.to_owned());}});
    ui.monospace(s);
    let p=program(s);
    if p.warnings.is_empty(){
        for r in p.rungs(){crate::ladder::help_example(ui,r,settings);}
    }else{ui.weak(if en{"Example renderer reported diagnostics; source only."}else{"Рендер примера выдал диагностику; показан только исходник."});}
    ui.small(if en{"Illustrative source, not a controller-ready program."}else{"Учебный фрагмент, не готовая программа контроллера."});
}
pub fn eval(op:usize,a:bool,b:bool)->bool{match op{0=>a&&b,1=>a||b,_=>a&&!b}}
pub fn interactive(ui:&mut egui::Ui,op:&mut usize,a:&mut bool,b:&mut bool,settings:Settings,en:bool){
    ui.horizontal_wrapped(|ui|{for (i,s) in ["AND","OR","AND-NOT"].iter().enumerate(){ui.selectable_value(op,i,*s);}ui.checkbox(a,"A");ui.checkbox(b,"B");});
    let s=format!("STR #10010\n{} #10011\nOUT #20010",["AND","OR","AND-NOT"][(*op).min(2)]);
    let result=eval(*op,*a,*b);
    ui.strong(format!("A={} B={} → Q={}",u8::from(*a),u8::from(*b),u8::from(result)));
    show(ui,&s,settings,en);
    ui.small(if en{"Boolean teaching example only; no live I/O."}else{"Только учебная булева модель; не онлайн-сигналы."});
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
    ui.small(if en{"Relative time; no scan or physical timing guarantee. CNT reset has priority according to the current catalog."}else{"Относительное время; не модель скана и не гарантия времени контроллера. Сброс CNT показан отдельно."});
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn boolean_truth_table(){for a in [false,true]{for b in [false,true]{assert_eq!(eval(0,a,b),a&&b);assert_eq!(eval(1,a,b),a||b);assert_eq!(eval(2,a,b),a&&!b);}}}
    #[test]fn samples_cover_catalog(){for i in cioprg_ladder::instr::all(){if matches!(i.op,"PART"|"END"){continue;}let s=sample(i.op).unwrap();let p=program(&s);assert!(p.rung_count()>0,"{}",i.op);}}
}
