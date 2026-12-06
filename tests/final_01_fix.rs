use cioprg_ladder::{check, compare, impact, parser, trace::{Graph, Limits, Profile}};
use std::{fs, path::PathBuf, process::Command, sync::atomic::{AtomicU64, Ordering}};

const INVALID: [&str; 5] = [
    "",
    "/CIOPRG YAS\n",
    "/CIOPRG YAS\nPART 1\nEND\n",
    "/CIOPRG YAS\nPART 1\n// comment\nEND\n",
    "/CIOPRG YAS\n//MESSAGE1\nmessage only\n",
];
const VALID: &str = "/CIOPRG YAS\nPART 1\nSTR #10010\nOUT #20010\nEND\n//MESSAGE1\nmessage\n";
const DIAGNOSTIC: &str = "No Ladder instructions (empty listing)";

#[test]
fn fa_01_core_compare_and_impact_diagnose_each_empty_side() {
    for invalid in INVALID {
        let empty = parser::parse(invalid);
        let valid = parser::parse(VALID);
        assert_eq!(check::instruction_diagnostic(&empty), Some(DIAGNOSTIC));
        assert_eq!(check::instruction_diagnostic(&valid), None);
        for (b, a, bad_b, bad_a) in [
            (&empty, &empty, true, true),
            (&empty, &valid, true, false),
            (&valid, &empty, false, true),
            (&valid, &valid, false, false),
        ] {
            let c = compare::compare(b, a, Profile::Yrc1000);
            assert_eq!(c.incomplete(), bad_b || bad_a);
            assert_eq!(c.before_diagnostics.iter().any(|d| d.message == DIAGNOSTIC), bad_b);
            assert_eq!(c.after_diagnostics.iter().any(|d| d.message == DIAGNOSTIC), bad_a);
            let r = impact::analyze(&c, &Graph::build(b, Profile::Yrc1000), &Graph::build(a, Profile::Yrc1000),
                impact::Scope::All, Limits::default()).unwrap();
            assert_eq!(r.incomplete(), bad_b || bad_a);
            assert_eq!(r.before.diagnostics.iter().any(|d| d.message == DIAGNOSTIC), bad_b);
            assert_eq!(r.after.diagnostics.iter().any(|d| d.message == DIAGNOSTIC), bad_a);
            if bad_b { assert!(r.before.incomplete); }
            if bad_a { assert!(r.after.incomplete); }
            if !bad_b && !bad_a { assert!(r.roots.is_empty()); }
        }
    }
}

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        loop {
            let p = std::env::temp_dir().join(format!("ladder-fa01-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
            match fs::create_dir(&p) {
                Ok(()) => return Self(p),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("{e}"),
            }
        }
    }
}
impl Drop for Fixture {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

#[test]
fn fa_01_cli_check_compare_impact_exit_codes_and_side_diagnostics() {
    let f = Fixture::new();
    let valid = f.0.join("valid.lst");
    fs::write(&valid, VALID).unwrap();
    let cmd = env!("CARGO_BIN_EXE_ladder");
    let good = Command::new(cmd).arg("check").arg(&valid).output().unwrap();
    assert!(good.status.success(), "{:?}", good);
    for invalid in INVALID {
        let empty = f.0.join("empty.lst");
        fs::write(&empty, invalid).unwrap();
        let check = Command::new(cmd).arg("check").arg(&empty).output().unwrap();
        assert_eq!(check.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&check.stdout).contains(DIAGNOSTIC));
        for (b, a, bad_b, bad_a) in [
            (&empty, &empty, true, true),
            (&empty, &valid, true, false),
            (&valid, &empty, false, true),
            (&valid, &valid, false, false),
        ] {
            for action in ["compare", "impact"] {
                let out = Command::new(cmd).arg(action).arg(b).arg(a).output().unwrap();
                let stdout = String::from_utf8_lossy(&out.stdout);
                let stderr = String::from_utf8_lossy(&out.stderr);
                assert_eq!(out.status.code(), Some(if bad_b || bad_a { 1 } else { 0 }), "{action}: {stdout}\n{stderr}");
                if action == "compare" {
                    assert_eq!(stdout.lines().any(|l| l.starts_with("BEFORE diagnostic") && l.contains(DIAGNOSTIC)), bad_b);
                    assert_eq!(stdout.lines().any(|l| l.starts_with("AFTER diagnostic") && l.contains(DIAGNOSTIC)), bad_a);
                    assert_eq!(stdout.contains("COMPARE COMPLETE"), !bad_b && !bad_a);
                } else {
                    let (_, sides) = stdout.split_once("\nBEFORE:").unwrap();
                    let (before, after) = sides.split_once("\nAFTER:").unwrap();
                    assert_eq!(before.contains(DIAGNOSTIC), bad_b);
                    assert_eq!(after.contains(DIAGNOSTIC), bad_a);
                    assert_eq!(stdout.contains("Status: Within model and bounds"), !bad_b && !bad_a);
                }
                if bad_b || bad_a { assert!(stderr.contains("REVIEW REQUIRED")); }
            }
        }
        assert_eq!(fs::read(&empty).unwrap(), invalid.as_bytes());
        assert_eq!(fs::read(&valid).unwrap(), VALID.as_bytes());
    }
}
