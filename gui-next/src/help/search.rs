use super::catalog::{self,Page};
use cioprg_ladder::instr;
pub struct Item{pub page:Page,pub title:String,pub group:String,hay:String}
pub fn items(en:bool)->Vec<Item>{
    let mut rows=Vec::new();
    for a in catalog::ARTICLES{
        rows.push(Item{page:Page::Topic(a.id),title:if en{a.en}else{a.ru}.into(),group:if en{"Guide"}else{"Руководство"}.into(),hay:format!("{} {} {} {} {}",a.id,a.ru,a.en,a.body_ru,a.body_en).to_lowercase()});
    }
    for i in instr::all(){
        let params=i.params.iter().map(|p|format!("{} {:?} {}",p.name,p.role,p.types)).collect::<Vec<_>>().join(" ");
        rows.push(Item{page:Page::Instruction(i.op.into()),title:instruction_title(i.op,if en{i.title_en}else{i.title}),group:catalog::group(i,en).into(),hay:format!("{} {} {} {} {} {} {} {} {}",i.op,i.title,i.title_en,i.format,i.func,i.func_en,params,i.notes.join(" "),i.source).to_lowercase()});
    }
    for (code,ru,eng) in catalog::DIAGS{
        rows.push(Item{page:Page::Diagnostic((*code).into()),title:(*code).into(),group:if en{"Diagnostics"}else{"Диагностика"}.into(),hay:format!("{code} {ru} {eng}").to_lowercase()});
    }
    rows
}
fn instruction_title(op:&str,title:&str)->String{
    // Catalog titles already start with the mnemonic (e.g. TMR — ...).
    let trimmed=title.trim();
    if trimmed.eq_ignore_ascii_case(op)||trimmed.strip_prefix(op).is_some_and(|rest|rest.starts_with(' ')||rest.starts_with('—')||rest.starts_with('–')||rest.starts_with(':')){
        trimmed.into()
    }else{format!("{op} · {trimmed}")}
}
pub fn find<'a>(rows:&'a [Item],query:&str)->Vec<&'a Item>{
    let q=query.trim().to_lowercase();
    let mut out:Vec<_>=rows.iter().filter_map(|r|{
        let exact=match &r.page{Page::Instruction(s)|Page::Diagnostic(s)=>s.eq_ignore_ascii_case(&q),Page::Topic(s)=>*s==q};
        let title=r.title.to_lowercase();
        let rank=if q.is_empty(){0}else if exact{0}else if title.contains(&q){1}else if r.hay.contains(&q){2}else if q.split_whitespace().all(|s|r.hay.contains(s)){3}else{return None;};
        Some((rank,r))
    }).collect();
    out.sort_by_key(|(rank,_)|*rank);out.into_iter().map(|(_,r)|r).collect()
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn ranks_exact_and_searches_content(){let rows=items(false);assert_eq!(find(&rows,"tmr")[0].page,Page::Instruction("TMR".into()));assert_eq!(find(&rows,"PAR-END")[0].page,Page::Diagnostic("PAR-END".into()));assert!(find(&rows,"0,1 с").iter().any(|r|r.page==Page::Instruction("TMR".into())));assert!(find(&rows,"write:").iter().any(|r|r.page==Page::Topic("search")));assert!(find(&rows,"M021").iter().any(|r|r.page==Page::Topic("addresses")));assert!(find(&rows,"GOUT").iter().any(|r|r.page==Page::Instruction("GRP".into())));}
    #[test]fn title_does_not_repeat_opcode(){assert_eq!(instruction_title("TMR","TMR — timer"),"TMR — timer");assert_eq!(instruction_title("STR","Store"),"STR · Store");}
    #[test]fn coverage_and_unique_pages(){let rows=items(true);assert_eq!(rows.len(),catalog::ARTICLES.len()+instr::all().len()+catalog::DIAGS.len());for(i,r)in rows.iter().enumerate(){assert!(!rows[..i].iter().any(|x|x.page==r.page));}}
}
