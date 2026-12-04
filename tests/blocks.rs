//! Правила отрисовки функциональных блоков: источники сверху, назначение снизу.

use cioprg_ladder::layout::{layout_rung, Prim};
use cioprg_ladder::parser;

fn box_of(body: &str) -> (String, String, String) {
    let text = format!("/CIOPRG YAS\n//NAME T\n//KEY 0\nPART 1\nSTR #70010\n{body}\nEND\n");
    let program = parser::parse(&text);
    let rung = &program.sections[0].rungs[0];
    let lay = layout_rung(rung);
    for prim in lay.prims {
        if let Prim::Box {
            title, detail, extra, ..
        } = prim
        {
            return (title, detail, extra);
        }
    }
    panic!("блок не найден для {body}");
}

#[test]
fn timer_shows_set_value_on_top_and_current_below() {
    let (top, op, bottom) = box_of("TMR M021,20");
    assert_eq!(op, "TMR");
    assert_eq!(top, "20", "Set Value — сверху");
    assert_eq!(bottom, "M021", "Curr Value — снизу");
}

#[test]
fn counter_same_order() {
    let (top, op, bottom) = box_of("STR #70011\nCNT M479,250\nOUT #70200");
    assert_eq!(op, "CNT");
    assert_eq!(top, "250");
    assert_eq!(bottom, "M479");
}

#[test]
fn arithmetic_sources_top_destination_bottom() {
    let (top, op, bottom) = box_of("ADD M010,M011,M012");
    assert_eq!(op, "ADD");
    assert_eq!(top, "M010, M011");
    assert_eq!(bottom, "M012");

    let (top, _, bottom) = box_of("SHL M012,1,M013");
    assert_eq!(top, "M012, 1");
    assert_eq!(bottom, "M013");

    let (top, _, bottom) = box_of("WAND M010,M011,M020");
    assert_eq!(top, "M010, M011");
    assert_eq!(bottom, "M020");
}

#[test]
fn mul_shows_two_destination_registers() {
    let (top, op, bottom) = box_of("MUL M010,M011,M012");
    assert_eq!(op, "MUL");
    assert_eq!(top, "M010, M011");
    assert_eq!(bottom, "M012, M013", "произведение занимает D и D+1");
}

#[test]
fn move_and_bmov_layout() {
    let (top, _, bottom) = box_of("MOV 65535,M010");
    assert_eq!(top, "65535");
    assert_eq!(bottom, "M010");

    let (top, _, bottom) = box_of("BMOV M010,5,M100");
    assert_eq!(top, "M010, 5");
    assert_eq!(bottom, "M100");
}

#[test]
fn cmp_has_two_sources_and_no_destination() {
    let (top, op, bottom) = box_of("CMP M010,M011");
    assert_eq!(op, "CMP");
    assert_eq!(top, "M010, M011");
    assert_eq!(bottom, "");
}

#[test]
fn grp_source_top_destination_bottom() {
    let text = "/CIOPRG YAS\n//NAME T\n//KEY 0\nPART 1\nGSTR #20060\nGOUT #00040\nEND\n";
    let program = parser::parse(text);
    let rung = &program.sections[0].rungs[0];
    let lay = layout_rung(rung);
    for prim in lay.prims {
        if let Prim::Box {
            title, detail, extra, ..
        } = prim
        {
            assert_eq!(detail, "GRP");
            assert_eq!(title, "#20060");
            assert_eq!(extra, "#00040");
            return;
        }
    }
    panic!("блок GRP не найден");
}
