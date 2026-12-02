//! Пользовательские комментарии к строкам (network) и сигналам.
//!
//! Комментарии хранятся рядом с CIO-файлом: `<файл>.notes.tsv`. Формат простой
//! и правится вручную:
//!
//! ```text
//! net<TAB>0:12<TAB>проверка захвата
//! sig<TAB>70025<TAB>разрешение цикла
//! ```

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Default, Clone)]
pub struct Notes {
    /// Ключ `секция:номер строки` → текст.
    networks: BTreeMap<String, String>,
    /// Адрес без `#` → комментарий.
    signals: BTreeMap<String, String>,
}

impl Notes {
    pub fn is_empty(&self) -> bool {
        self.networks.is_empty() && self.signals.is_empty()
    }

    fn net_key(section: usize, index: usize) -> String {
        format!("{}:{}", section, index)
    }

    pub fn network(&self, section: usize, index: usize) -> Option<&str> {
        self.networks
            .get(&Self::net_key(section, index))
            .map(|s| s.as_str())
    }

    pub fn set_network(&mut self, section: usize, index: usize, text: &str) {
        let key = Self::net_key(section, index);
        if text.trim().is_empty() {
            self.networks.remove(&key);
        } else {
            self.networks.insert(key, text.trim().to_string());
        }
    }

    pub fn signal(&self, addr: &str) -> Option<&str> {
        self.signals
            .get(&normalize(addr))
            .map(|s| s.as_str())
    }

    pub fn set_signal(&mut self, addr: &str, text: &str) {
        let key = normalize(addr);
        if text.trim().is_empty() {
            self.signals.remove(&key);
        } else {
            self.signals.insert(key, text.trim().to_string());
        }
    }

    pub fn len(&self) -> usize {
        self.networks.len() + self.signals.len()
    }

    /// Путь файла заметок для конкретного CIO.
    pub fn path_for(lst: &Path) -> PathBuf {
        PathBuf::from(format!("{}.notes.tsv", lst.display()))
    }

    pub fn load(path: &Path) -> Notes {
        let mut notes = Notes::default();
        let Ok(text) = std::fs::read_to_string(path) else {
            return notes;
        };
        for line in text.lines() {
            let mut parts = line.splitn(3, '\t');
            let (Some(kind), Some(key), Some(value)) = (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            let value = value.trim();
            if value.is_empty() {
                continue;
            }
            match kind {
                "net" => {
                    notes.networks.insert(key.trim().to_string(), value.to_string());
                }
                "sig" => {
                    notes.signals.insert(normalize(key), value.to_string());
                }
                _ => {}
            }
        }
        notes
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        let mut body = String::new();
        for (key, value) in &self.networks {
            body.push_str(&format!("net\t{}\t{}\n", key, value));
        }
        for (key, value) in &self.signals {
            body.push_str(&format!("sig\t{}\t{}\n", key, value));
        }
        std::fs::write(path, body)
    }
}

fn normalize(addr: &str) -> String {
    let t = addr.trim().trim_start_matches('#');
    let up = t.to_ascii_uppercase();
    if let Some(rest) = up.strip_prefix('M') {
        if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()) {
            let n: u64 = rest.parse().unwrap_or(0);
            return format!("M{}", n);
        }
    }
    t.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn network_and_signal_roundtrip() {
        let dir = std::env::temp_dir().join("cioprg-notes-test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("x.notes.tsv");
        let mut notes = Notes::default();
        notes.set_network(1, 12, "проверка захвата");
        notes.set_signal("#70025", "разрешение цикла");
        notes.set_signal("m010", "счётчик");
        notes.save(&path).unwrap();

        let back = Notes::load(&path);
        assert_eq!(back.network(1, 12), Some("проверка захвата"));
        assert_eq!(back.network(1, 13), None);
        assert_eq!(back.signal("70025"), Some("разрешение цикла"));
        assert_eq!(back.signal("M10"), Some("счётчик"));
        assert_eq!(back.len(), 3);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn empty_text_removes_note() {
        let mut notes = Notes::default();
        notes.set_network(0, 1, "x");
        notes.set_network(0, 1, "   ");
        assert_eq!(notes.network(0, 1), None);
        assert!(notes.is_empty());
    }

    #[test]
    fn notes_path_is_next_to_cio() {
        let p = Notes::path_for(Path::new(r"C:\x\CIOPRG6.LST"));
        assert!(p.to_string_lossy().ends_with("CIOPRG6.LST.notes.tsv"));
    }
}
