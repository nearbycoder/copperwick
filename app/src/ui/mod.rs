//! The views. `view` picks the phase; `shell` is the window frame around the screens.

pub mod accounts;
pub mod ask;
pub mod bills;
pub mod budget;
pub mod charts;
pub mod dialogs;
pub mod icons;
pub mod import;
pub mod onboarding;
pub mod organize;
pub mod overview;
pub mod reports;
pub mod settings;
pub mod transactions;
pub mod widgets;

use std::sync::OnceLock;

use rune::{Cx, El, ScrollSpec, Tx, col, row, text};
use rune_kit::shell::{Sidebar, SidebarRow, SidebarToggle, SplitView, Toolbar};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit};

use crate::state::{App, Dialog, Phase, Screen, ToastKind};
use crate::theme::{self, Colors, ty};

pub fn view(s: &App, cx: &mut Cx<App>) -> El {
    let dark = s.dark(cx.system_dark());
    let k = theme::kit(dark);
    let c = theme::colors(dark);
    let mut layer: Vec<El> = vec![];
    let body = match &s.phase {
        Phase::Starting => splash(&c),
        Phase::Welcome => onboarding::welcome(s, &k, &c, &mut layer),
        Phase::Locked => onboarding::unlock(s, &k, &c),
        Phase::Failed(msg) => onboarding::failed(msg, &k, &c),
        Phase::Ready => shell(s, cx, &k, &c, &mut layer),
    };
    dialogs::build(s, &k, &c, &mut layer);
    if let Some(t) = toasts(s, &k, &c) {
        layer.push(t);
    }
    rune_kit::root(body.fill(c.paper), layer)
}

fn splash(c: &Colors) -> El {
    col()
        .key("splash")
        .w_full()
        .h_full()
        .center()
        .gap(14.0)
        .fill(c.paper)
        .child(widgets::receipt_mark(c))
        .child(text("Copperwick").font(ty::DISPLAY).color(c.ink))
}

fn nav_icon(sc: Screen) -> &'static rune::Icon {
    match sc {
        Screen::Overview => &icons::OVERVIEW,
        Screen::Transactions => &icons::TRANSACTIONS,
        Screen::Budget => &icons::BUDGET,
        Screen::Reports => &icons::REPORTS,
        Screen::Ask => &icons::ASK,
        Screen::Accounts => &icons::ACCOUNTS,
        Screen::Bills => &icons::BILLS,
        Screen::Organize => &icons::ORGANIZE,
        Screen::Import => &icons::IMPORT,
        Screen::Settings => &icons::SETTINGS,
    }
}

fn sidebar(s: &App, k: &Kit, c: &Colors) -> El {
    let mut sb = Sidebar::new().label("Navigation").row_gap(2.0).header_padding(0.0, 12.0).header(brand(c));
    for sc in Screen::NAV {
        let mut r = SidebarRow::new(sc.title())
            .icon(nav_icon(sc))
            .selected(s.screen == sc)
            .on_select(move |s: &mut App, _: &mut Tx| s.go(sc));
        if sc == Screen::Transactions && s.d.uncategorized > 0 {
            r = r.badge(s.d.uncategorized.to_string());
        }
        if sc == Screen::Bills && s.d.upcoming_7_count > 0 {
            r = r.detail(format!("{} due", s.d.upcoming_7_count));
        }
        sb = sb.child(r.build(k).key(format!("nav-{}", sc.key())));
    }
    sb = sb.footer(
        SidebarRow::new("Settings")
            .icon(&icons::SETTINGS)
            .selected(s.screen == Screen::Settings)
            .on_select(|s: &mut App, _: &mut Tx| s.go(Screen::Settings))
            .build(k)
            .key("nav-settings"),
    );
    sb.build(k)
}

fn brand(c: &Colors) -> El {
    row()
        .key("brand")
        .px(10.0)
        .pt(4.0)
        .pb(6.0)
        .gap(9.0)
        .center_y()
        .child(coin(c, 22.0))
        .child(text("Copperwick").font(ty::TITLE).color(c.ink))
}

/// The copper coin mark.
pub fn coin(c: &Colors, size: f32) -> El {
    let rim = c.copper;
    let face = c.copper.mix(c.gold, 0.25);
    let ink = c.paper;
    rune::canvas(
        rune::Shape::new()
            .fill(widgets_circle([12.0, 12.0], 11.0), rim)
            .fill(widgets_circle([12.0, 12.0], 8.6), face)
            .stroke(vec![[8.0, 9.0], [16.0, 9.0]], 1.6, ink)
            .stroke(vec![[8.0, 12.5], [16.0, 12.5]], 1.6, ink)
            .stroke(vec![[8.0, 16.0], [13.0, 16.0]], 1.6, ink)
            .view_box(24.0, 24.0),
    )
    .size(size, size)
    .a11y_hidden()
}

fn widgets_circle(center: [f32; 2], r: f32) -> Vec<[f32; 2]> {
    static UNIT: OnceLock<[[f32; 2]; 40]> = OnceLock::new();
    let unit = UNIT.get_or_init(|| {
        std::array::from_fn(|i| {
            let (s, c) = (i as f32 / 40.0 * std::f32::consts::TAU).sin_cos();
            [c, s]
        })
    });
    unit.iter().map(|&[ux, uy]| [center[0] + ux * r, center[1] + uy * r]).collect()
}

