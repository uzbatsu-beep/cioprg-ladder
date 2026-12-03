//! Импорт имён сигналов из файла имён Yaskawa (`.NAM`).
//!
//! Формат описан в руководстве Ladder Editor 32 for YRC1000, раздел 27.3
//! «Name File Format»:
//!
//! ```text
//! //TYPE:ARCWELD           : имя блока (лестницы)
//! ///11280                 : базовый номер реле
//! short,long              : имя реле 11280
//! short,long              : имя реле 11281
//! ...                     : всего восемь строк на блок
//! //REGISTER               : секция регистров
//! M209=short,long         : имя регистра
//! ```
//!
//! Короткое имя — до 8 символов, длинное — до 60.

use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameEntry {
    pub short: String,
    pub long: String,
    /// Файл-источник имени (IONAME.DAT, IOMNAME.DAT, *.nam).
    pub source: String,
    /// Приоритет источника: чем больше, тем важнее.
    pub priority: u8,
}

#[derive(Debug, Default, Clone)]
pub struct Names {
    map: BTreeMap<String, NameEntry>,
    /// Имя блока из `//TYPE:` (например, `ARCWELD`).
    pub ladder_type: String,
}

impl Names {
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn get(&self, addr: &str) -> Option<&NameEntry> {
        self.map.get(&normalize(addr))
    }

    pub fn short(&self, addr: &str) -> Option<&str> {
        self.get(addr)
            .map(|e| e.short.as_str())
            .filter(|s| !s.is_empty())
    }

    pub fn long(&self, addr: &str) -> Option<&str> {
        self.get(addr)
            .map(|e| e.long.as_str())
            .filter(|s| !s.is_empty())
    }

    pub fn iter(&self) -> impl Iterator<Item = (&String, &NameEntry)> {
        self.map.iter()
    }

    pub fn insert(&mut self, addr: &str, short: &str, long: &str) {
        if short.is_empty() && long.is_empty() {
            return;
        }
        self.map.insert(
            normalize(addr),
            NameEntry {
                short: short.trim().to_string(),
                long: long.trim().to_string(),
                source: String::new(),
                priority: 0,
            },
        );
    }

    /// Разобрать файл имён.
    ///
    /// Нумерация внутри блока `///<номер>` идёт по строкам: пустая строка или
    /// строка из одного `,` означает «имени нет», но номер адреса не сдвигает.
    pub fn parse(text: &str) -> Names {
        let mut names = Names::default();
        let mut block_base: Option<u64> = None;
        let mut block_index: u64 = 0;
        let mut in_registers = false;

        for raw in text.lines() {
            let line = raw.trim_end_matches('\r').trim();

            if let Some(rest) = line.strip_prefix("//TYPE:") {
                names.ladder_type = rest.split(':').next().unwrap_or("").trim().to_string();
                block_base = None;
                in_registers = false;
                continue;
            }
            if let Some(rest) = line.strip_prefix("///") {
                let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
                block_base = digits.parse::<u64>().ok();
                block_index = 0;
                in_registers = false;
                continue;
            }
            if line.to_ascii_uppercase().starts_with("//REGISTER") {
                block_base = None;
                in_registers = true;
                continue;
            }
            if line.starts_with("//") {
                continue;
            }

            if in_registers {
                let Some((left, right)) = line.split_once('=') else {
                    continue;
                };
                let addr = left.trim();
                if !addr.to_ascii_uppercase().starts_with('M') {
                    continue;
                }
                let (short, long) = split_names(right);
                names.insert(addr, &short, &long);
                continue;
            }

            if let Some(base) = block_base {
                let (short, long) = split_names(line);
                if let Some(addr) = base.checked_add(block_index).filter(|_| block_index < 8) {
                    names.insert(&addr.to_string(), &short, &long);
                }
                block_index = block_index.saturating_add(1);
            }
        }
        names
    }


    /// Файл `IONAME.DAT`: секции `//IN` и `//OUT`, по четыре имени в строке.
    ///
    /// Нумерация — с нуля внутри секции; адрес считается по раскладке Yaskawa
    /// (00010-00017, 00020-00027, ...): `addr = base + (i / 8) * 10 + (i % 8)`,
    /// где base = 0 для входов (0xxxx) и 1 для выходов (1xxxx).
    pub fn parse_ioname(text: &str) -> Names {
        let mut names = Names::default();
        let mut base: Option<u64> = None;
        let mut index: u64 = 0;
        for raw in text.lines() {
            let line = raw.trim_end_matches('\r');
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if trimmed.eq_ignore_ascii_case("//IN") {
                base = Some(0);
                index = 0;
                continue;
            }
            if trimmed.eq_ignore_ascii_case("//OUT") {
                base = Some(1);
                index = 0;
                continue;
            }
            if trimmed.starts_with('/') {
                base = None;
                continue;
            }
            let Some(b) = base else { continue };
            let mut fields = line.split(',');
            for _ in 0..4 {
                let field = fields.next().unwrap_or("").trim();
                if !field.is_empty() {
                    let addr = format!(
                        "{:05}",
                        b * 10000 + 10 + (index / 8) * 10 + (index % 8)
                    );
                    names.insert(&addr, field, "");
                }
                index += 1;
            }
        }
        names
    }

    /// Файл `IOMNAME.DAT`: по одному имени в строке, начиная с M0.
    pub fn parse_iomname(text: &str) -> Names {
        let mut names = Names::default();
        let mut index: u64 = 0;
        for raw in text.lines() {
            let line = raw.trim_end_matches('\r').trim();
            if line.starts_with("//") {
                // //NAME — начало секции имён
                index = 0;
                continue;
            }
            if line.starts_with('/') {
                continue;
            }
            if !line.is_empty() {
                names.insert(&format!("M{:03}", index), line, "");
            }
            index += 1;
        }
        names
    }

