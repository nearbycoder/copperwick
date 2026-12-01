//! Small building blocks shared by the screens.

use rune::{Align, Color, El, col, el, row, text};

use crate::theme::{Colors, ty};

/// A tactile paper ledger card with a hairline border and soft shadow.
pub fn card(c: &Colors) -> El {
    col().w_full().fill(c.card).radius(13.0).border(1.0, c.rule).shadow(1.5, 6.0, c.shadow).padding(18.0).gap(12.0)
}

/// Section label: small, spaced capitals feel.
pub fn label(s: impl Into<String>, c: &Colors) -> El {
    text(s.into().to_uppercase()).font(ty::LABEL).color(c.ink_faint)
}

pub fn body(s: impl Into<String>, c: &Colors) -> El {
    text(s.into()).font(ty::BODY).color(c.ink_soft).wrap()
}

pub fn small(s: impl Into<String>, c: &Colors) -> El {
    text(s.into()).font(ty::SMALL).color(c.ink_faint)
}

/// A big figure tile: label, value, and a line under it.
pub fn tile(key: &str, label_s: &str, value: String, note: El, c: &Colors) -> El {
    col()
        .key(key.to_string())
        .w_full()
        .min_w(0.0)
        .fill(c.card)
        .radius(13.0)
        .border(1.0, c.rule)
        .shadow(1.0, 5.0, c.shadow)
        .padding(16.0)
        .gap(6.0)
        .child(label(label_s, c))
        .child(text(value).key("value").font(ty::FIGURE_L).color(c.ink).truncate())
        .child(note)
}

/// A thin progress bar; red past 100%.
pub fn progress(fraction: f64, c: &Colors, key: impl Into<String>) -> El {
    let f = fraction.clamp(0.0, 1.0) as f32;
    let over = fraction > 1.0;
    let color = if over {
        c.rose
    } else if fraction > 0.85 {
        c.gold
    } else {
        c.sage
    };
    el().key(key.into())
        .w_full()
        .h(6.0)
        .radius(3.0)
        .fill(c.rule)
        .role("progressbar")
        .range_value(f64::from(f) * 100.0, 0.0, 100.0)
        .child(el().key("fill").w_frac(f).h_full().radius(3.0).fill(color))
}

/// A rounded pill with text.
pub fn pill(s: impl Into<String>, fg: Color, bg: Color) -> El {
    row().px(8.0).py(2.5).radius(10.0).fill(bg).child(text(s.into()).font(ty::SMALL_MEDIUM).color(fg))
}

/// Centered message for empty lists.
pub fn empty(title_s: &str, body_s: &str, action: Option<El>, c: &Colors) -> El {
    let mut b = col()
        .w_full()
        .py(48.0)
        .px(24.0)
        .items_center()
        .gap(8.0)
        .child(receipt_mark(c))
        .child(text(title_s.to_string()).font(ty::TITLE).color(c.ink).align(Align::Center))
        .child(text(body_s.to_string()).font(ty::BODY).color(c.ink_soft).wrap().align(Align::Center).max_w(420.0));
    if let Some(a) = action {
        b = b.child(row().pt(8.0).child(a));
    }
    b
}

/// A little torn-receipt glyph used on empty states.
pub fn receipt_mark(c: &Colors) -> El {
    let paper = c.card;
    let line = c.rule_strong;
    let edge = c.copper;
    rune::canvas(
        rune::Shape::new()
            .fill(
                vec![
                    [8.0, 4.0],
                    [40.0, 4.0],
                    [40.0, 46.0],
                    [36.0, 50.0],
                    [32.0, 46.0],
                    [28.0, 50.0],
                    [24.0, 46.0],
                    [20.0, 50.0],
                    [16.0, 46.0],
                    [12.0, 50.0],
                    [8.0, 46.0],
                ],
                paper,
            )
            .stroke(
                vec![
                    [8.0, 4.0],
                    [40.0, 4.0],
                    [40.0, 46.0],
                    [36.0, 50.0],
                    [32.0, 46.0],
                    [28.0, 50.0],
                    [24.0, 46.0],
                    [20.0, 50.0],
                    [16.0, 46.0],
                    [12.0, 50.0],
                    [8.0, 46.0],
                    [8.0, 4.0],
                ],
                1.5,
                edge,
            )
            .stroke(vec![[14.0, 14.0], [34.0, 14.0]], 1.5, line)
            .stroke(vec![[14.0, 22.0], [30.0, 22.0]], 1.5, line)
            .stroke(vec![[14.0, 30.0], [34.0, 30.0]], 1.5, line)
            .stroke(vec![[24.0, 38.0], [34.0, 38.0]], 2.0, edge)
            .view_box(48.0, 54.0),
    )
    .size(44.0, 50.0)
    .a11y_hidden()
}

/// A row of label and value, ruled underneath like a ledger line.
/// The left child always grows and can shrink to zero width so long labels never collide with right-hand controls.
pub fn ledger_line(left: El, right: El, c: &Colors) -> El {
    row()
        .w_full()
        .py(9.0)
        .gap(12.0)
        .center_y()
        .justify_between()
        .border_sides([0.0, 0.0, 1.0, 0.0], c.rule)
        .child(left.grow(1.0).min_w(0.0))
        .child(right)
}

/// A banner across the top of the main pane.
pub fn banner(key: &str, msg: El, action: Option<El>, fg: Color, bg: Color, border: Color) -> El {
    let mut r = row()
        .key(key.to_string())
        .w_full()
        .px(15.0)
        .py(9.0)
        .gap(12.0)
        .center_y()
        .justify_between()
        .fill(bg)
        .border(1.0, border)
        .radius(11.0)
        .child(msg.grow(1.0).min_w(0.0));
    if let Some(a) = action {
        r = r.child(a);
    }
    let _ = fg;
    r
}
