//! The rule-based parser: turns common questions into a [`Plan`] deterministically, with no
//! model. It knows dates ("October", "last month", "Q3 2025", "since June", "the last 90 days",
//! "October vs September"), measures ("how much", "how many", "average", "income", "net",
//! "show me", "top 5 merchants") and the ledger's own category, group, merchant and account
//! names. It reports how much of the question it understood, so the app can ask the on-device
//! model instead when it understood too little.

use chrono::{Datelike, Duration, NaiveDate};
use cw_core::{Book, Month};

use crate::{Filters, GroupBy, Measure, Period, Plan, Sort};

/// Names the parser may match, from the ledger.
#[derive(Clone, Debug, Default)]
pub struct Context {
    pub today: NaiveDate,
    pub categories: Vec<String>,
    pub groups: Vec<String>,
    /// Most-used first.
    pub merchants: Vec<String>,
    pub accounts: Vec<String>,
}

impl Context {
    pub fn from_book(book: &Book, today: NaiveDate) -> Context {
        let mut counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
        for t in &book.txns {
            *counts.entry(book.payee_name(t)).or_default() += 1;
        }
        let mut merchants: Vec<(&str, usize)> = counts.into_iter().filter(|(n, _)| !n.trim().is_empty()).collect();
        merchants.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        Context {
            today,
            categories: book.categories.iter().map(|c| c.name.clone()).collect(),
            groups: book.groups.iter().map(|g| g.name.clone()).collect(),
            merchants: merchants.into_iter().take(2_000).map(|(n, _)| n.to_string()).collect(),
            accounts: book.accounts.iter().filter(|a| !a.closed).map(|a| a.name.clone()).collect(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Parsed {
    pub plan: Plan,
    /// 0.0–1.0: share of the question's meaningful words the parser used.
    pub confidence: f32,
    /// Things the person should know ("No period given, so this month").
    pub notes: Vec<String>,
    /// Meaningful words it couldn't place.
    pub unknown: Vec<String>,
}

// Sorted alphabetically for O(log n) binary search.
const STOP: &[&str] = &[
    "a",
    "about",
    "above",
    "account",
    "accounts",
    "actually",
    "after",
    "again",
    "against",
    "ago",
    "all",
    "also",
    "amount",
    "an",
    "and",
    "any",
    "anything",
    "approximately",
    "are",
    "around",
    "at",
    "at least",
    "average",
    "avg",
    "be",
    "been",
    "before",
    "being",
    "below",
    "between",
    "biggest",
    "bill",
    "bills",
    "blew",
    "blow",
    "both",
    "bought",
    "break",
    "breakdown",
    "bring",
    "brought",
    "buy",
    "buying",
    "by",
    "came",
    "can",
    "cash",
    "categories",
    "category",
    "change",
    "changed",
    "charge",
    "charges",
    "come",
    "coming",
    "compare",
    "compared",
    "comparison",
    "cost",
    "costs",
    "could",
    "count",
    "current",
    "currently",
    "date",
    "day",
    "days",
    "decrease",
    "decreased",
    "did",
    "differ",
    "difference",
    "do",
    "does",
    "down",
    "dropped",
    "during",
    "each",
    "earlier",
    "earn",
    "earned",
    "either",
    "entire",
    "every",
    "everything",
    "exactly",
    "expense",
    "expenses",
    "family",
    "far",
    "fell",
    "flow",
    "for",
    "from",
    "get",
    "getting",
    "give",
    "go",
    "goes",
    "going",
    "got",
    "habits",
    "had",
    "happen",
    "happened",
    "has",
    "have",
    "higher",
    "history",
    "household",
    "how",
    "i",
    "in",
    "income",
    "increase",
    "increased",
    "into",
    "is",
    "it",
    "its",
    "just",
    "know",
    "largest",
    "last",
    "lately",
    "later",
    "least",
    "less",
    "like",
    "list",
    "look",
    "looking",
    "lot",
    "lots",
    "lower",
    "made",
    "make",
    "many",
    "me",
    "merchant",
    "merchants",
    "money",
    "month",
    "monthly",
    "months",
    "more",
    "most",
    "much",
    "my",
    "net",
    "now",
    "number",
    "of",
    "on",
    "only",
    "or",
    "our",
    "out",
    "outgoings",
    "over",
    "overall",
    "paid",
    "past",
    "pattern",
    "pay",
    "paying",
    "per",
    "please",
    "previous",
    "prior",
    "purchase",
    "purchases",
    "put",
    "q1",
    "q2",
    "q3",
    "q4",
    "quarter",
    "rate",
    "really",
    "recent",
    "recently",
    "rise",
    "rose",
    "roughly",
    "same",
    "save",
    "saved",
    "savings",
    "season",
    "see",
    "shop",
    "shops",
    "show",
    "since",
    "so",
    "so far",
    "some",
    "spend",
    "spending",
    "spent",
    "store",
    "stores",
    "stuff",
    "tell",
    "than",
    "that",
    "the",
    "then",
    "there",
    "these",
    "thing",
    "things",
    "think",
    "this",
    "those",
    "till",
    "time",
    "times",
    "to",
    "today",
    "too",
    "top",
    "total",
    "totals",
    "transaction",
    "transactions",
    "trend",
    "trends",
    "typical",
    "under",
    "until",
    "up",
    "us",
    "usually",
    "versus",
    "via",
    "vs",
    "was",
    "we",
    "week",
    "weekend",
    "weeks",
    "went",
    "were",
    "what",
    "what's",
    "whats",
    "when",
    "where",
    "which",
    "who",
    "whole",
    "with",
    "would",
    "year",
    "years",
    "yesterday",
    "you",
    "your",
    "ytd",
];

#[inline]
fn is_stop(w: &str) -> bool {
    STOP.binary_search(&w).is_ok()
}

pub(crate) fn norm(q: &str) -> String {
    let mut out = String::with_capacity(q.len() + 2);
    out.push(' ');
    let mut prev_space = true;
    let push_char = |out: &mut String, prev_space: &mut bool, ch: char| {
        let c = match ch {
            '’' | '‘' => '\'',
            '“' | '”' => '"',
            c if c.is_alphanumeric() || matches!(c, '&' | '\'' | '$' | '.' | '"' | '-' | '£' | '€' | '%') => c,
            _ => ' ',
        };
        if c == ' ' {
            if !*prev_space {
                if out.ends_with('.') {
                    out.pop();
                }
                out.push(' ');
                *prev_space = true;
            }
        } else {
            out.push(c);
            *prev_space = false;
        }
    };
    for ch in q.chars() {
        if ch.is_ascii() {
            push_char(&mut out, &mut prev_space, ch.to_ascii_lowercase());
        } else {
            for lc in ch.to_lowercase() {
                push_char(&mut out, &mut prev_space, lc);
            }
        }
    }
    if !prev_space {
        if out.ends_with('.') {
            out.pop();
        }
        out.push(' ');
    }
    out
}

/// Find `phrase` (normalised) as whole words in `hay`; returns the byte range including surrounding spaces.
pub(crate) fn find_words(hay: &str, phrase: &str) -> Option<(usize, usize)> {
    let p = phrase.trim();
    if p.is_empty() || hay.len() < p.len() + 2 {
        return None;
    }
    let bytes = hay.as_bytes();
    let mut from = 1usize;
    while from + p.len() < hay.len() {
        let rel = hay[from..].find(p)?;
        let pos = from + rel;
        let end = pos + p.len();
        if bytes[pos - 1] == b' ' && end < bytes.len() && bytes[end] == b' ' {
            return Some((pos - 1, end + 1));
        }
        from = pos + 1;
        while from < hay.len() && !hay.is_char_boundary(from) {
            from += 1;
        }
    }
    None
}

/// Blank out a matched span so it isn't matched twice (keeps lengths).
fn consume(s: &mut String, (a, b): (usize, usize)) {
    let b = b.min(s.len());
    let a = a.min(b);
    if !s.is_char_boundary(a) || !s.is_char_boundary(b) {
        return;
    }
    let blank: String = s[a..b].chars().map(|c| if c == ' ' { ' ' } else { '\u{1}' }).collect();
    s.replace_range(a..b, &blank);
    // Keep word boundaries at both ends.
    if a < s.len() {
        s.replace_range(a..a + 1, " ");
    }
    if b > 0 && b <= s.len() {
        s.replace_range(b - 1..b, " ");
    }
}

const MONTHS_LOWER: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

fn month_index(word: &str) -> Option<u32> {
    let w = word.trim_end_matches('.');
    if w.len() < 3 {
        return None;
    }
    for (i, &n) in MONTHS_LOWER.iter().enumerate() {
        if n == w || n.starts_with(w) || (w == "sept" && i == 8) {
            return Some(i as u32 + 1);
        }
    }
    None
}

fn year_of(word: &str) -> Option<i32> {
    let w = word.trim_start_matches('\'');
    if w.len() == 4 && w.chars().all(|c| c.is_ascii_digit()) {
        let y: i32 = w.parse().ok()?;
        return (1990..=2100).contains(&y).then_some(y);
    }
    None
}

fn number_word(w: &str) -> Option<i64> {
    match w {
        "one" | "a" => Some(1),
        "two" => Some(2),
        "three" => Some(3),
        "four" => Some(4),
        "five" => Some(5),
        "six" => Some(6),
        "seven" => Some(7),
        "eight" => Some(8),
        "nine" => Some(9),
        "ten" => Some(10),
        "twelve" => Some(12),
        "fifteen" => Some(15),
        "twenty" => Some(20),
        "thirty" => Some(30),
        "ninety" => Some(90),
        _ => w.parse().ok().filter(|n: &i64| *n > 0 && *n < 10_000),
    }
}

fn month_period(m: Month, today: NaiveDate) -> Period {
    let end = m.last_day().min(today.max(m.first_day()));
    Period {
        label: m.label(),
        start: m.first_day(),
        end: if m == Month::of(today) { today } else { end.max(m.last_day()) },
    }
}

/// The most recent `month` (1-12) not after today's month.
fn recent_month(month: u32, today: NaiveDate) -> Month {
    let cur = Month::of(today);
    if month <= cur.month { Month::new(cur.year, month) } else { Month::new(cur.year - 1, month) }
}

fn quarter_period(q: u32, year: i32) -> Period {
    let start = Month::new(year, (q - 1) * 3 + 1);
    Period { label: format!("Q{q} {year}"), start: start.first_day(), end: start.add(2).last_day() }
}

/// Every date expression in `s` (normalised), in order, consuming what it uses.
fn periods(s: &mut String, today: NaiveDate) -> (Vec<Period>, Vec<String>) {
    let mut found: Vec<(usize, Period)> = vec![];
    let mut notes = vec![];
    let words: Vec<(usize, String)> = {
        let mut v = vec![];
        let mut i = 0;
        for w in s.split(' ') {
            v.push((i, w.to_string()));
            i += w.len() + 1;
        }
        v
    };
    let mut used = vec![false; words.len()];
    let mark = |used: &mut Vec<bool>, a: usize, b: usize| {
        for u in used.iter_mut().take(b).skip(a) {
            *u = true;
        }
    };

    let mut i = 0;
    while i < words.len() {
        let w = words[i].1.as_str();
        let next = words.get(i + 1).map(|x| x.1.as_str()).unwrap_or("");
        let next2 = words.get(i + 2).map(|x| x.1.as_str()).unwrap_or("");
        let pos = words[i].0;
        let cur = Month::of(today);

        // "this month", "last month", "this year", "last year", "this week", "last week", "next ..." (ignored)
        if matches!(w, "this" | "current") && matches!(next, "month" | "year" | "week") {
            let p = match next {
                "month" => Period { label: "This month".into(), start: cur.first_day(), end: today },
                "year" => Period {
                    label: format!("{} so far", today.year()),
                    start: NaiveDate::from_ymd_opt(today.year(), 1, 1).expect("date"),
                    end: today,
                },
                _ => {
                    let start = today - Duration::days(today.weekday().num_days_from_monday() as i64);
                    Period { label: "This week".into(), start, end: today }
                }
            };
            found.push((pos, p));
            mark(&mut used, i, i + 2);
            i += 2;
            continue;
        }
        if matches!(w, "last" | "previous" | "prior") && matches!(next, "month" | "year" | "week") {
            let p = match next {
                "month" => month_period(cur.prev(), today),
                "year" => {
                    let y = today.year() - 1;
                    Period {
                        label: y.to_string(),
                        start: NaiveDate::from_ymd_opt(y, 1, 1).expect("date"),
                        end: NaiveDate::from_ymd_opt(y, 12, 31).expect("date"),
                    }
                }
                _ => {
                    let this_monday = today - Duration::days(today.weekday().num_days_from_monday() as i64);
                    Period {
                        label: "Last week".into(),
                        start: this_monday - Duration::days(7),
                        end: this_monday - Duration::days(1),
                    }
                }
            };
            found.push((pos, p));
            mark(&mut used, i, i + 2);
            i += 2;
            continue;
        }
        // "last/past N days|weeks|months|years"
        if matches!(w, "last" | "past" | "previous")
            && let Some(n) = number_word(next)
        {
            let unit = next2.trim_end_matches('s');
            let start = match unit {
                "day" => Some(today - Duration::days(n - 1)),
                "week" => Some(today - Duration::days(n * 7 - 1)),
                "month" => Some(Month::of(today).add(-(n as i32)).first_day().max(NaiveDate::MIN) + Duration::days(0))
                    .map(|_| {
                        // Same day n months ago, plus one.
                        let m = Month::of(today).add(-(n as i32));
                        let d = today.day().min(m.last_day().day());
                        NaiveDate::from_ymd_opt(m.year, m.month, d).expect("date") + Duration::days(1)
                    }),
                "year" => NaiveDate::from_ymd_opt(today.year() - n as i32, today.month(), today.day().min(28))
                    .map(|d| d + Duration::days(1)),
                _ => None,
            };
            if let Some(start) = start {
                let label = format!("Last {n} {}{}", unit, if n == 1 { "" } else { "s" });
                found.push((pos, Period { label, start, end: today }));
                mark(&mut used, i, i + 3);
                i += 3;
                continue;
            }
        }
        if w == "ytd" || (w == "year" && next == "to" && next2 == "date") {
            found.push((
                pos,
                Period {
                    label: format!("{} so far", today.year()),
                    start: NaiveDate::from_ymd_opt(today.year(), 1, 1).expect("date"),
                    end: today,
                },
            ));
            let span = if w == "ytd" { 1 } else { 3 };
            mark(&mut used, i, i + span);
            i += span;
            continue;
        }
        // Seasons (northern hemisphere): the most recent one that has started.
        if let Some((m0, name)) = match w {
            "spring" => Some((3u32, "Spring")),
            "summer" => Some((6, "Summer")),
            "autumn" | "fall" => Some((9, "Autumn")),
            "winter" => Some((12, "Winter")),
            _ => None,
        } {
            let year = year_of(next).unwrap_or_else(|| {
                let start_this = Month::new(today.year(), m0).first_day();
                if start_this <= today { today.year() } else { today.year() - 1 }
            });
            let start = Month::new(year, m0);
            let end = start.add(2).last_day().min(today.max(start.first_day()));
            found.push((pos, Period { label: format!("{name} {year}"), start: start.first_day(), end }));
            let span = if year_of(next).is_some() { 2 } else { 1 };
            mark(&mut used, i, i + span);
            i += span;
            continue;
        }
        if matches!(w, "lately" | "recently") {
            found.push((pos, Period { label: "Last 90 days".into(), start: today - Duration::days(89), end: today }));
            mark(&mut used, i, i + 1);
            i += 1;
            continue;
        }
        if w == "today" {
            found.push((pos, Period { label: "Today".into(), start: today, end: today }));
            mark(&mut used, i, i + 1);
            i += 1;
            continue;
        }
        if w == "yesterday" {
            let y = today - Duration::days(1);
            found.push((pos, Period { label: "Yesterday".into(), start: y, end: y }));
            mark(&mut used, i, i + 1);
            i += 1;
            continue;
        }
        // Quarters: "q3", "q3 2025", "third quarter"
        if w.len() == 2
            && w.starts_with('q')
            && let Some(q) = w[1..].parse::<u32>().ok().filter(|q| (1..=4).contains(q))
        {
            let (year, span) = match year_of(next) {
                Some(y) => (y, 2),
                None => {
                    let cur_q = (today.month() - 1) / 3 + 1;
                    (if q <= cur_q { today.year() } else { today.year() - 1 }, 1)
                }
            };
            found.push((pos, quarter_period(q, year)));
            mark(&mut used, i, i + span);
            i += span;
            continue;
        }
        // Month names, optionally with a year: "october", "oct 2025", "october of 2025".
        // "may" only counts as a month when a year follows or it's preceded by in/for/during.
        if let Some(mi) = month_index(w) {
            let prev = if i > 0 { words[i - 1].1.as_str() } else { "" };
            let is_may_verb = w == "may"
                && year_of(next).is_none()
                && !matches!(prev, "in" | "for" | "during" | "since" | "vs" | "and" | "to");
            if !is_may_verb {
                let (m, span) = if let Some(y) = year_of(next) {
                    (Month::new(y, mi), 2)
                } else if next == "of" && year_of(next2).is_some() {
                    (Month::new(year_of(next2).expect("year"), mi), 3)
                } else {
                    (recent_month(mi, today), 1)
                };
                found.push((pos, month_period(m, today)));
                mark(&mut used, i, i + span);
                i += span;
                continue;
            }
        }
        // A bare year: "in 2025".
        if let Some(y) = year_of(w) {
            let end = if y == today.year() { today } else { NaiveDate::from_ymd_opt(y, 12, 31).expect("date") };
            found.push((
                pos,
                Period {
                    label: if y == today.year() { format!("{y} so far") } else { y.to_string() },
                    start: NaiveDate::from_ymd_opt(y, 1, 1).expect("date"),
                    end,
                },
            ));
            mark(&mut used, i, i + 1);
            i += 1;
            continue;
        }
        i += 1;
    }

    // "since X" and "from X to Y" / "between X and Y" turn into one range.
    let text = s.clone();
    if found.len() == 1 && (text.contains(" since ") || text.contains(" after ")) {
        let p = &found[0].1;
        let label = format!("Since {}", p.label);
        found[0].1 = Period { label, start: p.start, end: today };
    } else if found.len() == 2
        && (text.contains(" between ")
            || (text.contains(" from ")
                && (text.contains(" to ") || text.contains(" through ") || text.contains(" until "))))
    {
        let (a, b) = (&found[0].1, &found[1].1);
        let (start, end) = (a.start.min(b.start), a.end.max(b.end));
        found = vec![(found[0].0, Period { label: format!("{} – {}", a.label, b.label), start, end })];
    }

    // Consume the words used.
    for (k, (pos, w)) in words.iter().enumerate() {
        if used[k] && !w.is_empty() {
            consume(s, (*pos, *pos + w.len() + 1));
        }
    }
    if found.len() > 3 {
        notes.push("That's a lot of dates; I compared the first three.".into());
        found.truncate(3);
    }
    (found.into_iter().map(|(_, p)| p).collect(), notes)
}

pub(crate) fn variants(name: &str) -> Vec<String> {
    let n = name.to_lowercase();
    let mut v = vec![n.clone()];
    for part in n.split(['&', ',', '/']).flat_map(|p| p.split(" and ")) {
        let p = part.trim();
        if p.len() >= 3 {
            v.push(p.to_string());
        }
    }
    let more: Vec<String> = v
        .iter()
        .flat_map(|x| {
            let mut out = vec![];
            if let Some(s) = x.strip_suffix("ies") {
                out.push(format!("{s}y"));
            } else if let Some(s) = x.strip_suffix('s')
                && s.len() >= 3
            {
                out.push(s.to_string());
            } else {
                out.push(format!("{x}s"));
            }
            out
        })
        .collect();
    v.extend(more);
    v.sort();
    v.dedup();
    v
}

/// Everyday words for the default categories (only used when the ledger has that category).
pub(crate) const SYNONYMS: &[(&str, &[&str])] = &[
    ("Groceries", &["grocery", "groceries", "supermarket", "supermarkets", "food shopping", "grocery store"]),
    (
        "Restaurants",
        &[
            "restaurant",
            "restaurants",
            "dining",
            "dining out",
            "eating out",
            "eat out",
            "takeout",
            "take out",
            "takeaway",
            "food delivery",
            "delivery",
        ],
    ),
    ("Coffee", &["coffee", "coffees", "cafe", "cafes", "café"]),
    ("Fuel", &["gas", "fuel", "petrol", "gasoline"]),
    ("Rent & mortgage", &["rent", "mortgage", "housing"]),
    ("Utilities", &["utilities", "utility", "electric", "electricity", "power bill", "water bill", "energy"]),
    ("Internet & phone", &["internet", "phone", "cell phone", "mobile", "wifi", "broadband"]),
    ("Home & garden", &["home improvement", "garden", "furniture", "hardware"]),
    ("Public transit", &["transit", "train", "trains", "bus", "subway", "metro", "public transport"]),
    ("Rideshare & taxi", &["rideshare", "ride share", "taxi", "taxis", "cab", "cabs", "rides"]),
    ("Car maintenance", &["car", "car repairs", "car maintenance", "auto"]),
    ("Parking & tolls", &["parking", "tolls"]),
    ("Subscriptions", &["subscription", "subscriptions", "streaming", "apps"]),
    ("Insurance", &["insurance"]),
    ("Fees & charges", &["fees", "fee", "bank fees", "charges"]),
    ("Health & pharmacy", &["health", "medical", "doctor", "doctors", "pharmacy", "medicine", "healthcare"]),
    ("Fitness", &["gym", "fitness", "workout", "exercise"]),
    ("Shopping", &["shopping", "online shopping"]),
    ("Clothing", &["clothes", "clothing", "apparel", "shoes"]),
    ("Electronics", &["electronics", "gadgets", "tech"]),
    ("Entertainment", &["entertainment", "fun", "movies", "concerts", "books", "games"]),
    ("Travel", &["travel", "trip", "trips", "vacation", "vacations", "holiday", "holidays", "flights", "hotels"]),
    ("Gifts & donations", &["gifts", "gift", "donations", "donation", "charity", "presents"]),
    ("Personal care", &["haircut", "haircuts", "salon", "beauty", "personal care"]),
    ("Education", &["education", "tuition", "school", "courses"]),
    ("Kids", &["kids", "children", "childcare", "daycare"]),
    ("Pets", &["pets", "pet", "dog", "cat", "vet"]),
    ("Savings", &["savings contributions"]),
    ("Loan payments", &["loan", "loans", "car payment", "student loans"]),
    ("Taxes", &["taxes", "tax"]),
    ("Paycheck", &["paycheck", "paychecks", "salary", "wages", "payroll", "my job", "job", "work", "employer"]),
    ("Interest & dividends", &["interest", "dividends"]),
];

pub fn parse(question: &str, ctx: &Context) -> Parsed {
    let mut s = norm(question);
    let original = s.clone();
    let mut notes = vec![];
    let mut filters = Filters::default();

    // Quoted text: “containing "refund"”.
    if let Some(a) = s.find('"')
        && let Some(b) = s[a + 1..].find('"')
    {
        let t = s[a + 1..a + 1 + b].trim().to_string();
        if !t.is_empty() {
            filters.text = Some(t);
        }
        consume(&mut s, (a.saturating_sub(1), a + b + 3));
    }

    // Amount bounds: "over $100", "more than 50", "under $20".
    for (words, is_min) in [
        (&["over", "more than", "above", "greater than", "at least", "bigger than", "larger than"][..], true),
        (&["under", "less than", "below", "at most", "smaller than", "cheaper than"][..], false),
    ] {
        for w in words {
            if let Some((i, pat_end)) = find_words(&s, w) {
                let rest = &s[pat_end..];
                let tok = rest.split(' ').next().unwrap_or("");
                let tok_len = tok.len();
                let cleaned_raw = tok.trim_start_matches(['$', '£', '€']);
                let owned;
                let cleaned = if cleaned_raw.contains(',') {
                    owned = cleaned_raw.replace(',', "");
                    owned.as_str()
                } else {
                    cleaned_raw
                };
                let (num, mult) = match cleaned.strip_suffix('k') {
                    Some(n) => (n, 1000.0),
                    None => (cleaned, 1.0),
                };
                if let Ok(v) = num.parse::<f64>() {
                    if is_min {
                        filters.min_amount = Some(v * mult);
                    } else {
                        filters.max_amount = Some(v * mult);
                    }
                    let end = (pat_end + tok_len + 1).min(s.len());
                    consume(&mut s, (i, end));
                }
            }
        }
    }

    // Top N.
    let mut limit = None;
    for w in ["top", "biggest", "largest", "first"] {
        if let Some((i, pat_end)) = find_words(&s, w) {
            let after = s[pat_end..].split(' ').next().unwrap_or("");
            let after_len = after.len();
            if let Some(n) = number_word(after).filter(|n| *n <= 100) {
                limit = Some(n as u32);
                consume(&mut s, (i, pat_end + after_len + 1));
            }
        }
    }
    // "5 biggest"
    for w in ["biggest", "largest", "top"] {
        if let Some((i, pat_end)) = find_words(&s, w) {
            let before = s[..i].split(' ').next_back().unwrap_or("");
            let before_len = before.len();
            if let Some(n) = number_word(before).filter(|n| *n <= 100) {
                limit = Some(n as u32);
                let start = i - before_len;
                consume(&mut s, (start.saturating_sub(1), pat_end));
            }
        }
    }

    let (mut periods, pnotes) = periods(&mut s, ctx.today);
    notes.extend(pnotes);

    // Measures and grouping (from the original text, so dates don't hide them).
    let has = |w: &str| find_words(&original, w).is_some();
    let mut measure = Measure::Spending;
    if has("how many") || has("number of") || has("count") || has("how often") {
        measure = Measure::Count;
    } else if has("average")
        || has("avg")
        || has("typical")
        || has("per month")
        || has("a month")
        || has("monthly average")
    {
        measure = Measure::AveragePerMonth;
    } else if has("net") || has("save") || has("saved") || has("cash flow") || has("savings rate") || has("left over") {
        measure = Measure::Net;
    } else if has("income")
        || has("earn")
        || has("earned")
        || has("make")
        || has("made")
        || has("paid me")
        || has("receive")
        || has("received")
        || has("came in")
        || has("come in")
        || has("comes in")
        || has("brought in")
    {
        measure = Measure::Income;
    } else if has("list")
        || has("show me")
        || has("which transactions")
        || has("what transactions")
        || has("transactions")
        || has("purchases")
        || has("charges")
    {
        measure = Measure::Transactions;
    }
    let mut group_by = None;
    if has("by category")
        || has("categories")
        || has("which category")
        || has("what category")
        || has("breakdown")
        || has("break down")
    {
        group_by = Some(GroupBy::Category);
    } else if has("by merchant")
        || has("merchants")
        || has("which merchant")
        || has("which store")
        || has("stores")
        || has("where do")
        || has("where did")
        || has("where am")
        || has("payees")
    {
        group_by = Some(GroupBy::Merchant);
    } else if has("by month")
        || has("each month")
        || has("every month")
        || has("month by month")
        || has("per month") && measure != Measure::AveragePerMonth
        || has("trend")
    {
        group_by = Some(GroupBy::Month);
    } else if has("by account") || has("each account") {
        group_by = Some(GroupBy::Account);
    }
    if (has("biggest") || has("largest") || has("most expensive")) && group_by.is_none() && measure == Measure::Spending
    {
        measure = Measure::Transactions;
    }
    if group_by.is_some() && measure == Measure::Transactions {
        measure = Measure::Spending;
    }

    // Categories and groups: longest phrase first.
    let mut phrases: Vec<(String, String, bool)> = vec![]; // (phrase, name, is_group)
    for c in &ctx.categories {
        for v in variants(c) {
            phrases.push((v, c.clone(), false));
        }
        if let Some((_, syns)) = SYNONYMS.iter().find(|(n, _)| n.eq_ignore_ascii_case(c)) {
            for sy in syns.iter() {
                phrases.push((sy.to_string(), c.clone(), false));
            }
        }
    }
    for g in &ctx.groups {
        phrases.push((g.to_lowercase(), g.clone(), true));
    }
    phrases.sort_by_key(|a| std::cmp::Reverse(a.0.len()));

    // Merchants: whole names first (longest first), then "at <word>" prefixes.
    let mut merchant_phrases: Vec<(String, String, &str)> = ctx
        .merchants
        .iter()
        .map(|m| {
            let cleaned = m.to_lowercase().replace(['.', ','], "");
            let normed = norm(&cleaned).trim().to_string();
            (cleaned, normed, m.as_str())
        })
        .collect();
    merchant_phrases.sort_by_key(|a| std::cmp::Reverse(a.0.len()));
    for (p, normed, name) in &merchant_phrases {
        if p.len() < 3 {
            continue;
        }
        if let Some(span) = find_words(&s, normed) {
            if !filters.merchants.iter().any(|m| m == name) {
                filters.merchants.push((*name).to_string());
            }
            consume(&mut s, span);
        }
    }
    for (p, name, is_group) in &phrases {
        if let Some(span) = find_words(&s, p) {
            let list = if *is_group { &mut filters.groups } else { &mut filters.categories };
            if !list.contains(name) {
                list.push(name.clone());
            }
            consume(&mut s, span);
        }
    }
    // "at fernwood" → the first merchant whose name starts with the word(s).
    for prep in [" at ", " from ", " to "] {
        let mut search_from = 0;
        while let Some(rel) = s[search_from..].find(prep) {
            let i = search_from + rel;
            search_from = i + prep.len();
            let rest: Vec<&str> = s[i + prep.len()..].split(' ').filter(|w| !w.is_empty()).take(3).collect();
            for take in (1..=rest.len()).rev() {
                let cand = rest[..take].join(" ");
                if cand.len() < 3 || is_stop(&cand) || cand.contains('\u{1}') {
                    continue;
                }
                if let Some((_, _, name)) =
                    merchant_phrases.iter().find(|(p, _, _)| p.starts_with(&cand) || p.split(' ').any(|w| w == cand))
                {
                    if !filters.merchants.iter().any(|m| m == name) {
                        filters.merchants.push((*name).to_string());
                    }
                    let start = i + prep.len();
                    consume(&mut s, (i, start + cand.len() + 1));
                    break;
                }
            }
        }
    }
    // Accounts.
    let mut account_phrases: Vec<(String, String)> =
        ctx.accounts.iter().map(|a| (a.to_lowercase(), a.clone())).collect();
    for a in &ctx.accounts {
        let l = a.to_lowercase();
        for kw in ["checking", "savings", "visa", "card", "credit card", "euro"] {
            if l.contains(kw) {
                account_phrases.push((kw.to_string(), a.clone()));
            }
        }
    }
    account_phrases.sort_by_key(|a| std::cmp::Reverse(a.0.len()));
    for (p, name) in &account_phrases {
        if let Some(span) = find_words(&s, p) {
            if !filters.accounts.contains(name) {
                filters.accounts.push(name.clone());
            }
            consume(&mut s, span);
        }
    }

    // Income questions about an income category ("salary") stay income; spending questions about
    // an income category become income.
    let income_cats = ["paycheck", "interest & dividends", "other income"];
    if measure == Measure::Spending
        && !filters.categories.is_empty()
        && filters.categories.iter().all(|c| income_cats.contains(&c.to_lowercase().as_str()))
    {
        measure = Measure::Income;
    }

    if periods.is_empty() {
        let today = ctx.today;
        let p = match measure {
            Measure::AveragePerMonth => {
                let last = Month::of(today).prev();
                Period { label: "Last 6 full months".into(), start: last.add(-5).first_day(), end: last.last_day() }
            }
            _ if group_by == Some(GroupBy::Month) => {
                let m = Month::of(today);
                Period { label: "Last 6 months".into(), start: m.add(-5).first_day(), end: today }
            }
            _ => {
                notes.push("You didn't say when, so this is this month so far.".into());
                Period { label: "This month".into(), start: Month::of(today).first_day(), end: today }
            }
        };
        periods.push(p);
    }
    if measure == Measure::Transactions && limit.is_none() {
        limit = Some(if has("biggest") || has("largest") || has("most expensive") { 10 } else { 50 });
    }
    if matches!(group_by, Some(GroupBy::Merchant) | Some(GroupBy::Category)) && limit.is_none() {
        limit = Some(10);
    }

    // What's left that we didn't understand?
    let unknown: Vec<String> = s
        .split(' ')
        .filter(|w| !w.is_empty() && !w.contains('\u{1}'))
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
        .filter(|w| w.len() >= 3 && !is_stop(w) && w.parse::<f64>().is_err())
        .map(str::to_string)
        .collect();
    let content =
        original.split(' ').filter(|w| w.len() >= 3 && !is_stop(w) && w.parse::<f64>().is_err()).count().max(1);
    let confidence = (1.0 - unknown.len() as f32 / content as f32).clamp(0.0, 1.0);
    if !unknown.is_empty() {
        notes.push(format!("I didn't use: {}.", unknown.join(", ")));
    }

    let sort = if measure == Measure::Transactions && !(has("biggest") || has("largest") || has("most expensive")) {
        Sort::DateDesc
    } else {
        Sort::AmountDesc
    };
    Parsed { plan: Plan { measure, filters, periods, group_by, limit, sort }, confidence, notes, unknown }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> Context {
        Context {
            today: NaiveDate::from_ymd_opt(2026, 11, 28).unwrap(),
            categories: [
                "Groceries",
                "Restaurants",
                "Coffee",
                "Fuel",
                "Paycheck",
                "Rent & mortgage",
                "Travel",
                "Subscriptions",
                "Gifts & donations",
            ]
            .map(String::from)
            .to_vec(),
            groups: ["Food", "Home", "Income"].map(String::from).to_vec(),
            merchants: ["Fernwood Market", "Corner Grind Coffee", "Streamly", "Larkspur Bistro", "Halcyon Labs"]
                .map(String::from)
                .to_vec(),
            accounts: ["Everyday Checking", "Rewards Visa", "Rainy Day Savings"].map(String::from).to_vec(),
        }
    }

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn stop_words_are_strictly_sorted() {
        assert!(STOP.windows(2).all(|w| w[0] < w[1]), "STOP must stay strictly sorted for binary_search");
    }

    #[test]
    fn the_headline_question() {
        let p = parse("What did I spend on groceries in October vs September?", &ctx());
        assert_eq!(p.plan.measure, Measure::Spending);
        assert_eq!(p.plan.filters.categories, vec!["Groceries"]);
        assert_eq!(p.plan.periods.len(), 2);
        assert_eq!((p.plan.periods[0].start, p.plan.periods[0].end), (d(2026, 10, 1), d(2026, 10, 31)));
        assert_eq!((p.plan.periods[1].start, p.plan.periods[1].end), (d(2026, 9, 1), d(2026, 9, 30)));
        assert_eq!(p.plan.periods[0].label, "October 2026");
        assert!(p.confidence > 0.9, "{p:?}");
    }

    #[test]
    fn relative_dates() {
        let c = ctx();
        let p = parse("how much on coffee last month", &c);
        assert_eq!(p.plan.periods[0].start, d(2026, 10, 1));
        assert_eq!(p.plan.filters.categories, vec!["Coffee"]);
        let p = parse("restaurants this year", &c);
        assert_eq!((p.plan.periods[0].start, p.plan.periods[0].end), (d(2026, 1, 1), d(2026, 11, 28)));
        let p = parse("spending in the last 90 days", &c);
        assert_eq!(p.plan.periods[0].start, d(2026, 8, 31));
        let p = parse("fuel in Q3 2025", &c);
        assert_eq!((p.plan.periods[0].start, p.plan.periods[0].end), (d(2025, 7, 1), d(2025, 9, 30)));
        let p = parse("travel since june", &c);
        assert_eq!((p.plan.periods[0].start, p.plan.periods[0].end), (d(2026, 6, 1), d(2026, 11, 28)));
        // December hasn't happened yet this year, so "December" is last December.
        let p = parse("gifts in december", &c);
        assert_eq!(p.plan.periods[0].start, d(2025, 12, 1));
        let p = parse("groceries between march and may 2026", &c);
        assert_eq!((p.plan.periods[0].start, p.plan.periods[0].end), (d(2026, 3, 1), d(2026, 5, 31)));
        let p = parse("coffee in 2025", &c);
        assert_eq!((p.plan.periods[0].start, p.plan.periods[0].end), (d(2025, 1, 1), d(2025, 12, 31)));
    }

    #[test]
    fn measures_groups_and_limits() {
        let c = ctx();
        let p = parse("How many times did I go to Corner Grind Coffee in October?", &c);
        assert_eq!(p.plan.measure, Measure::Count);
        assert_eq!(p.plan.filters.merchants, vec!["Corner Grind Coffee"]);
        assert!(p.plan.filters.categories.is_empty(), "{p:?}");
        let p = parse("top 5 merchants last month", &c);
        assert_eq!(p.plan.group_by, Some(GroupBy::Merchant));
        assert_eq!(p.plan.limit, Some(5));
        let p = parse("spending by category this month", &c);
        assert_eq!(p.plan.group_by, Some(GroupBy::Category));
        let p = parse("what's my average monthly spend on restaurants", &c);
        assert_eq!(p.plan.measure, Measure::AveragePerMonth);
        let p = parse("how much did I earn in 2025", &c);
        assert_eq!(p.plan.measure, Measure::Income);
        let p = parse("show me my 3 biggest purchases in september", &c);
        assert_eq!(p.plan.measure, Measure::Transactions);
        assert_eq!(p.plan.limit, Some(3));
        assert_eq!(p.plan.sort, Sort::AmountDesc);
        let p = parse("how much did I save last month", &c);
        assert_eq!(p.plan.measure, Measure::Net);
        let p = parse("spending at fernwood over $100 this year", &c);
        assert_eq!(p.plan.filters.merchants, vec!["Fernwood Market"]);
        assert_eq!(p.plan.filters.min_amount, Some(100.0));
        let p = parse("what did I spend on my rewards visa in october", &c);
        assert_eq!(p.plan.filters.accounts, vec!["Rewards Visa"]);
        let p = parse("food spending by month", &c);
        assert_eq!(p.plan.filters.groups, vec!["Food"]);
        assert_eq!(p.plan.group_by, Some(GroupBy::Month));
        let p = parse("how much was my salary last month", &c);
        assert_eq!(p.plan.measure, Measure::Income);
        assert_eq!(p.plan.filters.categories, vec!["Paycheck"]);
    }

    #[test]
    fn reports_what_it_did_not_understand() {
        let p = parse("how much did the flux capacitor cost in october", &ctx());
        assert!(p.unknown.contains(&"flux".to_string()), "{p:?}");
        assert!(p.confidence < 0.7);
        let p = parse("groceries", &ctx());
        assert_eq!(p.plan.periods[0].label, "This month");
        assert!(p.notes.iter().any(|n| n.contains("this month")));
    }
}
