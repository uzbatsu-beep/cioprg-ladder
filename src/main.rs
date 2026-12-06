//! `ladder` — читает CIOPRG.LST робота YASKAWA и показывает лестничную программу.

use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use cioprg_ladder::model::Program;
use cioprg_ladder::{ascii, check, html, selftest};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        usage();
        return ExitCode::SUCCESS;
    }

    let result = match args[0].as_str() {
        "build" | "html" | "render" => cmd_build(&args[1..]),
        "ascii" | "text" | "dump" => cmd_ascii(&args[1..]),
        "find" | "search" | "xref" => cmd_find(&args[1..]),
        "check" | "lint" => cmd_check(&args[1..]),
        "compare" => cmd_compare(&args[1..]),
        "impact" => cmd_impact(&args[1..]),
        "open" | "show" => cmd_open(&args[1..]),
        "selftest" => cmd_selftest(&args[1..]),
        "names" => cmd_names(&args[1..]),
        "-h" | "--help" | "help" => {
            usage();
            Ok(())
        }
        other => {
            if Path::new(other).exists() {
                cmd_build(&args)
            } else {
                Err(format!("неизвестная команда: {}", other))
            }
        }
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            if let Some(detail) = msg.strip_prefix("ANALYSIS: ") {
                eprintln!("ошибка анализа: {}", detail);
                ExitCode::from(1)
            } else {
                eprintln!("ошибка: {}", msg);
                ExitCode::from(2)
            }
        }
    }
}

fn usage() {
    println!(
        "cioprg-ladder — просмотр лестничных программ YASKAWA YRC1000 (CIOPRG.LST)

Использование:
  ladder build  <CIOPRG.LST> [-o out.html]   собрать интерактивное приложение (по умолчанию рядом с файлом)
  ladder open   <CIOPRG.LST>                 собрать и сразу открыть в браузере
  ladder ascii  <CIOPRG.LST> [-o out.txt]    текстовый вид лестницы в терминал/файл
  ladder find   <CIOPRG.LST> <значение...>   найти цепи по адресу, инструкции или операнду
  ladder impact <before.lst> <after.lst> [--depth N] [--nodes N]   потенциальные последствия
  ladder compare <before.lst> <after.lst>   сравнить две версии (YRC1000, только чтение)
  ladder check  <CIOPRG.LST>                 статистика, замечания и проверка round-trip
  ladder selftest <CIOPRG.LST>               случайная проверка дерева против списка инструкций
  ladder names  <IONAME.DAT> [адрес...]      показать имена сигналов из файла имён

Примеры:
  ladder open CIOPRG.LST
  ladder find CIOPRG.LST 70025
  ladder find CIOPRG.LST MOV M007
  ladder find CIOPRG.LST write:M007
  ladder find CIOPRG.LST \"text:65535\"
  ladder check CIOPRG.LST

Обозначения в приложении: | | — НО контакт, |/| — НЗ контакт, ( ) — катушка,
[MOV] — функциональный блок (MOVE/ADD/CNT/TMR/...)."
    );
}

fn load(path: &str) -> Result<Program, String> {
    cioprg_ladder::load(Path::new(path)).map_err(|e| format!("не удалось прочитать {} (требуется UTF-8): {}", path, e))
}

// Новый файл создаётся атомарно относительно проверки существования.
fn write_new(path: &Path, data: &[u8]) -> Result<(), String> {
    let mut file = fs::OpenOptions::new().write(true).create_new(true).open(path)
        .map_err(|e| format!("не удалось создать {} (укажите новый путь): {}", path.display(), e))?;
    file.write_all(data).map_err(|e| format!("не удалось записать {}: {}", path.display(), e))
}

fn file_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string())
}

/// Split `[file] [-o out]` arguments.
fn split_io(args: &[String], default_ext: &str) -> Result<(String, String), String> {
    let mut file: Option<String> = None;
    let mut out: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-o" | "--out" | "--output" => {
                i += 1;
                out = args.get(i).cloned();
                if out.is_none() {
                    return Err("после -o нужен путь".to_string());
                }
            }
            other => {
                if file.is_none() {
                    file = Some(other.to_string());
                } else {
                    return Err(format!("лишний аргумент: {}", other));
                }
            }
        }
        i += 1;
    }
    let file = file.ok_or_else(|| "не указан файл CIOPRG.LST".to_string())?;
    let out = out.unwrap_or_else(|| {
        let mut p = PathBuf::from(&file);
        p.set_extension(default_ext);
        p.to_string_lossy().to_string()
    });
    Ok((file, out))
}

