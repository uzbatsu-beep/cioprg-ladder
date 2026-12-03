//! UTF-8 sidecar comments; legacy net/sig and escaped v2 records.
use std::{collections::BTreeMap, fs, io::{self, Write}, path::{Path, PathBuf}, sync::atomic::{AtomicU64, Ordering}};

#[derive(Debug, Default, Clone)]
pub struct Notes {
    networks: BTreeMap<String, String>,
    bindings: BTreeMap<String, String>,
    signals: BTreeMap<String, String>,
    baseline: Option<Vec<u8>>,
}
fn invalid(line: usize) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("Некорректная запись комментариев, строка {line}"))
}
fn escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\t', "\\t").replace('\r', "\\r").replace('\n', "\\n")
}
fn unescape(s: &str, line: usize) -> io::Result<String> {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' { out.push(c); continue; }
        out.push(match chars.next() {
            Some('\\') => '\\', Some('t') => '\t', Some('r') => '\r', Some('n') => '\n',
            _ => return Err(invalid(line)),
        });
    }
    Ok(out)
}
fn read_optional(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(b) => Ok(Some(b)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}
impl Notes {
    pub fn is_empty(&self) -> bool { self.len() == 0 }
    fn key(section: usize, index: usize) -> String { format!("{section}:{index}") }
    pub fn network(&self, section: usize, index: usize) -> Option<&str> {
        self.networks.get(&Self::key(section, index)).map(String::as_str)
    }
    pub fn network_for(&self, section: usize, index: usize, binding: &str) -> Option<&str> {
        let key = Self::key(section, index);
        if self.bindings.get(&key).is_some_and(|v| v == binding) {
            self.networks.get(&key).map(String::as_str)
        } else { None }
    }
    pub fn network_count(&self) -> usize { self.networks.len() }
    pub fn set_network(&mut self, section: usize, index: usize, text: &str) {
        let key = Self::key(section, index);
        self.bindings.remove(&key);
        if text.trim().is_empty() { self.networks.remove(&key); }
        else { self.networks.insert(key, text.replace("\r\n", "\n")); }
    }
    pub fn set_bound_network(&mut self, section: usize, index: usize, binding: &str, text: &str) {
        self.set_network(section, index, text);
        if !text.trim().is_empty() { self.bindings.insert(Self::key(section, index), binding.to_string()); }
    }
    pub fn signal(&self, addr: &str) -> Option<&str> {
        self.signals.get(&crate::signals::normalize(addr)).map(String::as_str)
    }
    pub fn set_signal(&mut self, addr: &str, text: &str) {
        let key = crate::signals::normalize(addr);
        if text.trim().is_empty() { self.signals.remove(&key); }
        else { self.signals.insert(key, text.replace("\r\n", "\n")); }
    }
    pub fn len(&self) -> usize { self.networks.len() + self.signals.len() }
    pub fn path_for(lst: &Path) -> PathBuf {
        let mut path = lst.as_os_str().to_os_string();
        path.push(".notes.tsv");
        PathBuf::from(path)
    }
    pub fn load(path: &Path) -> io::Result<Self> {
        let mut notes = Self::default();
        let Some(bytes) = read_optional(path)? else { return Ok(notes); };
        let text = std::str::from_utf8(&bytes).map_err(|_| invalid(1))?;
        for (i, line) in text.trim_start_matches('\u{feff}').lines().enumerate() {
            let n = i + 1;
            if line.is_empty() || line == "# cioprg-notes v2" { continue; }
            let mut fields = line.splitn(3, '\t');
            let (Some(kind), Some(key), Some(rest)) = (fields.next(), fields.next(), fields.next()) else { return Err(invalid(n)); };
            match kind {
                "net" | "net2" | "net0" => {
                    let (a, b) = key.split_once(':').ok_or_else(|| invalid(n))?;
                    let section: usize = a.parse().map_err(|_| invalid(n))?;
                    let index: usize = b.parse().map_err(|_| invalid(n))?;
                    if index == 0 || notes.networks.contains_key(&Self::key(section,index)) { return Err(invalid(n)); }
                    if kind == "net2" {
                        let (binding, value) = rest.split_once('\t').ok_or_else(|| invalid(n))?;
                        let binding = unescape(binding, n)?;
                        let value = unescape(value, n)?;
                        if binding.is_empty() || value.trim().is_empty() || value.contains('\0') { return Err(invalid(n)); }
                        notes.set_bound_network(section, index, &binding, &value);
                    } else {
                        let value = if kind == "net0" { unescape(rest,n)? } else { rest.to_string() };
                        if value.contains('\0') { return Err(invalid(n)); }
                        notes.set_network(section,index,&value);
                    }
                }
                "sig" | "sig2" => {
                    let k = crate::signals::normalize(key);
                    if k.is_empty() || notes.signals.contains_key(&k) { return Err(invalid(n)); }
                    let value = if kind == "sig2" { unescape(rest,n)? } else { rest.to_string() };
                    if value.contains('\0') { return Err(invalid(n)); }
                    notes.set_signal(&k,&value);
                }
                _ => return Err(invalid(n)),
            }
        }
        notes.baseline = Some(bytes);
        Ok(notes)
    }
    pub fn save(&mut self, path: &Path) -> io::Result<()> {
        if read_optional(path)? != self.baseline {
            return Err(io::Error::new(io::ErrorKind::AlreadyExists, "Файл комментариев изменён извне. Перечитайте CIOPRG.LST."));
        }
        let mut body = String::from("# cioprg-notes v2\n");
        for (key,value) in &self.networks {
            if let Some(binding) = self.bindings.get(key) {
                body.push_str(&format!("net2\t{key}\t{}\t{}\n",escape(binding),escape(value)));
            } else { body.push_str(&format!("net0\t{key}\t{}\n",escape(value))); }
        }
        for (key,value) in &self.signals { body.push_str(&format!("sig2\t{key}\t{}\n",escape(value))); }
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let (temp,mut file) = loop {
            let mut name = path.as_os_str().to_os_string();
            name.push(format!(".tmp-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));
            let p = PathBuf::from(name);
            match fs::OpenOptions::new().write(true).create_new(true).open(&p) {
                Ok(f) => break (p,f),
                Err(e) if e.kind()==io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        };
        let written = file.write_all(body.as_bytes()).and_then(|_| file.sync_all());
        drop(file);
        let result = written.and_then(|_| {
            if read_optional(path)? != self.baseline {
                return Err(io::Error::new(io::ErrorKind::AlreadyExists,"Файл комментариев изменён извне"));
            }
            fs::rename(&temp,path)
        });
        if result.is_err() { let _ = fs::remove_file(&temp); }
        result?;
        self.baseline = Some(body.into_bytes());
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn path() -> PathBuf {
        static NEXT: AtomicU64=AtomicU64::new(0);
        loop {
            let p=std::env::temp_dir().join(format!("cioprg-notes-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));
            match fs::create_dir(&p) {
                Ok(())=>return p.join("test.notes.tsv"),
                Err(e) if e.kind()==io::ErrorKind::AlreadyExists=>continue,
                Err(e)=>panic!("{e}"),
            }
        }
    }
    fn cleanup(p:&Path) {fs::remove_dir_all(p.parent().unwrap()).unwrap();}
    #[test]
    fn network_and_signal_roundtrip() {
        let p=path();
        let mut n=Notes::default();
        n.set_bound_network(1,12,"PART 1\n31\nSTR #10010\nOUT #20010","проверка\nзахвата\t\\");
        n.set_signal("#70025","разрешение\nцикла"); n.set_signal("m010","счётчик");
        n.save(&p).unwrap();
        let mut back=Notes::load(&p).unwrap();
        assert_eq!(back.network_for(1,12,"PART 1\n31\nSTR #10010\nOUT #20010"),Some("проверка\nзахвата\t\\"));
        assert_eq!(back.network_for(1,12,"changed"),None);
        assert_eq!(back.signal("70025"),Some("разрешение\nцикла"));
        assert_eq!(back.signal("M10"),Some("счётчик"));
        back.set_signal("M10","");back.save(&p).unwrap();
        assert_eq!(Notes::load(&p).unwrap().len(),2);cleanup(&p);
    }
    #[test]
    fn legacy_and_conflict() {
        let p=path();fs::write(&p,"net\t0:1\tстарый\\текст\nsig\t70025\tсигнал\n").unwrap();
        let mut n=Notes::load(&p).unwrap();
        assert_eq!(n.network(0,1),Some("старый\\текст"));assert_eq!(n.network_for(0,1,"anything"),None);
        n.set_signal("#70025","new");n.save(&p).unwrap();
        assert_eq!(Notes::load(&p).unwrap().network(0,1),Some("старый\\текст"));
        fs::write(&p,"corrupt").unwrap();assert!(n.save(&p).is_err());
        assert_eq!(fs::read_to_string(&p).unwrap(),"corrupt");assert!(Notes::load(&p).is_err());cleanup(&p);
    }
    #[test]
    fn empty_text_removes_note() {
        let mut n=Notes::default();n.set_network(0,1,"x");n.set_network(0,1,"  ");assert!(n.is_empty());
    }
    #[test]
    fn notes_path_is_next_to_cio() {
        assert!(Notes::path_for(Path::new(r"C:\x\CIOPRG6.LST")).to_string_lossy().ends_with("CIOPRG6.LST.notes.tsv"));
    }
}
