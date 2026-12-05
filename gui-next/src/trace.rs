//! Interactive, document-local views over the offline semantic graph.
use crate::document::Document;
use cioprg_ladder::trace::*;
use eframe::egui;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Clone, Copy, PartialEq, Eq)]
enum View { Tree, Graph, Ladder }

#[derive(Clone, Copy, PartialEq, Eq)]
struct Pick { node: NodeId, edge: Option<EdgeId>, source: Option<Source> }

#[derive(Clone, PartialEq, Eq)]
struct Page {
    root: String,
    direction: Direction,
    path: bool,
    target: String,
    limits: Limits,
    view: View,
    pick: Option<Pick>,
    expanded: BTreeSet<(bool, EdgeId)>,
    pinned: Option<String>,
}

#[derive(Default)]
pub struct Workspace {
    page: Option<Page>,
    history: Vec<Page>,
    cache: Option<(String, Direction, Option<String>, Limits, TraceResult)>,
}

fn label(graph: &Graph, id: NodeId) -> String {
    match &graph.nodes()[id].kind {
        NodeKind::Signal { address, .. } => address.clone(),
        NodeKind::Instruction { opcode, lane } => lane.map_or_else(|| opcode.clone(), |n| format!("{opcode} [{n}]")),
        NodeKind::Expression { logic, .. } => match logic {
            Logic::And => "И", Logic::Or => "ИЛИ", Logic::Not => "НЕ",
            Logic::Contact => "Контакт", Logic::True => "Без условия",
        }.into(),
        NodeKind::Constant(v) | NodeKind::Unresolved(v) => v.clone(),
        NodeKind::State(s) => format!("{s:?}"),
    }
}
fn address_at(g: &Graph, pick: Pick) -> Option<&str> {
    let address = |n: NodeId| match &g.nodes()[n].kind {
        NodeKind::Signal { address, .. } => Some(address.as_str()), _ => None
    };
    address(pick.node).or_else(|| {
        let e = g.edges().get(pick.edge?)?;
        address(e.from).or_else(||address(e.to))
    }).or_else(|| {
        if !matches!(g.nodes()[pick.node].kind,NodeKind::Expression{logic: Logic::Contact|Logic::Not,..}) {return None}
        g.inputs(pick.node).iter().find_map(|&i|address(g.edges()[i].from))
    })
}
fn relation(r: Relation) -> &'static str {
    match r {
        Relation::Control | Relation::Condition => "Условие",
        Relation::Data => "Данные", Relation::Write => "Запись",
        Relation::InvertedWrite => "Инверсная запись", Relation::Count => "Счёт C",
        Relation::Reset => "Сброс R", Relation::Preset => "Уставка",
        Relation::CurrentValue => "Текущее значение", Relation::Completion => "Выход Q",
        Relation::Retained => "Сохранение значения", Relation::Set => "Установка",
        Relation::ResetLatch => "Сброс защёлки", Relation::History => "Предыдущее состояние",
        Relation::Implicit(_) => "Неявный эффект", Relation::Unresolved => "Неизвестная связь",
    }
}
fn boundary(b: &Boundary, g: &Graph) -> String {
    match b {
        Boundary::MissingRoot(a) => format!("{a} — адрес отсутствует в модели"),
        Boundary::PartialWord(a) => format!("{a} — представлены отдельные биты слова"),
        Boundary::NoLocalWriter(n) => format!("{} — в листинге нет записи", label(g,*n)),
        Boundary::NoLocalReader(n) => format!("{} — в листинге нет чтения", label(g,*n)),
        Boundary::Unresolved(n) => label(g,*n),
        Boundary::DepthLimit => "Достигнута заданная глубина".into(),
        Boundary::NodeLimit => "Достигнут лимит узлов".into(),
        Boundary::IncompleteModel => "Семантическая модель неполна".into(),
    }
}
impl Page {
    fn new(root: String, direction: Direction) -> Self {
        Self { root, direction, path:false, target:String::new(), limits:Limits::default(),
            view:View::Tree, pick:None, expanded:Default::default(), pinned:None }
    }
}

