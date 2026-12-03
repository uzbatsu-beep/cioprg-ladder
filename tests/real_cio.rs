//! Проверки на реальном CIO и на файле с сообщениями.

use cioprg_ladder::{check, parser, search, signals};

/// Реальный CIO читается во время теста: файл производственный и в репозиторий
/// не попадает, поэтому при его отсутствии тесты просто пропускаются.
fn real_cio() -> Option<String> {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/samples/CIOPRG.LST")).ok()
}
const MSG: &str = include_str!("../samples/messages.lst");

#[test]
#[ignore = "нужен локальный производственный fixture; не хранить в Git"]
fn real_cio_structure() {
    let text = real_cio().expect("поместите локальный CIOPRG.LST в samples/");
    let p = parser::parse(&text);
    assert_eq!(p.header.name, "STANDARD");
    // Реальный файл: PART 1 + PART 2, остальные секции пустые.
    assert_eq!(p.sections.len(), 6);
    assert_eq!(p.sections[0].rungs.len(), 24);
    assert_eq!(p.sections[1].rungs.len(), 298);
    assert_eq!(p.rung_count(), 322);
    assert_eq!(p.instr_count(), 863);
    assert!(p.warnings.is_empty(), "{:?}", p.warnings);
    assert!(check::roundtrip(&p).ok());
}

#[test]
fn messages_are_not_ladder() {
    let p = parser::parse(MSG);
    let alarm1 = p
        .sections
        .iter()
        .find(|s| s.title == "ALARM1")
        .expect("ALARM1");
    assert!(alarm1.rungs.is_empty(), "сообщения не должны стать цепями");
    assert_eq!(alarm1.messages, vec!["Low Air Pressure".to_string()]);

    let message1 = p
        .sections
        .iter()
        .find(|s| s.title == "MESSAGE1")
        .expect("MESSAGE1");
    assert!(message1.rungs.is_empty());
    assert_eq!(message1.messages.len(), 2);

    // В Ladder остаётся только PART 1: MOV и OUT — одна цепь (блок + катушка)
    assert_eq!(p.rung_count(), 1);
    assert_eq!(p.instr_count(), 3);
}

#[test]
fn word_address_search_matches_index() {
    let p = parser::parse(MSG);
    let index = signals::Index::build(&p);
    // индекс хранит словный адрес как W30010
    assert!(index.get("W#30010").is_some(), "W#30010 должен найтись");
    assert!(index.get("w#30010").is_some());
    assert!(index.get("W30010").is_some());

    let hits = search::run(&p, &index, "W#30010");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].kind, search::HitKind::Read);
}

#[test]
fn bit_and_register_normalization() {
    assert_eq!(signals::normalize("#70025"), "70025");
    assert_eq!(signals::normalize("70025"), "70025");
    assert_eq!(signals::normalize("M010"), "M10");
    assert_eq!(signals::normalize("m10"), "M10");
    assert_eq!(signals::normalize("W#30010"), "W30010");

    let p = parser::parse(MSG);
    let index = signals::Index::build(&p);
    assert!(index.get("#70025").is_some());
    assert!(index.get("M010").is_some());
    assert!(index.get("m10").is_some());
    assert_eq!(
        index.get("M010").unwrap().addr,
        index.get("m10").unwrap().addr
    );
}

fn program(text: &str) -> cioprg_ladder::Program {
    parser::parse(text)
}

#[test]
fn grp_expands_to_eight_bits() {
    let text = "/CIOPRG YAS\n//NAME G\n//KEY 0\nPART 1\nGSTR #10310\nGOUT #20310\nEND\n";
    let p = program(text);
    let index = signals::Index::build(&p);
    // источник: 8 бит чтения
    for k in 0..8 {
        let addr = format!("{}", 10310 + k);
        let sig = index.get(&addr).unwrap_or_else(|| panic!("нет {addr}"));
        assert_eq!(sig.reads(), 1, "{addr}");
        assert_eq!(sig.writes(), 0, "{addr}");
    }
    // приёмник: 8 бит записи
    for k in 0..8 {
        let addr = format!("{}", 20310 + k);
        let sig = index.get(&addr).unwrap_or_else(|| panic!("нет {addr}"));
        assert_eq!(sig.writes(), 1, "{addr}");
    }
    // за пределами группы адресов нет
    assert!(index.get("10318").is_none());
}

