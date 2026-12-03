//! Синтетические регрессии STAB-01A.
use cioprg_ladder::{check, model::Instr, parser, signals::{self, Index, Kind, Width}};
use std::{fs, path::PathBuf, process::{Command, Stdio}, thread, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};
fn listing(body: &str) -> String { format!("/CIOPRG YAS\n//NAME TEST\nPART 1\n{}\nEND\n", body) }
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).expect("system clock before epoch").as_nanos();
        let prefix = format!("cioprg-stab-{}-{}", std::process::id(), stamp);
        loop {
            let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let p = std::env::temp_dir().join(format!("{prefix}-{id}"));
            match fs::create_dir(&p) {
                Ok(()) => return Self(p),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("cannot create test directory {}: {e}", p.display()),
            }
        }
    }
}
#[test]
fn concurrent_temp_dirs_are_isolated() {
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(16));
    let handles: Vec<_> = (0..16).map(|_| {
        let barrier = barrier.clone();
        thread::spawn(move || {
            barrier.wait();
            Temp::new()
        })
    }).collect();
    let dirs: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    let unique: std::collections::HashSet<_> = dirs.iter().map(|d| &d.0).collect();
    assert_eq!(unique.len(), dirs.len());
    assert!(dirs.iter().all(|d| d.0.is_dir()));
}
impl Drop for Temp { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }
fn cli(args: &[&str]) -> i32 {
    let mut child = Command::new(env!("CARGO_BIN_EXE_ladder")).args(args).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(s) = child.try_wait().unwrap() { return s.code().unwrap_or(-1); }
        if Instant::now() > deadline { let _ = child.kill(); let _ = child.wait(); panic!("CLI завис: {args:?}"); }
        thread::sleep(Duration::from_millis(20));
    }
}
#[test]
fn malformed_outputs_terminate() {
    let t = Temp::new();
    for op in ["OUT", "OUT-NOT", "SET", "RST"] {
        let file = t.0.join("bad.lst");
        fs::write(&file, listing(&format!("STR #10010\n{op}\nOUT #20010\nSTR #10011\nOUT #20011"))).unwrap();
        assert_eq!(cli(&["check", file.to_str().unwrap()]), 1);
        let p = cioprg_ladder::load(&file).unwrap();
        assert!(!p.warnings.is_empty());
        assert_eq!(p.rung_count(), 1);
        assert!(Index::build(&p).get("#20010").is_none());
        assert!(!check::roundtrip(&p).ok());
    }
}
#[test]
fn cascade_and_unknown_recovery() {
    let p = parser::parse(&listing("STR #10010\nTMR M021,20\nOUT\nOUT #20010\nSTR #10011\nFOO #20011\nOUT #20012\nSTR #10012\nOUT #20013"));
    let idx = Index::build(&p);
    assert!(p.warnings.iter().any(|w| w.contains("PAR-UNSUPPORTED")));
    for a in ["#20010", "#20011", "#20012"] { assert!(idx.get(a).is_none(), "{a}"); }
    assert!(idx.get("#20013").is_some());
}
#[test]
fn operands_and_stack() {
    assert_eq!(Instr::parse(1, "ADD M001,,M003").args, vec!["M001", "", "M003"]);
    for body in ["AND #10010\nOUT #20010", "STR #10010\nAND-STR\nOUT #20010", "STR #10010\nADD M001,,M003"] {
        let p = parser::parse(&listing(body));
        assert!(!p.warnings.is_empty(), "{body}"); assert_eq!(p.rung_count(), 0);
    }
}
#[test]
fn export_protection() {
    let t = Temp::new();
    let source = t.0.join("source.lst");
    let bytes = listing("STR #10010\nOUT #20010");
    fs::write(&source, &bytes).unwrap();
    let s = source.to_str().unwrap();
    assert_eq!(cli(&["build", s, "-o", s]), 2);
    let target = t.0.join("output.html");
    assert_eq!(cli(&["build", s, "-o", target.to_str().unwrap()]), 0);
    let html = fs::read(&target).unwrap();
    assert_eq!(cli(&["build", s, "-o", target.to_str().unwrap()]), 2);
    assert_eq!(fs::read(&target).unwrap(), html);
    let alias = t.0.join("alias.txt"); fs::hard_link(&source, &alias).unwrap();
    assert_eq!(cli(&["ascii", s, "-o", alias.to_str().unwrap()]), 2);
    assert_eq!(fs::read(&source).unwrap(), bytes.as_bytes());
}
#[test]
fn encoding() {
    let t = Temp::new(); let p = t.0.join("file.lst");
    let text = listing("STR #10010\nOUT #20010");
    for s in [text.clone(), format!("\u{feff}{}", text.replace('\n', "\r\n"))] {
        fs::write(&p, s).unwrap(); assert_eq!(cli(&["check", p.to_str().unwrap()]), 0);
    }
    fs::write(&p, [0xff, 0xfe, 0xfd]).unwrap();
    assert_eq!(cli(&["check", p.to_str().unwrap()]), 2); assert!(cioprg_ladder::load(&p).is_err());
}
#[test]
fn bmov_unique_bits_and_register_width() {
    let p = parser::parse(&listing("STR #70010\nBMOV #00010,3,#20010\nSTR #70011\nMOV M001,M002"));
    let idx = Index::build(&p);
    for byte in 0..3 { for bit in 0..8 {
        let n = 10 + byte * 10 + bit;
        assert_eq!(idx.get(&format!("#{n:05}")).unwrap().reads(), 1);
        assert_eq!(idx.get(&format!("{}", 20000 + n)).unwrap().writes(), 1);
    }}
    assert_eq!(idx.get("#10").unwrap().reads(), 1);
    assert!(idx.get("#00018").is_none());
    assert_eq!(idx.get("M002").unwrap().uses[0].width, Width::Register);
}
#[test]
fn overflow_and_invalid_addresses() {
    for invalid in ["W#", "M", "T", "#70018", "M18446744073709551616"] {
        assert_eq!(signals::classify(invalid), Kind::Constant, "{invalid}");
    }
    assert_ne!(signals::normalize("M18446744073709551616"), "M0");
    assert!(signals::offset_addr("M18446744073709551615", 1).is_none());
    assert!(signals::bits_of_word("W#18446744073709551610").is_none());
    let p = parser::parse(&listing("STR #70010\nBMOV #18446744073709551610,3,#20010"));
    assert!(Index::build(&p).warnings.iter().any(|w| w.contains("переполнение")));
}
#[test]
fn zero_selftest() {
    let t = Temp::new(); let file = t.0.join("unconditional.lst");
    fs::write(&file, listing("MOV 1,M001")).unwrap();
    assert_eq!(cli(&["selftest", file.to_str().unwrap()]), 1);
}
#[test]
fn missing_header_end() {
    let p = parser::parse("PART 1\nSTR #10010\nOUT #20010\n");
    assert!(p.warnings.iter().any(|w| w.contains("PAR-HEADER")));
    assert!(p.warnings.iter().any(|w| w.contains("PAR-END")));
}
