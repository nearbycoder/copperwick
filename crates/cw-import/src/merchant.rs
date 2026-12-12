//! Merchant clean-up: "SQ *BLUE BOTTLE COFFEE 0123 OAKLAND CA" -> "Blue Bottle Coffee".
//!
//! Steps: strip card/POS/ACH boilerplate and payment-processor prefixes (`SQ *`, `TST*`,
//! `PAYPAL *`), keep the merchant part of `MERCHANT*REFERENCE`, reduce web addresses to their
//! name, stop at the first store number, date, phone or reference code, drop trailing city +
//! state/country codes and legal suffixes, then title-case (short vowel-less tokens such as `CVS`
//! and `&` names such as `PG&E` stay upper-case). A small table gives well-known chains their usual
//! spelling.

use std::borrow::Cow;

use crate::text::collapse_ws;

const MAX_INPUT_CHARS: usize = 512;

/// Leading boilerplate, longest phrases first within each group (matched on whole tokens).
const PREFIXES: &[&str] = &[
    "PURCHASE AUTHORIZED ON",
    "DEBIT CARD PURCHASE",
    "DEBIT CARD DEBIT",
    "POS DEBIT",
    "POS PURCHASE",
    "POS WITHDRAWAL",
    "DEBIT CARD",
    "DEBIT PURCHASE",
    "DBT CRD",
    "CHECKCARD",
    "CHECK CARD",
    "CHKCARD",
    "CARD PURCHASE",
    "CARD PAYMENT TO",
    "CARD PAYMENT",
    "PAYMENT TO",
    "DIRECT DEBIT TO",
    "DIRECT DEBIT",
    "VISA DEBIT",
    "VISA PURCHASE",
    "MC DEBIT",
    "ACH DEBIT",
    "ACH CREDIT",
    "ACH WITHDRAWAL",
    "ACH PMT",
    "ELECTRONIC PAYMENT",
    "ELECTRONIC WITHDRAWAL",
    "RECURRING PAYMENT",
    "PREAUTHORIZED DEBIT",
    "PRE-AUTH",
    "PREAUTH",
    "WEB PMT",
    "ONLINE PMT",
    "BILL PAYMENT",
    "BILL PMT",
    "POINT OF SALE",
    "CONTACTLESS",
    "AUTHORIZED ON",
    "PURCHASE",
    "RECURRING",
    "POS",
    "ACH",
    "EFT",
    "DBT",
    "VISA",
    "MASTERCARD",
    "INTL",
    "KARTENZAHLUNG",
    "SEPA-LASTSCHRIFT",
    "SEPA LASTSCHRIFT",
    "LASTSCHRIFT",
    "GIROCARD",
    "EC-KARTE",
    "PAIEMENT PAR CARTE",
    "PAIEMENT CB",
    "PRLV SEPA",
    "PRLV",
    "PRELEVEMENT",
    "CARTE",
    "CB",
    "COMPRA COM CARTAO",
    "COMPRA CARTAO",
    "COMPRA TARJETA",
    "COMPRA TARJ.",
    "COMPRA EN",
    "COMPRA",
    "PAGO EN",
    "BEA",
    "GEA",
    "BETAALAUTOMAAT",
    "PAGAMENTO POS",
    "PAG. POS",
    "PAGAMENTO",
    "TARJETA",
];

/// Payment processors written before a `*`: what follows is the real merchant.
const PROCESSORS: &[&str] = &[
    "SQ", "SQU", "TST", "PAYPAL", "PP", "SP", "IN", "WPY", "PY", "BT", "DD", "EB", "GOOGLE", "GOOG", "APL", "FSP",
    "CKE", "PAR", "ZTL", "SMK", "PMT", "CLR", "IZ", "SUMUP", "IC", "LS", "PLI", "EVT", "TOAST", "SQSP", "STRIPE",
    "UEP", "BEA", "MSFT",
];