fn cmd_build(args: &[String]) -> Result<(), String> {
    let (file, out) = split_io(args, "html")?;
    let p = load(&file)?;
    let page = html::render(&p, &file_name(&file));
    write_new(Path::new(&out), page.as_bytes())?;
    println!(
        "HTML: {}  ({} цепей, {} инструкций, {:.1} МБ)",
        out,
        p.rung_count(),
        p.instr_count(),
        page.len() as f64 / 1e6
    );
    if !p.warnings.is_empty() {
        println!("замечаний при разборе: {}", p.warnings.len());
    }
    Ok(())
}

fn cmd_ascii(args: &[String]) -> Result<(), String> {
    let (file, out) = split_io(args, "txt")?;
    let p = load(&file)?;
    let text = ascii::program_ascii(&p);
    write_new(Path::new(&out), text.as_bytes())?;
    println!("TXT: {}", out);
    Ok(())
}

fn cmd_open(args: &[String]) -> Result<(), String> {
    let (file, _) = split_io(args, "html")?;
    let p = load(&file)?;
    let page = html::render(&p, &file_name(&file));
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|e| e.to_string())?.as_nanos();
    let out = env::temp_dir().join(format!("cioprg-ladder-{}-{}.html", std::process::id(), stamp));
    write_new(&out, page.as_bytes())?;
    #[cfg(windows)]
    {
        Command::new("cmd")
            .args(["/C", "start", ""])
            .arg(out.as_os_str())
            .status()
            .map_err(|e| format!("не удалось открыть браузер: {}", e))?;
    }
    #[cfg(not(windows))]
    {
        println!("откройте файл в браузере: {}", out.display());
    }
    println!("Собрано: {} ({} цепей)", out.display(), p.rung_count());
    Ok(())
}

fn cmd_find(args: &[String]) -> Result<(), String> {
    let file=args.first().ok_or_else(||"не указан файл CIOPRG.LST".to_string())?;
    let terms:Vec<_>=args[1..].iter().map(|t|t.trim().to_string()).filter(|t|!t.is_empty()).collect();
    if terms.is_empty(){return Err("укажите запрос: #70025, read:#70025, write:M010, op:MOV, text:фрагмент".into());}
    let p=load(file)?;
    let index=cioprg_ladder::signals::Index::build(&p);
    let hits=cioprg_ladder::search::run_all(&p,&index,&terms);
    println!("{} · поиск: {}",if p.header.name.is_empty(){file}else{&p.header.name},terms.join(" "));
    println!("стр.   секция     сеть   роль             совпадение");
    for h in &hits {
        println!("{:<6} {:<10} {:>4}   {:<16} {}",h.line,p.sections[h.section].title,h.rung_index,h.kind.ru(),h.what);
    }
    let count=hits.iter().map(|h|h.rung).collect::<std::collections::BTreeSet<_>>().len();
    println!("совпадений: {} · сетей: {}",hits.len(),count);
    if !p.warnings.is_empty() || !index.warnings.is_empty() {
        eprintln!("ВНИМАНИЕ: неполный анализ; найденные ссылки не гарантируют полноту.");
    }
    Ok(())
}

fn cmd_impact(args: &[String]) -> Result<(), String> {
    use cioprg_ladder::{compare, impact, trace::{Graph, Limits, Profile}};
    if args.len()<2 {return Err("использование: ladder impact <before.lst> <after.lst> [--depth N] [--nodes N]".into());}
    let mut limits=Limits::default();
    let mut seen=std::collections::BTreeSet::new();
    for pair in args[2..].chunks(2) {
        if pair.len()!=2 || !seen.insert(&pair[0]) {return Err("Некорректные параметры impact".into());}
        let n=pair[1].parse::<usize>().map_err(|_|"Ожидается целое число")?;
        match pair[0].as_str(){
            "--depth" if n<=20=>limits.depth=n,
            "--nodes" if (1..=5000).contains(&n)=>limits.nodes=n,
            _=>return Err("Допустимо: --depth 0..20, --nodes 1..5000".into()),
        }
    }
    let before=load(&args[0])?;let after=load(&args[1])?;
    let c=compare::compare(&before,&after,Profile::Yrc1000);
    let a=Graph::build(&before,Profile::Yrc1000);let b=Graph::build(&after,Profile::Yrc1000);
    let r=impact::analyze(&c,&a,&b,impact::Scope::All,limits)?;
    print!("{}",impact::report(&r,&args[0],&args[1]));
    if r.incomplete(){return Err("ANALYSIS: IMPACT REVIEW REQUIRED".into());}
    Ok(())
}

