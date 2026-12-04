//! Local, read-only STAB-01F report. This is an invariant check, not a
//! controller emulator or proof of equivalence to the original robot.
use crate::{document::{Document,Network,source_rows},engineering};
use cioprg_ladder::{check,selftest,instr::Role,search::HitKind};
use std::{collections::{BTreeMap,BTreeSet},fmt::Write,path::Path,time::Instant};

pub struct Report{pub text:String,pub passed:bool}
pub fn inspect(path:&Path)->std::io::Result<Report>{
    let before=std::fs::read(path)?;
    let started=Instant::now();
    let doc=Document::open(path)?;
    let load_ms=started.elapsed().as_secs_f64()*1000.0;
    let mut report=inspect_document(&doc,load_ms);
    if std::fs::read(path)?!=before{
        report.passed=false;
        report.text.push_str("\nFAIL: input file changed while being inspected\n");
    }
    Ok(report)
}
fn inspect_document(doc:&Document,load_ms:f64)->Report{
    let p=&doc.program;
    let mut text=String::new();
    let mut issues=Vec::new();
    let _=writeln!(text,"cioprg-ladder NEXT {}\nSTAB-01F — local invariant report\nFile: {}\nLoad + index + cache: {:.2} ms\n",env!("CARGO_PKG_VERSION"),doc.file_name(),load_ms);
    let stats=check::stats(p);
    let _=writeln!(text,"Networks: {}\nInstructions: {}\nSignals: {} (bit={}, word={}, register={})\nContacts: {} (NC={})\nCoils: {}\nBlocks: {}",stats.rungs,stats.instrs,stats.signals,stats.bits,stats.words,stats.registers,stats.contacts,stats.negated_contacts,stats.coils,stats.funcs);
    for sec in &p.sections{let _=writeln!(text,"Section {}: networks={}, messages={}",sec.title,sec.rungs.len(),sec.messages.len());}
    let _=writeln!(text,"\nOpcodes:");for(op,count)in &stats.opcodes{let _=writeln!(text,"  {op}: {count}");}
    let rt=check::roundtrip(p);
    let _=writeln!(text,"\nNormalized instruction coverage: {}/{}; {}",rt.actual,rt.expected,if rt.ok(){"PASS"}else{"FAIL"});
    if !rt.ok(){issues.push("normalized instruction sequence differs".to_owned());}
    if p.rung_count()==0{issues.push("no ladder networks".into());}
    let expected=p.rungs().map(|r|r.conditions().count()).sum::<usize>().saturating_mul(32);
    match selftest::run(p,32){
        Ok(n)=>{
            let _=writeln!(text,"Boolean replay: {n}/{expected}; {}",if n==expected&&n>0{"PASS"}else if expected==0{"NOT APPLICABLE"}else{"FAIL"});
            if n!=expected{issues.push("boolean replay coverage mismatch".into());}
        }
        Err(e)=>{issues.push(format!("boolean replay failed: {} finding(s)",e.len()));for msg in e{let _=writeln!(text,"  {msg}");}}
    }
    let boundary=check::stateful_boundaries(p);
    let _=writeln!(text,"Stateful source boundaries: {} checked; {} findings",boundary.checked,boundary.findings.len());
    issues.extend(boundary.findings);
    let effects=cioprg_ladder::signals::implicit_arithmetic_writes(p);
    let _=writeln!(text,"YRC1000 arithmetic flag effects: {} (separate from explicit XREF; model-specific)",effects.len());
    let mut lines=BTreeMap::new();
    let mut global=0;
    for (section,sec) in p.sections.iter().enumerate(){
        for(offset,rung)in sec.rungs.iter().enumerate(){
            global+=1;
            let key=Network{section,offset};
            lines.insert(global,(key,rung.index,source_rows(rung).iter().map(|i|i.line).collect::<BTreeSet<_>>()));
        }
    }
    let mut uses=0;let mut invalid=0;let mut parity_fail=0;
    // All uses, including covered bits and restored conditions, must point at
    // an actual source line of the corresponding network.
    for s in doc.index.iter(){
        uses+=s.uses.len();
        for u in &s.uses{
            if !lines.get(&u.rung).is_some_and(|(key,index,rows)|key.section==u.section&&*index==u.rung_index&&rows.contains(&u.line)){invalid+=1;}
        }
        let addr=engineering::display_address(&s.addr,s.kind);
        let hits=doc.search(&format!("addr:{addr}"));
        let reads=hits.iter().filter(|h|matches!(h.kind,HitKind::Read|HitKind::ReadWrite)).count();
        let writes=hits.iter().filter(|h|matches!(h.kind,HitKind::Write|HitKind::ReadWrite)).count();
        // Compare the exact occurrence multiset, not just aggregate counts.
        let mut expected:Vec<_>=s.uses.iter().map(|u|(u.rung,u.line,match u.role{Role::Read=>0,Role::Write=>1,Role::ReadWrite=>2})).collect();
        let mut actual:Vec<_>=hits.iter().map(|h|(h.rung,h.line,match h.kind{HitKind::Read=>0,HitKind::Write=>1,HitKind::ReadWrite=>2,_=>3})).collect();
        expected.sort_unstable();actual.sort_unstable();
        if expected!=actual||reads!=s.reads()||writes!=s.writes(){parity_fail+=1;}
    }
    let _=writeln!(text,"Indexed uses: {uses}; invalid source references: {invalid}\nAddress query parity failures: {parity_fail}");
    if invalid>0{issues.push(format!("{invalid} invalid source references"));}
    if parity_fail>0{issues.push(format!("{parity_fail} signal search mismatches"));}
    let geo=doc.geometry.audit(p);
    let _=writeln!(text,"Geometry: networks={}, primitives={}, invalid={}, ambiguous provenance={}\nViewport at 600 points: max visible networks={}",geo.networks,geo.primitives,geo.invalid,geo.ambiguous,geo.max_visible);
    if geo.invalid>0||geo.networks!=stats.rungs{issues.push("geometry invariant failed".into());}
    let bound=lines.values().filter(|(key,_,_)|doc.bound_note(*key).is_some()).count();
    let _=writeln!(text,"Names: {}; network notes bound: {bound}/{}; total notes: {}",doc.names.len(),doc.notes.network_count(),doc.notes.len());
    let _=writeln!(text,"Effective name sources: {}",engineering::name_summary(&doc.names));
    if let Some(e)=&doc.notes_error{issues.push(e.clone());}
    for e in &doc.name_errors{issues.push(e.clone());}
    for w in p.warnings.iter().chain(doc.index.warnings.iter()){let _=writeln!(text,"WARNING: {w}");}
    let warnings=doc.warning_count();
    let _=writeln!(text,"\nWarnings: {warnings}; structural/data findings: {}",issues.len());
    for issue in &issues{let _=writeln!(text,"FAIL: {issue}");}
    let passed=issues.is_empty()&&warnings==0;
    let _=writeln!(text,"Automatic invariant status: {}\nManual comparison with YASKAWA editor, visual rendering and timings on target Windows: NOT TESTED\nAmbiguous provenance and unbound comments require manual review; report is not safety certification.",if passed{"PASS"}else{"REVIEW REQUIRED"});
    Report{text,passed}
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn bundled_samples_have_consistent_reference_and_geometry(){
        for name in ["demo.lst","timer.lst","messages.lst"]{
            let path=Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples").join(name);
            let report=inspect(&path).unwrap();
            assert!(report.text.contains("invalid source references: 0"),"{}",report.text);
            assert!(report.text.contains("Address query parity failures: 0"),"{}",report.text);
            assert!(report.text.contains("invalid=0"),"{}",report.text);
            assert!(report.text.contains("NOT TESTED"));
        }
    }
    #[test]
    fn empty_document_never_passes(){
        let doc=Document::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/demo.lst")).unwrap();
        let mut doc=doc;doc.program.sections.clear();
        let report=inspect_document(&doc,0.0);
        assert!(!report.passed);
    }
}
