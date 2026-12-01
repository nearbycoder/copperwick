//! Runs detect → parse on every file in `fixtures/` and compares with its `.expect.json`.
//!
//! Expectation keys (all optional except `file`): `format`, `encoding`, `layout` (`sign`,
//! `date_format`, `decimal`, `has_header`, `skip_rows`, `skip_footer_rows`, `delimiter`),
//! `min_confidence`, `max_confidence`, `notes_contain`, `count`, `sum_minor`, `first`, `last`
//! (`date`, `amount_minor`, `payee`), `account` (`number_masked`, `kind`, `currency`,
//! `institution`, `name`, `balance_minor`, `balance_date`), `statements`, `checks`
//! (`index`, `field`, `value`), `warnings_contain`, `warning_count`.

use std::path::{Path, PathBuf};

use cw_import::{Detection, ParsedFile, RawTxn, SignConvention, detect, fingerprint, parse};
use serde_json::{Value, json};

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures")
}

fn sign_name(s: &SignConvention) -> &'static str {
    match s {
        SignConvention::Standard => "Standard",
        SignConvention::Inverted => "Inverted",
        SignConvention::DebitCreditColumns => "DebitCreditColumns",
        SignConvention::TypeColumn { .. } => "TypeColumn",
    }
}

fn txn_field(t: &RawTxn, field: &str) -> Value {
    match field {
        "date" => json!(t.date.to_string()),
        "amount_minor" => json!(t.amount_minor),
        "payee" => json!(t.payee),
        "memo" => json!(t.memo),
        "category_hint" => json!(t.category_hint),
        "check_number" => json!(t.check_number),
        "bank_id" => json!(t.bank_id),
        "balance_minor" => json!(t.balance_minor),
        "currency" => json!(t.currency),
        "line" => json!(t.line),
        "statement" => json!(t.statement),
        "splits" => json!(t.splits.len()),
        "split_amounts" => json!(t.splits.iter().map(|s| s.amount_minor).collect::<Vec<_>>()),
        other => json!(format!("unknown field {other}")),
    }
}

fn eq(errs: &mut Vec<String>, what: &str, got: Value, want: &Value) {
    if &got != want {
        errs.push(format!("{what}: got {got}, want {want}"));
    }
}

fn check_detection(exp: &Value, det: &Detection, errs: &mut Vec<String>) {
    if let Some(v) = exp.get("format") {
        eq(errs, "format", json!(format!("{:?}", det.format)), v);
    }
    if let Some(v) = exp.get("encoding") {
        eq(errs, "encoding", json!(format!("{:?}", det.encoding)), v);
    }
    if let Some(layout) = exp.get("layout").and_then(Value::as_object) {
        match &det.csv {
            None => errs.push("no CSV layout".into()),
            Some(l) => {
                for (k, want) in layout {
                    let got = match k.as_str() {
                        "sign" => json!(sign_name(&l.sign)),
                        "date_format" => json!(format!("{:?}", l.date_format)),
                        "decimal" => json!(format!("{:?}", l.decimal)),
                        "has_header" => json!(l.has_header),
                        "skip_rows" => json!(l.skip_rows),
                        "skip_footer_rows" => json!(l.skip_footer_rows),
                        "delimiter" => json!((l.delimiter as char).to_string()),
                        "currency" => json!(l.currency),
                        other => json!(format!("unknown layout key {other}")),
                    };
                    eq(errs, &format!("layout.{k}"), got, want);
                }
            }
        }
    }
    if let Some(min) = exp.get("min_confidence").and_then(Value::as_f64)
        && f64::from(det.confidence) < min
    {
        errs.push(format!("confidence {} < {min}", det.confidence));
    }
    if let Some(max) = exp.get("max_confidence").and_then(Value::as_f64)
        && f64::from(det.confidence) > max
    {
        errs.push(format!("confidence {} > {max}", det.confidence));
    }
    for needle in exp
        .get("notes_contain")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let needle = needle.as_str().unwrap_or_default();
        if !det.notes.iter().any(|n| n.contains(needle)) {
            errs.push(format!("no note contains {needle:?}"));
        }
    }
}