    /// Определить формат по заголовку файла и разобрать.
    pub fn parse_auto(text: &str) -> Names {
        let head = text
            .lines()
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_uppercase();
        if head.starts_with("/IONAME") {
            Names::parse_ioname(text)
        } else if head.starts_with("/IOM") {
            Names::parse_iomname(text)
        } else {
            Names::parse(text)
        }
    }

    pub fn load(path: &Path) -> std::io::Result<Names> {
        let bytes = std::fs::read(path)?;
        let text = std::str::from_utf8(&bytes).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        Ok(Names::parse_auto(text.trim_start_matches('\u{feff}')))
    }

    /// Загрузить файл и пометить все имена источником/приоритетом.
    pub fn load_with(path: &Path, priority: u8) -> std::io::Result<Names> {
        let mut names = Names::load(path)?;
        let source = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        for entry in names.map.values_mut() {
            entry.source = source.clone();
            entry.priority = priority;
        }
        Ok(names)
    }

    /// Объединить справочники: имя с более высоким приоритетом побеждает.
    pub fn merge(&mut self, other: &Names) {
        for (addr, entry) in &other.map {
            match self.map.get(addr) {
                Some(existing) if existing.priority >= entry.priority => {}
                _ => {
                    self.map.insert(addr.clone(), entry.clone());
                }
            }
        }
    }

    pub fn source_of(&self, addr: &str) -> Option<&str> {
        self.get(addr)
            .map(|e| e.source.as_str())
            .filter(|s| !s.is_empty())
    }
}

use std::path::Path;

/// `short,long` → пара; длинное имя может содержать запятые.
fn split_names(line: &str) -> (String, String) {
    let line = line.trim();
    if line.is_empty() {
        return (String::new(), String::new());
    }
    match line.split_once(',') {
        Some((short, long)) => (short.trim().to_string(), long.trim().to_string()),
        None => (line.to_string(), String::new()),
    }
}

/// `#70025` и `70025` — один адрес; `m010` и `M010` — тоже.
fn normalize(addr: &str) -> String {
    crate::signals::normalize(addr)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
//TYPE:ARCWELD
///11280
ssssssss,LLLLLLLL
aaaaaaaa,BBBBBBBB
,
Arestart,arc off restart processing memory reset
Restart,restart processing reset
Inching,inching
Retract,retract
,spare
///20010
,External start
,
,Call master job
//REGISTER
M209=ssssssss,LLLLLLLLLL
M210=Aconfirm relay sticking,
";

    #[test]
    fn relay_blocks_do_not_overflow_or_spill_into_next_byte(){
        let n=Names::parse("///18446744073709551615\nA\nB\n///11280\nA\nB\nC\nD\nE\nF\nG\nH\nBAD\n");
        assert_eq!(n.short("11287"),Some("H"));
        assert!(n.short("11288").is_none());
    }

    #[test]
    fn parses_relay_block() {
        let n = Names::parse(SAMPLE);
        assert_eq!(n.ladder_type, "ARCWELD");
        assert_eq!(n.short("11280"), Some("ssssssss"));
        assert_eq!(n.long("11281"), Some("BBBBBBBB"));
        assert_eq!(n.short("#11283"), Some("Arestart"));
        assert_eq!(n.long("11283"), Some("arc off restart processing memory reset"));
        assert_eq!(n.short("11286"), Some("Retract"));
        assert_eq!(n.short("11287"), None);
    }

    #[test]
    fn empty_lines_keep_numbering() {
        let n = Names::parse(SAMPLE);
        // 11282 — строка "," → имени нет, но нумерация не сдвигается
        assert_eq!(n.short("11282"), None);
        assert_eq!(n.short("11284"), Some("Restart"));
    }

    #[test]
    fn parses_second_block_and_registers() {
        let n = Names::parse(SAMPLE);
        assert_eq!(n.short("20010"), None);
        assert_eq!(n.long("20010"), Some("External start"));
        assert_eq!(n.short("20011"), None);
        assert_eq!(n.long("20012"), Some("Call master job"));
        assert_eq!(n.short("M209"), Some("ssssssss"));
        assert_eq!(n.short("m210"), Some("Aconfirm relay sticking"));
        assert_eq!(n.long("M210"), None);
    }

    #[test]
    fn total_entries() {
        let n = Names::parse(SAMPLE);
        assert_eq!(n.len(), 11); // 7 реле в первом блоке + 2 во втором + 2 регистра
    }

    #[test]
    fn parses_ioname_four_per_line() {
        let text = "/IONAME\n//IN\nA,B,C,D\nE,F,,H\n//OUT\nO1,O2,O3,O4\n";
        let n = Names::parse_auto(text);
        assert_eq!(n.short("00010"), Some("A"));
        assert_eq!(n.short("00013"), Some("D"));
        assert_eq!(n.short("00014"), Some("E")); // пятое имя в секции → 00014
        assert_eq!(n.short("00017"), Some("H"));
        assert_eq!(n.short("10010"), Some("O1"));
        assert_eq!(n.short("10013"), Some("O4"));
    }

    #[test]
    fn parses_iomname_line_per_register() {
        let text = "/IOMMAME\n//NAME\n\n\n\n\n\nChisloMestOstyv\nAdresOstyvaniya\n";
        let n = Names::parse_auto(text);
        assert_eq!(n.short("M5"), Some("ChisloMestOstyv"));
        assert_eq!(n.short("M6"), Some("AdresOstyvaniya"));
        assert_eq!(n.short("M0"), None);
    }
}