/// Trailing words that aren't part of the name.
const NOISE: &[&str] = &[
    "WEB",
    "ONLINE",
    "PPD",
    "CCD",
    "TEL",
    "ACH",
    "PMT",
    "PYMT",
    "PAYMT",
    "PAYMENT",
    "PAYMENTS",
    "AUTOPAY",
    "AUTO",
    "PAY",
    "BILL",
    "BILLPAY",
    "DEBIT",
    "CREDIT",
    "ID",
    "WEBPMT",
    "E-CHECK",
    "ECHECK",
    "RECURRING",
    "PURCHASE",
    "POS",
    "SALE",
    "STORE",
    "STR",
    "NO",
    "NR",
    "XFER",
    "TARJ",
    "ON",
];

/// Legal-form suffixes.
const LEGAL: &[&str] = &[
    "INC",
    "LLC",
    "LTD",
    "CORP",
    "CORPORATION",
    "CO",
    "COMPANY",
    "GMBH",
    "AG",
    "SA",
    "SAS",
    "SARL",
    "BV",
    "NV",
    "SRL",
    "SPA",
    "SL",
    "AB",
    "OY",
    "PLC",
    "LIMITED",
    "KG",
    "EV",
    "LDA",
];

const STATES: &[&str] = &[
    "AL", "AK", "AZ", "AR", "CA", "CO", "CT", "DE", "FL", "GA", "HI", "ID", "IL", "IN", "IA", "KS", "KY", "LA", "ME",
    "MD", "MA", "MI", "MN", "MS", "MO", "MT", "NE", "NV", "NH", "NJ", "NM", "NY", "NC", "ND", "OH", "OK", "OR", "PA",
    "RI", "SC", "SD", "TN", "TX", "UT", "VT", "VA", "WA", "WV", "WI", "WY", "DC", "AB", "BC", "MB", "NB", "NL", "NS",
    "NT", "NU", "ON", "PE", "QC", "SK", "YT", "US", "USA", "GB", "GBR", "UK", "DEU", "FR", "FRA", "NLD", "IE", "IRL",
    "SE", "SWE", "LU", "LUX", "ES", "ESP", "IT", "ITA", "PT", "PRT", "BE", "BEL", "CH", "CHE", "AT", "AUT", "AU",
    "AUS", "NZ", "NZL", "CAN", "DK", "DNK", "NO", "NOR", "FI", "FIN", "PL", "POL", "CZ", "JP", "JPN", "MX", "MEX",
    "BR", "BRA",
];

const CITY_PREFIXES: &[&str] = &[
    "SAN", "LOS", "LAS", "NEW", "SANTA", "ST", "SAINT", "FORT", "FT", "PORT", "EL", "LA", "PALO", "MOUNTAIN", "SALT",
    "LONG", "KANSAS", "OKLAHOMA", "CARSON", "JERSEY", "MENLO", "REDWOOD", "DALY", "SOUTH", "NORTH", "EAST", "WEST",
    "BATON", "CORPUS", "COLORADO", "GRAND", "VIRGINIA", "PALM", "BEVERLY", "CULVER", "FOSTER", "UNION", "DEL", "SIOUX",
    "IOWA", "RIO",
];

const TLDS: &[&str] = &[
    "COM", "NET", "ORG", "CO", "UK", "DE", "FR", "ES", "IT", "NL", "IO", "CA", "AU", "US", "EU", "BE", "CH", "AT",
    "IE", "SE", "NO", "DK", "FI", "PT", "BR", "MX", "JP", "INFO", "BIZ", "APP", "TV", "ME", "LY", "WWW",
];

const SMALL_WORDS: &[&str] = &[
    "OF", "AND", "THE", "DE", "LA", "DU", "DES", "VAN", "DER", "DEN", "DI", "DA", "DO", "DOS", "Y", "E", "AT", "FOR",
    "VON", "LE", "DEL",
];

