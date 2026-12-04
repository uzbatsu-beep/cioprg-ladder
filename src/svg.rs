//! SVG output for a single rung.

use crate::layout::{layout_rung, Prim, CONTACT_W, COIL_W, ROW_H};
use crate::model::Rung;

const TOP: f64 = 30.0;
const BOTTOM: f64 = 12.0;

fn n(v: f64) -> String {
    let s = format!("{:.1}", v);
    s.trim_end_matches(".0").to_string()
}

pub fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// Draw the rung and return an inline `<svg>` element.
pub fn rung_svg(r: &Rung) -> String {
    let lay = layout_rung(r);
    let w = lay.width + 2.0;
    let h = TOP + lay.rows * ROW_H + BOTTOM;
    let py = |y: f64| TOP + y * ROW_H + ROW_H / 2.0;

    let mut s = String::with_capacity(700 + lay.prims.len() * 220);
    s.push_str(&format!(
        "<svg class=\"ld\" viewBox=\"0 0 {} {}\" width=\"{}\" height=\"{}\">",
        n(w),
        n(h),
        n(w),
        n(h)
    ));

    for p in &lay.prims {
        match p {
            Prim::Wire { x1, y1, x2, y2 } => {
                s.push_str(&format!(
                    "<line class=\"wire\" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"/>",
                    n(*x1),
                    n(py(*y1)),
                    n(*x2),
                    n(py(*y2))
                ));
            }
            Prim::Rail { x, y1, y2 } => {
                s.push_str(&format!(
                    "<line class=\"rail\" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"/>",
                    n(*x),
                    n(py(*y1)),
                    n(*x),
                    n(py(*y2))
                ));
            }
            Prim::Contact {
                x,
                y,
                negated,
                label,
                sig,
            } => {
                let yp = py(*y);
                let l = x + 36.0;
                let r = x + 60.0;
                s.push_str(&format!(
                    "<g class=\"ct\" data-sig=\"{}\"><rect class=\"hit\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"36\"/>",
                    esc(sig),
                    n(*x),
                    n(yp - 18.0),
                    n(CONTACT_W)
                ));
                s.push_str(&format!(
                    "<line class=\"wire\" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"/>",
                    n(*x),
                    n(yp),
                    n(l),
                    n(yp)
                ));
                s.push_str(&format!(
                    "<line class=\"bar\" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"/>",
                    n(l),
                    n(yp - 9.0),
                    n(l),
                    n(yp + 9.0)
                ));
                s.push_str(&format!(
                    "<line class=\"bar\" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"/>",
                    n(r),
                    n(yp - 9.0),
                    n(r),
                    n(yp + 9.0)
                ));
                s.push_str(&format!(
                    "<line class=\"wire\" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"/>",
                    n(r),
                    n(yp),
                    n(x + CONTACT_W),
                    n(yp)
                ));
                if *negated {
                    s.push_str(&format!(
                        "<line class=\"nc\" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"/>",
                        n(l),
                        n(yp + 9.0),
                        n(r),
                        n(yp - 9.0)
                    ));
                }
                s.push_str(&format!(
                    "<text class=\"lbl{}\" x=\"{}\" y=\"{}\" text-anchor=\"middle\">{}</text></g>",
                    if *negated { " neg" } else { "" },
                    n(x + 48.0),
                    n(yp - 13.0),
                    esc(label)
                ));
            }
            Prim::Coil {
                x,
                y,
                negated,
                label,
                sig,
                marker,
            } => {
                let yp = py(*y);
                s.push_str(&format!(
                    "<g class=\"coil\" data-sig=\"{}\"><rect class=\"hit\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"36\"/>",
                    esc(sig),
                    n(*x),
                    n(yp - 18.0),
                    n(COIL_W)
                ));
                s.push_str(&format!(
                    "<line class=\"wire\" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"/>",
                    n(*x),
                    n(yp),
                    n(x + 30.0),
                    n(yp)
                ));
                s.push_str(&format!(
                    "<path class=\"paren\" d=\"M {} {} Q {} {} {} {}\"/>",
                    n(x + 30.0),
                    n(yp - 11.0),
                    n(x + 21.0),
                    n(yp),
                    n(x + 30.0),
                    n(yp + 11.0)
                ));
                s.push_str(&format!(
                    "<path class=\"paren\" d=\"M {} {} Q {} {} {} {}\"/>",
                    n(x + 52.0),
                    n(yp - 11.0),
                    n(x + 61.0),
                    n(yp),
                    n(x + 52.0),
                    n(yp + 11.0)
                ));
                s.push_str(&format!(
                    "<line class=\"wire\" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"/>",
                    n(x + 52.0),
                    n(yp),
                    n(x + COIL_W),
                    n(yp)
                ));
                let cls = if *negated { "lbl neg" } else { "lbl" };
                s.push_str(&format!(
                    "<text class=\"{}\" x=\"{}\" y=\"{}\" text-anchor=\"middle\">{}</text>",
                    cls,
                    n(x + 41.0),
                    n(yp - 13.0),
                    esc(label)
                ));
                if let Some(mk) = marker {
                    s.push_str(&format!(
                        "<text class=\"mk\" x=\"{}\" y=\"{}\" text-anchor=\"middle\">{}</text>",
                        n(x + 41.0),
                        n(yp + 22.0),
                        esc(mk)
                    ));
                }
                if *negated {
                    s.push_str(&format!(
                        "<line class=\"nc\" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"/>",
                        n(x + 22.0),
                        n(yp + 10.0),
                        n(x + 60.0),
                        n(yp - 10.0)
                    ));
                }
                s.push_str("</g>");
            }
            Prim::Box {
                x,
                y,
                w: bw,
                op,
                reset_row,
                args: _,
                writes: _,
                title,
                detail,
                extra,
                tip,
                sig,
            } => {
                let yp = py(*y);
                let data = match sig {
                    Some(s) => format!(" data-sig=\"{}\"", esc(s)),
                    None => String::new(),
                };
                s.push_str(&format!(
                    "<g class=\"box\"{}><title>{}</title>",
                    data,
                    esc(tip)
                ));
                s.push_str(&format!(
                    "<rect class=\"bx\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"4\"/>",
                    n(*x),
                    n(yp - 22.0),
                    n(*bw),
                    n(44.0 + reset_row.unwrap_or(0.0)*ROW_H)
                ));
                if let Some(reset)=reset_row {
                    for (port,row) in [("C",*y),("R",*y+*reset)] {
                        s.push_str(&format!("<text class=\"bd\" x=\"{}\" y=\"{}\" text-anchor=\"end\">{}</text>",n(x-3.0),n(py(row)-4.0),port));
                    }
                }
                if matches!(op.as_str(),"CNT"|"TMR") {
                    s.push_str(&format!("<text class=\"bd\" x=\"{}\" y=\"{}\">Q</text>",n(x+bw+3.0),n(yp-4.0)));
                }
                // Три строки как в руководстве: вход, инструкция, выход.
                if !title.is_empty() {
                    s.push_str(&format!(
                        "<text class=\"bd\" x=\"{}\" y=\"{}\" text-anchor=\"middle\">{}</text>",
                        n(x + bw / 2.0),
                        n(yp - 9.0),
                        esc(title)
                    ));
                }
                s.push_str(&format!(
                    "<text class=\"bt\" x=\"{}\" y=\"{}\" text-anchor=\"middle\">{}</text>",
                    n(x + bw / 2.0),
                    n(yp + 3.0),
                    esc(detail)
                ));
                if !extra.is_empty() {
                    s.push_str(&format!(
                        "<text class=\"bd\" x=\"{}\" y=\"{}\" text-anchor=\"middle\">{}</text>",
                        n(x + bw / 2.0),
                        n(yp + 15.0),
                        esc(extra)
                    ));
                }
                s.push_str("</g>");
            }
        }
    }

    s.push_str("</svg>");
    s
}