fn toolbar_actions(s: &App, k: &Kit) -> El {
    let mut r = row().gap(4.0).center_y();
    if !s.undo.is_empty() {
        r = r.child(
            IconButton::new(&icons::UNDO)
                .variant(IconButtonVariant::GhostMuted)
                .help(format!("Undo {}", s.undo.back().map(|a| a.label.as_str()).unwrap_or("")))
                .on_press(|s: &mut App| s.undo())
                .build(k)
                .key("tb-undo"),
        );
    }
    r = r.child(
        IconButton::new(&icons::ASK)
            .variant(IconButtonVariant::GhostMuted)
            .help("Ask a question")
            .shortcut(if cfg!(target_os = "macos") { "⌘K" } else { "Ctrl+K" })
            .on_press(|s: &mut App| s.go(Screen::Ask))
            .build(k)
            .key("tb-ask"),
    );
    r = r.child(
        Button::new("Import")
            .variant(ButtonVariant::Neutral)
            .control_size(ControlSize::Small)
            .on_press(|s: &mut App, tx: &mut Tx| crate::actions::pick_import_file(s, tx))
            .build(k)
            .key("tb-import"),
    );
    r = r.child(
        IconButton::new(&icons::MORE)
            .variant(IconButtonVariant::GhostMuted)
            .label("More")
            .on_press(|s: &mut App, tx: &mut Tx| crate::actions::more_menu(s, tx))
            .build(k)
            .key("tb-more"),
    );
    r
}

fn banners(s: &App, k: &Kit, c: &Colors) -> Option<El> {
    if !s.book.is_sample() {
        return None;
    }
    Some(widgets::banner(
        "banner-sample",
        row().gap(10.0).center_y().child(widgets::pill("Sample", c.copper, c.copper_soft)).child(
            text("You're exploring sample data. Nothing here is real.").font(ty::BODY).color(c.ink).wrap().shrink(),
        ),
        Some(
            Button::new("Start my own ledger")
                .variant(ButtonVariant::Neutral)
                .control_size(ControlSize::Small)
                .on_press(|s: &mut App| s.dialog = Some(Dialog::Confirm(crate::state::Confirm::LeaveSample)))
                .build(k)
                .key("banner-leave-sample"),
        ),
        c.ink,
        c.well,
        c.rule,
    ))
}

fn shell(s: &App, cx: &mut Cx<App>, k: &Kit, c: &Colors, layer: &mut Vec<El>) -> El {
    let content = match s.screen {
        Screen::Overview => overview::view(s, k, c, layer),
        Screen::Transactions => transactions::view(s, k, c, layer),
        Screen::Budget => budget::view(s, k, c, layer),
        Screen::Reports => reports::view(s, k, c, layer),
        Screen::Ask => ask::view(s, k, c, layer),
        Screen::Accounts => accounts::view(s, k, c, layer),
        Screen::Bills => bills::view(s, k, c, layer),
        Screen::Organize => organize::view(s, k, c, layer),
        Screen::Import => import::view(s, k, c, layer),
        Screen::Settings => settings::view(s, k, c, layer),
    };
    let banner = banners(s, k, c);
    // Transactions brings its own scrolling table; everything else scrolls as a centered page.
    let page = if s.screen == Screen::Transactions {
        let mut p = col().key("page").w_full().h_full().min_h(0.0).px(24.0).pt(8.0).pb(16.0).gap(12.0);
        if let Some(b) = banner {
            p = p.child(b);
        }
        p.child(content.grow(1.0).min_h(0.0))
    } else {
        let mut inner = col().key("page").w_full().max_w(1180.0).px(28.0).pt(8.0).pb(36.0).gap(16.0);
        if let Some(b) = banner {
            inner = inner.child(b);
        }
        inner = inner.child(content);
        col().key("page-scroll").w_full().h_full().min_h(0.0).items_center().scroll(ScrollSpec::default()).child(inner)
    };
    let main = col().key("main").w_full().h_full().min_h(0.0).fill(c.paper).child(page);
    SplitView::new(main)
        .sidebar(&s.sidebar, |s: &mut App| &mut s.sidebar, sidebar(s, k, c))
        .toolbar(Toolbar::new().title(s.screen.title()).trailing(toolbar_actions(s, k)))
        .titlebar_inset(cx.titlebar_inset())
        .frame_inset(8.0)
        .toolbar_in_panel()
        .sidebar_padding(14.0, 10.0)
        .sidebar_toggle(SidebarToggle::new().past_lights(16.0).in_header())
        .reduced_motion(cx.is_reduced_motion())
        .build(k)
}

fn toasts(s: &App, k: &Kit, c: &Colors) -> Option<El> {
    if s.toasts.is_empty() {
        return None;
    }
    let mut stack = col()
        .key("toasts")
        .gap(8.0)
        .items_end()
        .pin(None, None, Some(20.0), Some(20.0))
        .live_region(rune::LiveRegion::Polite);
    for t in &s.toasts {
        let (accent, bg) = match t.kind {
            ToastKind::Info => (c.blue, c.card),
            ToastKind::Success => (c.sage, c.card),
            ToastKind::Warning => (c.gold, c.card),
            ToastKind::Error => (c.rose, c.card),
        };
        let id = t.id;
        let mut r = row()
            .key(format!("toast-{id}"))
            .max_w(420.0)
            .px(14.0)
            .py(10.0)
            .gap(10.0)
            .center_y()
            .fill(bg)
            .radius(10.0)
            .border(1.0, c.rule_strong)
            .shadow(6.0, 18.0, rune::Color::BLACK.alpha(0.12))
            .child(rune::el().size(8.0, 8.0).radius(4.0).fill(accent))
            .child(text(t.text.clone()).font(ty::BODY).color(c.ink).wrap().shrink());
        if t.undo {
            r = r.child(
                Button::new("Undo")
                    .variant(ButtonVariant::Ghost)
                    .control_size(ControlSize::Small)
                    .on_press(move |s: &mut App| {
                        s.toasts.retain(|x| x.id != id);
                        s.undo();
                    })
                    .build(k),
            );
        }
        stack = stack.child(r);
    }
    Some(stack)
}