/// Well-known merchants: leading tokens → usual spelling.
const CANONICAL: &[(&str, &str)] = &[
    ("AMAZON PRIME", "Amazon Prime"),
    ("AMZN PRIME", "Amazon Prime"),
    ("PRIME VIDEO", "Prime Video"),
    ("AMZN", "Amazon"),
    ("AMAZON", "Amazon"),
    ("AMZ", "Amazon"),
    ("WHOLEFDS", "Whole Foods"),
    ("WHOLE FOODS", "Whole Foods"),
    ("WM SUPERCENTER", "Walmart"),
    ("WAL-MART", "Walmart"),
    ("WAL MART", "Walmart"),
    ("WALMART", "Walmart"),
    ("MCDONALD'S", "McDonald's"),
    ("MCDONALDS", "McDonald's"),
    ("STARBUCKS", "Starbucks"),
    ("UBER EATS", "Uber Eats"),
    ("UBEREATS", "Uber Eats"),
    ("UBER", "Uber"),
    ("LYFT", "Lyft"),
    ("NETFLIX", "Netflix"),
    ("SPOTIFY", "Spotify"),
    ("APPLE", "Apple"),
    ("ITUNES", "Apple"),
    ("YOUTUBE", "YouTube"),
    ("GOOGLE", "Google"),
    ("DOORDASH", "DoorDash"),
    ("GRUBHUB", "Grubhub"),
    ("IKEA", "IKEA"),
    ("EBAY", "eBay"),
    ("PAYPAL", "PayPal"),
    ("7-ELEVEN", "7-Eleven"),
    ("7 ELEVEN", "7-Eleven"),
    ("7-11", "7-Eleven"),
    ("SHELL", "Shell"),
    ("CHEVRON", "Chevron"),
    ("EXXONMOBIL", "ExxonMobil"),
    ("EXXON", "Exxon"),
    ("COSTCO", "Costco"),
    ("TARGET", "Target"),
    ("SAFEWAY", "Safeway"),
    ("TRADER JOE'S", "Trader Joe's"),
    ("TRADER JOES", "Trader Joe's"),
    ("TRADER JOE", "Trader Joe's"),
    ("CVS", "CVS"),
    ("WALGREENS", "Walgreens"),
    ("THE HOME DEPOT", "Home Depot"),
    ("HOME DEPOT", "Home Depot"),
    ("LOWE'S", "Lowe's"),
    ("LOWES", "Lowe's"),
    ("BEST BUY", "Best Buy"),
    ("KROGER", "Kroger"),
    ("ALDI", "Aldi"),
    ("LIDL", "Lidl"),
    ("TESCO", "Tesco"),
    ("SAINSBURY'S", "Sainsbury's"),
    ("SAINSBURYS", "Sainsbury's"),
    ("REWE", "REWE"),
    ("EDEKA", "Edeka"),
    ("CARREFOUR", "Carrefour"),
    ("MERCADONA", "Mercadona"),
    ("ALBERT HEIJN", "Albert Heijn"),
    ("ESSELUNGA", "Esselunga"),
    ("PINGO DOCE", "Pingo Doce"),
    ("AIRBNB", "Airbnb"),
    ("DROPBOX", "Dropbox"),
    ("GITHUB", "GitHub"),
    ("LINKEDIN", "LinkedIn"),
    ("MICROSOFT", "Microsoft"),
    ("ADOBE", "Adobe"),
    ("HULU", "Hulu"),
    ("DISNEY PLUS", "Disney+"),
    ("DISNEYPLUS", "Disney+"),
    ("PG&E", "PG&E"),
    ("AT&T", "AT&T"),
    ("T-MOBILE", "T-Mobile"),
    ("VERIZON", "Verizon"),
    ("COMCAST", "Comcast"),
    ("XFINITY", "Xfinity"),
    ("CHIPOTLE", "Chipotle"),
    ("DUNKIN", "Dunkin'"),
    ("SUBWAY", "Subway"),
    ("TACO BELL", "Taco Bell"),
    ("CHICK-FIL-A", "Chick-fil-A"),
    ("PANERA", "Panera Bread"),
    ("BP", "BP"),
    ("ARCO", "ARCO"),
    ("WAWA", "Wawa"),
    ("ETSY", "Etsy"),
    ("STEAMGAMES", "Steam"),
    ("NINTENDO", "Nintendo"),
    ("PLAYSTATION", "PlayStation"),
    ("H&M", "H&M"),
    ("ZARA", "Zara"),
    ("PRIMARK", "Primark"),
    ("DECATHLON", "Decathlon"),
    ("ATM", "ATM Withdrawal"),
];

