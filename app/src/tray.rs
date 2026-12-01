//! The menu-bar (macOS) / system-tray (Windows, Linux) icon: this month at a glance and quick
//! actions.

use rune::{AppHandle, Tray, TrayEvent, TrayIcon, TrayItem, TraySpec, Tx};

use crate::state::{App, Screen};

/// A coin with three ledger lines, drawn per pixel with smooth edges. Black on clear for the
/// macOS template image; copper elsewhere.
pub fn icon(template: bool) -> TrayIcon {
    const N: u32 = 36;
    let c = N as f32 / 2.0;
    let mut px = vec![0u8; (N * N * 4) as usize];
    let (r, g, b) = if template { (0, 0, 0) } else { (0xC6, 0x74, 0x3F) };
    let seg = |x: f32, y: f32, ax: f32, bx: f32, cy: f32, half: f32| -> f32 {
        let dx = if x < ax {
            ax - x
        } else if x > bx {
            x - bx
        } else {
            0.0
        };
        let d = (dx * dx + (y - cy) * (y - cy)).sqrt();
        (half + 0.5 - d).clamp(0.0, 1.0)
    };
    for y in 0..N {
        for x in 0..N {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;
            let d = ((fx - c) * (fx - c) + (fy - c) * (fy - c)).sqrt();
            let ring = ((16.5 - d).clamp(0.0, 1.0)) * ((d - 13.0).clamp(0.0, 1.0));
            let lines = seg(fx, fy, 11.5, 24.5, 13.0, 1.6)
                .max(seg(fx, fy, 11.5, 24.5, 18.0, 1.6))
                .max(seg(fx, fy, 11.5, 19.5, 23.0, 1.6));
            let a = ring.max(lines);
            let i = ((y * N + x) * 4) as usize;
            px[i] = r;
            px[i + 1] = g;
            px[i + 2] = b;
            px[i + 3] = (a * 255.0).round() as u8;
        }
    }
    TrayIcon::rgba(N, N, px).template(template)
}

pub fn menu(s: &App) -> Vec<TrayItem> {
    let mut items = vec![TrayItem::action("open", "Open Copperwick")];
    if s.phase == crate::state::Phase::Ready {
        let spent = s.money(s.d.this_month.spending);
        let summary = match &s.d.budget {
            Some(b) if b.budgeted > 0 => {
                format!("{}: {spent} spent of {} budgeted", s.month.label(), s.money(b.budgeted))
            }
            _ => format!("{}: {spent} spent", s.month.label()),
        };
        items.push(TrayItem::action("summary", summary).enabled(false));
        if s.d.uncategorized > 0 {
            items.push(TrayItem::action("review", format!("Review {} uncategorized…", s.d.uncategorized)));
        }
    }
    items.extend([
        TrayItem::Separator,
        TrayItem::action("import", "Import a bank file…"),
        TrayItem::action("ask", "Ask a question…"),
        TrayItem::Separator,
        TrayItem::action("quit", "Quit Copperwick"),
    ]);
    items
}

pub fn start(handle: AppHandle<App>) -> Option<Tray> {
    let spec = TraySpec::new(crate::APP_ID, "Copperwick", icon(cfg!(target_os = "macos")))
        .tooltip("Copperwick")
        .icon_name("copperwick")
        .menu(vec![TrayItem::action("open", "Open Copperwick"), TrayItem::action("quit", "Quit Copperwick")]);
    let h = handle.clone();
    Tray::new(spec, move |event| match event {
        TrayEvent::Activate { token } => match token {
            Some(t) => h.activate(t),
            None => h.open(),
        },
        TrayEvent::Menu(id) => {
            h.open();
            match id.as_str() {
                "quit" => h.quit(),
                "import" => h.update(|s: &mut App, tx: &mut Tx| crate::actions::pick_import_file(s, tx)),
                "ask" => h.update(|s: &mut App, _: &mut Tx| s.go(Screen::Ask)),
                "review" => h.update(|s: &mut App, _: &mut Tx| {
                    s.txv.category = Some(None);
                    s.refresh_txn_rows();
                    s.go(Screen::Transactions);
                }),
                _ => {}
            }
        }
        _ => {}
    })
    .map_err(|e| eprintln!("copperwick: no tray icon ({e})"))
    .ok()
}