impl Workspace {
    fn remember(&mut self, page: Page) {
        if self.history.last() != Some(&page) {
            if self.history.len() == 128 { self.history.remove(0); }
            self.history.push(page);
        }
    }
    pub fn start(&mut self, root: String, direction: Direction) {
        let mut page = Page::new(root, direction);
        if let Some(old) = self.page.take() {
            page.pinned = old.pinned.clone();
            page.limits = old.limits;
            self.remember(old);
        }
        self.page = Some(page);
    }
    pub fn ladder_selection(&mut self, doc: &Document, selected: Option<&crate::ladder::Selection>) {
        let Some(page)=self.page.as_mut().filter(|p|p.view==View::Ladder) else{return};
        let old=page.clone();
        let result=self.cache.as_ref().map(|cached|&cached.4);
        page.pick=selected.and_then(|s|{
            let line=s.line?;
            let network=doc.rung(s.network)?.index;
            let graph=doc.trace();
            result?.edges.iter().find_map(|&id|{
                let e=&graph.edges()[id];
                if (e.source.section,e.source.network,e.source.line)!=(s.network.section,network,line) {return None}
                if let Some(addr)=&s.address {
                    let roots=graph.signal_roots(addr);
                    if !roots.contains(&e.from) && !roots.contains(&e.to) {return None}
                }
                let node=if matches!(graph.nodes()[e.from].kind,NodeKind::Instruction{..}) {e.from} else {e.to};
                Some(occurrence_pick(graph,id,node))
            })
        });
        if old.pick!=page.pick {self.remember(old);}
    }
    pub fn show(&mut self, ui: &mut egui::Ui, doc: &Document) -> (bool, Option<Source>) {
        let Some(mut p) = self.page.take() else { return (true,None) };
        let before = p.clone();
        let g = doc.trace();
        let mut back = false;
        let mut close = false;
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("TRACE · {}",p.root));
            if let Some(name) = doc.names.short(&p.root) { ui.label(name); }
            back = ui.add_enabled(!self.history.is_empty(),egui::Button::new("Назад")).clicked();
            if let Some(pin) = p.pinned.clone() {
                if ui.button(format!("К корню {pin}")).clicked() {
                    p.root=pin; p.view=View::Tree; p.path=false; p.pick=None; p.expanded.clear();
                }
                if ui.small_button("Открепить").clicked() { p.pinned=None; }
            } else if ui.button("Закрепить корень").clicked() { p.pinned=Some(p.root.clone()); }
            close = ui.button("Закрыть TRACE").clicked();
        });
        if close { self.history.clear(); self.cache=None; return (true,None); }
        if back {
            let restored = self.history.pop().unwrap();
            let ladder = restored.view == View::Ladder;
            let source = restored.pick.and_then(|s|s.source);
            self.page=Some(restored);
            ui.ctx().request_repaint();
            return (ladder,source);
        }
        ui.horizontal_wrapped(|ui| {
            for (d,title) in [(Direction::Backward,"Причины"),(Direction::Forward,"Следствия"),(Direction::Both,"Оба направления")] {
                if ui.selectable_label(!p.path && p.direction==d,title).clicked() { p.direction=d; p.path=false; }
            }
            if ui.selectable_label(p.path,"Путь").clicked() { p.path=true; }
            if p.path { ui.add(egui::TextEdit::singleline(&mut p.target).desired_width(90.).hint_text("К адресу")); }
            ui.label("Глубина"); ui.add(egui::DragValue::new(&mut p.limits.depth));
            ui.label("Узлы"); ui.add(egui::DragValue::new(&mut p.limits.nodes).range(1..=usize::MAX));
        });
        if (p.direction,p.path,&p.target,p.limits,&p.root) != (before.direction,before.path,&before.target,before.limits,&before.root) {
            p.pick=None; p.expanded.clear();
        }
        ui.horizontal_wrapped(|ui| {
            for (v,title) in [(View::Tree,"Дерево"),(View::Graph,"Граф"),(View::Ladder,"Ladder")] { ui.selectable_value(&mut p.view,v,title); }
            if let Some(pick)=p.pick {
                if let Some(address)=address_at(g,pick) {
                    if address!=p.root && ui.button(format!("Исследовать {address}")).clicked() {
                        p.root=address.to_owned(); p.view=View::Tree; p.path=false; p.pick=None; p.expanded.clear();
                    }
                }
                if let Some(s)=pick.source {
                    if ui.button(format!("LST · {}",s.line)).clicked() { p.view=View::Ladder; }
                    if ui.button("Копировать").clicked() {
                        let addr=address_at(g,pick).unwrap_or(&p.root);
                        ui.ctx().copy_text(format!("{addr} · {}:{} · сеть {}",doc.path.display(),s.line,s.network));
                    }
                }
            }
        });
        let target=p.path.then(||p.target.trim().to_uppercase());
        if self.cache.as_ref().is_none_or(|(a,d,t,l,_)| (a,*d,t,*l)!=(&p.root,p.direction,&target,p.limits)) {
            let result=match &target { Some(t)=>g.path(&p.root,t,p.limits), None=>g.trace(&p.root,p.direction,p.limits) };
            self.cache=Some((p.root.clone(),p.direction,target,p.limits,result));
        }
        let r=&self.cache.as_ref().unwrap().4;
        if p.view!=View::Ladder {
            egui::ScrollArea::both().id_salt("trace-results").show(ui,|ui| {
                match &r.path {
                    PathStatus::Found{potential,..} => {ui.label(if *potential {"Найден путь с потенциальной связью"} else {"Найден путь влияния"});}
                    PathStatus::NotFound=>{ui.label("Путь отсутствует в модели");}
                    PathStatus::Indeterminate=>{ui.label("Недостаточно данных для вывода о пути");}
                    PathStatus::NotRequested=>{}
                }
                if !r.boundaries.is_empty() {
                    let limited=r.boundaries.contains(&Boundary::NodeLimit)||r.boundaries.contains(&Boundary::DepthLimit);
                    ui.collapsing(if limited {"Границы поиска · достигнут лимит"} else {"Границы модели"},|ui|{
                        for b in &r.boundaries { ui.label(boundary(b,g)); }
                        for d in g.diagnostics() { ui.label(&d.message); }
                    });
                    for b in &r.boundaries {
                        if matches!(b,Boundary::DepthLimit|Boundary::NodeLimit) ||
                           matches!(b,Boundary::NoLocalWriter(n)|Boundary::NoLocalReader(n) if r.roots.contains(n)) {
                            ui.label(boundary(b,g));
                        }
                    }
                }
                if let Some(pick)=p.pick {
                    if matches!(g.nodes()[pick.node].kind,NodeKind::Instruction{..}) {
                        ui.group(|ui| { ui.strong("Logic Inspector"); inspector(ui,g,&mut p,pick.node); });
                    }
                }
                match p.view {
                    View::Tree=>tree(ui,g,r,&mut p),
                    View::Graph=>diagram(ui,g,r,&mut p),
                    View::Ladder=>{}
                }
            });
        }
        let ladder=p.view==View::Ladder;
        let source=if ladder && (before.view!=View::Ladder || before.pick!=p.pick) {p.pick.and_then(|s|s.source)} else {None};
        if before!=p { self.remember(before); }
        self.page=Some(p);
        (ladder,source)
    }
}