/// A short, human-readable merchant name from a raw bank description, used as the payee name and
/// as the key the categoriser learns from. Deterministic and pure.
pub fn normalize_merchant(raw: &str) -> String {
    if raw.trim().is_empty() {
        return String::new();
    }
    // Descriptors are short; a runaway field (an unterminated quote) shouldn't cost more.
    let head = if raw.len() <= MAX_INPUT_CHARS {
        raw
    } else {
        raw.char_indices().nth(MAX_INPUT_CHARS).map_or(raw, |(i, _)| &raw[..i])
    };
    let cleaned = clean(head);
    if cleaned.trim().is_empty() { collapse_ws(raw) } else { cleaned }
}

fn is_numberish(t: &str) -> bool {
    t.bytes().any(|b| b.is_ascii_digit()) && t.bytes().all(|b| b.is_ascii_digit() || b"#-/.:()+*".contains(&b))
}

/// Store codes and references: `F12345`, `2K4LM0PQ1`, `S586278657789512`, `XXXX1234`.
fn is_reference(t: &str) -> bool {
    let digits = t.bytes().filter(u8::is_ascii_digit).count();
    let letters = t.chars().filter(|c| c.is_alphabetic()).count();
    if t.contains('-') && letters >= 3 {
        return false; // `7-ELEVEN`, `T-MOBILE`
    }
    (digits >= 3 && letters <= 3 && t.len() >= 4)
        || (digits >= 2 && t.len() >= 6)
        || (t.starts_with("XX") && digits >= 2)
        || (t.starts_with('*') && digits >= 2)
}

fn is_punct(t: &str) -> bool {
    !t.chars().any(char::is_alphanumeric)
}

/// `NETFLIX.COM` → `NETFLIX`, `HELP.UBER.COM` → `UBER`, `AMZN.COM/BILL` → `AMZN`.
fn domain_name(t: &str) -> Option<&str> {
    if !t.contains('.') {
        return None;
    }
    let host = t.split('/').next().unwrap_or(t).trim_end_matches('.');
    if !host.contains('.') {
        return None;
    }
    let mut parts = host.rsplit('.').filter(|l| !l.is_empty());
    let last = parts.next()?;
    if !TLDS.contains(&last) {
        return None;
    }
    let mut count = 1usize;
    let mut found = None;
    for l in parts {
        count += 1;
        if found.is_none() && !TLDS.contains(&l) && l.len() > 1 {
            found = Some(l);
        }
    }
    (count >= 2).then_some(found).flatten()
}

fn tokenize(s: &str) -> Vec<String> {
    let mut out = Vec::with_capacity(8);
    for raw in s.split(' ').filter(|t| !t.is_empty()) {
        if raw == "|" {
            out.push(raw.to_string());
            continue;
        }
        let t = raw.trim_matches(|c: char| matches!(c, ',' | ';' | '"' | '(' | ')' | '[' | ']' | '\''));
        if t.is_empty() {
            continue;
        }
        if let Some(name) = domain_name(t) {
            out.push(name.to_string());
            continue;
        }
        if is_numberish(t) {
            out.push(t.to_string());
            continue;
        }
        for part in t.split(['/', ',', ';']) {
            let part = part.trim_end_matches(['.', ':']);
            // `BP#1234567` → `BP`, `#1234567`.
            if let Some(hash) = part.find('#').filter(|&h| h > 0) {
                out.push(part[..hash].to_string());
                out.push(part[hash..].to_string());
            } else if !part.is_empty() {
                out.push(part.to_string());
            }
        }
    }
    out
}

fn matches_prefix(tokens: &[String], prefix: &str) -> Option<usize> {
    let mut n = 0usize;
    for w in prefix.split(' ') {
        if tokens.get(n).is_none_or(|t| t != w) {
            return None;
        }
        n += 1;
    }
    (tokens.len() > n).then_some(n)
}

