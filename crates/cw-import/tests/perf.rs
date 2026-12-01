//! Large-file performance. The 100,000-row timing runs in release builds:
//! `cargo test -p cw-import --release --test perf -- --nocapture`.

use std::time::{Duration, Instant};

use cw_import::{SignConvention, detect, parse};

const PAYEES: &[&str] = &[
    "SQ *BLUE BOTTLE COFFEE 0123 OAKLAND CA",
    "\"SAFEWAY #1234, SAN JOSE CA\"",
    "AMZN Mktp US*2K4LM0PQ1",
    "PAYROLL NORTHWIND LOGISTICS",
    "CHECKCARD 1005 SHELL OIL 57444",
    "ONLINE TRANSFER TO SAVINGS",
];

/// A realistic export: preamble, header, `rows` rows with quoted fields, running balance, footer.
fn generate(rows: usize) -> String {
    let mut out = String::with_capacity(rows * 64);
    out.push_str("Account Name:,Everyday Checking\nAccount Number:,000123456789\n\nPosting Date,Description,Amount,Running Bal.\n");
    let mut balance: i64 = 1_000_000;
    let start = chrono::NaiveDate::from_ymd_opt(2015, 1, 1).unwrap();
    for i in 0..rows {
        let date = start + chrono::Duration::days((i / 30) as i64);
        let amount: i64 = if i % 7 == 3 {
            250_000
        } else {
            -((i as i64 * 7919) % 25_000 + 1)
        };
        balance += amount;
        let sign = if amount < 0 { "-" } else { "" };
        out.push_str(&format!(
            "{},{},{sign}{}.{:02},{}.{:02}\n",
            date.format("%m/%d/%Y"),
            PAYEES[i % PAYEES.len()],
            amount.abs() / 100,
            amount.abs() % 100,
            balance / 100,
            balance.abs() % 100
        ));
    }
    out.push_str("\nTotal,,,\n");
    out
}

fn run(rows: usize) -> Duration {
    let csv = generate(rows);
    let start = Instant::now();
    let det = detect(csv.as_bytes(), Some("export.csv")).expect("detect");
    let parsed = parse(csv.as_bytes(), &det).expect("parse");
    let elapsed = start.elapsed();
    assert_eq!(parsed.txns.len(), rows);
    let layout = det.csv.expect("layout");
    assert_eq!(layout.sign, SignConvention::Standard);
    assert_eq!((layout.skip_rows, layout.skip_footer_rows), (3, 1));
    assert!(
        parsed.warnings.is_empty(),
        "{:?}",
        &parsed.warnings[..parsed.warnings.len().min(3)]
    );
    eprintln!(
        "{rows} rows ({} MB): detect + parse took {elapsed:?}",
        csv.len() / (1024 * 1024)
    );
    elapsed
}

/// Always runs: a mid-sized file parses correctly in a debug build.
#[test]
fn twenty_thousand_rows_parse_correctly() {
    run(20_000);
}

#[test]
#[cfg_attr(
    debug_assertions,
    ignore = "timing is only meaningful in release builds"
)]
fn hundred_thousand_rows_under_a_second() {
    let elapsed = run(100_000);
    assert!(elapsed < Duration::from_secs(1), "took {elapsed:?}");
}