#[test]
fn bmov_one_byte_bit_relay() {
    let p = program("/CIOPRG YAS\n//NAME B\n//KEY 0\nPART 1\nSTR #70010\nBMOV #10010,1,#20010\nEND\n");
    let index = signals::Index::build(&p);
    for b in 0..8 {
        assert!(index.get(&format!("{}", 10010 + b)).is_some(), "источник {}", 10010 + b);
        assert!(index.get(&format!("{}", 20010 + b)).is_some(), "приёмник {}", 20010 + b);
    }
    assert!(index.get("10018").is_none(), "второго байта нет");
}

#[test]
fn bmov_four_bytes_bit_relay() {
    // BMOV #10010, 4, #20010: четыре байта, следующий байт через +10
    let p = program("/CIOPRG YAS\n//NAME B\n//KEY 0\nPART 1\nSTR #70010\nBMOV #10010,4,#20010\nEND\n");
    let index = signals::Index::build(&p);
    for byte in 0..4 {
        let base = 10010 + byte * 10;
        for b in 0..8 {
            assert!(index.get(&format!("{}", base + b)).is_some(), "источник {}", base + b);
        }
    }
    assert!(index.get("10018").is_none());
    assert!(index.get("10019").is_none());
    assert!(index.get("20018").is_none());
    assert!(index.get("10048").is_none(), "пятого байта нет");
}

#[test]
fn bmov_registers_odd_bytes() {
    // 5 байт = 2.5 регистра: M010, M011, M012 (последний — один байт)
    let p = program("/CIOPRG YAS\n//NAME B\n//KEY 0\nPART 1\nSTR #70010\nBMOV M010,5,M100\nEND\n");
    let index = signals::Index::build(&p);
    for addr in ["M10", "M11", "M12"] {
        assert!(index.get(addr).is_some(), "источник {addr}");
    }
    for addr in ["M100", "M101", "M102"] {
        assert!(index.get(addr).is_some(), "приёмник {addr}");
    }
    assert!(index.get("M13").is_none(), "четвёртый регистр не нужен");
    assert!(
        index.warnings.iter().any(|w| w.contains("1 байт")),
        "должно быть предупреждение о неполном регистре: {:?}",
        index.warnings
    );
}

#[test]
fn bmov_registers_even_bytes() {
    let p = program("/CIOPRG YAS\n//NAME B\n//KEY 0\nPART 1\nSTR #70010\nBMOV M010,4,M100\nEND\n");
    let index = signals::Index::build(&p);
    assert!(index.get("M10").is_some());
    assert!(index.get("M11").is_some());
    assert!(index.get("M12").is_none(), "4 байта — ровно два регистра");
}

#[test]
fn bmov_invalid_byte_address_warns() {
    // #10015 не является началом байта
    let p = program("/CIOPRG YAS\n//NAME B\n//KEY 0\nPART 1\nSTR #70010\nBMOV #10015,2,#20010\nEND\n");
    let index = signals::Index::build(&p);
    assert!(
        index.warnings.iter().any(|w| w.contains("заканчиваться на 0")),
        "{:?}",
        index.warnings
    );
    assert!(index.get("10018").is_none());
}

#[test]
fn bmov_bad_count_warns() {
    for count in ["0", "1000", "abc"] {
        let text = format!(
            "/CIOPRG YAS\n//NAME B\n//KEY 0\nPART 1\nSTR #70010\nBMOV #10010,{count},#20010\nEND\n"
        );
        let index = signals::Index::build(&program(&text));
        assert!(
            index
                .warnings
                .iter()
                .any(|w| w.contains("BMOV") && w.contains("1-999")),
            "количество {count}: {:?}",
            index.warnings
        );
    }
}

#[test]
fn bmov_end_address_is_limited() {
    // 3 байта от #10010: последний байт — #10030..#10037, дальше ничего
    let p = program("/CIOPRG YAS\n//NAME B\n//KEY 0\nPART 1\nSTR #70010\nBMOV #10010,3,#20010\nEND\n");
    let index = signals::Index::build(&p);
    assert!(index.get("10037").is_some());
    assert!(index.get("10038").is_none());
    assert!(index.get("10040").is_none(), "четвёртый байт не передаётся");
}