fn check_parsed(exp: &Value, p: &ParsedFile, errs: &mut Vec<String>) {
    if let Some(v) = exp.get("count") {
        eq(errs, "count", json!(p.txns.len()), v);
    }
    if let Some(v) = exp.get("sum_minor") {
        eq(
            errs,
            "sum_minor",
            json!(p.txns.iter().map(|t| t.amount_minor).sum::<i64>()),
            v,
        );
    }
    for (key, txn) in [("first", p.txns.first()), ("last", p.txns.last())] {
        let (Some(want), Some(t)) = (exp.get(key).and_then(Value::as_object), txn) else {
            continue;
        };
        for (field, v) in want {
            eq(errs, &format!("{key}.{field}"), txn_field(t, field), v);
        }
    }
    if let Some(acct) = exp.get("account").and_then(Value::as_object) {
        let a = &p.account;
        for (k, want) in acct {
            let got = match k.as_str() {
                "number_masked" => json!(a.number_masked),
                "kind" => json!(a.kind),
                "currency" => json!(a.currency),
                "institution" => json!(a.institution),
                "name" => json!(a.name),
                "balance_minor" => json!(a.balance.map(|b| b.0)),
                "balance_date" => json!(a.balance.map(|b| b.1.to_string())),
                other => json!(format!("unknown account key {other}")),
            };
            eq(errs, &format!("account.{k}"), got, want);
        }
    }
    if let Some(v) = exp.get("statements") {
        eq(errs, "statements", json!(p.statements.len()), v);
    }
    for check in exp
        .get("checks")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let index = check["index"].as_u64().unwrap_or(0) as usize;
        let field = check["field"].as_str().unwrap_or_default();
        match p.txns.get(index) {
            Some(t) => eq(
                errs,
                &format!("txns[{index}].{field}"),
                txn_field(t, field),
                &check["value"],
            ),
            None => errs.push(format!("no txn {index}")),
        }
    }
    for needle in exp
        .get("warnings_contain")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let needle = needle.as_str().unwrap_or_default();
        if !p.warnings.iter().any(|w| w.message.contains(needle)) {
            errs.push(format!("no warning contains {needle:?}"));
        }
    }
    if let Some(v) = exp.get("warning_count") {
        eq(errs, "warning_count", json!(p.warnings.len()), v);
    }
    // Invariants every parse must hold.
    for t in &p.txns {
        if t.statement >= p.statements.len().max(1) {
            errs.push(format!("line {}: statement index out of range", t.line));
        }
        if t.payee.trim().is_empty() {
            errs.push(format!("line {}: empty payee", t.line));
        }
    }
    if let Some(n) = &p.account.number_masked
        && !n.starts_with('•')
    {
        errs.push(format!("account number not masked: {n}"));
    }
}

fn summary(det: &Detection, parsed: Option<&ParsedFile>) -> String {
    let mut s = format!(
        "    detection: conf {:.2}, notes {:?}\n",
        det.confidence, det.notes
    );
    if let Some(l) = &det.csv {
        s += &format!(
            "    layout: {:?} sign {:?} skip {} footer {} mapping {:?}\n",
            l.date_format, l.sign, l.skip_rows, l.skip_footer_rows, l.mapping
        );
    }
    if let Some(p) = parsed {
        for t in p.txns.iter().take(3) {
            s += &format!(
                "    txn {} {} {:?} memo {:?}\n",
                t.date, t.amount_minor, t.payee, t.memo
            );
        }
        s += &format!(
            "    warnings: {:?}\n",
            p.warnings.iter().map(|w| &w.message).collect::<Vec<_>>()
        );
    }
    s
}

fn expectation_files() -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(fixtures_dir())
        .expect("fixtures directory")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.to_string_lossy().ends_with(".expect.json"))
        .collect();
    files.sort();
    files
}