fn strip_prefixes(tokens: &mut Vec<String>) {
    loop {
        let mut changed = false;
        if let Some(first_byte) = tokens.first().and_then(|t| t.as_bytes().first().copied()) {
            for &p in PREFIXES {
                if p.as_bytes()[0] == first_byte
                    && let Some(n) = matches_prefix(tokens, p)
                {
                    tokens.drain(..n);
                    changed = true;
                    break;
                }
            }
        }
        // Leading dates, numbers, card masks and separators.
        let drop_leading = tokens
            .iter()
            .take_while(|t| is_numberish(t) || is_reference(t) || is_punct(t) || t.as_str() == "ON")
            .count();
        if drop_leading > 0 {
            tokens.drain(..drop_leading);
            changed = true;
        }
        if !changed {
            break;
        }
    }
}

/// `SQ *NAME` → `NAME`; `NAME*REF` → `NAME`.
fn split_star(s: &str) -> Cow<'_, str> {
    let trimmed = s.trim();
    if !trimmed.contains('*') {
        return Cow::Borrowed(trimmed);
    }
    let mut s = trimmed.to_string();
    for _ in 0..4 {
        let Some(pos) = s.find('*') else { break };
        let left = s[..pos].trim();
        let right = s[pos + 1..].trim_start_matches('*').trim();
        let left_last = left.rsplit(' ').next().unwrap_or("");
        if PROCESSORS.contains(&left) || (left.split(' ').count() <= 3 && PROCESSORS.contains(&left_last)) {
            if PROCESSORS.contains(&left) {
                s = right.to_string();
            } else {
                let before = left.rsplit_once(' ').map_or("", |(b, _)| b);
                s = format!("{before} {right}");
            }
        } else if left.chars().filter(|c| c.is_alphabetic()).count() >= 2 {
            s = left.to_string();
        } else {
            s = right.to_string();
        }
    }
    Cow::Owned(s)
}

fn canonical(tokens: &[String]) -> Option<&'static str> {
    if tokens.is_empty() {
        return None;
    }
    let joined = tokens.join(" ");
    let first = joined.as_bytes().first().copied()?;
    let squeezed = joined.contains('\'').then(|| joined.replace('\'', ""));
    let starts = |s: &str, key: &str| s == key || (s.starts_with(key) && s.as_bytes().get(key.len()) == Some(&b' '));
    for &(key, name) in CANONICAL {
        if key.as_bytes()[0] != first {
            continue;
        }
        if starts(&joined, key) || squeezed.as_deref().is_some_and(|sq| starts(sq, key)) {
            return Some(name);
        }
    }
    None
}