#[test]
fn mul_writes_two_registers() {
    let text = "/CIOPRG YAS\n//NAME M\n//KEY 0\nPART 1\nSTR #70010\nMUL M010,M011,M012\nEND\n";
    let p = program(text);
    let index = signals::Index::build(&p);
    assert_eq!(index.get("M12").unwrap().writes(), 1);
    assert_eq!(index.get("M13").unwrap().writes(), 1, "старшая часть произведения");
    assert_eq!(index.get("M10").unwrap().reads(), 1);
    assert_eq!(index.get("M11").unwrap().reads(), 1);
}

#[test]
fn unknown_instruction_warns() {
    let text = "/CIOPRG YAS\n//NAME U\n//KEY 0\nPART 1\nSTR #70010\nFOO #70011\nEND\n";
    let p = program(text);
    let index = signals::Index::build(&p);
    assert!(
        index.warnings.iter().any(|w| w.contains("FOO")),
        "должно быть предупреждение о неизвестной инструкции: {:?}",
        index.warnings
    );
}

#[test]
fn search_keeps_several_uses_in_one_rung() {
    let text = "/CIOPRG YAS\n//NAME S\n//KEY 0\nPART 1\nSTR #70010\nAND #70010\nOUT #70010\nEND\n";
    let p = program(text);
    let index = signals::Index::build(&p);
    let hits = search::run(&p, &index, "#70010");
    assert_eq!(hits.len(), 3, "два контакта и катушка — три разных использования: {hits:?}");
    assert_eq!(
        hits.iter().filter(|h| h.kind == search::HitKind::Read).count(),
        2
    );
    assert_eq!(
        hits.iter().filter(|h| h.kind == search::HitKind::Write).count(),
        1
    );
}

#[test]
fn word_operand_covers_sixteen_bits() {
    // MOV W#30030, M010: слово — это #30030-#30037 и #30040-#30047
    let p = program("/CIOPRG YAS\n//NAME W\n//KEY 0\nPART 1\nSTR #70010\nMOV W#30030,M010\nEND\n");
    let index = signals::Index::build(&p);
    assert!(index.get("W#30030").is_some(), "агрегированный словный адрес");
    for b in 0..8 {
        assert!(index.get(&format!("{}", 30030 + b)).is_some(), "младший байт {}", 30030 + b);
        assert!(index.get(&format!("{}", 30040 + b)).is_some(), "старший байт {}", 30040 + b);
    }
    assert!(index.get("30038").is_none());
    assert!(index.get("30048").is_none());

    // поиск по отдельному биту внутри слова находит инструкцию
    let hits = search::run(&p, &index, "#30033");
    assert!(!hits.is_empty(), "бит внутри слова должен находиться");
    assert!(hits.iter().any(|h| h.what.contains("30033")));
}

#[test]
fn word_address_must_start_on_byte_boundary() {
    let p = program("/CIOPRG YAS\n//NAME W\n//KEY 0\nPART 1\nSTR #70010\nMOV W#30035,M010\nEND\n");
    let index = signals::Index::build(&p);
    assert!(
        index.warnings.iter().any(|w| w.contains("оканчивающегося на 0")),
        "{:?}",
        index.warnings
    );
}

#[test]
fn timer_and_coil_share_one_network() {
    // Реальный случай: TMR и OUT стоят подряд после общего условия —
    // в Yaskawa Ladder Editor это одна цепь (таймер, затем катушка).
    let text = "/CIOPRG YAS\n//NAME T\n//KEY 0\nPART 1\nSTR-NOT #20011\nSTR-NOT #20030\nAND-NOT #50053\nOR-STR\nSTR #70234\nAND-NOT #50053\nOR-STR\nTMR M021,20\nOUT #40065\nEND\n";
    let p = program(text);
    assert_eq!(p.rung_count(), 1, "TMR и OUT — одна цепь");
    let rung = &p.sections[0].rungs[0];
    assert_eq!(rung.outputs().count(), 2);
    let ops: Vec<&str> = rung.outputs().map(|o| o.op()).collect();
    assert_eq!(ops, vec!["TMR", "OUT"]);
    assert!(rung.cond.is_some());

    let index = signals::Index::build(&p);
    assert!(index.get("M021").is_some(), "регистр таймера индексируется");
    assert!(index.get("40065").is_some(), "катушка после таймера индексируется");
    assert_eq!(index.get("40065").unwrap().writes(), 1);
}