fn occurrence_pick(g: &Graph, id: EdgeId, node: NodeId) -> Pick {
    let edge=&g.edges()[id];
    // A transfer operation may read and write on different LST lines (GSTR/GOUT).
    // Boolean subexpressions carry their own contact or condition span.
    let source=if matches!(g.nodes()[node].kind,NodeKind::Expression{..}) {
        g.nodes()[node].source.unwrap_or(edge.source)
    } else { edge.source };
    Pick {node, edge:Some(id), source:Some(source)}
}
fn occurrence(ui:&mut egui::Ui,g:&Graph,p:&mut Page,id:EdgeId,node:NodeId) {
    let e=&g.edges()[id];
    let pick=occurrence_pick(g,id,node);
    let s=pick.source.unwrap();
    let qualifier=if e.certainty==Certainty::Potential {" · потенциальная связь"} else {""};
    let name=match &g.nodes()[node].kind {
        NodeKind::Expression{logic:Logic::Contact|Logic::Not,..} => format!("{} {}",label(g,node),address_at(g,pick).unwrap_or("")),
        _=>label(g,node),
    };
    let caption=format!("{} · {} · L{}{}",relation(e.relation),name,s.line,qualifier);
    if ui.selectable_label(p.pick==Some(pick),caption).clicked() {
        p.pick=Some(pick);
        if matches!(g.nodes()[node].kind,NodeKind::Expression{logic:Logic::Contact|Logic::Not,..}) { p.view=View::Ladder; }
    }
    if ui.small_button("↗").on_hover_text("К этому вхождению в Ladder").clicked() {
        p.pick=Some(pick); p.view=View::Ladder;
    }
}

