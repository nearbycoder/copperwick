//! Charts drawn by Rune itself. Bars are layout elements, so they spring to new values; lines and
//! donuts are vector shapes sized to their element.

use rune::{Align, Color, El, LineCap, Path, Shape, canvas_with, col, el, row, text};

use crate::theme::{Colors, ty};

pub struct Bar {
    pub label: String,
    pub value: i64,
    pub color: Color,
    /// A second, lighter bar behind (budget, last year…).
    pub ghost: Option<i64>,
}

/// Vertical bars with labels underneath and the value on hover/assistive tech.
pub fn columns(key: &str, bars: &[Bar], height: f32, fmt: &dyn Fn(i64) -> String, c: &Colors) -> El {
    let max = bars.iter().map(|b| b.value.max(b.ghost.unwrap_or(0))).max().unwrap_or(1).max(1) as f32;
    let mut r = row().key(key.to_string()).w_full().h(height + 22.0).gap(8.0).role("list").label("Chart");
    for (i, b) in bars.iter().enumerate() {
        let h = (b.value.max(0) as f32 / max * height).max(2.0);
        let mut stack = el().w_full().h(height).items_end().justify_center();
        if let Some(g) = b.ghost {
            let gh = (g.max(0) as f32 / max * height).max(2.0);
            stack =
                stack.child(el().absolute(0.0, height - gh).w_frac(1.0).h(gh).radius(5.0).border(1.0, c.rule_strong));
        }
        stack = stack.child(el().key(format!("bar-{i}")).w_frac(0.62).h(h).radius(5.0).fill(b.color));
        r = r.child(
            col()
                .key(format!("col-{i}"))
                .grow(1.0)
                .gap(6.0)
                .items_center()
                .role("listitem")
                .label(format!("{}: {}", b.label, fmt(b.value)))
                .help(format!("{} · {}", b.label, fmt(b.value)))
                .child(stack)
                .child(text(b.label.clone()).font(ty::SMALL).color(c.ink_faint).align(Align::Center)),
        );
    }
    r
}

/// Paired columns per period: income (sage) and spending (copper).
pub fn paired(key: &str, items: &[(String, i64, i64)], height: f32, fmt: &dyn Fn(i64) -> String, c: &Colors) -> El {
    let max = items.iter().map(|(_, a, b)| (*a).max(*b)).max().unwrap_or(1).max(1) as f32;
    let mut r = row()
        .key(key.to_string())
        .w_full()
        .h(height + 22.0)
        .gap(10.0)
        .role("list")
        .label("Income and spending by month");
    for (i, (label, inc, out)) in items.iter().enumerate() {
        let hi = (inc.max(&0).to_owned() as f32 / max * height).max(2.0);
        let ho = (out.max(&0).to_owned() as f32 / max * height).max(2.0);
        r = r.child(
            col()
                .key(format!("pair-{i}"))
                .grow(1.0)
                .gap(6.0)
                .items_center()
                .role("listitem")
                .label(format!("{label}: income {}, spending {}", fmt(*inc), fmt(*out)))
                .help(format!("{label}\nIn {}\nOut {}", fmt(*inc), fmt(*out)))
                .child(
                    row()
                        .h(height)
                        .gap(3.0)
                        .items_end()
                        .child(el().key("in").w(12.0).h(hi).radius(4.0).fill(c.sage))
                        .child(el().key("out").w(12.0).h(ho).radius(4.0).fill(c.copper)),
                )
                .child(text(label.clone()).font(ty::SMALL).color(c.ink_faint)),
        );
    }
    r
}

/// Horizontal bars: a ranked list (merchants, categories).
pub fn ranked(key: &str, rows: &[(String, i64, Color)], fmt: &dyn Fn(i64) -> String, c: &Colors) -> El {
    let max = rows.iter().map(|r| r.1).max().unwrap_or(1).max(1) as f32;
    let mut list = col().key(key.to_string()).w_full().gap(10.0).role("list");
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
                        .justify_between()
                        .child(text(name.clone()).font(ty::BODY).color(c.ink).truncate())
                        .child(text(fmt(*v)).font(ty::MONEY).color(c.ink_soft)),
                )
                .child(
                    el().w_full()
                        .h(8.0)
                        .radius(4.0)
                        .fill(c.rule)
                        .child(el().key("fill").w_frac(f).h_full().radius(4.0).fill(*color)),
                ),
        );
    }
    list
}

/// A filled area line (net worth), with the last point marked.
pub fn area(key: &str, values: &[i64], c: &Colors, height: f32) -> El {
    let vals: Vec<f32> = values.iter().map(|v| *v as f32).collect();
    let line = c.copper;
    let fill = c.copper.alpha(0.14);
    let grid = c.rule;
    canvas_with(move |[w, h], _scale| {
        if vals.len() < 2 || w <= 0.0 {
            return Shape::new();
        }
        let (lo, hi) = vals.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
        let pad = ((hi - lo) * 0.12).max(1.0);
        let (lo, hi) = (lo - pad, hi + pad);
        let x = |i: usize| i as f32 / (vals.len() - 1) as f32 * (w - 8.0) + 4.0;
        let y = |v: f32| h - 6.0 - (v - lo) / (hi - lo) * (h - 14.0);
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
        s.fill_path(&path, fill).stroke(pts, 2.0, line).fill(circle(last, 4.0), line)
    })
    .key(key.to_string())
    .w_full()
    .h(height)
}

fn circle(center: [f32; 2], r: f32) -> Vec<[f32; 2]> {
    (0..20)
        .map(|i| {
            let a = i as f32 / 20.0 * std::f32::consts::TAU;
            [center[0] + a.cos() * r, center[1] + a.sin() * r]
        })
        .collect()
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
        let r_in = r_out * 0.66;
        let mut s = Shape::new();
        s = s.fill_path(&ring_path(cx, cy, r_out, r_in, 0.0, 1.0), track);
        let mut start = 0.0f32;
        for (share, col) in &segs {
            let end = start + share;
            if *share > 0.002 {
                s = s.fill_path(&ring_path(cx, cy, r_out, r_in, start + 0.002, end - 0.002), *col);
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
    let ang = |t: f32| t * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
    let mut p = Path::new();
    for i in 0..=steps {
        let a = ang(t0 + (t1 - t0) * i as f32 / steps as f32);
        let pt = [cx + a.cos() * ro, cy + a.sin() * ro];
        p = if i == 0 { p.move_to(pt) } else { p.line_to(pt) };
    }
    for i in (0..=steps).rev() {
        let a = ang(t0 + (t1 - t0) * i as f32 / steps as f32);
        p = p.line_to([cx + a.cos() * ri, cy + a.sin() * ri]);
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
                .child(el().size(10.0, 10.0).radius(3.0).fill(*color))
                .child(text(name.clone()).font(ty::BODY).color(c.ink).truncate().grow(1.0))
                .child(text(value.clone()).font(ty::MONEY).color(c.ink_soft)),
        );
    }
    l
}
