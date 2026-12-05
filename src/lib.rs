//! Reader and ladder viewer for YASKAWA YRC1000 `CIOPRG.LST` files.
//!
//! The crate has no dependencies: it parses the listing, rebuilds the ladder
//! rungs, renders them as SVG and produces a single-file HTML application.

pub mod ascii;
pub mod builder;
pub mod check;
pub mod compare;
pub mod impact;
pub mod html;
pub mod instr;
pub mod layout;
pub mod model;
pub mod names;
pub mod notes;
pub mod parser;
pub mod project;
pub mod search;
pub mod signals;
pub mod selftest;
pub mod svg;
pub mod theme;
pub mod trace;

pub use model::{BitRef, Expr, Out, Program, Rung, Section};

use std::path::Path;

/// Читает ASCII/UTF-8 (включая BOM); недопустимая кодировка — ошибка.
pub fn load(path: &Path) -> std::io::Result<Program> {
    let bytes = std::fs::read(path)?;
    let text = std::str::from_utf8(&bytes).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    Ok(parser::parse(text))
}

pub mod inventory;

pub mod project_report;
