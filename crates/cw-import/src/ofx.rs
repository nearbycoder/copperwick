//! OFX 1.x (SGML, unclosed leaf tags), OFX 2.x (XML) and QFX (OFX plus `INTU.BID`).
//!
//! A forgiving tag reader builds a small tree: known aggregates (`STMTRS`, `STMTTRN`, …) nest, any
//! other element is a leaf whose value is the text after it. Closing tags are optional for leaves
//! and matched loosely for aggregates, so SGML, XML and the mixtures banks produce all read the same.

use chrono::NaiveDate;

use crate::amounts::parse_amount;
use crate::text::{collapse_ws, digits_for, fold_key, mask_account};
use crate::{
    AccountHint, DecimalStyle, FileFormat, ImportError, ImportWarning, ParsedFile, RawTxn,
};

const AGGREGATES: &[&str] = &[
    "OFX",
    "SIGNONMSGSRSV1",
    "SONRS",
    "STATUS",
    "FI",
    "BANKMSGSRSV1",
    "STMTTRNRS",
    "STMTRS",
    "BANKACCTFROM",
    "BANKACCTTO",
    "BANKTRANLIST",
    "STMTTRN",
    "LEDGERBAL",
    "AVAILBAL",
    "CREDITCARDMSGSRSV1",
    "CCSTMTTRNRS",
    "CCSTMTRS",
    "CCACCTFROM",
    "CCACCTTO",
    "PAYEE",
    "CURRENCY",
    "ORIGCURRENCY",
    "INVSTMTMSGSRSV1",
    "INVSTMTTRNRS",
    "INVSTMTRS",
    "INVACCTFROM",
    "INVTRANLIST",
    "INVPOSLIST",
    "INVBAL",
    "BALLIST",
    "BAL",
    "MKTGINFO",
    "SIGNUPMSGSRSV1",
    "ACCTINFOTRNRS",
    "ACCTINFORS",
    "ACCTINFO",
    "PENDINGTRANLIST",
    "STMTTRNP",
];
const MAX_DEPTH: usize = 32;

#[derive(Debug, Default)]
struct Node {
    name: String,
    value: Option<String>,
    children: Vec<Node>,
}

impl Node {
    fn child(&self, name: &str) -> Option<&Node> {
        self.children.iter().find(|c| c.name == name)
    }
    fn text(&self, name: &str) -> Option<&str> {
        self.child(name)
            .and_then(|c| c.value.as_deref())
            .filter(|v| !v.is_empty())
    }
    /// Every descendant named in `names`, in document order (not descending into matches).
    fn find_all<'a>(&'a self, names: &[&str], out: &mut Vec<&'a Node>) {
        for c in &self.children {
            if names.contains(&c.name.as_str()) {
                out.push(c);
            } else {
                c.find_all(names, out);
            }
        }
    }
    fn find_text(&self, name: &str) -> Option<&str> {
        let mut found = Vec::new();
        self.find_all(&[name], &mut found);
        found
            .into_iter()
            .find_map(|n| n.value.as_deref().filter(|v| !v.is_empty()))
    }
}

