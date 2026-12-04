use super::catalog::{self,Page};
use crate::{document::{Document,Network,source_rows},ladder::Selection};
pub fn resolve(doc:Option<&Document>,selected:Option<Network>,line:Option<usize>,picked:Option<&Selection>,signal:bool,search:bool)->(Page,Option<usize>){
    if search{return(Page::Topic("search"),None);}
    if signal{return(Page::Topic("addresses"),None);}
    let picked=picked.filter(|p|Some(p.network)==selected);
    if let Some(p)=picked{
        if let Some(op)=&p.op{
            // GRP parameter indices refer to the combined graphical block.
            return(catalog::instruction(op),p.parameter);
        }
    }
    if let Some(instr)=doc.zip(selected).and_then(|(d,k)|d.rung(k)).and_then(|r|source_rows(r).into_iter().find(|i|Some(i.line)==line.or(picked.and_then(|p|p.line)))){
        return(catalog::instruction(&instr.op),None);
    }
    if picked.is_some(){return(Page::Topic("contacts"),None);}
    (Page::Topic("home"),None)
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn context_priority(){assert_eq!(resolve(None,None,None,None,false,true).0,Page::Topic("search"));assert_eq!(resolve(None,None,None,None,true,false).0,Page::Topic("addresses"));assert_eq!(resolve(None,None,None,None,false,false).0,Page::Topic("home"));}
    #[test]fn source_context_uses_opcode(){let d=Document::open(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/demo.lst")).unwrap();let k=d.first().unwrap();let i=source_rows(d.rung(k).unwrap())[0];assert_eq!(resolve(Some(&d),Some(k),Some(i.line),None,false,false).0,catalog::instruction(&i.op));}
}