fn clean(raw: &str) -> String {
    // In fixed-width layouts (name, city, state) runs of 2+ spaces separate the fields: mark them
    // when the text ends with a state or country code.
    let fixed_width = raw
        .split_whitespace()
        .next_back()
        .is_some_and(|last| last.len() <= 3 && STATES.iter().any(|s| s.eq_ignore_ascii_case(last)));
    let mut marked = String::with_capacity(raw.len());
    let mut spaces = 0;
    for c in raw.trim().chars() {
        if c.is_whitespace() || c == '\u{a0}' {
            spaces += 1;
            continue;
        }
        if spaces >= 2 && fixed_width {
            marked.push_str(" | ");
        } else if spaces >= 1 {
            marked.push(' ');
        }
        spaces = 0;
        marked.push(c);
    }
    let mut upper = marked.to_uppercase();
    if let Some(pos) = upper.find("ORIG CO NAME:") {
        let rest = &upper[pos + "ORIG CO NAME:".len()..];
        let end = ["ORIG ID", "CO ENTRY", "DESC DATE", "SEC:"]
            .iter()
            .filter_map(|m| rest.find(m))
            .min()
            .unwrap_or(rest.len());
        upper = rest[..end].to_string();
    }
    let mut tokens = tokenize(&split_star(&upper));
    strip_prefixes(&mut tokens);
    if tokens.iter().any(|t| t.contains('*')) {
        let joined = tokens.join(" ");
        tokens = tokenize(&split_star(&joined));
        strip_prefixes(&mut tokens);
    }
    strip_check_number(&mut tokens);
    if let Some(name) = canonical(&tokens) {
        return name.to_string();
    }
    let mut name: Vec<String> = Vec::with_capacity(tokens.len());
    let mut cut = false;
    for t in tokens {
        if t == "|" || is_numberish(&t) || is_reference(&t) {
            if name.is_empty() {
                continue;
            }
            cut = true;
            break;
        }
        if !is_punct(&t) {
            name.push(t);
        }
    }
    let orig_len = name.len();
    let mut end = orig_len;
    let mut location_done = cut;
    while end > 0 {
        let last = name[end - 1].as_str();
        if end > 1 && (NOISE.contains(&last) || LEGAL.contains(&last)) {
            end -= 1;
            continue;
        }
        if !location_done && end >= 2 && STATES.contains(&last) {
            end -= 1;
            if end >= 2 {
                end -= 1;
                if end >= 2 && CITY_PREFIXES.contains(&name[end - 1].as_str()) {
                    end -= 1;
                }
            }
            location_done = true;
            continue;
        }
        break;
    }
    let slice = if end == 1 && NOISE.contains(&name[0].as_str()) && orig_len > 1 { &name[..] } else { &name[..end] };
    if let Some(found) = canonical(slice) {
        return found.to_string();
    }
    title_case(slice)
}

/// `CHECK #1042, LINDEN DENTAL` → `LINDEN DENTAL`. A check with no payee written after its
/// number stays a plain `CHECK`, so checks group together instead of one payee per number.
fn strip_check_number(tokens: &mut Vec<String>) {
    const CHECK_WORDS: &[&str] = &["CHECK", "CHEQUE", "CHK", "CHQ", "SCHECK"];
    let is_number_part = |t: &str| is_numberish(t) || is_punct(t) || matches!(t, "NO" | "NR" | "NUMBER" | "NUM");
    if tokens.len() < 2
        || !CHECK_WORDS.contains(&tokens[0].as_str())
        || !tokens[1..].iter().take(2).any(|t| is_numberish(t))
        || !is_number_part(&tokens[1])
    {
        return;
    }
    let rest = 1 + tokens[1..].iter().take_while(|t| is_number_part(t)).count();
    if rest < tokens.len() {
        tokens.drain(..rest);
    } else {
        tokens.truncate(1);
    }
}

fn title_case(tokens: &[String]) -> String {
    let cap: usize = tokens.iter().map(|t| t.len() + 1).sum();
    let mut out = String::with_capacity(cap);
    for (i, t) in tokens.iter().enumerate() {
        if !out.is_empty() {
            out.push(' ');
        }
        let mut char_count = 0usize;
        let mut letter_count = 0usize;
        let mut has_vowel = false;
        for c in t.chars() {
            char_count += 1;
            if c.is_alphabetic() {
                letter_count += 1;
                if matches!(c, 'A' | 'E' | 'I' | 'O' | 'U' | 'Y' | 'Ä' | 'Ö' | 'Ü' | 'É' | 'È' | 'À') {
                    has_vowel = true;
                }
            }
        }
        let vowel_less = (2..=4).contains(&letter_count) && letter_count == char_count && !has_vowel;
        if (t.contains('&') && t.len() <= 5) || vowel_less {
            out.push_str(t);
        } else if i > 0 && SMALL_WORDS.contains(&t.as_str()) {
            for b in t.bytes() {
                out.push(char::from(b.to_ascii_lowercase()));
            }
        } else {
            let mut start = true;
            let mut prev = ' ';
            for c in t.chars() {
                if start || (matches!(prev, '-' | '.' | '/' | '+') && c.is_alphabetic()) {
                    out.extend(c.to_uppercase());
                } else if c.is_ascii() {
                    out.push(c.to_ascii_lowercase());
                } else {
                    out.extend(c.to_lowercase());
                }
                start = false;
                prev = c;
            }
        }
    }
    out
}
