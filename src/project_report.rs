//! Point-in-time, read-only project overview and explicitly selected analysis.
//! No safety assessment, no controller execution and no automatic pair selection.
use crate::{compare::{self, Change}, impact, inventory::{Fingerprint, MAX_FILE_BYTES},
    project::{FingerprintOrigin, Project, Revision}, trace::{Direction, Graph, Limits, NodeKind, Profile}};
use std::{collections::BTreeMap, fmt::Write as _, fs, io::{self, Read}, path::{Path, PathBuf}, time::{SystemTime, UNIX_EPOCH}};

const MAX_REVISIONS: usize = 1000;
const MAX_TOTAL_BYTES: u64 = 256 * 1024 * 1024;
const MAX_ANALYSIS_BYTES: usize = 8 * 1024 * 1024;
const MAX_ANALYSIS_LINES: usize = 100_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Selection {
    Overview,
    Revision { id: u64, signal: String },
    Pair { before: u64, after: u64, signal: Option<String> },
}
#[derive(Clone, Debug)]
pub struct Request {
    pub selection: Selection,
    pub limits: Limits,
    pub unsaved: bool,
}
impl Default for Request {
    fn default() -> Self { Self { selection: Selection::Overview, limits: Limits::default(), unsaved: false } }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status { Match, Changed, Unrecorded, Missing, Unreadable, Skipped }
impl Status {
    pub fn label(self) -> &'static str {
        match self { Self::Match=>"MATCH",Self::Changed=>"CHANGED",Self::Unrecorded=>"UNRECORDED",
            Self::Missing=>"MISSING",Self::Unreadable=>"UNREADABLE",Self::Skipped=>"SKIPPED" }
    }
    pub fn needs_review(self) -> bool { self!=Self::Match }
}
#[derive(Clone, Debug)]
pub struct Row {
    pub id: u64, pub robot: u64, pub label: String, pub path: String,
    pub resolved: Option<PathBuf>, pub status: Status, pub observed: Option<Fingerprint>, pub origin: Option<FingerprintOrigin>, pub detail: String,
}
#[derive(Debug)]
pub struct Report {
    pub rows: Vec<Row>,
    pub robot_count: usize,
    pub counts: BTreeMap<Status, usize>,
    pub duplicate_groups: usize,
    pub legacy_provenance: usize,
    pub analysis_status: String,
    pub analysis_summary: Vec<String>,
    pub review_required: bool,
    pub text: String,
}
fn read_snapshot(path: &Path, budget: &mut u64) -> Result<Vec<u8>, (Status,String)> {
    let err=|e:io::Error| (if e.kind()==io::ErrorKind::NotFound{Status::Missing}else{Status::Unreadable}, e.to_string());
    let meta=fs::metadata(path).map_err(err)?;
    if !meta.is_file(){return Err((Status::Unreadable,"Not a regular file".into()));}
    if meta.len()>MAX_FILE_BYTES || meta.len()>*budget{
        return Err((Status::Skipped,"File or cumulative read budget exceeded".into()));
    }
    *budget-=meta.len();
    let file=fs::File::open(path).map_err(err)?;
    let before=file.metadata().map_err(err)?;
    if !before.is_file() || before.len()!=meta.len(){return Err((Status::Unreadable,"File changed before read".into()));}
    let mut b=Vec::new();
    (&file).take(meta.len()+1).read_to_end(&mut b).map_err(err)?;
    let after=file.metadata().map_err(err)?;
    if b.len() as u64!=meta.len() || after.len()!=meta.len() || before.modified().ok()!=after.modified().ok() {
        return Err((Status::Unreadable,"File changed during read".into()));
    }
    Ok(b)
}
fn row(r:&Revision, base:&Path, budget:&mut u64, admitted:bool) -> (Row,Option<Vec<u8>>) {
    let mut row=Row{id:r.id,robot:r.robot,label:r.label.clone(),path:r.listing.display().into(),resolved:None,
        status:Status::Skipped,observed:None,origin:r.fingerprint_origin,detail:String::new()};
    let path=match r.listing.resolve(base){Ok(p)=>p,Err(e)=>{row.status=Status::Unreadable;row.detail=e.to_string();return (row,None);}};
    row.resolved=Some(path.clone());
    if !admitted{row.detail="Revision count limit".into();return (row,None);}
    match read_snapshot(&path,budget){
        Ok(b)=>{
            let fp=Fingerprint::from_bytes(&b);
            row.observed=Some(fp);
            row.status=match r.fingerprint{Some(expected) if expected==fp=>Status::Match,Some(_)=>Status::Changed,None=>Status::Unrecorded};
            if row.status==Status::Changed{row.detail="Recorded fingerprint differs; analysis blocked".into();}
            else if row.status==Status::Unrecorded{row.detail="Historical fingerprint absent; current bytes only".into();}
            (row,Some(b))
        }
        Err((s,e))=>{row.status=s;row.detail=e;(row,None)}
    }
}
fn checked_signal(s:&str)->bool{!s.trim().is_empty() && s.len()<=128 && !s.chars().any(char::is_control)}
fn select_ids(p:&Project, selection:&Selection)->Result<Vec<u64>,String>{
    match selection{
        Selection::Overview=>Ok(vec![]),
        Selection::Revision{id,signal}=>{
            if p.revision(*id).is_none()||!checked_signal(signal){return Err("Invalid revision or signal".into());}
            Ok(vec![*id])
        }
        Selection::Pair{before,after,signal}=>{
            let b=p.revision(*before).ok_or("Unknown baseline")?;
            let a=p.revision(*after).ok_or("Unknown candidate")?;
            if before==after || b.robot!=a.robot || signal.as_ref().is_some_and(|s|!checked_signal(s)){
                return Err("Select two distinct revisions of the same robot and a valid optional signal".into());
            }
            Ok(vec![*before,*after])
        }
    }
}
fn parse_snapshot(bytes:&[u8])->Result<crate::model::Program,String>{
    if bytes.len()>MAX_ANALYSIS_BYTES{return Err("Analysis file size limit (8 MiB)".into());}
    let s=std::str::from_utf8(bytes).map_err(|e|format!("Invalid UTF-8 listing: {e}"))?;
    if s.lines().take(MAX_ANALYSIS_LINES+1).count()>MAX_ANALYSIS_LINES{return Err("Analysis line limit (100000)".into());}
    Ok(crate::parser::parse(s))
}
fn node_label(kind:&NodeKind)->String{
    match kind{
        NodeKind::Signal{address,..}=>address.clone(),
        NodeKind::Expression{logic,..}=>format!("{logic:?}"),
        NodeKind::Instruction{opcode,lane}=>format!("{opcode} lane={lane:?}"),
        NodeKind::State(s)=>format!("{s:?}"),
        NodeKind::Constant(s)=>format!("constant {:?}",s.chars().take(128).collect::<String>()),
        NodeKind::Unresolved(s)=>format!("unresolved {:?}",s.chars().take(128).collect::<String>()),
    }
}
fn location(n:Option<&compare::Network>)->String{
    n.map(|n|format!("section={} network={} L{}",n.location.section+1,n.location.network,n.location.line)).unwrap_or_else(||"-".into())
}
fn trace_text(out:&mut String, graph:&Graph, signal:&str, limits:Limits, label:&str)->bool{
    let result=graph.trace(signal,Direction::Both,limits);
    let _=writeln!(out,"\nTRACE {label} signal={signal:?} direction=Both depth={} nodes={} edges={} cycles={}",limits.depth,result.nodes.len(),result.edges.len(),result.cycles.len());
    for id in &result.nodes{
        if let NodeKind::Signal{address,..}=&graph.nodes()[*id].kind{
            let _=writeln!(out,"  {address}: backward={:?} forward={:?}",result.backward_depth.get(id),result.forward_depth.get(id));
        }
    }
    for id in &result.edges{
        let e=&graph.edges()[*id];
        let _=writeln!(out,"  N{} {} -> N{} {} | {:?} {:?} | section={} network={} L{} operand={:?} lane={:?}",
            e.from,node_label(&graph.nodes()[e.from].kind),e.to,node_label(&graph.nodes()[e.to].kind),e.relation,e.certainty,e.source.section+1,e.source.network,e.source.line,e.source.operand,e.source.lane);
    }
    for b in &result.boundaries{let _=writeln!(out,"  Boundary: {b:?}");}
    for d in graph.diagnostics(){let _=writeln!(out,"  Diagnostic {:?}: {}",d.source,d.message);}
    let _=writeln!(out,"TRACE incomplete={}",result.incomplete());
    result.incomplete()
}
fn pair_text(out:&mut String,b:&crate::model::Program,a:&crate::model::Program,signal:Option<&str>,limits:Limits)->Result<bool,String>{
    let c=compare::compare(b,a,Profile::Yrc1000);
    let mut counts=[0usize;5];let(mut order,mut notes)=(0,0);
    for n in c.networks(){
        counts[match n.change{Change::Unchanged=>0,Change::Modified=>1,Change::Added=>2,Change::Removed=>3,Change::Ambiguous=>4}]+=1;
        order+=usize::from(n.reordered);notes+=usize::from(n.notes_changed);
    }
    let _=writeln!(out,"\nCOMPARE: unchanged={} modified={} added={} removed={} ambiguous={} reordered={} notes_changed={} header_changed={} incomplete={}",
        counts[0],counts[1],counts[2],counts[3],counts[4],order,notes,c.header_changed,c.incomplete());
    for s in &c.sections{
        if s.change!=Change::Unchanged || s.reordered {
            let _=writeln!(out,"  Section {:?}: {:?} before={:?} after={:?} reordered={} messages_changed={} end_changed={}",s.title,s.change,s.before.map(|n|n+1),s.after.map(|n|n+1),s.reordered,s.messages_changed,s.end_changed);
        }
        for n in &s.networks{
            if n.change!=Change::Unchanged || n.reordered || n.notes_changed{
                let _=writeln!(out,"  {:?} before={} after={} match={:?} reordered={} notes_changed={}",
                    n.change,location(n.before.as_ref()),location(n.after.as_ref()),n.matched_by,n.reordered,n.notes_changed);
            }
        }
    }
    let bg=Graph::build(b,Profile::Yrc1000);
    let ag=Graph::build(a,Profile::Yrc1000);
    let r=impact::analyze(&c,&bg,&ag,impact::Scope::All,limits).map_err(str::to_owned)?;
    out.push_str(&impact::report(&r,"selected baseline","selected candidate"));
    let mut review=r.incomplete()||c.incomplete();
    if let Some(s)=signal{
        review|=trace_text(out,&bg,s,limits,"BEFORE");
        review|=trace_text(out,&ag,s,limits,"AFTER");
    }
    Ok(review)
}

