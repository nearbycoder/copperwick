//! Copperwick's look: warm paper, ink and copper, with a serif for figures and titles.

use std::sync::OnceLock;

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
    /// Window background: warm cotton paper (light) or deep espresso-slate (dark).
    pub paper: Color,
    /// Elevated ledger sheets and cards.
    pub card: Color,
    /// Recessed surfaces: inset code blocks, sample banners, table wells.
    pub well: Color,
    pub ink: Color,
    pub ink_soft: Color,
    pub ink_faint: Color,
    /// Ledger hairlines.
    pub rule: Color,
    pub rule_strong: Color,
    /// Subtle elevation shadow for cards and modals.
    pub shadow: Color,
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
    static LIGHT: OnceLock<Colors> = OnceLock::new();
    static DARK: OnceLock<Colors> = OnceLock::new();
    if dark {
        *DARK.get_or_init(|| Colors {
            dark: true,
            paper: oklch(0.180, 0.011, 58.0),
            card: oklch(0.228, 0.013, 58.0),
            well: oklch(0.152, 0.010, 58.0),
            ink: oklch(0.945, 0.016, 80.0),
            ink_soft: oklch(0.80, 0.018, 75.0),
            ink_faint: oklch(0.64, 0.018, 70.0),
            rule: oklch(0.305, 0.012, 58.0),
            rule_strong: oklch(0.40, 0.015, 58.0),
            shadow: Color::BLACK.alpha(0.28),
            copper: oklch(0.73, 0.135, 52.0),
            copper_soft: oklch(0.33, 0.06, 52.0),
            sage: oklch(0.76, 0.09, 150.0),
            sage_soft: oklch(0.30, 0.045, 150.0),
            rose: oklch(0.73, 0.12, 24.0),
            rose_soft: oklch(0.32, 0.055, 24.0),
            blue: oklch(0.75, 0.07, 245.0),
            gold: oklch(0.82, 0.11, 85.0),
            series: [
                oklch(0.73, 0.135, 52.0),
                oklch(0.75, 0.09, 150.0),
                oklch(0.74, 0.075, 245.0),
                oklch(0.81, 0.11, 85.0),
                oklch(0.71, 0.095, 330.0),
                oklch(0.71, 0.085, 200.0),
                oklch(0.69, 0.11, 25.0),
                oklch(0.62, 0.02, 70.0),
            ],
        })
    } else {
        *LIGHT.get_or_init(|| Colors {
            dark: false,
            paper: oklch(0.960, 0.016, 84.0),
            card: oklch(0.994, 0.005, 84.0),
            well: oklch(0.934, 0.018, 81.0),
            ink: oklch(0.24, 0.016, 58.0),
            ink_soft: oklch(0.43, 0.018, 60.0),
            ink_faint: oklch(0.54, 0.018, 64.0),
            rule: oklch(0.885, 0.018, 80.0),
            rule_strong: oklch(0.79, 0.022, 74.0),
            shadow: oklch(0.24, 0.02, 55.0).alpha(0.055),
            copper: oklch(0.55, 0.14, 46.0),
            copper_soft: oklch(0.92, 0.045, 58.0),
            sage: oklch(0.49, 0.09, 150.0),
            sage_soft: oklch(0.92, 0.032, 150.0),
            rose: oklch(0.52, 0.15, 26.0),
            rose_soft: oklch(0.93, 0.032, 26.0),
            blue: oklch(0.49, 0.08, 245.0),
            gold: oklch(0.68, 0.13, 80.0),
            series: [
                oklch(0.58, 0.14, 46.0),
                oklch(0.56, 0.09, 150.0),
                oklch(0.54, 0.08, 245.0),
                oklch(0.72, 0.12, 84.0),
                oklch(0.55, 0.095, 330.0),
                oklch(0.58, 0.075, 200.0),
                oklch(0.56, 0.13, 25.0),
                oklch(0.66, 0.02, 70.0),
            ],
        })
    }
}

/// The rune-kit theme derived from the palette (cached per color scheme).
pub fn kit(dark: bool) -> Kit {
    static LIGHT: OnceLock<Kit> = OnceLock::new();
    static DARK: OnceLock<Kit> = OnceLock::new();
    let build = |d: bool| {
        let c = colors(d);
        let mut k = Kit::from_palette(PaletteSeed { bg: c.paper, fg: c.ink, accent: c.copper });
        k.radius.sm = 6.0;
        k.radius.md = 9.0;
        k.radius.lg = 13.0;
        k.c.border_focus = c.copper;
        k
    };
    if dark { DARK.get_or_init(|| build(true)).clone() } else { LIGHT.get_or_init(|| build(false)).clone() }
}

const fn serif(size: f32, weight: f32) -> TextStyle {
    let mut t = TextStyle::new(size, weight);
    t.family = Family::Named("Fraunces");
    t.line_height = size * 1.22;
    t
}

const fn serif_figures(size: f32, weight: f32) -> TextStyle {
    let mut t = serif(size, weight);
    t.features = "\"tnum\" 1";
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
    pub const FIGURE_XL: TextStyle = serif_figures(34.0, 560.0);
    pub const FIGURE_L: TextStyle = serif_figures(24.0, 560.0);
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