fn decode_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(pos) = rest.find('&') {
        out.push_str(&rest[..pos]);
        rest = &rest[pos..];
        let end = rest.find(';').filter(|&e| e <= 10);
        let decoded = end.and_then(|e| {
            let ent = &rest[1..e];
            let ch = match ent {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some(' '),
                _ => ent
                    .strip_prefix("#x")
                    .or_else(|| ent.strip_prefix("#X"))
                    .and_then(|h| u32::from_str_radix(h, 16).ok())
                    .or_else(|| ent.strip_prefix('#').and_then(|d| d.parse().ok()))
                    .and_then(char::from_u32),
            }?;
            Some((ch, e))
        });
        match decoded {
            Some((ch, e)) => {
                out.push(ch);
                rest = &rest[e + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn is_aggregate(name: &str) -> bool {
    AGGREGATES.contains(&name)
}

/// Close the top node and attach it to its parent.
fn pop_into_parent(stack: &mut Vec<Node>) {
    if stack.len() > 1
        && let Some(node) = stack.pop()
        && let Some(parent) = stack.last_mut()
    {
        parent.children.push(node);
    }
}

fn build_tree(text: &str) -> Node {
    let mut stack = vec![Node {
        name: "#root".into(),
        ..Node::default()
    }];
    let mut rest = text;
    while let Some(lt) = rest.find('<') {
        let before = rest[..lt].trim();
        if !before.is_empty()
            && stack.len() > 1
            && let Some(top) = stack.last_mut()
            && top.value.is_none()
            && top.children.is_empty()
        {
            top.value = Some(collapse_ws(&decode_entities(before)));
        }
        rest = &rest[lt..];
        if let Some(after) = rest.strip_prefix("<!--") {
            rest = after.find("-->").map_or("", |e| &after[e + 3..]);
            continue;
        }
        let Some(gt) = rest.find('>') else { break };
        let tag = &rest[1..gt];
        rest = &rest[gt + 1..];
        if tag.starts_with('?') || tag.starts_with('!') {
            continue;
        }
        let self_closing = tag.ends_with('/');
        let tag = tag.trim_end_matches('/');
        if let Some(name) = tag.strip_prefix('/') {
            let name = name.trim().to_ascii_uppercase();
            if let Some(pos) = stack.iter().rposition(|n| n.name == name)
                && pos > 0
            {
                while stack.len() > pos {
                    pop_into_parent(&mut stack);
                }
            }
            continue;
        }
        let name = tag
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_ascii_uppercase();
        if name.is_empty() {
            continue;
        }
        // An open leaf (SGML: no closing tag) ends where the next element starts.
        while stack.len() > 1 && stack.last().is_some_and(|t| !is_aggregate(&t.name)) {
            pop_into_parent(&mut stack);
        }
        if stack.len() >= MAX_DEPTH {
            continue;
        }
        stack.push(Node {
            name,
            ..Node::default()
        });
        if self_closing {
            pop_into_parent(&mut stack);
        }
    }
    while stack.len() > 1 {
        pop_into_parent(&mut stack);
    }
    stack.pop().unwrap_or_default()
}

/// `20261005`, `20261005120000.000[-5:EST]` → 2026-10-05 (the bank's own calendar date).
pub(crate) fn parse_ofx_date(s: &str) -> Option<NaiveDate> {
    let digits: String = s
        .trim()
        .chars()
        .take_while(char::is_ascii_digit)
        .take(8)
        .collect();
    if digits.len() < 8 {
        return None;
    }
    let y = digits[0..4].parse().ok()?;
    let m = digits[4..6].parse().ok()?;
    let d = digits[6..8].parse().ok()?;
    NaiveDate::from_ymd_opt(y, m, d)
}

fn parse_ofx_amount(s: &str, digits: u32) -> Option<i64> {
    let style = if s.contains(',') && !s.contains('.') {
        DecimalStyle::Comma
    } else {
        DecimalStyle::Dot
    };
    let a = parse_amount(s, style, digits)?;
    Some(a.marked_value().unwrap_or(a.minor))
}

/// Cheap checks used by format sniffing.
pub(crate) fn looks_like_ofx(text: &str) -> bool {
    let head: String = text
        .chars()
        .take(4096)
        .collect::<String>()
        .to_ascii_uppercase();
    head.contains("OFXHEADER")
        || head.contains("<OFX>")
        || head.contains("<OFX ")
        || head.contains("<?OFX")
}

pub(crate) fn is_qfx(text: &str, file_name: Option<&str>) -> bool {
    text.to_ascii_uppercase().contains("<INTU.BID>")
        || file_name.is_some_and(|n| n.to_ascii_lowercase().ends_with(".qfx"))
}

fn account_kind(acct_type: Option<&str>, credit_card: bool) -> Option<String> {
    if credit_card {
        return Some("credit".into());
    }
    let kind = match acct_type?.trim().to_ascii_uppercase().as_str() {
        "CHECKING" => "checking",
        "SAVINGS" | "MONEYMRKT" | "CD" => "savings",
        "CREDITLINE" => "credit",
        _ => "other",
    };
    Some(kind.into())
}

/// The institution names in a file: `FI/ORG`, `FI/FID` and `INTU.BID`, for hints and fingerprints.
pub(crate) struct Institution {
    pub org: Option<String>,
    pub fid: Option<String>,
    pub bid: Option<String>,
}

fn institution(root: &Node) -> Institution {
    let fi = {
        let mut v = Vec::new();
        root.find_all(&["FI"], &mut v);
        v.into_iter().next()
    };
    Institution {
        org: fi.and_then(|f| f.text("ORG")).map(str::to_string),
        fid: fi.and_then(|f| f.text("FID")).map(str::to_string),
        bid: root.find_text("INTU.BID").map(str::to_string),
    }
}

pub(crate) struct OfxFile {
    pub parsed: ParsedFile,
    pub institution: Institution,
    pub xml: bool,
    pub notes: Vec<String>,
}

pub(crate) fn parse(text: &str, file_name: Option<&str>) -> Result<OfxFile, ImportError> {
    if !looks_like_ofx(text) {
        return Err(ImportError::UnknownFormat);
    }
    let root = build_tree(text);
    let inst = institution(&root);
    let format = if is_qfx(text, file_name) {
        FileFormat::Qfx
    } else {
        FileFormat::Ofx
    };
    let xml = text.trim_start().starts_with("<?xml") || text.contains("<?OFX");
    let mut statements = Vec::new();
    root.find_all(&["STMTRS", "CCSTMTRS"], &mut statements);
    let mut warnings = Vec::new();
    let mut notes = Vec::new();
    let mut investments = Vec::new();
    root.find_all(&["INVSTMTRS"], &mut investments);
    if !investments.is_empty() {
        let msg = "Investment statements in this file were skipped; only bank and card transactions are imported.";
        warnings.push(ImportWarning {
            line: 0,
            message: msg.into(),
        });
        notes.push(msg.to_string());
    }
    let mut loose = Node::default();
    if statements.is_empty() {
        // Some exports omit the statement wrapper; read any transactions we can find.
        let mut trns = Vec::new();
        root.find_all(&["STMTTRN"], &mut trns);
        if trns.is_empty() {
            return Err(ImportError::NoTransactions);
        }
        loose.name = "STMTRS".into();
        loose.children = vec![Node {
            name: "BANKTRANLIST".into(),
            children: trns.into_iter().map(clone_node).collect(),
            ..Node::default()
        }];
        statements.push(&loose);
    }

    let mut hints = Vec::new();
    let mut txns = Vec::new();
    let mut record = 0usize;
    for (index, stmt) in statements.iter().enumerate() {
        let credit_card = stmt.name == "CCSTMTRS";
        let currency = stmt.text("CURDEF").map(|c| c.trim().to_ascii_uppercase());
        let digits = digits_for(currency.as_deref());
        let acct = stmt
            .child("BANKACCTFROM")
            .or_else(|| stmt.child("CCACCTFROM"));
        let balance = stmt.child("LEDGERBAL").and_then(|b| {
            Some((
                parse_ofx_amount(b.text("BALAMT")?, digits)?,
                parse_ofx_date(b.text("DTASOF")?)?,
            ))
        });
        hints.push(AccountHint {
            number_masked: acct.and_then(|a| a.text("ACCTID")).and_then(mask_account),
            kind: account_kind(acct.and_then(|a| a.text("ACCTTYPE")), credit_card),
            currency: currency.clone(),
            institution: inst
                .org
                .clone()
                .or_else(|| inst.bid.clone())
                .or_else(|| inst.fid.clone()),
            balance,
            name: None,
        });
        let mut trns = Vec::new();
        stmt.find_all(&["STMTTRN"], &mut trns);
        for trn in trns {
            record += 1;
            match convert(trn, digits, currency.as_deref(), record, index) {
                Ok(Some(t)) => txns.push(t),
                Ok(None) => {}
                Err(message) => warnings.push(ImportWarning {
                    line: record,
                    message,
                }),
            }
        }
    }
    if statements.len() > 1 {
        let accounts: Vec<String> = hints
            .iter()
            .map(|h| {
                h.number_masked
                    .clone()
                    .or_else(|| h.kind.clone())
                    .unwrap_or_else(|| "unknown".into())
            })
            .collect();
        let msg = format!(
            "This file holds {} statements ({}). Transactions from all of them are included.",
            statements.len(),
            accounts.join(", ")
        );
        warnings.push(ImportWarning {
            line: 0,
            message: msg.clone(),
        });
        notes.push(msg);
    }
    if txns.is_empty() {
        return Err(ImportError::NoTransactions);
    }
    let account = hints.first().cloned().unwrap_or_default();
    Ok(OfxFile {
        parsed: ParsedFile {
            format,
            account,
            statements: hints,
            txns,
            warnings,
        },
        institution: inst,
        xml,
        notes,
    })
}

fn clone_node(n: &Node) -> Node {
    Node {
        name: n.name.clone(),
        value: n.value.clone(),
        children: n.children.iter().map(clone_node).collect(),
    }
}

fn convert(
    trn: &Node,
    digits: u32,
    currency: Option<&str>,
    record: usize,
    statement: usize,
) -> Result<Option<RawTxn>, String> {
    if trn
        .text("CORRECTACTION")
        .is_some_and(|a| a.eq_ignore_ascii_case("DELETE"))
    {
        return Ok(None);
    }
    let date = trn
        .text("DTPOSTED")
        .and_then(parse_ofx_date)
        .or_else(|| trn.text("DTUSER").and_then(parse_ofx_date))
        .ok_or_else(|| format!("Skipped transaction {record}: its date couldn't be read."))?;
    let raw_amount = trn
        .text("TRNAMT")
        .ok_or_else(|| format!("Skipped transaction {record}: it has no amount."))?;
    let amount = parse_ofx_amount(raw_amount, digits).ok_or_else(|| {
        format!(
            "Skipped transaction {record}: the amount \u{201c}{raw_amount}\u{201d} isn't a number."
        )
    })?;
    let name = trn
        .text("NAME")
        .or_else(|| trn.child("PAYEE").and_then(|p| p.text("NAME")))
        .or_else(|| trn.text("EXTDNAME"))
        .map(collapse_ws);
    let memo = trn.text("MEMO").map(collapse_ws);
    let (payee, memo) = match (name, memo) {
        (Some(n), m) => {
            let m = m.filter(|m| fold_key(m) != fold_key(&n));
            (n, m)
        }
        (None, Some(m)) => (m, None),
        (None, None) => (
            trn.text("TRNTYPE")
                .map_or_else(|| "(no description)".to_string(), trntype_label),
            None,
        ),
    };
    Ok(Some(RawTxn {
        date,
        amount_minor: amount,
        payee,
        memo,
        category_hint: None,
        check_number: trn
            .text("CHECKNUM")
            .map(|c| c.trim().to_string())
            .filter(|c| !c.is_empty()),
        bank_id: trn
            .text("FITID")
            .map(|f| f.trim().to_string())
            .filter(|f| !f.is_empty()),
        balance_minor: None,
        currency: currency.map(str::to_string),
        line: record,
        splits: Vec::new(),
        statement,
    }))
}

fn trntype_label(t: &str) -> String {
    match t.trim().to_ascii_uppercase().as_str() {
        "INT" => "Interest",
        "DIV" => "Dividend",
        "FEE" | "SRVCHG" => "Bank fee",
        "DEP" => "Deposit",
        "ATM" => "Cash machine",
        "XFER" => "Transfer",
        "CHECK" => "Check",
        "PAYMENT" => "Payment",
        "CASH" => "Cash",
        "DIRECTDEP" => "Direct deposit",
        "DIRECTDEBIT" => "Direct debit",
        "REPEATPMT" => "Repeating payment",
        "CREDIT" => "Credit",
        "DEBIT" => "Debit",
        "POS" => "Card purchase",
        _ => "(no description)",
    }
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sgml_leaves_and_aggregates() {
        let root = build_tree(
            "OFXHEADER:100\n<OFX><STMTTRN><TRNTYPE>DEBIT<NAME>A &amp; B<MEMO></STMTTRN><STMTTRN><NAME>C</NAME></STMTTRN></OFX>",
        );
        let mut trns = Vec::new();
        root.find_all(&["STMTTRN"], &mut trns);
        assert_eq!(trns.len(), 2);
        assert_eq!(trns[0].text("NAME"), Some("A & B"));
        assert_eq!(trns[0].text("TRNTYPE"), Some("DEBIT"));
        assert_eq!(trns[1].text("NAME"), Some("C"));
    }

    #[test]
    fn dates_and_amounts() {
        assert_eq!(
            parse_ofx_date("20261005120000.000[-5:EST]"),
            NaiveDate::from_ymd_opt(2026, 10, 5)
        );
        assert_eq!(
            parse_ofx_date("20261005"),
            NaiveDate::from_ymd_opt(2026, 10, 5)
        );
        assert_eq!(parse_ofx_date("2026"), None);
        assert_eq!(parse_ofx_amount("-12.34", 2), Some(-1234));
        assert_eq!(parse_ofx_amount("-12,34", 2), Some(-1234));
        assert_eq!(parse_ofx_amount("+1000", 0), Some(1000));
    }

    #[test]
    fn deep_nesting_is_capped() {
        let text = format!("<OFX>{}", "<STMTRS>".repeat(100_000));
        let root = build_tree(&text);
        let mut depth = 0;
        let mut node = &root;
        while let Some(c) = node.children.first() {
            depth += 1;
            node = c;
        }
        assert!(depth <= MAX_DEPTH);
    }

    #[test]
    fn entities() {
        assert_eq!(
            decode_entities("A&amp;B &lt;x&gt; &#39;q&#x27; &bogus; &"),
            "A&B <x> 'q' &bogus; &"
        );
    }
}
