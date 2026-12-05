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
    origin: Option<Source>,
    direction: Direction,
    path: bool,
    target: String,
    limits: Limits,
    view: View,
    pick: Option<Pick>,
    expanded: BTreeSet<(bool, EdgeId)>,
    pinned: Option<(String, Option<Source>)>,
}

pub struct Workspace {
    page: Option<Page>,
    history: Vec<Page>,
    cache: Option<(String, Direction, Option<String>, Limits, TraceResult)>,
    zoom: f32,
}

impl Default for Workspace {
    fn default() -> Self { Self { page:None, history:Vec::new(), cache:None, zoom:1.0 } }
}
fn signal_label(doc: &Document, address: &str) -> String {
    let name=doc.names.short(address).or_else(||doc.names.long(address));
    name.map_or_else(||address.to_owned(),|n|format!("{address} · {n}"))
}
fn signal_details(doc: &Document, address: &str) -> String {
    let mut text=signal_label(doc,address);
    if let Some(long)=doc.names.long(address).filter(|n|Some(*n)!=doc.names.short(address)) {
        text.push_str(&format!("
{long}"));
    }
    if let Some(note)=doc.notes.signal(address) { text.push_str(&format!("
Комментарий: {note}")); }
    text
}
fn node_label(doc: &Document, g: &Graph, id: NodeId) -> String {
    let pick=Pick{node:id,edge:None,source:g.nodes()[id].source};
    match &g.nodes()[id].kind {
        NodeKind::Signal{address,..}=>signal_label(doc,address),
        NodeKind::Expression{logic:Logic::Contact|Logic::Not,..} =>
            format!("{} {}",label(g,id),address_at(g,pick).map(|a|signal_label(doc,a)).unwrap_or_default()),
        _=>label(g,id),
    }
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
        Relation::Implicit(cioprg_ladder::signals::FlagEffect::Calculated) => "Вычисление флага",
        Relation::Implicit(cioprg_ladder::signals::FlagEffect::Cleared) => "Сброс флага", Relation::Unresolved => "Неизвестная связь",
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
    fn new(root: String, direction: Direction, origin: Option<Source>) -> Self {
        Self { root, origin, direction, path:false, target:String::new(), limits:Limits::default(),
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
    pub fn active(&self) -> bool { self.page.is_some() }
    pub fn start(&mut self, root: String, direction: Direction, origin: Option<Source>) {
        let mut page = Page::new(root, direction, origin);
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
            ui.strong(format!("TRACE · {}",signal_label(doc,&p.root))).on_hover_text(signal_details(doc,&p.root));
            if let Some(s)=p.origin { ui.small(format!("Контекст L{}",s.line)); }
            back = ui.add_enabled(!self.history.is_empty(),egui::Button::new("Назад")).clicked();
            if let Some((pin,origin)) = p.pinned.clone() {
                if ui.button(format!("К корню {pin}")).clicked() {
                    p.root=pin; p.origin=origin; p.view=View::Tree; p.path=false; p.pick=None; p.expanded.clear();
                }
                if ui.small_button("Открепить").clicked() { p.pinned=None; }
            } else if ui.button("Закрепить корень").clicked() { p.pinned=Some((p.root.clone(),p.origin)); }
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
                        p.root=address.to_owned(); p.origin=pick.source; p.view=View::Tree; p.path=false; p.pick=None; p.expanded.clear();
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
        if p.view==View::Graph {
            ui.horizontal(|ui| {
                ui.label("Масштаб");
                ui.add(egui::Slider::new(&mut self.zoom,0.5..=1.5).step_by(0.1).custom_formatter(|v,_|format!("{:.0}%",v*100.)));
                if ui.small_button("100%").clicked(){self.zoom=1.;}
                ui.label("Синий — путь / выбор · фиолетовый — обратная связь · ? — потенциальная связь");
            });
        }
        if p.view!=View::Ladder {
            egui::ScrollArea::both().id_salt("trace-results").show(ui,|ui| {
                match &r.path {
                    PathStatus::Found{potential,..} => {ui.label(if *potential {"Структурный путь с потенциальной связью"} else {"Структурный путь влияния"});}
                    PathStatus::NotFound=>{ui.label("Путь отсутствует в модели");}
                    PathStatus::Indeterminate=>{ui.label("Недостаточно данных для вывода о пути");}
                    PathStatus::NotRequested=>{}
                }
                if let PathStatus::Found{nodes,edges,..}=&r.path {
                    ui.label(format!("Маршрут: {} узлов · {} связей",nodes.len(),edges.len()));
                }else{
                    ui.label(format!("{} узлов · {} связей · {} циклических компонент",r.nodes.len(),r.edges.len(),r.cycles.len()));
                }
                if !r.cycles.is_empty() {
                    ui.small("Обратные связи описывают структуру программы.");
                }
                if let Some(note)=doc.notes.signal(&p.root) {ui.label(format!("Комментарий: {note}"));}
                occurrence_summary(ui,doc,g,r,&mut p);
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
                        ui.group(|ui| { ui.strong("Logic Inspector"); inspector(ui,doc,g,&mut p,pick.node); });
                    }
                }
                match p.view {
                    View::Tree=>tree(ui,doc,g,r,&mut p),
                    View::Graph=>diagram(ui,doc,g,r,&mut p,self.zoom),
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

fn direct_edges(g: &Graph, address: &str, forward: bool) -> Vec<EdgeId> {
    let mut ids: Vec<_> = g.signal_roots(address).into_iter().flat_map(|n|
        if forward {g.outputs(n)} else {g.inputs(n)}).copied().collect();
    ids.sort_by_key(|&id| (g.edges()[id].source,id));
    ids
}

fn flag_read_context(g: &Graph, address: &str, source: Option<Source>) -> Option<Source> {
    let s=source?;
    if !matches!(address,"#51400"|"#51401"|"#51402") {return None}
    direct_edges(g,address,true).iter().any(|&id| {
        let read=g.edges()[id].source;
        (read.section,read.network,read.line)==(s.section,s.network,s.line)
    }).then_some(s)
}

fn preceding_flag_write(g: &Graph, address: &str, read: Source) -> Option<EdgeId> {
    direct_edges(g,address,false).into_iter().rev().find(|&id| {
        let s=g.edges()[id].source;
        (s.section,s.line)<(read.section,read.line)
    })
}

fn occurrence_summary(ui: &mut egui::Ui, doc: &Document, g: &Graph, r: &TraceResult, p: &mut Page) {
    let (address,source)=p.pick.and_then(|pick|address_at(g,pick).map(|a|(a.to_owned(),pick.source)))
        .unwrap_or_else(||(p.root.clone(),p.origin));
    let root=g.signal_roots(&address);
    if root.is_empty(){return}
    let writes=direct_edges(g,&address,false);
    let reads=direct_edges(g,&address,true);
    let visible:BTreeSet<_>=match &r.path {
        PathStatus::Found{edges,..}=>edges.iter().copied().collect(),
        PathStatus::NotRequested=>r.edges.clone(),
        _=>BTreeSet::new(),
    };
    let count=|ids:&[EdgeId]|ids.iter().filter(|id|visible.contains(id)).count();
    let read_context=flag_read_context(g,&address,source).or_else(|| {
        if address==p.root {flag_read_context(g,&address,p.origin)} else {None}
    });
    ui.group(|ui| {
        ui.strong(signal_label(doc,&address)).on_hover_text(signal_details(doc,&address));
        if let Some(note)=doc.notes.signal(&address) {ui.label(format!("Комментарий: {note}"));}
        ui.label(format!("Связи записи: {} из {} · чтения: {} из {} в текущем результате",
            count(&writes),writes.len(),count(&reads),reads.len()));
        if matches!(address.as_str(),"#51400"|"#51401"|"#51402") {
            ui.label("Арифметический флаг: записи рассматриваются во всей программе. Фактически действующую запись определяет цикл контроллера.");
            if let Some(read)=read_context {
                ui.label(format!("Контакт L{} · контекст порядка листинга",read.line));
                if let Some(id)=preceding_flag_write(g,&address,read) {
                    let e=&g.edges()[id];
                    if ui.button(format!("Ближайшая предшествующая запись · {} · L{}",label(g,e.from),e.source.line)).clicked() {
                        p.pick=Some(occurrence_pick(g,id,e.from));p.view=View::Ladder;
                    }
                }else{ui.label("До места чтения в листинге нет записи.");}
            }else{ui.small("Выберите контакт флага в Ladder для контекста строки чтения.");}
        }
        for (forward,ids,title) in [(false,&writes,"Все записи"),(true,&reads,"Все чтения")] {
            ui.collapsing(format!("{title} ({})",ids.len()),|ui|{
                // This explicit occurrence list is independent of the graph budget.
                let row_height=ui.text_style_height(&egui::TextStyle::Body)+8.;
                egui::ScrollArea::vertical().id_salt(("trace-occurrences",&address,forward)).max_height(190.).show_rows(ui,row_height,ids.len(),|ui,range|{
                    for &id in &ids[range] {
                        let e=&g.edges()[id];let n=if forward{e.to}else{e.from};
                        ui.horizontal(|ui| {
                            if let Some(read)=read_context.filter(|_|!forward) {
                                let pos=(e.source.section,e.source.line);
                                let read_pos=(read.section,read.line);
                                ui.small(if pos<read_pos{"До"}else if pos==read_pos{"В"}else{"После"});
                            }
                            occurrence(ui,doc,g,p,id,n);
                        });
                    }
                });
            });
        }
    });
    if r.nodes.iter().any(|&n| matches!(&g.nodes()[n].kind,NodeKind::Signal{address,..} if matches!(address.as_str(),"#51400"|"#51401"|"#51402"))) {
        ui.small("Результат может включать связи через глобальную запись арифметического флага; порядок его фактического изменения не вычисляется.");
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
fn occurrence(ui:&mut egui::Ui,doc:&Document,g:&Graph,p:&mut Page,id:EdgeId,node:NodeId) {
    let e=&g.edges()[id];
    let pick=occurrence_pick(g,id,node);
    let s=pick.source.unwrap();
    let qualifier=if e.certainty==Certainty::Potential {" · потенциальная связь"} else {""};
    let name=node_label(doc,g,node);
    let caption=format!("{} · {} · L{}{}",relation(e.relation),name,s.line,qualifier);
    let details=address_at(g,pick).map(|a|signal_details(doc,a)).unwrap_or_else(||name.clone());
    if ui.add(egui::Button::new(caption).selected(p.pick==Some(pick)).truncate()).on_hover_text(format!("{details}\nLST · {}",s.line)).clicked() {
        p.pick=Some(pick);
        if matches!(g.nodes()[node].kind,NodeKind::Expression{logic:Logic::Contact|Logic::Not,..}) { p.view=View::Ladder; }
    }
    if ui.small_button("↗").on_hover_text("К этому вхождению в Ladder").clicked() {
        p.pick=Some(pick); p.view=View::Ladder;
    }
}

fn inspector(ui:&mut egui::Ui,doc:&Document,g:&Graph,p:&mut Page,op:NodeId) {
    let mut stack:Vec<_>=g.inputs(op).iter().rev().map(|&id|(id,0)).collect();
    let mut count=0;
    while let Some((id,depth))=stack.pop() {
        if count>=p.limits.nodes { ui.label("Достигнут лимит узлов инспектора"); break; }
        count+=1;
        let node=g.edges()[id].from;
        ui.horizontal(|ui| {ui.add_space(12.*depth.min(16) as f32); occurrence(ui,doc,g,p,id,node);});
        if matches!(g.nodes()[node].kind,NodeKind::Expression{..}) {
            stack.extend(g.inputs(node).iter().rev().map(|&i|(i,depth+1)));
        }
    }
}

fn tree(ui:&mut egui::Ui,doc:&Document,g:&Graph,r:&TraceResult,p:&mut Page) {
    if p.path {
        if let PathStatus::Found{nodes,edges,..}=&r.path {
            if let Some(&n)=nodes.first(){ui.strong(node_label(doc,g,n));}
            for &id in edges {ui.horizontal(|ui|occurrence(ui,doc,g,p,id,g.edges()[id].to));}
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
                if r.cycles.iter().any(|c|c.contains(&node)) {ui.small("↺").on_hover_text("Узел обратной связи");}
                occurrence(ui,doc,g,p,id,node);
            });
            if p.expanded.contains(&(forward,id)) {
                if let Some(children)=adj.get(&node) {stack.extend(children.iter().rev().map(|&(s,i,n)|(s,i,n,depth+1)));}
            }
        }
    }
}

// Graph columns follow dependency direction. All nodes in the chosen
// result remain selectable, including cyclic and convergent dependencies.
fn columns(g:&Graph,r:&TraceResult,nodes:&[NodeId],edges:&[EdgeId]) -> BTreeMap<NodeId,i32> {
    if let PathStatus::Found{nodes,..}=&r.path {
        return nodes.iter().enumerate().map(|(i,&n)|(n,i as i32)).collect()
    }
    let mut level=BTreeMap::new();
    for &root in &r.roots { level.insert(root,0); }
    let allowed:BTreeSet<_>=edges.iter().copied().collect();
    for forward in [false,true] {
        let dist=if forward{&r.forward_depth}else{&r.backward_depth};
        let mut visited:BTreeSet<_>=r.roots.iter().copied().collect();
        let mut queue:VecDeque<_>=r.roots.iter().map(|&n|(n,0i32)).collect();
        while let Some((n,d))=queue.pop_front() {
            let list=if forward{g.outputs(n)}else{g.inputs(n)};
            for &id in list {
                if !allowed.contains(&id){continue}
                let e=&g.edges()[id];
                let next=if forward{e.to}else{e.from};
                if dist.contains_key(&next)&&visited.insert(next){
                    let depth=d+if forward{1}else{-1};
                    level.entry(next).or_insert(depth);
                    queue.push_back((next,depth));
                }
            }
        }
    }
    for &n in nodes{level.entry(n).or_insert(0);}
    level
}

fn diagram(ui:&mut egui::Ui,doc:&Document,g:&Graph,r:&TraceResult,p:&mut Page,zoom:f32) {
    let (nodes,edges):(Vec<_>,Vec<_>)=match &r.path {
        PathStatus::Found{nodes,edges,..}=>(nodes.clone(),edges.clone()),
        PathStatus::NotRequested=>(r.nodes.iter().copied().collect(),r.edges.iter().copied().collect()),
        _=>return,
    };
    let level=columns(g,r,&nodes,&edges);
    let min=level.values().copied().min().unwrap_or(0);
    let max=level.values().copied().max().unwrap_or(0);
    let mut rows=BTreeMap::new();
    let mut positions=BTreeMap::new();
    for n in nodes {
        let column=level[&n]-min;
        let row=rows.entry(column).or_insert(0usize);
        positions.insert(n,egui::vec2(column as f32*246.*zoom,*row as f32*82.*zoom));
        *row+=1;
    }
    let extent=egui::vec2(((max-min) as f32*246.+240.)*zoom,
                           rows.values().max().copied().unwrap_or(1) as f32*82.*zoom);
    let (area,_)=ui.allocate_exact_size(extent,egui::Sense::hover());
    let rect=|n:&NodeId|egui::Rect::from_min_size(area.min+positions[n],egui::vec2(196.*zoom,54.*zoom));
    let cycle:BTreeMap<_,_>=r.cycles.iter().enumerate().flat_map(|(i,c)|c.iter().map(move |&n|(n,i))).collect();
    let accent=if ui.visuals().dark_mode{egui::Color32::from_rgb(100,181,255)}else{egui::Color32::from_rgb(0,91,180)};
    let feedback=if ui.visuals().dark_mode{egui::Color32::from_rgb(211,158,255)}else{egui::Color32::from_rgb(125,62,166)};
    for &id in &edges {
        let e=&g.edges()[id];
        let a=rect(&e.from); let b=rect(&e.to);
        let potential=e.certainty==Certainty::Potential;
        let cyclic=cycle.get(&e.from).is_some_and(|c|cycle.get(&e.to)==Some(c));
        let focused=p.path||p.pick.is_some_and(|s|s.edge==Some(id)||s.node==e.from||s.node==e.to);
        let color=if potential {ui.visuals().warn_fg_color} else if focused{accent}else if cyclic{feedback}else{ui.visuals().text_color().gamma_multiply(0.55)};
        let stroke=egui::Stroke::new(if focused{2.5}else{1.2}*zoom,color);
        if e.from==e.to {
            let from=a.right_center(); let to=a.right_top();
            let x=from.x+18.*zoom;
            ui.painter().line_segment([from,egui::pos2(x,from.y)],stroke);
            ui.painter().line_segment([egui::pos2(x,from.y),egui::pos2(x,to.y)],stroke);
            ui.painter().arrow(egui::pos2(x,to.y),to-egui::pos2(x,to.y),stroke);
            continue
        }
        let (from,to,x)=if a.left()<b.left(){(a.right_center(),b.left_center(),(a.right()+b.left())/2.)}
            else if a.left()>b.left(){(a.left_center(),b.right_center(),(a.left()+b.right())/2.)}
            else{(a.right_center(),b.right_center(),a.right()+22.*zoom)};
        let corner1=egui::pos2(x,from.y);let corner2=egui::pos2(x,to.y);
        ui.painter().line_segment([from,corner1],stroke);
        ui.painter().line_segment([corner1,corner2],stroke);
        ui.painter().arrow(corner2,to-corner2,stroke);
        if potential {
            ui.painter().text(corner2,egui::Align2::CENTER_CENTER,"?",egui::FontId::proportional(14.*zoom),color);
        }
    }
    for (&node,_) in &positions {
        let selected=p.pick.is_some_and(|s|s.node==node);
        let caption=node_label(doc,g,node);
        let text=if caption.chars().count()>42 {format!("{}…",caption.chars().take(41).collect::<String>())}else{caption.clone()};
        let text=if cycle.contains_key(&node){format!("↺ {text}")}else{text};
        let details=address_at(g,Pick{node,edge:None,source:g.nodes()[node].source}).map(|a|signal_details(doc,a)).unwrap_or(caption);
        let response=ui.put(rect(&node),egui::Button::new(egui::RichText::new(text).size(13.*zoom)).truncate().selected(selected||r.roots.contains(&node))).on_hover_text(details);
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
    fn flag_context_keeps_all_writers_and_uses_strict_source_order() {
        let prog=cioprg_ladder::parser::parse("/CIOPRG YAS\nPART 1\nSTR #10010\nADD M001,M002,M003\nSTR #51400\nOUT #20010\nSTR #10011\nSHL M001,1,M004\nEND\n");
        let g=Graph::build(&prog,Profile::Yrc1000);
        let reads=direct_edges(&g,"#51400",true);
        let context=flag_read_context(&g,"#51400",Some(g.edges()[reads[0]].source)).unwrap();
        assert_eq!(context.line,5);
        let write=preceding_flag_write(&g,"#51400",context).unwrap();
        assert_eq!(g.edges()[write].source.line,4);
        assert_eq!(direct_edges(&g,"#51400",false).len(),2);
        assert!(flag_read_context(&g,"#51400",Some(g.edges()[write].source)).is_none());
        let empty=g.trace("#51400",Direction::Backward,Limits{depth:1,nodes:1});
        assert!(empty.edges.is_empty());
        assert_eq!(direct_edges(&g,"#51400",false).len(),2);
    }

    #[test]
    fn graph_places_causes_left_and_effects_right() {
        let prog=cioprg_ladder::parser::parse("/CIOPRG YAS\nPART 1\nSTR #10010\nOUT #70010\nSTR #70010\nOUT #20010\nEND\n");
        let g=Graph::build(&prog,Profile::Yrc1000);
        let r=g.trace("#70010",Direction::Both,Limits::default());
        let nodes=r.nodes.iter().copied().collect::<Vec<_>>();
        let edges=r.edges.iter().copied().collect::<Vec<_>>();
        let level=columns(&g,&r,&nodes,&edges);
        assert!(level[&g.signal("#10010").unwrap()]<0);
        assert_eq!(level[&g.signal("#70010").unwrap()],0);
        assert!(level[&g.signal("#20010").unwrap()]>0);
    }
    #[test]
    fn new_focus_retains_pinned_root_and_previous_occurrence() {
        let mut w=Workspace::default();
        w.start("#10010".into(),Direction::Backward,None);
        let p=w.page.as_mut().unwrap();
        p.pinned=Some((p.root.clone(),p.origin));
        p.pick=Some(Pick{node:7,edge:Some(3),source:Some(Source{section:0,network:2,line:9,operand:Some(0),lane:None})});
        let old=p.clone();
        w.start("#20010".into(),Direction::Forward,None);
        assert_eq!(w.page.as_ref().unwrap().pinned,old.pinned);
        assert!(w.history.last()==Some(&old));
    }
}
