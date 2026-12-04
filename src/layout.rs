//! Geometry of one rung.
//!
//! The tree is laid out on a grid where the vertical unit is a *row* (one
//! horizontal wire) and the horizontal unit is a pixel.  A layout always
//! connects to the rest of the diagram at row 0, which makes a series chain a
//! simple left-to-right concatenation and a parallel group a vertical stack of
//! branches between two vertical rails.

use crate::instr;
use crate::model::{CoilKind, Expr, Out, Rung};

/// Vertical distance between two branch wires, pixels.
pub const ROW_H: f64 = 46.0;
/// Width of one contact including its leads, pixels.
pub const CONTACT_W: f64 = 104.0;
/// Width of a coil including its leads, pixels.
pub const COIL_W: f64 = 92.0;
/// Gap between a rail and the first/last element of a rung.
pub const RAIL_GAP: f64 = 14.0;
/// Расстояние между соседними выходными элементами каскада.
pub const OUT_GAP: f64 = 20.0;
/// Approximate advance of the 11 px monospace font.
pub const CHAR_W: f64 = 6.55;

/// One drawing primitive in rung-local coordinates (x: px, y: rows).
#[derive(Debug, Clone, PartialEq)]
pub enum Prim {
    Wire {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
    },
    Rail {
        x: f64,
        y1: f64,
        y2: f64,
    },
    Contact {
        x: f64,
        y: f64,
        negated: bool,
        label: String,
        sig: String,
    },
    Coil {
        x: f64,
        y: f64,
        negated: bool,
        label: String,
        sig: String,
        marker: Option<String>,
    },
    Box {
        x: f64,
        y: f64,
        w: f64,
        /// Reset port row relative to the count port (CNT only).
        reset_row: Option<f64>,
        /// Мнемоника инструкции (MOV, ADD, TMR, GRP ...).
        op: String,
        title: String,
        detail: String,
        /// Третья строка блока (например, приёмник D или адрес GOUT).
        extra: String,
        /// Параметры инструкции в исходном порядке.
        args: Vec<String>,
        /// true — параметр является назначением (нижняя строка).
        writes: Vec<bool>,
        tip: String,
        sig: Option<String>,
    },
}

impl Prim {
    pub fn shifted(&self, dx: f64, dy: f64) -> Prim {
        match self {
            Prim::Wire { x1, y1, x2, y2 } => Prim::Wire {
                x1: x1 + dx,
                y1: y1 + dy,
                x2: x2 + dx,
                y2: y2 + dy,
            },
            Prim::Rail { x, y1, y2 } => Prim::Rail {
                x: x + dx,
                y1: y1 + dy,
                y2: y2 + dy,
            },
            Prim::Contact {
                x,
                y,
                negated,
                label,
                sig,
            } => Prim::Contact {
                x: x + dx,
                y: y + dy,
                negated: *negated,
                label: label.clone(),
                sig: sig.clone(),
            },
            Prim::Coil {
                x,
                y,
                negated,
                label,
                sig,
                marker,
            } => Prim::Coil {
                x: x + dx,
                y: y + dy,
                negated: *negated,
                label: label.clone(),
                sig: sig.clone(),
                marker: marker.clone(),
            },
            Prim::Box {
                x,
                y,
                w,
                reset_row,
                op,
                title,
                detail,
                extra,
                args,
                writes,
                tip,
                sig,
            } => Prim::Box {
                x: x + dx,
                y: y + dy,
                w: *w,
                reset_row: *reset_row,
                op: op.clone(),
                title: title.clone(),
                detail: detail.clone(),
                extra: extra.clone(),
                args: args.clone(),
                writes: writes.clone(),
                tip: tip.clone(),
                sig: sig.clone(),
            },
        }
    }
}

/// Result of laying out a subtree.
#[derive(Debug, Clone, Default)]
pub struct Lay {
    pub rows: f64,
    pub width: f64,
    pub prims: Vec<Prim>,
}

pub fn layout_expr(e: &Expr) -> Lay {
    match e {
        Expr::Bit(bit, negated) => Lay {
            rows: 1.0,
            width: CONTACT_W,
            prims: vec![Prim::Contact {
                x: 0.0,
                y: 0.0,
                negated: *negated,
                label: bit.label().to_string(),
                sig: bit.addr().to_string(),
            }],
        },
        Expr::And(children) => {
            let mut prims = Vec::new();
            let mut x = 0.0;
            let mut rows: f64 = 1.0;
            for child in children {
                let l = layout_expr(child);
                rows = rows.max(l.rows);
                for p in &l.prims {
                    prims.push(p.shifted(x, 0.0));
                }
                x += l.width;
            }
            Lay {
                rows,
                width: x,
                prims,
            }
        }
        Expr::Or(children) => {
            if children.len() == 1 {
                return layout_expr(&children[0]);
            }
            let lays: Vec<Lay> = children.iter().map(layout_expr).collect();
            let inner = lays.iter().map(|l| l.width).fold(0.0, f64::max);
            let right_rail = inner + RAIL_GAP;
            let mut prims = Vec::new();
            let mut y = 0.0;
            for l in &lays {
                for p in &l.prims {
                    prims.push(p.shifted(RAIL_GAP, y));
                }
                prims.push(Prim::Wire {
                    x1: 0.0,
                    y1: y,
                    x2: RAIL_GAP,
                    y2: y,
                });
                prims.push(Prim::Wire {
                    x1: RAIL_GAP + l.width,
                    y1: y,
                    x2: right_rail,
                    y2: y,
                });
                y += l.rows;
            }
            prims.push(Prim::Rail {
                x: 0.0,
                y1: -0.5,
                y2: y - 0.5,
            });
            prims.push(Prim::Rail {
                x: right_rail,
                y1: -0.5,
                y2: y - 0.5,
            });
            Lay {
                rows: y,
                width: right_rail,
                prims,
            }
        }
    }
}