fn inspector(ui:&mut egui::Ui,g:&Graph,p:&mut Page,op:NodeId) {
    let mut stack:Vec<_>=g.inputs(op).iter().rev().map(|&id|(id,0)).collect();
    let mut count=0;
    while let Some((id,depth))=stack.pop() {
        if count>=p.limits.nodes { ui.label("Достигнут лимит узлов инспектора"); break; }
        count+=1;
        let node=g.edges()[id].from;
        ui.horizontal(|ui| {ui.add_space(12.*depth.min(16) as f32); occurrence(ui,g,p,id,node);});
        if matches!(g.nodes()[node].kind,NodeKind::Expression{..}) {
            stack.extend(g.inputs(node).iter().rev().map(|&i|(i,depth+1)));
        }
    }
}

fn tree(ui:&mut egui::Ui,g:&Graph,r:&TraceResult,p:&mut Page) {
    if p.path {
        if let PathStatus::Found{edges,..}=&r.path {
            for &id in edges {ui.horizontal(|ui|occurrence(ui,g,p,id,g.edges()[id].to));}
        }
        return;
    }
    for forward in [false,true] {
        if forward && p.direction==Direction::Backward || !forward && p.direction==Direction::Forward {continue}
        ui.strong(if forward {"Места использования"} else {"Места записи"});
        let dist=if forward {&r.forward_depth} else {&r.backward_depth};
        let mut adj:BTreeMap<NodeId,Vec<(Source,EdgeId,NodeId)>>=BTreeMap::new();
        for &id in &r.edges {
            let e=&g.edges()[id];
            let (a,b)=if forward {(e.from,e.to)} else {(e.to,e.from)};
            if dist.contains_key(&a)&&dist.contains_key(&b) {
                adj.entry(a).or_default().push((e.source,id,b));
            }
        }
        for v in adj.values_mut(){v.sort();}
        let mut stack:Vec<_>=r.roots.iter().flat_map(|n|adj.get(n).into_iter().flatten()).map(|&(s,i,n)|(s,i,n,0usize)).collect();
        stack.sort();stack.reverse();
        let mut seen=BTreeSet::new();
        while let Some((_,id,node,depth))=stack.pop() {
            if !seen.insert(id) {continue}
            ui.horizontal(|ui|{
                ui.add_space(12.*depth.min(16) as f32);
                if adj.contains_key(&node) {
                    let key=(forward,id);
                    if ui.small_button(if p.expanded.contains(&key) {"−"} else {"+"}).clicked() && !p.expanded.remove(&key) {p.expanded.insert(key);}
                }
                occurrence(ui,g,p,id,node);
            });
            if p.expanded.contains(&(forward,id)) {
                if let Some(children)=adj.get(&node) {stack.extend(children.iter().rev().map(|&(s,i,n)|(s,i,n,depth+1)));}
            }
        }
    }
}

