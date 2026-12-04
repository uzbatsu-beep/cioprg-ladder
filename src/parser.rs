//! Reads a `CIOPRG.LST` file into [`Program`].

use std::collections::HashMap;

use crate::builder;
use crate::model::{Header, Instr, Program, Section, SectionKind};

/// Parse the whole listing. Never fails: malformed lines become warnings so
/// that a damaged backup still shows whatever could be understood.
pub fn parse(text: &str) -> Program {
    let mut header = Header::default();
    let mut sections: Vec<Section> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut source_lines: Vec<(usize, String)> = Vec::new();
    let mut instrs: Vec<Vec<Instr>> = Vec::new();
    let mut notes: HashMap<usize, Vec<String>> = HashMap::new();
    let mut pending_notes: Vec<String> = Vec::new();
    let mut cur: Option<usize> = None;

    for (i, raw) in text.lines().enumerate() {
        let ln = i + 1;
        let t = raw.trim_start_matches('\u{feff}').trim();
        if t.is_empty() {
            continue;
        }

        if t.starts_with("/CIOPRG") {
            header.magic = t.to_string();
            continue;
        }

        if let Some(rest) = t.strip_prefix("//") {
            let (key, val) = split_key(rest);
            let upper = key.to_ascii_uppercase();
            match upper.as_str() {
                "NAME" => header.name = val.clone(),
                "ATTR" => header.attr = val.clone(),
                "CIOAP" => header.cioap = val.clone(),
                "KEY" => header.key = val.clone(),
                _ if is_section_key(&upper) => {
                    let kind = if upper.starts_with("ALARM") {
                        SectionKind::Alarm
                    } else {
                        SectionKind::Message
                    };
                    sections.push(Section::new(kind, key.clone(), ln));
                    instrs.push(Vec::new());
                    cur = Some(sections.len() - 1);
                    pending_notes.clear();
                }
                _ => {
                    if cur.is_some() {
                        pending_notes.push(t.to_string());
                    } else {
                        header.extra.push(t.to_string());
                    }
                }
            }
            continue;
        }

        if let Some(n) = part_number(t) {
            sections.push(Section::new(SectionKind::Part, format!("PART {}", n), ln));
            instrs.push(Vec::new());
            cur = Some(sections.len() - 1);
            pending_notes.clear();
            continue;
        }

        if looks_numeric_row(t) {
            if cur.is_none() {
                header.preamble.push(t.to_string());
            } else {
                warnings.push(format!(
                    "строка {}: строка чисел внутри программы — проигнорирована",
                    ln
                ));
            }
            continue;
        }

        // Секции ALARM/MESSAGE — это текст, а не Ladder.
        if let Some(section) = cur {
            if matches!(
                sections[section].kind,
                SectionKind::Alarm | SectionKind::Message
            ) {
                sections[section].messages.push(t.to_string());
                continue;
            }
        }

        // A real instruction.
        if cur.is_none() {
            warnings.push(format!(
                "строка {}: инструкция до первого PART — создана секция PROGRAM",
                ln
            ));
            sections.push(Section::new(SectionKind::Other, "PROGRAM".to_string(), ln));
            instrs.push(Vec::new());
            cur = Some(sections.len() - 1);
        }
        let section = cur.unwrap();
        let instr = Instr::parse(ln, t);
        if instr.op == "END" {
            sections[section].end_line = Some(ln);
            cur = None;
            pending_notes.clear();
            continue;
        }
        source_lines.push((ln, t.to_string()));
        if !pending_notes.is_empty() {
            notes.insert(ln, std::mem::take(&mut pending_notes));
        }
        instrs[section].push(instr);
    }

    if header.magic.is_empty() {
        warnings.push("[ERROR PAR-HEADER] отсутствует заголовок /CIOPRG".to_string());
    }
    for (idx, list) in instrs.into_iter().enumerate() {
        // Сообщения и аварии не проходят через Ladder-машину.
        if matches!(
            sections[idx].kind,
            SectionKind::Alarm | SectionKind::Message
        ) {
            sections[idx].rungs.clear();
            continue;
        }
        // Concurrent I/O manuals DX100/DX200/YRC1000 §§12.2.10–11:
        // PART 1 (system) can be followed directly by PART 2 (user).
        // END terminates the program; do not invent an END at the boundary.
        let system_to_user = sections[idx].kind == SectionKind::Part
            && sections[idx].title == "PART 1"
            && sections.get(idx + 1).is_some_and(|s| s.kind == SectionKind::Part && s.title == "PART 2");
        if (!list.is_empty() || sections[idx].kind == SectionKind::Part)
            && sections[idx].end_line.is_none() && !system_to_user {
            warnings.push(format!("[ERROR PAR-END] строка {}: отсутствует END секции {}", sections[idx].line, sections[idx].title));
        }
        let (rungs, warn) = builder::build(&list, idx, &notes);
        sections[idx].rungs = rungs;
        warnings.extend(warn);
    }

    Program {
        header,
        sections,
        warnings,
        source_lines,
    }
}