/// The manifest is an in-memory snapshot; no write is performed. Selected
/// revision(s) are read first and analyzed from those same observed bytes.
pub fn build(p:&Project, manifest:&Path, request:&Request)->Result<Report,String>{
    p.encode().map_err(|e|e.to_string())?;
    if request.limits.nodes==0||request.limits.nodes>5000||request.limits.depth>20{return Err("Invalid analysis limits".into());}
    let selected=select_ids(p,&request.selection)?;
    let base=manifest.parent().ok_or("Manifest has no parent directory")?;
    let mut budget=MAX_TOTAL_BYTES;
    let mut rows=BTreeMap::new();let mut data=BTreeMap::new();
    // Prefer explicitly selected snapshots when an overview exceeds its bounds.
    for (i,r) in selected.iter().filter_map(|id|p.revision(*id)).chain(p.revisions.iter().filter(|r|!selected.contains(&r.id))).enumerate(){
        let (row,bytes)=row(r,base,&mut budget,i<MAX_REVISIONS);
        if selected.contains(&r.id) && matches!(row.status,Status::Match|Status::Unrecorded){
            if let Some(b)=bytes{data.insert(r.id,b);}
        }
        rows.insert(r.id,row);
    }
    let rows:Vec<Row>=p.revisions.iter().filter_map(|r|rows.remove(&r.id)).collect();
    let mut counts=BTreeMap::new();
    let mut duplicates=BTreeMap::<(u64,u64),Vec<u64>>::new();
    for r in &rows{
        *counts.entry(r.status).or_insert(0)+=1;
        if let Some(f)=r.observed{duplicates.entry((f.bytes,f.fnv1a64)).or_default().push(r.id);}
    }
    let duplicate_groups=duplicates.values().filter(|ids|ids.len()>1).count();
    let legacy_provenance=rows.iter().filter(|r|r.origin.is_some_and(|origin|origin!=FingerprintOrigin::Registered)).count();
    let revision_map:BTreeMap<_,_>=p.revisions.iter().map(|r|(r.id,r)).collect();
    let mut by_robot=BTreeMap::<u64,Vec<&Row>>::new();
    for row in &rows{by_robot.entry(row.robot).or_default().push(row);}
    let now=SystemTime::now().duration_since(UNIX_EPOCH).map(|d|d.as_secs()).ok();
    let mut out=String::new();
    let _=writeln!(out,"CIOPRG WORKSPACE REPORT v1 | static offline engineering review\nProject: {:?}\nManifest: {:?}\nGenerated UTC unix seconds: {:?}\nUnsaved manifest snapshot: {}\nSelection: {:?}\nProfile: YRC1000 model (controller fields are metadata only)\nLimits: {} revisions / {} bytes admitted; analysis per listing {} bytes / {} lines; depth={} nodes={}\nFingerprint: raw LST bytes + FNV-1a64; non-cryptographic; DAT/NAM/sidecars excluded. Not an execution, equivalence or safety proof.",
        p.title,manifest,now,request.unsaved,request.selection,MAX_REVISIONS,MAX_TOTAL_BYTES,MAX_ANALYSIS_BYTES,MAX_ANALYSIS_LINES,request.limits.depth,request.limits.nodes);
    let _=writeln!(out,"\nOverview: robots={} revisions={} duplicate fingerprint groups={} legacy provenance={} counts={counts:?}",p.robots.len(),rows.len(),duplicate_groups,legacy_provenance);
    for robot in &p.robots{
        let _=writeln!(out,"\nRobot #{} {:?} controller={:?}",robot.id,robot.name,robot.controller);
        for row in by_robot.get(&robot.id).into_iter().flatten(){
            let r=revision_map[&row.id];
            let _=writeln!(out,"  Revision #{} {:?} {} path={:?} resolved={:?}\n    expected={} origin={} observed={} note={:?} detail={:?}",
                row.id,row.label,row.status.label(),row.path,row.resolved,r.fingerprint.map_or("-".into(),Fingerprint::display),
                r.fingerprint_origin.map_or("-",|o|o.label()),row.observed.map_or("-".into(),Fingerprint::display),r.note,row.detail);
        }
    }
    for ((bytes,hash),ids) in duplicates.iter().filter(|(_,ids)|ids.len()>1){
        let _=writeln!(out,"Observed duplicate fingerprint (not proof of identity): {bytes} B {hash:016x} revisions={ids:?}");
    }
    let selected_unverified=rows.iter().any(|r|selected.contains(&r.id)&&(r.status!=Status::Match||r.origin!=Some(FingerprintOrigin::Registered)));
    if legacy_provenance>0{let _=writeln!(out,"WARNING: Legacy provenance records current observed bytes, not the historical backup.");}
    if rows.is_empty(){let _=writeln!(out,"WARNING: No registered revisions.");}
    let mut review=request.unsaved||rows.is_empty()||legacy_provenance>0||rows.iter().any(|r|r.status.needs_review());
    let analysis:Result<bool,String>= (||match &request.selection{
        Selection::Overview=>Ok(false),
        Selection::Revision{id,signal}=>{
            let b=data.get(id).ok_or("Selected revision unavailable or changed")?;
            let program=parse_snapshot(b)?;
            let graph=Graph::build(&program,Profile::Yrc1000);
            let incomplete=trace_text(&mut out,&graph,signal,request.limits,&format!("revision #{id}"));
            // Empty/partially parsed source must not be reported as complete.
            for w in &program.warnings{let _=writeln!(out,"Parser warning: {w:?}");}
            Ok(incomplete||!program.warnings.is_empty())
        }
        Selection::Pair{before,after,signal}=>{
            let b=parse_snapshot(data.get(before).ok_or("Baseline unavailable or changed")?)?;
            let a=parse_snapshot(data.get(after).ok_or("Candidate unavailable or changed")?)?;
            let _=writeln!(out,"\nAnalysis pair: baseline #{before}; candidate #{after} (network locations local to each snapshot)");
            pair_text(&mut out,&b,&a,signal.as_deref(),request.limits)
        }
    })();
    let analysis_status=match analysis{
        Ok(incomplete)=>{let incomplete=incomplete||selected_unverified;review|=incomplete;if selected.is_empty(){"NOT REQUESTED".into()}else if incomplete{"REVIEW REQUIRED".into()}else{"WITHIN MODEL AND BOUNDS".into()}},
        Err(e)=>{review=true;format!("NOT AVAILABLE: {e}")}
    };
    let _=writeln!(out,"\nAnalysis: {analysis_status}\nProject status: {}\nPoint-in-time observations; external files may change after generation. No automatic engineering approval.",if review{"REVIEW REQUIRED"}else{"OBSERVED WITHIN CHECKS"});
    let analysis_summary=out.lines().filter(|line|line.starts_with("COMPARE: ")||line.starts_with("Scope (comparison row indices")||line.starts_with("TRACE ")&&line.contains("direction=Both")).map(str::to_owned).collect();
    Ok(Report{rows,robot_count:p.robots.len(),counts,duplicate_groups,legacy_provenance,analysis_status,analysis_summary,review_required:review,text:out})
}
