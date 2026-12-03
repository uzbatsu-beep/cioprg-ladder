use cioprg_ladder::{model::{Out, Program, Rung}, search, signals::Index};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Network {
    pub section: usize,
    pub offset: usize,
}
pub struct Document {
    pub path: PathBuf,
    pub program: Program,
    pub index: Index,
    pub rows: Vec<Vec<(Network, String)>>,
    pub geometry: crate::ladder::Cache,
}
impl Document {
    pub fn open(path: &Path) -> std::io::Result<Self> {
        let program = cioprg_ladder::load(path)?;
        let index = Index::build(&program);
        let rows = program.sections.iter().enumerate().map(|(section, s)| {
            s.rungs.iter().enumerate().map(|(offset, rung)| {
                let suffix = match &rung.out {
                    Out::Coil { bit, .. } => bit.raw.clone(),
                    Out::Func { args, .. } => args.join(", "),
                };
                (Network {section, offset}, format!("{:>3}  {:<8} {}", rung.index, rung.out.op(), suffix))
            }).collect()
        }).collect();
        let geometry = crate::ladder::Cache::new(&program);
        Ok(Self {path: path.to_owned(), program, index, rows, geometry})
    }
    pub fn first(&self) -> Option<Network> {
        self.rows.iter().find_map(|r| r.first().map(|v| v.0))
    }
    pub fn rung(&self, key: Network) -> Option<&Rung> {
        self.program.sections.get(key.section)?.rungs.get(key.offset)
    }
    pub fn hit_network(&self, h: &search::Hit) -> Option<Network> {
        self.program.sections.get(h.section)?.rungs.iter().position(|r| r.index == h.rung_index)
            .map(|offset| Network {section: h.section, offset})
    }
    pub fn search(&self, query: &str) -> Vec<search::Hit> {
        search::run(&self.program, &self.index, query)
    }
    pub fn file_name(&self) -> String {
        self.path.file_name().unwrap_or(self.path.as_os_str()).to_string_lossy().into_owned()
    }
    pub fn warning_count(&self) -> usize {
        self.program.warnings.len() + self.index.warnings.len()
    }
}
pub fn source_rows(rung: &Rung) -> Vec<&cioprg_ladder::model::Instr> {
    let mut rows: Vec<_> = rung.instrs.iter().chain(rung.condition_instrs.iter()).collect();
    rows.sort_by_key(|r| r.line);
    rows.dedup_by_key(|r| r.line);
    rows
}
#[cfg(test)]
mod tests {
    use super::*;
    fn demo() -> Document {
        Document::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/demo.lst")).unwrap()
    }
    #[test]
    fn load_and_navigate_demo() {
        let d = demo();
        assert_eq!(d.program.rung_count(), 16);
        assert_eq!(d.program.instr_count(), 41);
        let key = d.first().unwrap();
        assert_eq!(d.rung(key).unwrap().index, 1);
        assert!(d.rung(Network{section:usize::MAX,offset:0}).is_none());
        for h in d.search("addr:#20010") {
            let r = d.rung(d.hit_network(&h).unwrap()).unwrap();
            assert!(source_rows(r).iter().any(|i|i.line == h.line));
        }
    }
    #[test]
    fn nonexistent_file_is_an_error() {
        assert!(Document::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("missing-fixture.lst")).is_err());
    }
}