fn split_key(rest: &str) -> (String, String) {
    match rest.split_once(char::is_whitespace) {
        Some((k, v)) => (k.trim().to_string(), v.trim().to_string()),
        None => (rest.trim().to_string(), String::new()),
    }
}

fn is_section_key(key: &str) -> bool {
    let rest = key
        .strip_prefix("ALARM")
        .or_else(|| key.strip_prefix("MESSAGE"));
    match rest {
        Some(r) => r.is_empty() || r.chars().all(|c| c.is_ascii_digit()),
        None => false,
    }
}

fn part_number(t: &str) -> Option<u32> {
    let up = t.to_ascii_uppercase();
    let rest = up.strip_prefix("PART")?.trim();
    if rest.is_empty() {
        return None;
    }
    rest.parse::<u32>().ok()
}

/// `0,0,0,0,0,0,0,0,0,0` — the CIO allocation table after `//$M`.
fn looks_numeric_row(t: &str) -> bool {
    if !t.contains(',') {
        return false;
    }
    let mut any = false;
    for part in t.split(',') {
        let p = part.trim();
        if p.is_empty() {
            continue;
        }
        if p.parse::<u32>().is_err() {
            return false;
        }
        any = true;
    }
    any
}

#[cfg(test)]
mod part_boundary_tests {
    use super::*;
    fn parse_parts(t:&str)->Program {parse(&format!("/CIOPRG YAS\n//NAME HELP\n{t}\n"))}
    #[test]
    fn system_to_user_without_intermediate_end_is_documented(){
        let p=parse_parts("PART 1\nSTR #70010\nOUT #70100\nPART 2\nSTR #70011\nOUT #70101\nEND");
        assert!(!p.warnings.iter().any(|w|w.contains("PAR-END")));
        assert_eq!(p.rung_count(),2);
        assert_eq!(p.sections[0].end_line,None);
        assert_eq!(p.sections[1].end_line,Some(9));
    }
    #[test]
    fn missing_final_end_still_diagnosed_even_if_empty(){
        for t in ["PART 1\nSTR #70010\nOUT #70100\nPART 2\nSTR #70011\nOUT #70101","PART 1\nSTR #70010\nOUT #70100\nPART 2"]{
            let p=parse_parts(t);
            let w:Vec<_>=p.warnings.iter().filter(|w|w.contains("PAR-END")).collect();
            assert_eq!(w.len(),1);
            assert!(w[0].contains("PART 2"));
        }
    }
    #[test]
    fn unexpected_part_or_message_boundary_does_not_hide_missing_end(){
        for t in ["PART 1\nSTR #70010\nOUT #70100\nPART 3\nEND","PART 1\nSTR #70010\nOUT #70100\n//MESSAGE\nExample"]{
            let p=parse_parts(t);
            assert!(p.warnings.iter().any(|w|w.contains("PAR-END")&&w.contains("PART 1")));
        }
    }
}
