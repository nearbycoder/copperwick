//! Charts drawn by Rune itself. Bars are layout elements, so they spring to new values; lines,
//! gridlines and donuts are vector shapes sized to their element.

use std::sync::OnceLock;

use rune::{Align, Color, El, LineCap, Path, Shape, canvas_with, col, el, row, text};

use crate::theme::{Colors, ty};

pub struct Bar {
    pub label: String,
    pub value: i64,
    pub color: Color,
    /// Optional reference value (e.g. period average); rendered as one clean horizontal guide line.
    pub ghost: Option<i64>,
}

/// Horizontal hairline gridlines + optional dashed reference line behind column/bar charts.
fn chart_backdrop(height: f32, ref_fraction: Option<f32>, c: &Colors) -> El {
    let grid = c.rule.alpha(if c.dark { 0.65 } else { 0.85 });
    let base = c.rule_strong.alpha(0.75);
    let ref_col = c.copper.alpha(0.65);
    canvas_with(move |[w, h], _| {
        if w <= 0.0 || h <= 0.0 {
            return Shape::new();
        }
        let mut s = Shape::new();
        for i in 1..3 {
            let gy = h * i as f32 / 3.0;
            s = s.line([0.0, gy], [w, gy], 1.0, LineCap::Butt, grid);
        }
        s = s.line([0.0, h - 0.5], [w, h - 0.5], 1.0, LineCap::Butt, base);
        if let Some(f) = ref_fraction {
            let ry = (h - f.clamp(0.0, 1.0) * h).clamp(2.0, h - 2.0);
            let dash = 5.0f32;
            let gap = 4.0f32;
            let mut x = 0.0f32;
            while x < w {
                let x2 = (x + dash).min(w);
                s = s.line([x, ry], [x2, ry], 1.25, LineCap::Round, ref_col);
                x += dash + gap;
            }
        }
        s
    })
    .w_full()
    .h(height)
    .a11y_hidden()
}

/// Vertical bars with labels underneath, crisp gridlines and an optional horizontal reference line.
pub fn columns(key: &str, bars: &[Bar], height: f32, fmt: &dyn Fn(i64) -> String, c: &Colors) -> El {
    let max = bars.iter().map(|b| b.value.max(b.ghost.unwrap_or(0))).max().unwrap_or(1).max(1) as f32;
    let ref_frac = bars.iter().find_map(|b| b.ghost).map(|g| g.max(0) as f32 / max);

    let mut cols = row().w_full().h(height + 24.0).gap(10.0).role("list").label("Chart");
    for (i, b) in bars.iter().enumerate() {
        let h = (b.value.max(0) as f32 / max * height).max(3.0);
        let stack = el()
            .w_full()
            .h(height)
            .items_end()
            .justify_center()
            .child(el().key(format!("bar-{i}")).w_frac(0.56).max_w(44.0).h(h).radius(5.0).fill(b.color));
        cols = cols.child(
            col()
                .key(format!("col-{i}"))
                .grow(1.0)
                .min_w(0.0)
                .gap(7.0)
                .items_center()
                .role("listitem")
                .label(format!("{}: {}", b.label, fmt(b.value)))
                .help(format!("{} · {}", b.label, fmt(b.value)))
                .child(stack)
                .child(text(b.label.clone()).font(ty::SMALL).color(c.ink_faint).align(Align::Center)),
        );
    }
    el().key(key.to_string())
        .w_full()
        .h(height + 24.0)
        .child(chart_backdrop(height, ref_frac, c).absolute(0.0, 0.0))
        .child(cols)
}

