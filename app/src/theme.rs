//! Copperwick's look: warm paper, ink and copper, with a serif for figures and titles.

use rune::tok::{Family, TextStyle};
use rune::{Color, oklch};
use rune_kit::{Kit, PaletteSeed};

pub static FRAUNCES: &[u8] = include_bytes!("../assets/fonts/Fraunces-Variable.ttf");

/// Register the bundled faces once, before the first frame lays out text.
pub fn register_fonts() {
    let _ = rune::text::add_font(FRAUNCES);
}

#[derive(Clone, Copy, Debug)]
pub struct Colors {
    pub dark: bool,
    /// Window background: paper.
    pub paper: Color,
    /// Cards and panes.
    pub card: Color,
    /// A slightly deeper paper for wells and table headers.
    pub well: Color,
    pub ink: Color,
    pub ink_soft: Color,
    pub ink_faint: Color,
    /// Ledger rules.
    pub rule: Color,
    pub rule_strong: Color,
    pub copper: Color,
    pub copper_soft: Color,
    pub sage: Color,
    pub sage_soft: Color,
    pub rose: Color,
    pub rose_soft: Color,
    pub blue: Color,
    pub gold: Color,
    /// Chart series, in order.
    pub series: [Color; 8],
}

pub fn colors(dark: bool) -> Colors {
    if dark {
        Colors {
            dark,
            paper: oklch(0.205, 0.012, 60.0),
            card: oklch(0.245, 0.013, 60.0),
            well: oklch(0.225, 0.012, 60.0),
            ink: oklch(0.93, 0.02, 80.0),
            ink_soft: oklch(0.78, 0.02, 75.0),
            ink_faint: oklch(0.62, 0.02, 70.0),
            rule: oklch(0.32, 0.012, 60.0),
            rule_strong: oklch(0.40, 0.014, 60.0),
            copper: oklch(0.72, 0.12, 52.0),
            copper_soft: oklch(0.36, 0.06, 52.0),
            sage: oklch(0.76, 0.08, 150.0),
            sage_soft: oklch(0.33, 0.04, 150.0),
            rose: oklch(0.72, 0.11, 25.0),
            rose_soft: oklch(0.34, 0.05, 25.0),
            blue: oklch(0.74, 0.06, 245.0),
            gold: oklch(0.82, 0.11, 85.0),
            series: [
                oklch(0.72, 0.12, 52.0),
                oklch(0.74, 0.08, 150.0),
                oklch(0.74, 0.07, 245.0),
                oklch(0.80, 0.10, 85.0),
                oklch(0.70, 0.09, 330.0),
                oklch(0.70, 0.08, 200.0),
                oklch(0.68, 0.10, 25.0),
                oklch(0.62, 0.02, 70.0),
            ],
        }
    } else {
        Colors {
            dark,
            paper: oklch(0.962, 0.016, 85.0),
            card: oklch(0.992, 0.006, 85.0),
            well: oklch(0.938, 0.018, 82.0),
            ink: oklch(0.26, 0.015, 60.0),
            ink_soft: oklch(0.45, 0.018, 60.0),
            ink_faint: oklch(0.58, 0.018, 65.0),
            rule: oklch(0.89, 0.018, 80.0),
            rule_strong: oklch(0.80, 0.022, 75.0),
            copper: oklch(0.56, 0.13, 48.0),
            copper_soft: oklch(0.92, 0.04, 60.0),
            sage: oklch(0.52, 0.08, 150.0),
            sage_soft: oklch(0.92, 0.03, 150.0),
            rose: oklch(0.53, 0.14, 28.0),
            rose_soft: oklch(0.93, 0.03, 28.0),
            blue: oklch(0.50, 0.07, 245.0),
            gold: oklch(0.70, 0.12, 80.0),
            series: [
                oklch(0.60, 0.13, 48.0),
                oklch(0.60, 0.08, 150.0),
                oklch(0.56, 0.07, 245.0),
                oklch(0.74, 0.11, 85.0),
                oklch(0.56, 0.09, 330.0),
                oklch(0.60, 0.07, 200.0),
                oklch(0.58, 0.12, 25.0),
                oklch(0.68, 0.02, 70.0),
            ],
        }
    }
}

/// The rune-kit theme derived from the palette.
pub fn kit(dark: bool) -> Kit {
    let c = colors(dark);
    let mut k = Kit::from_palette(PaletteSeed { bg: c.paper, fg: c.ink, accent: c.copper });
    k.radius.sm = 6.0;
    k.radius.md = 9.0;
    k.radius.lg = 13.0;
    k.c.border_focus = c.copper;
    k
}

const fn serif(size: f32, weight: f32) -> TextStyle {
    let mut t = TextStyle::new(size, weight);
    t.family = Family::Named("Fraunces");
    t.line_height = size * 1.22;
    t
}

const fn sans(size: f32, weight: f32) -> TextStyle {
    TextStyle::new(size, weight)
}

const fn figures(size: f32, weight: f32) -> TextStyle {
    let mut t = TextStyle::new(size, weight);
    t.features = "\"tnum\" 1";
    t
}

pub mod ty {
    use super::*;
    /// Screen titles.
    pub const DISPLAY: TextStyle = serif(26.0, 560.0);
    /// Large money figures on tiles.
    pub const FIGURE_XL: TextStyle = serif(34.0, 560.0);
    pub const FIGURE_L: TextStyle = serif(24.0, 560.0);
    pub const TITLE: TextStyle = serif(17.0, 600.0);
    pub const HEADING: TextStyle = sans(13.5, 600.0);
    pub const BODY: TextStyle = sans(13.0, 400.0);
    pub const BODY_MEDIUM: TextStyle = sans(13.0, 500.0);
    pub const SMALL: TextStyle = sans(11.5, 400.0);
    pub const SMALL_MEDIUM: TextStyle = sans(11.5, 550.0);
    /// Section labels: small caps feel.
    pub const LABEL: TextStyle = {
        let mut t = sans(10.5, 650.0);
        t.tracking = 0.06;
        t
    };
    pub const MONEY: TextStyle = figures(13.0, 500.0);
    pub const MONEY_STRONG: TextStyle = figures(13.0, 650.0);
    pub const MONEY_SMALL: TextStyle = figures(11.5, 500.0);
}

/// Money in, money out, nothing: sage, ink, faint.
pub fn amount_color(c: &Colors, minor: i64) -> Color {
    if minor > 0 { c.sage } else { c.ink }
}
