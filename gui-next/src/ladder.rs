//! Geometry adapter for the NEXT viewer. Core topology stays unchanged.
use crate::{document::{Document, Network}, engineering::{self,Action,Target}, theme};
use cioprg_ladder::{instr::{self, Category}, layout::{self, Prim, RungLayout}, model::Program, signals::{self, Kind}, theme::Settings};
use eframe::egui::{self, Align2, Color32, FontId, Painter, Pos2, Rect, Sense, Stroke, StrokeKind, pos2, vec2};

const HEADER: f32 = 25.0;
const PAD: f32 = 12.0;
const GAP: f32 = 4.0;
const CONTACT: f32 = layout::CONTACT_W as f32;
const COIL: f32 = layout::COIL_W as f32;

#[derive(Clone, Debug)]
struct Expansion { end: f64, extra: f64 }
#[derive(Debug)]
struct Geometry {
    raw: RungLayout,
    expansions: Vec<Expansion>,
    row_height: f32,
    width: f32,
    height: f32,
}
fn parameter_name(op: &str, i: usize) -> String {
    instr::info(op).and_then(|info|info.params.get(i)).map(|p|p.name.to_owned())
        .unwrap_or_else(||format!("P{}",i+1))
}
fn block_width(op: &str, args: &[String], original: f64) -> f64 {
    let mut width = (op.chars().count() as f64 * 8.0 + 24.0).max(132.0);
    for (i, arg) in args.iter().enumerate() {
        width = width.max((parameter_name(op,i).chars().count()+arg.chars().count()) as f64*8.0+30.0);
    }
    width.max(original)
}
fn block_height(n: usize) -> f32 { 26.0 + 20.0 * n.max(1) as f32 + 8.0 }
impl Geometry {
    fn new(raw:RungLayout)->Self {
        let mut expansions=Vec::new();
        let mut row_height=66.0_f32;
        for prim in &raw.prims {
            if let Prim::Box{x,w,op,args,..}=prim {
                expansions.push(Expansion{end:x+w,extra:block_width(op,args,*w)-w});
                row_height=row_height.max(block_height(args.len())+16.0);
            }
        }
        expansions.sort_by(|a,b|a.end.total_cmp(&b.end));
        let width=(raw.width+expansions.iter().map(|e|e.extra).sum::<f64>()) as f32+2.0*PAD;
        let height=HEADER+2.0*PAD+row_height*raw.rows as f32;
        Self{raw,expansions,row_height,width,height}
    }
    fn x(&self,x:f64)->f32 {
        (x+self.expansions.iter().filter(|e|e.end<=x+1e-7).map(|e|e.extra).sum::<f64>()) as f32
    }
}
struct Entry {key:Network, geometry:Geometry}
pub struct Cache {
    entries: Vec<Entry>,
    starts: Vec<f32>, // unscaled cumulative heights, final entry = total
    width:f32,
}
impl Cache {
    pub fn new(program:&Program)->Self {
        let mut entries=Vec::new();
        let mut starts=vec![0.0];
        let mut width=0.0_f32;
        for (section,s) in program.sections.iter().enumerate(){
            for (offset,rung) in s.rungs.iter().enumerate(){
                let geometry=Geometry::new(layout::layout_rung(rung));
                width=width.max(geometry.width);
                starts.push(starts.last().copied().unwrap_or(0.0)+geometry.height+GAP);
                entries.push(Entry{key:Network{section,offset},geometry});
            }
        }
        Self{entries,starts,width}
    }
    fn position(&self,key:Network)->Option<usize>{
        self.entries.binary_search_by_key(&(key.section,key.offset),|e|(e.key.section,e.key.offset)).ok()
    }
    fn visible(&self, top:f32,bottom:f32)->std::ops::Range<usize>{
        let n=self.entries.len();
        if top>=bottom||n==0{return 0..0;}
        let first=self.starts.partition_point(|v|*v<=top).saturating_sub(1).min(n);
        let last=self.starts.partition_point(|v|*v<bottom).min(n);
        first.min(last)..last
    }
    fn total(&self)->f32{self.starts.last().copied().unwrap_or(0.0)}
    pub fn audit(&self,p:&Program)->GeometryAudit{
        let mut a=GeometryAudit{networks:self.entries.len(),..Default::default()};
        if self.starts.len()!=self.entries.len()+1||self.starts.windows(2).any(|v|!v[0].is_finite()||!v[1].is_finite()||v[1]<=v[0]){a.invalid+=1;}
        for (n,entry) in self.entries.iter().enumerate(){
            let g=&entry.geometry;
            let Some(r)=p.sections.get(entry.key.section).and_then(|s|s.rungs.get(entry.key.offset))else{a.invalid+=1;continue};
            if !g.width.is_finite()||!g.height.is_finite()||g.width<=0.0||g.height<=0.0{a.invalid+=1;}
            let mut expected_contacts=Vec::new();
            if let Some(c)=&r.cond{c.contacts(&mut expected_contacts);}
            let contacts=g.raw.prims.iter().filter(|v|matches!(v,Prim::Contact{..})).count();
            let outputs=g.raw.prims.iter().filter(|v|matches!(v,Prim::Coil{..}|Prim::Box{..})).count();
            if contacts!=expected_contacts.len()||outputs!=r.outputs().count(){a.invalid+=1;}
            a.primitives+=g.raw.prims.len();
            for (i,prim) in g.raw.prims.iter().enumerate(){
                let points=match prim{
                    Prim::Wire{x1,y1,x2,y2}=>[(*x1,*y1),(*x2,*y2)],
                    Prim::Rail{x,y1,y2}=>[(*x,*y1),(*x,*y2)],
                    Prim::Contact{x,y,..}=>[(*x,*y),(*x+CONTACT as f64,*y)],
                    Prim::Coil{x,y,..}=>[(*x,*y),(*x+COIL as f64,*y)],
                    Prim::Box{x,y,w,..}=>[(*x,*y),(*x+*w,*y)],
                };
                if points.iter().any(|(x,y)|!x.is_finite()||!y.is_finite()||g.x(*x) < -0.01||g.x(*x)>g.width+0.01||*y< -0.51||*y>g.raw.rows-0.49){a.invalid+=1;}
                if matches!(prim,Prim::Contact{..}|Prim::Coil{..}|Prim::Box{..})&&primitive_line(r,&g.raw.prims,i,None).is_none(){a.ambiguous+=1;}
            }
            if let Some(&start)=self.starts.get(n){a.max_visible=a.max_visible.max(self.visible(start,start+600.0).len());}
        }
        a
    }

}
#[derive(Default)]
pub struct GeometryAudit{pub networks:usize,pub primitives:usize,pub invalid:usize,pub ambiguous:usize,pub max_visible:usize}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selection {
    pub network: Network,
    pub primitive: usize,
    pub parameter: Option<usize>,
    pub address: Option<String>,
    pub op: Option<String>,
    pub line: Option<usize>,
}
struct Hit {rect:Rect, selection:Selection}
pub struct View {
    pub feed:bool,
    zoom:f32,
    jump:bool,
    pub picked:Option<Selection>,
    context:Option<Target>,
}
impl Default for View {
    fn default()->Self{Self{feed:true,zoom:1.0,jump:true,picked:None,context:None}}
}
impl View {
    pub fn navigate(&mut self){self.jump=true;self.picked=None;self.context=None;}
    pub fn reset_document(&mut self){self.navigate();}
    pub fn select_line(&mut self,doc:&Document,key:Network,line:usize){
        self.navigate();
        if let Some((rung,entry))=doc.rung(key).zip(doc.geometry.position(key).map(|i|&doc.geometry.entries[i])){
            let mut matches=Vec::new();
            for (i,prim) in entry.geometry.raw.prims.iter().enumerate(){
                if primitive_line(rung,&entry.geometry.raw.prims,i,None)==Some(line){
                    let (addr,op)=match prim{
                        Prim::Contact{label,..}|Prim::Coil{label,..}=>(signal_address(label),None),
                        Prim::Box{op,..}=>(None,Some(op.clone())),_=>continue,
                    };
                    matches.push(Selection{network:key,primitive:i,parameter:None,address:addr,op,line:Some(line)});
                }else if let Prim::Box{args,op,..}=prim{
                    for (n,arg) in args.iter().enumerate(){
                        if primitive_line(rung,&entry.geometry.raw.prims,i,Some(n))==Some(line){
                            matches.push(Selection{network:key,primitive:i,parameter:Some(n),address:signal_address(arg),op:Some(op.clone()),line:Some(line)});
                        }
                    }
                }
            }
            if matches.len()==1{self.picked=matches.pop();}
        }
    }
    fn change_zoom(&mut self,v:f32){self.zoom=v.clamp(0.4,2.5);self.jump=true;}
    pub fn zoom_by(&mut self,delta:f32){self.change_zoom(self.zoom+delta);}
    pub fn zoom_reset(&mut self){self.change_zoom(1.0);}
    pub fn show(&mut self,ui:&mut egui::Ui,doc:&Document,selected:&mut Option<Network>,settings:Settings,action:&mut Option<Action>)->bool{
        let previous=*selected;
        ui.horizontal(|ui|{
            if ui.add_enabled(selected.is_some(),egui::Button::new("⊞")).on_hover_text("Комментарий к сети").clicked(){if let Some(k)=*selected{*action=Some(Action::Edit(Target::Network(k)));}}
            if ui.selectable_label(self.feed,"Лента").clicked()&&!self.feed{self.feed=true;self.jump=true;}
            if ui.selectable_label(!self.feed,"Фокус").clicked()&&self.feed{self.feed=false;self.jump=true;}
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                if ui.small_button("+").on_hover_text("Увеличить").clicked(){self.change_zoom(self.zoom+0.15);}
                if ui.small_button(format!("{}%",(self.zoom*100.0).round() as i32)).on_hover_text("Масштаб 100%").clicked(){self.change_zoom(1.0);}
                if ui.small_button("−").on_hover_text("Уменьшить").clicked(){self.change_zoom(self.zoom-0.15);}
            });
        });
        ui.separator();
        if ui.rect_contains_pointer(ui.available_rect_before_wrap()){
            // egui 0.38 supplies a zoom factor for Ctrl+wheel, not raw_scroll_delta.
            let factor=ui.ctx().input(|i|if i.modifiers.ctrl{i.zoom_delta()}else{1.0});
            if factor.is_finite() && factor > 0.0 && factor != 1.0 {
                self.change_zoom(self.zoom * factor);
            }
        }
        let cache=&doc.geometry;
        if cache.entries.is_empty(){ui.weak("Нет сетей Ladder");return false;}
        let chosen=(*selected).and_then(|k|cache.position(k)).unwrap_or(0);
        let z=self.zoom;
        let available=ui.available_size();
        let mut scroll=egui::ScrollArea::both().id_salt(if self.feed{"ladder-feed"}else{"ladder-focus"})
            .auto_shrink([false,false]).on_drag_cursor(egui::CursorIcon::Grabbing);
        if self.jump{
            if self.feed{scroll=scroll.vertical_scroll_offset(cache.starts[chosen]*z);}
            else{scroll=scroll.vertical_scroll_offset(0.0).horizontal_scroll_offset(0.0);}
            self.jump=false;
        }
        let feed=self.feed;
        let total=if feed{cache.total()*z}else{cache.entries[chosen].geometry.height*z};
        let width=(if feed{cache.width}else{cache.entries[chosen].geometry.width}*z).max(available.x);
        // Reserve the entire extent; only the visible variable-height networks are painted.
        scroll.show_viewport(ui,|ui,viewport|{
            let (canvas,response)=ui.allocate_exact_size(vec2(width,total.max(available.y)),Sense::click());
            let painter=ui.painter_at(canvas);
            let c=theme::colors(settings);
            painter.rect_filled(canvas,0.0,theme::color(c.canvas));
            let range=if feed{cache.visible(viewport.min.y/z,viewport.max.y/z)}else{chosen..chosen+1};
            let right=response.secondary_clicked();
            if right{self.context=None;}
            let click=(response.clicked()||right).then(||response.interact_pointer_pos()).flatten();
            for i in range{
                let entry=&cache.entries[i];
                let g=&entry.geometry;
                let y=if feed{cache.starts[i]*z}else{((available.y-g.height*z)*0.5).max(0.0)};
                let rect=Rect::from_min_size(canvas.min+vec2(0.0,y),vec2(width,g.height*z));
                if !painter.clip_rect().intersects(rect){continue;}
                let rung=doc.rung(entry.key).expect("cache belongs to document");
                let is_selected=*selected==Some(entry.key);
                let note=doc.bound_note(entry.key).map(|s|format!(" · {}",s.lines().next().unwrap_or(""))).unwrap_or_else(||if doc.stored_note(&Target::Network(entry.key)).is_some(){" · [?]".into()}else{String::new()});
                let hits=paint_network(&painter,rect,g,z,settings,entry.key,
                    &format!("{} · сеть {}    LST {}{}",doc.program.sections[entry.key.section].title,rung.index,rung.line,note),
                    is_selected,self.picked.as_ref());
                if let Some(pos)=click.filter(|p|rect.contains(*p)&&painter.clip_rect().contains(*p)){
                    *selected=Some(entry.key);
                    self.picked=hits.into_iter().rev().find(|h|h.rect.contains(pos)).map(|h|h.selection);
                    if let Some(p)=self.picked.as_mut(){p.line=primitive_line(rung,&g.raw.prims,p.primitive,p.parameter);}
                    if right{self.context=Some(self.picked.as_ref().and_then(|p|p.address.clone()).map(Target::Signal).unwrap_or(Target::Network(entry.key)));}
                }
            }
            response.context_menu(|ui|{if let Some(target)=self.context.clone(){engineering::menu(ui,target,action);}else{ui.close();}});
        });
        *selected!=previous
    }
}
// Map geometry to provenance only when the source sequence agrees with the renderer.
fn primitive_line(rung:&cioprg_ladder::Rung,prims:&[Prim],i:usize,param:Option<usize>)->Option<usize>{
    let p=prims.get(i)?;
    match p{
        Prim::Contact{..}=>{
            let drawn:Vec<_>=prims.iter().filter_map(|p|if let Prim::Contact{label,negated,..}=p{Some((label,*negated))}else{None}).collect();
            let source:Vec<_>=rung.condition_instrs.iter().filter(|s|matches!(s.op.as_str(),"STR"|"STR-NOT"|"AND"|"AND-NOT"|"OR"|"OR-NOT")).collect();
            if drawn.len()!=source.len()||!drawn.iter().zip(&source).all(|((a,n),s)|s.args.first()==Some(*a)&&s.op.ends_with("-NOT")==*n){return None;}
            let ordinal=prims[..i].iter().filter(|p|matches!(p,Prim::Contact{..})).count();
            source.get(ordinal).map(|s|s.line)
        }
        Prim::Box{op,..}=>{
            let ordinal=prims[..i].iter().filter(|p|matches!(p,Prim::Box{..}|Prim::Coil{..})).count();
            let cioprg_ladder::Out::Func{op:actual,line,..}=rung.outputs().nth(ordinal)? else{return None;};
            if op!=actual{return None;}
            if op=="GRP"&&param==Some(1){
                if let Some(pair)=rung.instrs.windows(2).find(|p|p[0].line==*line&&p[0].op=="GSTR"&&p[1].op=="GOUT"){return Some(pair[1].line);}
            }
            Some(*line)
        }
        Prim::Coil{label,..}=>{
            let ordinal=prims[..i].iter().filter(|p|matches!(p,Prim::Coil{..})).count();
            let source=rung.instrs.iter().filter(|s|matches!(s.op.as_str(),"OUT"|"OUT-NOT"|"SET"|"RST")).nth(ordinal)?;
            (source.args.first()==Some(label)).then_some(source.line)
        }
        _=>None,
    }
}
fn category_color(op:&str,dark:bool)->Color32{
    let category=instr::info(op).map(|i|i.category);
    let pair=match category{
        Some(Category::Timer|Category::Counter)=>(0x8c550f,0xedb85a),
        Some(Category::Transfer)=>(0x08776e,0x44c5ba),
        Some(Category::Arithmetic|Category::Logic|Category::Shift|Category::Compare)=>(0x7440bc,0xbba0fa),
        _=>(0x2463c7,0x66aaff),
    };
    theme::color(cioprg_ladder::theme::rgb(if dark{pair.1}else{pair.0}))
}
fn signal_address(s:&str)->Option<String>{
    (signals::classify(s)!=Kind::Constant).then(||s.to_owned())
}
fn paint_network(p:&Painter,rect:Rect,g:&Geometry,z:f32,settings:Settings,key:Network,title:&str,selected:bool,picked:Option<&Selection>)->Vec<Hit>{
    let c=theme::colors(settings);
    let wire=theme::color(c.wire);
    let accent=theme::color(c.accent);
    let text=theme::color(c.text);
    let dim=theme::color(c.dim);
    let bg=theme::color(c.canvas);
    let border=theme::color(c.line);
    let panel=theme::color(c.panel);
    let stroke=Stroke::new((1.35*z).max(0.8),wire);
    p.rect_filled(rect,0.0,bg);
    let header=Rect::from_min_size(rect.min,vec2(rect.width(),HEADER*z));
    p.rect_filled(header,0.0,theme::color(if selected{c.selection}else{c.header}));
    if selected{p.rect_filled(Rect::from_min_size(rect.min,vec2(3.0,HEADER*z)),0.0,accent);}
    p.text(header.min+vec2(8.0,HEADER*z/2.0),Align2::LEFT_CENTER,title,FontId::proportional((12.0*z).max(9.0)),if selected{accent}else{dim});
    p.line_segment([rect.left_bottom(),rect.right_bottom()],Stroke::new(1.0,border));
    let ox=rect.left()+((rect.width()-g.width*z)*0.5).max(0.0)+PAD*z;
    let oy=rect.top()+(HEADER+PAD+g.row_height/2.0)*z;
    let at=|x:f64,y:f64|pos2(ox+g.x(x)*z,oy+y as f32*g.row_height*z);
    let font=FontId::monospace((12.0*z).max(4.0));
    let mut hits=Vec::new();
    let line=|a:Pos2,b:Pos2|{p.line_segment([a,b],stroke);};
    let is_picked=|i:usize|picked.is_some_and(|s|s.network==key&&s.primitive==i);
    for (i,prim) in g.raw.prims.iter().enumerate(){
        match prim{
            Prim::Wire{x1,y1,x2,y2}=>line(at(*x1,*y1),at(*x2,*y2)),
            Prim::Rail{x,y1,y2}=>{p.line_segment([at(*x,*y1),at(*x,*y2)],Stroke::new((1.7*z).max(1.0),wire));}
            Prim::Contact{x,y,negated,label,..}=>{
                let a=at(*x,*y);let b=at(*x+CONTACT as f64,*y);let mid=a.x+(b.x-a.x)/2.0;
                let r=Rect::from_min_max(pos2(a.x+2.0*z,a.y-28.0*z),pos2(b.x-2.0*z,a.y+16.0*z));
                if is_picked(i){p.rect_filled(r,3.0,theme::color(c.selection));}
                let l=mid-10.0*z;let rr=mid+10.0*z;let h=11.0*z;
                line(a,pos2(l,a.y));line(pos2(rr,a.y),b);
                line(pos2(l,a.y-h),pos2(l,a.y+h));line(pos2(rr,a.y-h),pos2(rr,a.y+h));
                if *negated{line(pos2(l-4.0*z,a.y+h+2.0*z),pos2(rr+4.0*z,a.y-h-2.0*z));}
                p.text(pos2(mid,a.y-17.0*z),Align2::CENTER_BOTTOM,label,font.clone(),if is_picked(i){accent}else{text});
                hits.push(Hit{rect:r,selection:Selection{network:key,primitive:i,parameter:None,address:signal_address(label),op:None,line:None}});
            }
            Prim::Coil{x,y,negated,label,marker,..}=>{
                let a=at(*x,*y);let b=at(*x+COIL as f64,*y);let mid=(a.x+b.x)/2.0;
                let r=Rect::from_min_max(pos2(a.x+2.0*z,a.y-28.0*z),pos2(b.x-2.0*z,a.y+17.0*z));
                if is_picked(i){p.rect_filled(r,3.0,theme::color(c.selection));}
                line(a,pos2(mid-14.0*z,a.y));line(pos2(mid+14.0*z,a.y),b);
                // Smooth quadratic arcs sampled into a polyline, independent of scale.
                for sign in [-1.0_f32,1.0]{
                    let points=(0..=16).map(|n|{let t=n as f32/16.0;let dx=(8.0+24.0*t*(1.0-t))*sign*z;
                        pos2(mid+dx,a.y+(2.0*t-1.0)*12.0*z)}).collect();
                    p.add(egui::Shape::line(points,stroke));
                }
                if *negated{line(pos2(mid-9.0*z,a.y+12.0*z),pos2(mid+9.0*z,a.y-12.0*z));}
                if let Some(m)=marker{p.text(pos2(mid,a.y),Align2::CENTER_CENTER,m,font.clone(),text);}
                p.text(pos2(mid,a.y-18.0*z),Align2::CENTER_BOTTOM,label,font.clone(),if is_picked(i){accent}else{text});
                hits.push(Hit{rect:r,selection:Selection{network:key,primitive:i,parameter:None,address:signal_address(label),op:None,line:None}});
            }
            Prim::Box{x,y,w,op,args,tip,..}=>{
                let a=at(*x,*y);let b=at(*x+*w,*y);let h=block_height(args.len())*z;
                let r=Rect::from_min_max(pos2(a.x,a.y-h/2.0),pos2(b.x,a.y+h/2.0));
                let cat=category_color(op,c.dark);
                p.rect_filled(r,4.0,panel);
                p.rect_stroke(r,4.0,Stroke::new(if is_picked(i){2.0}else{1.0},if is_picked(i){accent}else{cat}),StrokeKind::Inside);
                let title=Rect::from_min_size(r.min+vec2(z,z),vec2((r.width()-2.0*z).max(0.0),24.0*z));
                p.rect_filled(title,2.0,theme::color(c.header));
                p.text(title.center(),Align2::CENTER_CENTER,op,FontId::proportional(13.0*z),cat);
                hits.push(Hit{rect:r,selection:Selection{network:key,primitive:i,parameter:None,address:None,op:Some(op.clone()),line:None}});
                for (n,arg) in args.iter().enumerate(){
                    let row=Rect::from_min_size(r.min+vec2(2.0*z,(26.0+20.0*n as f32)*z),vec2((r.width()-4.0*z).max(0.0),20.0*z));
                    let active=is_picked(i)&&picked.and_then(|s|s.parameter)==Some(n);
                    if active{p.rect_filled(row,2.0,theme::color(c.selection));}
                    let rp=p.with_clip_rect(row);
                    rp.text(row.left_center()+vec2(6.0*z,0.0),Align2::LEFT_CENTER,parameter_name(op,n),FontId::proportional(11.0*z),dim);
                    rp.text(row.right_center()-vec2(6.0*z,0.0),Align2::RIGHT_CENTER,arg,font.clone(),if active{accent}else{text});
                    if n+1<args.len(){p.line_segment([row.left_bottom(),row.right_bottom()],Stroke::new(0.6,border));}
                    hits.push(Hit{rect:row,selection:Selection{network:key,primitive:i,parameter:Some(n),address:signal_address(arg),op:Some(op.clone()),line:None}});
                }
                let _=tip; // Source provenance is provided by the core; detailed navigation in C.
            }
        }
    }
    hits
}

