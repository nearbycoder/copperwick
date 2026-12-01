//! Line icons, 16 point, drawn in the current colour.

use rune::Icon;

macro_rules! icon {
    ($id:ident, $name:literal, $body:literal) => {
        pub static $id: Icon = Icon { name: $name, view: 16.0, body: $body };
    };
}

icon!(OVERVIEW, "cw-overview", r#"<path d="M2.5 13.5V7.2L8 2.8l5.5 4.4v6.3H9.8V9.8H6.2v3.7z" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round"/>"#);
icon!(TRANSACTIONS, "cw-transactions", r#"<path d="M3 4h10M3 8h10M3 12h6" stroke="currentColor" stroke-width="1.2" stroke-linecap="round" fill="none"/><circle cx="12.5" cy="12" r="1.2" fill="currentColor"/>"#);
icon!(BUDGET, "cw-budget", r#"<rect x="2.5" y="3.5" width="11" height="9" rx="1.6" fill="none" stroke="currentColor" stroke-width="1.2"/><path d="M2.8 4.2L8 8.4l5.2-4.2" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round"/>"#);
icon!(REPORTS, "cw-reports", r#"<path d="M3 13V9M6.3 13V5.5M9.7 13V7.5M13 13V3" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" fill="none"/>"#);
icon!(ASK, "cw-ask", r#"<path d="M3 3.5h10a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1H8.5L5.5 14v-2.5H3a1 1 0 0 1-1-1v-6a1 1 0 0 1 1-1z" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round"/><path d="M5.5 7.5h5" stroke="currentColor" stroke-width="1.2" stroke-linecap="round"/>"#);
icon!(ACCOUNTS, "cw-accounts", r#"<path d="M2.5 6.2L8 3l5.5 3.2M3.5 6.5v5.5M6.5 6.5v5.5M9.5 6.5v5.5M12.5 6.5v5.5M2.5 13h11" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linecap="round" stroke-linejoin="round"/>"#);
icon!(BILLS, "cw-bills", r#"<rect x="2.5" y="3.5" width="11" height="10" rx="1.6" fill="none" stroke="currentColor" stroke-width="1.2"/><path d="M2.5 6.5h11M5.5 2.5v2M10.5 2.5v2" stroke="currentColor" stroke-width="1.2" stroke-linecap="round"/><circle cx="8" cy="10" r="1.3" fill="currentColor"/>"#);
icon!(ORGANIZE, "cw-organize", r#"<path d="M2.8 8.6V3.3a.5.5 0 0 1 .5-.5h5.3l4.6 4.6a1 1 0 0 1 0 1.4l-3.9 3.9a1 1 0 0 1-1.4 0z" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round"/><circle cx="5.6" cy="5.6" r="1.1" fill="currentColor"/>"#);
icon!(IMPORT, "cw-import", r#"<path d="M8 2.5v7.5M5 7l3 3 3-3M2.5 10.5v2a1 1 0 0 0 1 1h9a1 1 0 0 0 1-1v-2" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linecap="round" stroke-linejoin="round"/>"#);
icon!(SETTINGS, "cw-settings", r#"<path d="M3 5h10M3 11h10" stroke="currentColor" stroke-width="1.2" stroke-linecap="round"/><circle cx="6" cy="5" r="1.6" fill="currentColor"/><circle cx="10.5" cy="11" r="1.6" fill="currentColor"/>"#);
icon!(LOCK, "cw-lock", r#"<rect x="3.5" y="7" width="9" height="6.5" rx="1.4" fill="none" stroke="currentColor" stroke-width="1.2"/><path d="M5.5 7V5.3a2.5 2.5 0 0 1 5 0V7" fill="none" stroke="currentColor" stroke-width="1.2"/>"#);
icon!(PLUS, "cw-plus", r#"<path d="M8 3.5v9M3.5 8h9" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/>"#);
icon!(UNDO, "cw-undo", r#"<path d="M5.5 4.5L3 7l2.5 2.5M3.5 7h6a3 3 0 0 1 0 6H7" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linecap="round" stroke-linejoin="round"/>"#);
icon!(SEARCH, "cw-search", r#"<circle cx="7" cy="7" r="3.8" fill="none" stroke="currentColor" stroke-width="1.2"/><path d="M10 10l3 3" stroke="currentColor" stroke-width="1.2" stroke-linecap="round"/>"#);
icon!(SPARK, "cw-spark", r#"<path d="M8 2.5l1.4 3.6L13 7.5l-3.6 1.4L8 12.5 6.6 8.9 3 7.5l3.6-1.4z" fill="none" stroke="currentColor" stroke-width="1.1" stroke-linejoin="round"/>"#);
icon!(CHEVRON_L, "cw-chevron-l", r#"<path d="M9.5 4L5.5 8l4 4" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"/>"#);
icon!(CHEVRON_R, "cw-chevron-r", r#"<path d="M6.5 4l4 4-4 4" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"/>"#);
icon!(KEY, "cw-key", r#"<circle cx="5.5" cy="10.5" r="2.5" fill="none" stroke="currentColor" stroke-width="1.2"/><path d="M7.3 8.7L13 3M11 5l1.5 1.5M9.5 6.5L11 8" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linecap="round"/>"#);
icon!(MORE, "cw-more", r#"<circle cx="3.5" cy="8" r="1.2" fill="currentColor"/><circle cx="8" cy="8" r="1.2" fill="currentColor"/><circle cx="12.5" cy="8" r="1.2" fill="currentColor"/>"#);