/// Full layout of a rung: condition, driven instruction and the two rails.
#[derive(Debug, Clone, Default)]
pub struct RungLayout {
    pub rows: f64,
    pub width: f64,
    pub prims: Vec<Prim>,
}

pub fn layout_rung(r: &Rung) -> RungLayout {
    let mut prims: Vec<Prim> = Vec::new();
    // The condition starts right at the power rail so that a parallel group
    // does not draw a second vertical line next to it.
    let mut x = 0.0;
    let mut rows: f64 = 1.0;

    if let Some(cond) = &r.cond {
        let l = layout_expr(cond);
        rows = rows.max(l.rows);
        for p in &l.prims {
            prims.push(p.shifted(x, 0.0));
        }
        x += l.width;
    }

    // Independent C and R circuits terminate at separate ports of a single
    // CNT box. Never merge their wires with an OR rail.
    let reset_row = r.counter_reset.as_ref().map(|reset| {
        let reset_y = rows;
        let l = layout_expr(&reset.condition);
        for p in &l.prims { prims.push(p.shifted(0.0, reset_y)); }
        let count_end = x;
        x = x.max(l.width) + OUT_GAP;
        prims.push(Prim::Wire { x1: count_end, y1: 0.0, x2: x, y2: 0.0 });
        prims.push(Prim::Wire { x1: l.width, y1: reset_y, x2: x, y2: reset_y });
        rows += l.rows;
        reset_y
    });

    // Выходные инструкции цепи: основная и каскад за ней (`TMR` + `OUT`).
    let outputs: Vec<&Out> = r.outputs().collect();
    for (k, out) in outputs.iter().enumerate() {
        if k > 0 {
            // провод между соседними выходными элементами
            prims.push(Prim::Wire {
                x1: x,
                y1: 0.0,
                x2: x + OUT_GAP,
                y2: 0.0,
            });
            x += OUT_GAP;
        }
        match *out {
            Out::Coil {
                bit,
                negated,
                kind,
            } => {
                let marker = match kind {
                    CoilKind::Out => None,
                    CoilKind::Set => Some("S".to_string()),
                    CoilKind::Reset => Some("R".to_string()),
                };
                prims.push(Prim::Coil {
                    x,
                    y: 0.0,
                    negated: *negated,
                    label: bit.label().to_string(),
                    sig: bit.addr().to_string(),
                    marker,
                });
                x += COIL_W;
            }
            Out::Func { op, args, line } => {
                let (title, detail, extra) = box_lines(op, args);
                let writes: Vec<bool> = args
                    .iter()
                    .enumerate()
                    .map(|(i, _)| {
                        !matches!(
                            instr::info(op)
                                .and_then(|info| info.params.get(i))
                                .map(|p| p.role)
                                .unwrap_or(instr::Role::Read),
                            instr::Role::Read
                        )
                    })
                    .collect();
                let w = box_width(&title, &detail, &extra);
                let sig = args
                    .last()
                    .filter(|a| a.starts_with('#'))
                    .map(|a| a.trim_start_matches('#').to_string());
                prims.push(Prim::Box {
                    x,
                    y: 0.0,
                    w,
                    reset_row: if k == 0 { reset_row } else { None },
                    op: op.clone(),
                    title,
                    detail,
                    extra,
                    args: args.clone(),
                    writes,
                    tip: format!("стр. {}: {} {}", line, op, args.join(",")),
                    sig,
                });
                x += w;
            }
        }
    }

    let width = x + RAIL_GAP;
    // Rails reach half a row past the first and the last wire so that a rung
    // with a single condition still shows a visible power rail.
    prims.push(Prim::Rail {
        x: 0.0,
        y1: -0.5,
        y2: rows - 0.5,
    });
    prims.push(Prim::Rail {
        x: width,
        y1: -0.5,
        y2: rows - 0.5,
    });
    prims.push(Prim::Wire {
        x1: x,
        y1: 0.0,
        x2: width,
        y2: 0.0,
    });

    RungLayout {
        rows,
        width,
        prims,
    }
}

/// Строки блока по ролям параметров из базы инструкций:
/// источники — сверху, назначение — снизу, мнемоника — в середине.
///
/// Так `TMR D,S` показывает Set Value сверху и Curr Value снизу, `CMP S1,S2` —
/// только два источника, `BMOV S,n,D` — `S, n` сверху и `D` снизу.
fn box_lines(op: &str, args: &[String]) -> (String, String, String) {
    let mut top: Vec<String> = Vec::new();
    let mut bottom: Vec<String> = Vec::new();

    for (i, arg) in args.iter().enumerate() {
        let role = instr::info(op)
            .and_then(|info| info.params.get(i))
            .map(|p| p.role)
            .unwrap_or(instr::Role::Read);
        match role {
            instr::Role::Read => top.push(arg.clone()),
            instr::Role::Write | instr::Role::ReadWrite => bottom.push(arg.clone()),
        }
    }

    // MUL: произведение занимает D и D+1 — показываем оба регистра
    if op == "MUL" && args.len() >= 3 {
        if let Some(next) = crate::signals::offset_addr(&args[2], 1) {
            bottom = vec![args[2].clone(), next];
        }
    }

    (top.join(", "), op.to_string(), bottom.join(", "))
}

fn box_width(title: &str, detail: &str, extra: &str) -> f64 {
    let chars = title
        .chars()
        .count()
        .max(detail.chars().count())
        .max(extra.chars().count());
    (chars as f64 * CHAR_W + 26.0).max(126.0)
}