/// Paired columns per period: income (sage) and spending (copper), with ledger gridlines.
pub fn paired(key: &str, items: &[(String, i64, i64)], height: f32, fmt: &dyn Fn(i64) -> String, c: &Colors) -> El {
    let max = items.iter().map(|(_, a, b)| (*a).max(*b)).max().unwrap_or(1).max(1) as f32;
    let mut r = row().w_full().h(height + 24.0).gap(10.0).role("list").label("Income and spending by month");
    for (i, (label, inc, out)) in items.iter().enumerate() {
        let hi = (inc.max(&0).to_owned() as f32 / max * height).max(3.0);
        let ho = (out.max(&0).to_owned() as f32 / max * height).max(3.0);
        r = r.child(
            col()
                .key(format!("pair-{i}"))
                .grow(1.0)
                .min_w(0.0)
                .gap(7.0)
                .items_center()
                .role("listitem")
                .label(format!("{label}: income {}, spending {}", fmt(*inc), fmt(*out)))
                .help(format!("{label}\nIn {}\nOut {}", fmt(*inc), fmt(*out)))
                .child(
                    row()
                        .h(height)
                        .gap(4.0)
                        .items_end()
                        .child(el().key("in").w(13.0).h(hi).radius(4.0).fill(c.sage))
                        .child(el().key("out").w(13.0).h(ho).radius(4.0).fill(c.copper)),
                )
                .child(text(label.clone()).font(ty::SMALL).color(c.ink_faint)),
        );
    }
    el().key(key.to_string())
        .w_full()
        .h(height + 24.0)
        .child(chart_backdrop(height, None, c).absolute(0.0, 0.0))
        .child(r)
}

/// Horizontal bars: a ranked list (merchants, categories).
pub fn ranked(key: &str, rows: &[(String, i64, Color)], fmt: &dyn Fn(i64) -> String, c: &Colors) -> El {
    let max = rows.iter().map(|r| r.1).max().unwrap_or(1).max(1) as f32;
    let mut list = col().key(key.to_string()).w_full().gap(11.0).role("list");
    for (i, (name, v, color)) in rows.iter().enumerate() {
        let f = (*v as f32 / max).clamp(0.02, 1.0);
        list = list.child(
            col()
                .key(format!("rank-{i}"))
                .w_full()
                .gap(5.0)
                .role("listitem")
                .label(format!("{name}: {}", fmt(*v)))
                .child(
                    row()
                        .w_full()
                        .gap(12.0)
                        .justify_between()
                        .child(text(name.clone()).font(ty::BODY).color(c.ink).truncate().grow(1.0).min_w(0.0))
                        .child(text(fmt(*v)).font(ty::MONEY).color(c.ink_soft)),
                )
                .child(
                    el().w_full()
                        .h(7.0)
                        .radius(3.5)
                        .fill(c.rule)
                        .child(el().key("fill").w_frac(f).h_full().radius(3.5).fill(*color)),
                ),
        );
    }
    list
}

/// A filled area line (net worth), with gridlines, subtle glow halo on the latest point and optional range labels.
pub fn area(key: &str, values: &[i64], c: &Colors, height: f32) -> El {
    let vals: Vec<f32> = values.iter().map(|v| *v as f32).collect();
    let line = c.copper;
    let fill = c.copper.alpha(if c.dark { 0.16 } else { 0.12 });
    let halo = c.copper.alpha(0.24);
    let center_dot = c.card;
    let grid = c.rule.alpha(0.8);
    canvas_with(move |[w, h], _scale| {
        if vals.len() < 2 || w <= 0.0 {
            return Shape::new();
        }
        let (lo, hi) = vals.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
        let pad = ((hi - lo) * 0.14).max(1.0);
        let (lo, hi) = (lo - pad, hi + pad);
        let x = |i: usize| i as f32 / (vals.len() - 1) as f32 * (w - 14.0) + 7.0;
        let y = |v: f32| h - 8.0 - (v - lo) / (hi - lo) * (h - 18.0);
        let pts: Vec<[f32; 2]> = vals.iter().enumerate().map(|(i, v)| [x(i), y(*v)]).collect();
        let mut path = Path::new().move_to([pts[0][0], h]);
        for p in &pts {
            path = path.line_to(*p);
        }
        path = path.line_to([pts[pts.len() - 1][0], h]).close();
        let mut s = Shape::new();
        for g in 1..4 {
            let gy = h * g as f32 / 4.0;
            s = s.line([0.0, gy], [w, gy], 1.0, LineCap::Butt, grid);
        }
        let last = pts[pts.len() - 1];
        s.fill_path(&path, fill)
            .stroke(pts, 2.25, line)
            .fill(circle(last, 8.5), halo)
            .fill(circle(last, 4.5), line)
            .fill(circle(last, 2.0), center_dot)
    })
    .key(key.to_string())
    .w_full()
    .h(height)
}