// Lay out the bounded result by distance from the selected signal. Each node
// appears once, so converging branches and feedback retain their identity.
fn diagram(ui:&mut egui::Ui,g:&Graph,r:&TraceResult,p:&mut Page) {
    let (nodes,edges):(Vec<_>,Vec<_>)=match &r.path {
        PathStatus::Found{nodes,edges,..}=>(nodes.clone(),edges.clone()),
        PathStatus::NotRequested=>(r.nodes.iter().copied().collect(),r.edges.iter().copied().collect()),
        _=>return,
    };
    let mut neighbors:BTreeMap<NodeId,Vec<NodeId>>=BTreeMap::new();
    for &id in &edges {
        let e=&g.edges()[id];
        neighbors.entry(e.from).or_default().push(e.to);
        neighbors.entry(e.to).or_default().push(e.from);
    }
    let mut level=BTreeMap::new();
    let mut queue=VecDeque::new();
    for &root in &r.roots {level.insert(root,0usize); queue.push_back(root);}
    while let Some(n)=queue.pop_front(){
        let next=level[&n]+1;
        for &v in neighbors.get(&n).into_iter().flatten() {
            if let std::collections::btree_map::Entry::Vacant(entry)=level.entry(v) {
                entry.insert(next); queue.push_back(v);
            }
        }
    }
    let mut rows=BTreeMap::new();
    let mut positions=BTreeMap::new();
    for n in nodes {
        let column=level.get(&n).copied().unwrap_or(0);
        let row=rows.entry(column).or_insert(0usize);
        positions.insert(n,egui::vec2(column as f32*190.,*row as f32*66.));
        *row+=1;
    }
    let extent=egui::vec2(rows.keys().next_back().copied().unwrap_or(0) as f32*190.+150.,
                           rows.values().max().copied().unwrap_or(1) as f32*66.);
    let (area,_)=ui.allocate_exact_size(extent,egui::Sense::hover());
    let rect=|n:&NodeId|egui::Rect::from_min_size(area.min+positions[n],egui::vec2(132.,34.));
    for &id in &edges {
        let e=&g.edges()[id];
        let a=rect(&e.from); let b=rect(&e.to);
        let (from,to)=if a.left()<b.left(){(a.right_center(),b.left_center())}
            else if a.left()>b.left(){(a.left_center(),b.right_center())}
            else if a.top()<b.top(){(a.center_bottom(),b.center_top())}
            else{(a.center_top(),b.center_bottom())};
        let potential=e.certainty==Certainty::Potential;
        let color=if potential {ui.visuals().warn_fg_color} else {ui.visuals().text_color()};
        ui.painter().arrow(from,to-from,egui::Stroke::new(1.,color));
        if potential {
            ui.painter().text(from+(to-from)*0.5,egui::Align2::CENTER_CENTER,"?",egui::FontId::proportional(14.),color);
        }
    }
    for (&node,_) in &positions {
        let selected=p.pick.is_some_and(|s|s.node==node);
        let response=ui.put(rect(&node),egui::Button::new(label(g,node)).selected(selected));
        if response.clicked() && !selected {
            p.pick=Some(Pick{node,edge:None,source:g.nodes()[node].source});
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn group_write_and_contact_jump_to_their_own_source_rows() {
        let prog=cioprg_ladder::parser::parse(include_str!("../../samples/demo.lst"));
        let g=Graph::build(&prog,Profile::Yrc1000);
        let write=g.writers("#20310")[0];
        let id=g.inputs(write.to).iter().copied().find(|&i|g.edges()[i]==*write).unwrap();
        assert_eq!(occurrence_pick(&g,id,write.from).source.unwrap().line,50);
        let r=g.trace("#20020",Direction::Backward,Limits::default());
        let contact=r.edges.iter().find_map(|&i|{
            let n=g.edges()[i].to;
            if !matches!(g.nodes()[n].kind,NodeKind::Expression{logic:Logic::Not,..}) {return None}
            Some(occurrence_pick(&g,i,n))
        }).unwrap();
        assert_eq!(address_at(&g,contact),Some("#10021"));
        assert_eq!(contact.source.unwrap().line,21);
    }
    #[test]
    fn new_focus_retains_pinned_root_and_previous_occurrence() {
        let mut w=Workspace::default();
        w.start("#10010".into(),Direction::Backward);
        let p=w.page.as_mut().unwrap();
        p.pinned=Some(p.root.clone());
        p.pick=Some(Pick{node:7,edge:Some(3),source:Some(Source{section:0,network:2,line:9,operand:Some(0),lane:None})});
        let old=p.clone();
        w.start("#20010".into(),Direction::Forward);
        assert_eq!(w.page.as_ref().unwrap().pinned,old.pinned);
        assert!(w.history.last()==Some(&old));
    }
}