fn cmd_compare(args: &[String]) -> Result<(), String> {
    use cioprg_ladder::{compare::{self, Change}, trace::Profile};
    if args.len() != 2 {
        return Err("использование: ladder compare <before.lst> <after.lst>".into());
    }
    let before = load(&args[0])?;
    let after = load(&args[1])?;
    let result = compare::compare(&before, &after, Profile::Yrc1000);
    println!("COMPARE | YRC1000 | static structural comparison");
    println!("BEFORE: {} | AFTER: {}", args[0], args[1]);
    println!("Header changed: {}", result.header_changed);
    for section in &result.sections {
        println!("SECTION {} {:?} BEFORE={:?} AFTER={:?} messages_changed={} end_changed={} reordered={}",
            section.title, section.change, section.before.map(|i| i+1),
            section.after.map(|i| i+1), section.messages_changed, section.end_changed, section.reordered);
        if section.messages_changed || matches!(section.change, Change::Added | Change::Removed | Change::Ambiguous) {
            for (label, source, index) in [("BEFORE", &before, section.before), ("AFTER", &after, section.after)] {
                if let Some(i) = index {
                    for message in &source.sections[i].messages { println!("  {label} message: {message}"); }
                }
            }
        }
        for n in &section.networks {
            if n.change == Change::Unchanged && !n.reordered && !n.notes_changed { continue; }
            println!("  {:?} match={:?} reordered={} notes_changed={}", n.change, n.matched_by, n.reordered, n.notes_changed);
            for (label, side) in [("BEFORE", &n.before), ("AFTER", &n.after)] {
                if let Some(net) = side {
                    println!("    {label} network={} line={} potential={}", net.location.network, net.location.line, net.access.potential);
                    for line in net.text.lines() { println!("      {line}"); }
                    println!("      reads={:?} writes={:?} implicit={:?}", net.access.reads, net.access.writes, net.access.implicit_writes);
                }
            }
        }
    }
    for kind in [Change::Unchanged, Change::Modified, Change::Added, Change::Removed, Change::Ambiguous] {
        println!("{kind:?}: {}", result.networks().filter(|n| n.change == kind).count());
    }
    println!("Reordered: {}", result.networks().filter(|n| n.reordered).count());
    for (label, diagnostics) in [("BEFORE", &result.before_diagnostics), ("AFTER", &result.after_diagnostics)] {
        for d in diagnostics { println!("{label} diagnostic {:?}: {}", d.source, d.message); }
    }
    if result.incomplete() {
        return Err("ANALYSIS: COMPARE REVIEW REQUIRED (diagnostics or ambiguous matches)".into());
    }
    println!("COMPARE COMPLETE (structural scope only; no runtime equivalence claim)");
    Ok(())
}