fn circle(center: [f32; 2], r: f32) -> Vec<[f32; 2]> {
    static UNIT: OnceLock<[[f32; 2]; 24]> = OnceLock::new();
    let unit = UNIT.get_or_init(|| {
        std::array::from_fn(|i| {
            let (s, c) = (i as f32 / 24.0 * std::f32::consts::TAU).sin_cos();
            [c, s]
        })
    });
    unit.iter().map(|&[ux, uy]| [center[0] + ux * r, center[1] + uy * r]).collect()
}

/// A donut of shares, biggest first, with a total in the middle.
pub fn donut(key: &str, parts: &[(f32, Color)], center_value: String, center_label: &str, size: f32, c: &Colors) -> El {
    let total: f32 = parts.iter().map(|p| p.0).sum::<f32>().max(f32::EPSILON);
    let segs: Vec<(f32, Color)> = parts.iter().map(|(v, col)| (*v / total, *col)).collect();
    let track = c.rule;
    let ring = canvas_with(move |[w, h], _| {
        let cx = w / 2.0;
        let cy = h / 2.0;
        let r_out = w.min(h) / 2.0 - 2.0;
        let r_in = r_out * 0.67;
        let mut s = Shape::new();
        s = s.fill_path(&ring_path(cx, cy, r_out, r_in, 0.0, 1.0), track);
        let mut start = 0.0f32;
        for (share, col) in &segs {
            let end = start + share;
            if *share > 0.002 {
                // Clamp the inter-slice gap so very small slices never invert `t0 > t1`.
                let gap = (*share * 0.25).min(0.0025);
                s = s.fill_path(&ring_path(cx, cy, r_out, r_in, start + gap, end - gap), *col);
            }
            start = end;
        }
        s
    })
    .size(size, size)
    .a11y_hidden();
    el().key(key.to_string()).size(size, size).center().child(ring.absolute(0.0, 0.0)).child(
        col()
            .items_center()
            .gap(2.0)
            .child(text(center_value).font(ty::FIGURE_L).color(c.ink))
            .child(text(center_label.to_string()).font(ty::SMALL).color(c.ink_faint)),
    )
}

fn ring_path(cx: f32, cy: f32, ro: f32, ri: f32, t0: f32, t1: f32) -> Path {
    let steps = ((t1 - t0) * 96.0).ceil().max(2.0) as usize;
    let span = t1 - t0;
    let inv_steps = 1.0 / steps as f32;
    let mut dirs: Vec<[f32; 2]> = Vec::with_capacity(steps + 1);
    let mut p = Path::new();
    for i in 0..=steps {
        let a = (t0 + span * (i as f32 * inv_steps)) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        let (sa, ca) = a.sin_cos();
        dirs.push([ca, sa]);
        let pt = [cx + ca * ro, cy + sa * ro];
        p = if i == 0 { p.move_to(pt) } else { p.line_to(pt) };
    }
    for &[ca, sa] in dirs.iter().rev() {
        p = p.line_to([cx + ca * ri, cy + sa * ri]);
    }
    p.close()
}

/// A legend row: swatch, name, value.
pub fn legend(rows: &[(String, String, Color)], c: &Colors) -> El {
    let mut l = col().w_full().gap(8.0);
    for (name, value, color) in rows {
        l = l.child(
            row()
                .w_full()
                .gap(10.0)
                .center_y()
                .child(el().size(9.0, 9.0).radius(3.0).fill(*color))
                .child(text(name.clone()).font(ty::BODY).color(c.ink).truncate().grow(1.0).min_w(0.0))
                .child(text(value.clone()).font(ty::MONEY).color(c.ink_soft)),
        );
    }
    l
}