#[cfg(test)]
mod tests{
    use super::*;
    fn cache(text:&str)->Cache{
        Cache::new(&cioprg_ladder::parser::parse(&format!("/CIOPRG YAS\n//NAME TEST\nPART 1\n{text}\nEND\n")))
    }
    #[test]
    fn visible_range_uses_variable_heights(){
        let c=cache("STR #10010\nOUT #20010\nSTR #10011\nMOV M001,M002\nSTR #10012\nSTR #10013\nOR-STR\nOUT #20020");
        assert_eq!(c.entries.len(),3);
        assert!(c.entries[1].geometry.height>c.entries[0].geometry.height);
        assert_eq!(c.visible(c.starts[1],c.starts[2]),1..2);
        assert_eq!(c.visible(c.starts[1]-1.0,c.starts[1]+1.0),0..2);
        assert_eq!(c.visible(c.total()+1.0,c.total()+10.0),3..3);
        assert_eq!(c.position(Network{section:0,offset:2}),Some(2));
    }
    #[test]
    fn expanded_block_preserves_cascade_connection(){
        let c=cache("STR #10010\nTMR T001,20\nOUT #20010");
        let g=&c.entries[0].geometry;
        let (x,w)=g.raw.prims.iter().find_map(|p|if let Prim::Box{x,w,..}=p{Some((*x,*w))}else{None}).unwrap();
        let coil=g.raw.prims.iter().find_map(|p|if let Prim::Coil{x,..}=p{Some(*x)}else{None}).unwrap();
        assert!(g.x(x+w)-g.x(x)>=132.0);
        assert!((g.x(coil)-g.x(x+w)-layout::OUT_GAP as f32).abs()<0.01);
        assert!(g.row_height>=block_height(2)+16.0);
    }
    #[test]
    fn zoom_limits_and_constant_not_signal(){
        let mut v=View::default();
        assert!(v.feed);
        v.change_zoom(10.0);assert_eq!(v.zoom,2.5);
        v.change_zoom(0.0);assert_eq!(v.zoom,0.4);
        assert!(signal_address("20").is_none());
        assert_eq!(signal_address("T001").as_deref(),Some("T001"));
    }
    #[test]
    fn large_feed_visits_only_visible_networks(){
        let text=(0..2000).map(|_|"STR #10010\nOUT #20010\n").collect::<String>();
        let c=cache(&text);
        assert_eq!(c.entries.len(),2000);
        let v=c.visible(c.starts[1000],c.starts[1000]+600.0);
        assert_eq!(v.start,1000);assert!(v.len()<12);
    }
}

#[cfg(test)]
mod provenance_tests{
    use super::*;
    #[test]
    fn repeated_contacts_and_cascade_map_to_source(){
        let p=cioprg_ladder::parser::parse("/CIOPRG YAS\n//NAME TEST\nPART 1\nSTR #10010\nAND #10010\nTMR T001,20\nOUT #20010\nEND\n");
        let r=&p.sections[0].rungs[0];let l=layout::layout_rung(r);
        let lines:Vec<_>=l.prims.iter().enumerate().filter_map(|(i,_)|primitive_line(r,&l.prims,i,None)).collect();
        assert_eq!(lines,vec![4,5,6,7]);
    }
}