fn cmd_check(args: &[String]) -> Result<(), String> {
    let file = args
        .first()
        .cloned()
        .ok_or_else(|| "не указан файл CIOPRG.LST".to_string())?;
    let p = load(&file)?;
    let s = check::stats(&p);
    let rt = check::roundtrip(&p);
    let index = cioprg_ladder::signals::Index::build(&p);

    println!("Файл:      {}", file);
    println!(
        "Имя:       {}   ATTR: {}   KEY: {}   CIOAP: {}",
        if p.header.name.is_empty() { "—" } else { &p.header.name },
        p.header.attr,
        p.header.key,
        p.header.cioap
    );
    let secs: Vec<String> = p
        .sections
        .iter()
        .map(|x| format!("{} ({})", x.title, x.rungs.len()))
        .collect();
    println!("Секции:    {}", secs.join(", "));
    println!("Цепей:     {}", s.rungs);
    println!("Инструкций:{}", s.instrs);
    println!(
        "Контактов: {} (из них НЗ {})   катушек: {}   блоков: {}",
        s.contacts, s.negated_contacts, s.coils, s.funcs
    );
    println!(
        "Адресов:   уникальных {} (биты {}, слова {}, регистры {})",
        s.signals, s.bits, s.words, s.registers
    );
    println!(
        "Instruction coverage: {} ({}/{} инструкций)",
        if rt.ok() { "OK" } else { "РАСХОЖДЕНИЕ" },
        rt.actual,
        rt.expected
    );
    for (i, e, a) in rt.mismatches.iter().take(5) {
        println!("  #{}: было «{}», стало «{}»", i, e, a);
    }
    println!(
        "Замечания: {}",
        if p.warnings.is_empty() {
            "нет".to_string()
        } else {
            format!("{}", p.warnings.len())
        }
    );
    for w in p.warnings.iter().take(10) {
        println!("  · {}", w);
    }

    println!("Замечаний индекса сигналов: {}", index.warnings.len());
    for w in &index.warnings {
        println!("  · {}", w);
    }
    let mut ops: Vec<(&String, &usize)> = s.opcodes.iter().collect();
    ops.sort_by(|a, b| b.1.cmp(a.1));
    let line: Vec<String> = ops.iter().take(12).map(|(k, v)| format!("{}×{}", k, v)).collect();
    println!("Команды:   {}", line.join("  "));

    let instruction_diagnostic = check::instruction_diagnostic(&p);
    if let Some(message) = instruction_diagnostic { println!("Diagnostic: {message}"); }
    if !rt.ok() || !p.warnings.is_empty() || instruction_diagnostic.is_some()
        || index.warnings.iter().any(|w| !w.contains("в последнем регистре используется только 1 байт")) {
        Err("ANALYSIS: неполное покрытие или ошибки анализа; результат не подтверждён".to_string())
    } else {
        Ok(())
    }
}

fn cmd_selftest(args: &[String]) -> Result<(), String> {
    let mut file = String::new();
    let mut trials = 200u64;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--trials" => {
                i += 1;
                trials = args
                    .get(i)
                    .and_then(|v| v.parse().ok())
                    .ok_or_else(|| "после --trials нужно число".to_string())?;
            }
            other => file = other.to_string(),
        }
        i += 1;
    }
    if file.is_empty() {
        return Err("не указан файл CIOPRG.LST".to_string());
    }
    let p = load(&file)?;
    if !p.warnings.is_empty() || !check::roundtrip(&p).ok() {
        return Err("ANALYSIS: INCONCLUSIVE — неполный разбор".to_string());
    }
    match selftest::run(&p, trials) {
        Ok(0) => Err("ANALYSIS: INCONCLUSIVE — 0 сравнений".to_string()),
        Ok(n) => {
            println!("PASS: {} сравнений булевых условий (не симуляция контроллера)", n);
            Ok(())
        }
        Err(v) => {
            for line in &v {
                println!("{}", line);
            }
            Err("ANALYSIS: FAIL — дерево и список инструкций расходятся".to_string())
        }
    }
}

fn cmd_names(args: &[String]) -> Result<(), String> {
    let file = args
        .first()
        .cloned()
        .ok_or_else(|| "не указан файл имён".to_string())?;
    let names = cioprg_ladder::names::Names::load(std::path::Path::new(&file))
        .map_err(|e| format!("не удалось прочитать {}: {}", file, e))?;
    println!(
        "{} · тип {} · имён {}",
        file,
        if names.ladder_type.is_empty() { "—" } else { &names.ladder_type },
        names.len()
    );
    if args.len() > 1 {
        for addr in &args[1..] {
            match names.get(addr) {
                Some(e) => println!("  {:<8} {:<16} {}", addr, e.short, e.long),
                None => println!("  {:<8} (нет имени)", addr),
            }
        }
        return Ok(());
    }
    for (addr, e) in names.iter().take(12) {
        println!("  {:<8} {:<16} {}", addr, e.short, e.long);
    }
    Ok(())
}