#[test]
fn every_fixture_matches_its_expectations() {
    let files = expectation_files();
    let mut failures = Vec::new();
    for path in &files {
        let exp: Value =
            serde_json::from_str(&std::fs::read_to_string(path).expect("read expectation"))
                .expect("valid JSON");
        let file = exp["file"].as_str().expect("file key");
        let bytes = std::fs::read(fixtures_dir().join(file)).expect("fixture file");
        let mut errs = Vec::new();
        let mut detail = String::new();
        match detect(&bytes, Some(file)) {
            Err(e) => errs.push(format!("detect failed: {e}")),
            Ok(det) => {
                check_detection(&exp, &det, &mut errs);
                match parse(&bytes, &det) {
                    Err(e) => {
                        errs.push(format!("parse failed: {e}"));
                        detail = summary(&det, None);
                    }
                    Ok(p) => {
                        check_parsed(&exp, &p, &mut errs);
                        detail = summary(&det, Some(&p));
                    }
                }
            }
        }
        if !errs.is_empty() {
            failures.push(format!("{file}:\n  {}\n{detail}", errs.join("\n  ")));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} fixtures failed:\n{}",
        failures.len(),
        files.len(),
        failures.join("\n")
    );
    assert!(
        files.len() >= 35,
        "expected at least 35 fixtures, found {}",
        files.len()
    );
}

#[test]
fn fingerprints_are_stable_across_exports() {
    // The same layout with different rows (and different preamble dates) fingerprints the same.
    let a = "Account:,Everyday Checking\nDate,Description,Amount\n10/01/2026,A,-1.00\n10/02/2026,B,2.00\n";
    let b = "Account:,Everyday Checking\nDATE , description,  Amount \n11/03/2026,C,-3.00\n11/13/2026,D,4.00\n11/20/2026,E,5.00\n";
    let c = "Date;Description;Amount\n01.10.2026;A;-1,00\n02.10.2026;B;2,00\n";
    let (da, db, dc) = (
        detect(a.as_bytes(), None).unwrap(),
        detect(b.as_bytes(), None).unwrap(),
        detect(c.as_bytes(), None).unwrap(),
    );
    assert_eq!(fingerprint(&da), fingerprint(&db));
    assert_ne!(fingerprint(&da), fingerprint(&dc));
    assert!(fingerprint(&da).starts_with("csv:"));
    // Every fixture fingerprints deterministically.
    for path in expectation_files() {
        let exp: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let file = exp["file"].as_str().unwrap();
        let bytes = std::fs::read(fixtures_dir().join(file)).unwrap();
        if let Ok(det) = detect(&bytes, Some(file)) {
            assert_eq!(
                fingerprint(&det),
                fingerprint(&detect(&bytes, Some(file)).unwrap())
            );
        }
    }
}

#[test]
fn saved_profiles_apply_to_the_next_export() {
    let first = "Date,Description,Amount\n10/01/2026,A,-1.00\n10/02/2026,B,2.00\n";
    let next = "Date,Description,Amount\n11/01/2026,C,-3.00\n";
    let mut det = detect(first.as_bytes(), None).unwrap();
    let mut layout = det.csv.clone().unwrap();
    layout.sign = SignConvention::Inverted; // the user flipped the signs in the wizard
    let profile = cw_import::Profile {
        fingerprint: fingerprint(&det),
        name: "Everyday Checking".into(),
        layout,
    };
    let mut fresh = detect(next.as_bytes(), None).unwrap();
    assert!(cw_import::apply_profile(&mut fresh, &profile));
    assert_eq!(fresh.confidence, 1.0);
    let parsed = parse(next.as_bytes(), &fresh).unwrap();
    assert_eq!(parsed.txns[0].amount_minor, 300);
    // A different bank's layout doesn't take the profile.
    det = detect(
        "Fecha;Concepto;Importe\n01/10/2026;A;-1,00\n".as_bytes(),
        None,
    )
    .unwrap();
    assert!(!cw_import::apply_profile(&mut det, &profile));
}
