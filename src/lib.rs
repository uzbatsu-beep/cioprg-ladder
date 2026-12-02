//! Reader and ladder viewer for YASKAWA YRC1000 `CIOPRG.LST` files.
//!
//! The crate has no dependencies: it parses the listing, rebuilds the ladder
//! rungs, renders them as SVG and produces a single-file HTML application.

pub mod ascii;
pub mod builder;
pub mod check;
pub mod html;
pub mod instr;
pub mod layout;
pub mod model;
pub mod names;
pub mod notes;
pub mod parser;
pub mod search;
pub mod signals;
pub mod selftest;
pub mod svg;

pub use model::{BitRef, Expr, Out, Program, Rung, Section};

use std::path::Path;

/// Read and parse a `.LST` file (any encoding, decoded lossily).
pub fn load(path: &Path) -> std::io::Result<Program> {
    let bytes = std::fs::read(path)?;
    let text = String::from_utf8_lossy(&bytes);
    Ok(parser::parse(&text))
}
