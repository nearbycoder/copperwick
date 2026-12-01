//! A sample household for the first run ("Explore with sample data"): eighteen months of
//! believable transactions across checking, savings, a credit card and a euro account, with
//! budgets, goals, bills, a home and a car loan. Every name is fictional. Deterministic for a
//! given `today`.

use chrono::{Datelike, Duration, NaiveDate, Weekday};

use crate::book::{Book, Change, ChangeSet, META_SAMPLE};
use crate::categorize::{AUTO_THRESHOLD, Categorizer};
use crate::defaults::new_book_changes;
use crate::model::*;

/// The fixed "today" tests and marketing captures use.
pub const SAMPLE_TODAY: NaiveDate = match NaiveDate::from_ymd_opt(2026, 11, 28) {
    Some(d) => d,
    None => panic!(),
};

#[derive(Clone, Copy, Debug)]
pub struct SampleOptions {
    pub today: NaiveDate,
    pub months: i32,
}

impl Default for SampleOptions {
    fn default() -> Self {
        SampleOptions { today: SAMPLE_TODAY, months: 18 }
    }
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % ((hi - lo + 1) as u64)) as i64
    }
    fn chance(&mut self, pct: u64) -> bool {
        self.next() % 100 < pct
    }
    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[(self.next() % items.len() as u64) as usize]
    }
}

const CHECKING: Id = 1;
const SAVINGS: Id = 2;
const CARD: Id = 3;
const EURO: Id = 4;
const HOME: Id = 5;
const CAR_LOAN: Id = 6;

struct Gen {
    cs: ChangeSet,
    payees: Vec<(String, Id)>,
    next_payee: Id,
    next_txn: Id,
    next_transfer: Id,
    cats: Vec<(String, Id)>,
    today: NaiveDate,
}

impl Gen {
    fn cat(&self, name: &str) -> Option<Id> {
        self.cats.iter().find(|(n, _)| n == name).map(|(_, id)| *id)
    }
    fn payee(&mut self, name: &str) -> Id {
        if let Some((_, id)) = self.payees.iter().find(|(n, _)| n == name) {
            return *id;
        }
        let id = self.next_payee;
        self.next_payee += 1;
        self.payees.push((name.to_string(), id));
        self.cs.push(Change::Payee(Payee { id, name: name.to_string() }));
        id
    }
    #[allow(clippy::too_many_arguments)]
    fn txn(
        &mut self,
        account: Id,
        date: NaiveDate,
        amount: i64,
        payee: &str,
        raw: &str,
        category: Option<&str>,
        transfer: Option<Id>,
    ) -> Id {
        if date > self.today {
            return 0;
        }
        let payee_id = self.payee(payee);
        let id = self.next_txn;
        self.next_txn += 1;
        let category_id = category.and_then(|c| self.cat(c));
        self.cs.push(Change::Txn(Box::new(Transaction {
            id,
            account_id: account,
            date,
            amount,
            amount_base: None,
            payee_id: Some(payee_id),
            raw_payee: raw.to_string(),
            memo: String::new(),
            category_id,
            category_source: if category_id.is_some() { CategorySource::User } else { CategorySource::None },
            category_confidence: None,
            transfer_id: transfer,
            splits: vec![],
            bank_id: Some(format!("S{id:06}")),
            check_number: None,
            import_id: None,
        })));
        id
    }
    fn transfer(
        &mut self,
        from: Id,
        to: Id,
        date: NaiveDate,
        amount: i64,
        from_text: (&str, &str),
        to_text: (&str, &str),
    ) {
        if date > self.today {
            return;
        }
        let tid = self.next_transfer;
        self.next_transfer += 1;
        self.txn(from, date, -amount, from_text.0, from_text.1, None, Some(tid));
        self.txn(to, date, amount, to_text.0, to_text.1, None, Some(tid));
    }
}

/// EUR → USD around the period (illustrative, not market data).
fn eur_rate(m: Month) -> f64 {
    let idx = (m.year * 12 + m.month as i32) % 7;
    1.06 + idx as f64 * 0.008
}

pub fn changes(opts: SampleOptions) -> ChangeSet {
    let today = opts.today;
    let mut cs = new_book_changes("USD", &today.format("%Y-%m-%d").to_string());
    cs.push(Change::Meta { key: META_SAMPLE.into(), value: Some("1".into()) });
    let mut base = Book::default();
    base.apply_changes(&cs);
    let cats: Vec<(String, Id)> = base.categories.iter().map(|c| (c.name.clone(), c.id)).collect();

    let start_month = Month::of(today).add(-(opts.months - 1));
    let start = start_month.first_day();

    let accounts = [
        (
            CHECKING,
            "Everyday Checking",
            AccountKind::Checking,
            "USD",
            Some("Harbor Credit Union"),
            Some("••••4471"),
            245_000,
            true,
        ),
        (
            SAVINGS,
            "Rainy Day Savings",
            AccountKind::Savings,
            "USD",
            Some("Harbor Credit Union"),
            Some("••••9902"),
            800_000,
            false,
        ),
        (CARD, "Rewards Visa", AccountKind::Credit, "USD", Some("Juniper Card Services"), Some("••••3318"), 0, true),
        (
            EURO,
            "Euro Travel Account",
            AccountKind::Checking,
            "EUR",
            Some("Kestrel Bank"),
            Some("••••0157"),
            120_000,
            true,
        ),
        (HOME, "Home", AccountKind::Asset, "USD", None, None, 41_500_000, false),
        (CAR_LOAN, "Car loan", AccountKind::Liability, "USD", Some("Harbor Credit Union"), None, 1_420_000, false),
    ];
    for (i, (id, name, kind, cur, inst, num, opening, on_budget)) in accounts.into_iter().enumerate() {
        cs.push(Change::Account(Account {
            id,
            name: name.into(),
            kind,
            currency: cur.into(),
            institution: inst.map(Into::into),
            number_masked: num.map(Into::into),
            on_budget,
            closed: false,
            opening_balance: opening,
            opening_date: Some(start - Duration::days(1)),
            sort: i as i64,
        }));
    }

    let mut g = Gen { cs, payees: vec![], next_payee: 1, next_txn: 1, next_transfer: 1, cats, today };
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15 ^ (today.num_days_from_ce() as u64));

    // Exchange rates on the first of each month.
    let mut m = start_month.add(-1);
    while m <= Month::of(today) {
        g.cs.push(Change::Rate(Rate {
            currency: "EUR".into(),
            date: m.first_day(),
            rate: (eur_rate(m) * 10_000.0).round() / 10_000.0,
        }));
        m = m.next();
    }

    // Biweekly paychecks on Fridays.
    let mut d = start;
    while d.weekday() != Weekday::Fri {
        d = d.succ_opt().expect("date");
    }
    while d <= today {
        g.txn(CHECKING, d, 284_612, "Halcyon Labs", "DIRECT DEP HALCYON LABS PAYROLL PPD", Some("Paycheck"), None);
        d += Duration::days(14);
    }

    let mut month = start_month;
    while month.first_day() <= today {
        let f = month.first_day();
        let day =
            |n: u32| NaiveDate::from_ymd_opt(month.year, month.month, n.min(month.last_day().day())).expect("day");
        let winter = matches!(month.month, 11 | 12 | 1 | 2);

        // Bills.
        g.txn(
            CHECKING,
            day(1),
            -185_000,
            "Northgate Property Mgmt",
            "ACH DEBIT NORTHGATE PROPERTY MGMT RENT WEB",
            Some("Rent & mortgage"),
            None,
        );
        let energy = if winter { rng.range(11_800, 13_400) } else { rng.range(10_400, 11_900) };
        g.txn(
            CHECKING,
            day(12),
            -energy,
            "Brightline Energy",
            "BRIGHTLINE ENERGY WEB PMT 0042",
            Some("Utilities"),
            None,
        );
        g.txn(
            CHECKING,
            day(18),
            -rng.range(3_900, 4_600),
            "Cascade Water",
            "CASCADE WATER & SEWER AUTOPAY",
            Some("Utilities"),
            None,
        );
        g.txn(CARD, day(5), -6_500, "Lumen Fiber", "LUMEN FIBER AUTOPAY 888-555-0142", Some("Internet & phone"), None);
        g.txn(
            CARD,
            day(9),
            -4_500,
            "Signalpoint Wireless",
            "SIGNALPOINT WIRELESS BILL PAY",
            Some("Internet & phone"),
            None,
        );
        g.txn(CARD, day(14), -1_549, "Streamly", "STREAMLY.COM 800-555-0199", Some("Subscriptions"), None);
        g.txn(CARD, day(21), -1_099, "Tunewave", "TUNEWAVE*PREMIUM", Some("Subscriptions"), None);
        g.txn(CARD, day(3), -299, "Cloudnest", "CLOUDNEST STORAGE 2TB", Some("Subscriptions"), None);
        g.txn(CHECKING, day(2), -3_900, "Peakform Fitness", "PEAKFORM FITNESS CLUB MONTHLY", Some("Fitness"), None);
        g.txn(
            CHECKING,
            day(15),
            -11_200,
            "Harbor Mutual Insurance",
            "HARBOR MUTUAL INSURANCE PREMIUM",
            Some("Insurance"),
            None,
        );
        g.txn(
            CARD,
            day(1),
            -9_000,
            "Metro Transit",
            "METRO TRANSIT AUTHORITY MONTHLY PASS",
            Some("Public transit"),
            None,
        );
        g.txn(
            CHECKING,
            day(20),
            -38_500,
            "Harbor CU Auto Loan",
            "HARBOR CU AUTO LOAN PMT",
            Some("Loan payments"),
            None,
        );

        // Groceries: one or two trips a week.
        let mut d = f + Duration::days(rng.range(0, 2));
        while d <= month.last_day() {
            let (name, raw) = *rng.pick(&[
                ("Fernwood Market", "POS DEBIT FERNWOOD MARKET #212 PORTLAND OR"),
                ("Fernwood Market", "FERNWOOD MARKET #212"),
                ("Greenleaf Grocers", "GREENLEAF GROCERS 0031"),
                ("Saturday Farmers Market", "SQ *SATURDAY FARMERS MARKET"),
            ]);
            let acct = if rng.chance(70) { CARD } else { CHECKING };
            g.txn(acct, d, -rng.range(3_800, 16_500), name, raw, Some("Groceries"), None);
            d += Duration::days(rng.range(3, 6));
        }
        // Coffee.
        let mut d = f + Duration::days(rng.range(0, 3));
        while d <= month.last_day() {
            let (name, raw) = *rng.pick(&[
                ("Corner Grind Coffee", "SQ *CORNER GRIND COFFEE"),
                ("Blue Heron Cafe", "BLUE HERON CAFE 0098"),
            ]);
            g.txn(CARD, d, -rng.range(425, 725), name, raw, Some("Coffee"), None);
            d += Duration::days(rng.range(2, 4));
        }
        // Restaurants and delivery.
        for _ in 0..rng.range(3, 6) {
            let (name, raw) = *rng.pick(&[
                ("Larkspur Bistro", "LARKSPUR BISTRO"),
                ("Nonna's Pizza", "TST* NONNA'S PIZZA 44"),
                ("Sakura Ramen House", "SAKURA RAMEN HOUSE"),
                ("Doorstep Delivery", "DOORSTEP DELIVERY*ORDER 4F2A"),
                ("Taqueria El Sol", "TAQUERIA EL SOL #2"),
            ]);
            g.txn(CARD, day(rng.range(1, 28) as u32), -rng.range(1_800, 9_500), name, raw, Some("Restaurants"), None);
        }
        // Fuel.
        for _ in 0..rng.range(2, 3) {
            g.txn(
                CARD,
                day(rng.range(1, 28) as u32),
                -rng.range(3_400, 6_100),
                "Tidewater Fuel",
                "TIDEWATER FUEL #1182",
                Some("Fuel"),
                None,
            );
        }
        if rng.chance(45) {
            g.txn(
                CARD,
                day(rng.range(1, 28) as u32),
                -rng.range(1_200, 3_400),
                "Zipride",
                "ZIPRIDE *TRIP HELP.ZIPRIDE",
                Some("Rideshare & taxi"),
                None,
            );
        }
        // Shopping.
        for _ in 0..rng.range(1, 4) {
            let (name, raw, cat, lo, hi) = *rng.pick(&[
                ("Parcel & Co.", "PARCEL & CO MKTPLACE PMTS", "Shopping", 1_200, 8_900),
                ("Parcel & Co.", "PARCEL&CO*2K4LM0PQ1", "Shopping", 900, 4_500),
                ("Oak & Thread", "OAK & THREAD #88", "Clothing", 2_900, 11_000),
                ("Hearth Home Goods", "HEARTH HOME GOODS 0012", "Home & garden", 1_500, 9_000),
            ]);
            g.txn(CARD, day(rng.range(1, 28) as u32), -rng.range(lo, hi), name, raw, Some(cat), None);
        }
        if rng.chance(55) {
            g.txn(
                CARD,
                day(rng.range(1, 28) as u32),
                -rng.range(900, 4_800),
                "Riverside Pharmacy",
                "RIVERSIDE PHARMACY #31",
                Some("Health & pharmacy"),
                None,
            );
        }
        if rng.chance(40) {
            let (name, raw) = *rng.pick(&[("Summit Cinema", "SUMMIT CINEMA 12"), ("Bluebird Books", "BLUEBIRD BOOKS")]);
            g.txn(CARD, day(rng.range(1, 28) as u32), -rng.range(1_400, 4_200), name, raw, Some("Entertainment"), None);
        }
        if rng.chance(35) {
            g.txn(
                CARD,
                day(rng.range(1, 28) as u32),
                -rng.range(2_200, 6_800),
                "Wags & Whiskers",
                "WAGS & WHISKERS SUPPLY",
                Some("Pets"),
                None,
            );
        }
        if month.month.is_multiple_of(2) {
            g.txn(
                CARD,
                day(rng.range(5, 25) as u32),
                -6_500,
                "Maple & Mane Salon",
                "MAPLE & MANE SALON",
                Some("Personal care"),
                None,
            );
        }
        if month.month == 12 {
            for _ in 0..4 {
                g.txn(
                    CARD,
                    day(rng.range(1, 20) as u32),
                    -rng.range(2_500, 12_000),
                    "Parcel & Co.",
                    "PARCEL & CO MKTPLACE PMTS",
                    Some("Gifts & donations"),
                    None,
                );
            }
            g.txn(
                CHECKING,
                day(18),
                -5_000,
                "Riverbend Food Bank",
                "RIVERBEND FOOD BANK DONATION",
                Some("Gifts & donations"),
                None,
            );
        }
        if month.month == 3 {
            g.txn(CARD, day(9), -rng.range(18_000, 26_000), "Cedar Vet Clinic", "CEDAR VET CLINIC", Some("Pets"), None);
        }
        if month.month == 6 {
            g.txn(
                CARD,
                day(11),
                -129_900,
                "Pixelworks Electronics",
                "PIXELWORKS ELECTRONICS #4",
                Some("Electronics"),
                None,
            );
        }

        // Interest, savings and the card payment.
        let interest_day = day(28);
        g.txn(
            SAVINGS,
            interest_day,
            rng.range(2_100, 2_900),
            "Harbor Credit Union",
            "INTEREST PAID",
            Some("Interest & dividends"),
            None,
        );
        g.transfer(
            CHECKING,
            SAVINGS,
            day(16),
            40_000,
            ("Transfer to Rainy Day Savings", "ONLINE TRANSFER TO SAV ••9902"),
            ("Transfer from Everyday Checking", "ONLINE TRANSFER FROM CHK ••4471"),
        );
        month = month.next();
    }

    // Pay the card in full each month: last month's charges, on the 22nd.
    let mut m = start_month.next();
    while m.first_day() <= today {
        let prev = m.prev();
        let owed: i64 =
            g.cs.0
                .iter()
                .filter_map(|c| match c {
                    Change::Txn(t) if t.account_id == CARD && Month::of(t.date) == prev && t.transfer_id.is_none() => {
                        Some(t.amount)
                    }
                    _ => None,
                })
                .sum();
        let pay_day = NaiveDate::from_ymd_opt(m.year, m.month, 22).expect("day");
        if owed < 0 {
            g.transfer(
                CHECKING,
                CARD,
                pay_day,
                -owed,
                ("Rewards Visa", "JUNIPER CARD SVCS PAYMENT"),
                ("Payment received", "ONLINE PAYMENT - THANK YOU"),
            );
        }
        m = m.next();
    }

    // A trip to Lisbon two months ago, paid from the euro account, and the flights on the card.
    let trip = Month::of(today).add(-2);
    let td = |n: u32| NaiveDate::from_ymd_opt(trip.year, trip.month, n).expect("day");
    g.txn(CARD, td(2), -84_620, "Aeroluso", "AEROLUSO AIRLINES 0472", Some("Travel"), None);
    g.txn(EURO, td(10), -62_000, "Casa do Rio Lisboa", "CASA DO RIO LISBOA HOTEL", Some("Travel"), None);
    for (n, name, raw, amt, cat) in [
        (10, "Pastelaria Bela", "PASTELARIA BELA LISBOA", -680, "Coffee"),
        (11, "Taberna da Esquina", "TABERNA DA ESQUINA", -4_850, "Restaurants"),
        (11, "Carris Lisboa", "CARRIS VIVA VIAGEM", -1_200, "Public transit"),
        (12, "Mercado da Ribeira", "MERCADO DA RIBEIRA", -2_340, "Restaurants"),
        (13, "Museu do Azulejo", "MUSEU NACIONAL DO AZULEJO", -1_000, "Entertainment"),
        (14, "Taberna da Esquina", "TABERNA DA ESQUINA", -5_620, "Restaurants"),
    ] {
        g.txn(EURO, td(n), amt, name, raw, Some(cat), None);
    }
    g.txn(CARD, td(12), -312, "Juniper Card Services", "FOREIGN TRANSACTION FEE", Some("Fees & charges"), None);
    // A return.
    let ret = Month::of(today).add(-1);
    g.txn(
        CARD,
        NaiveDate::from_ymd_opt(ret.year, ret.month, 8).expect("day"),
        4_900,
        "Oak & Thread",
        "OAK & THREAD #88 RETURN",
        Some("Clothing"),
        None,
    );

    // A few odd ones this month for the review queue.
    let r1 = today - Duration::days(3);
    let r2 = today - Duration::days(6);
    let r3 = today - Duration::days(9);
    g.txn(CHECKING, r1, -6_000, "Peerpay J Morales", "PEERPAY *J MORALES", None, None);
    g.txn(CHECKING, r2, -12_500, "Check 1042", "CHECK 1042", None, None);
    g.txn(CARD, r3, -2_875, "Quillfeather Stationers", "QUILLFEATHER STATIONERS 007", None, None);

    // Manual accounts: home value and the car loan balance.
    let mut vid = 1;
    let mut mm = start_month;
    let mut k = 0;
    while mm.first_day() <= today {
        let on = mm.first_day();
        g.cs.push(Change::Valuation(Valuation { id: vid, account_id: HOME, date: on, value: 41_500_000 + k * 65_000 }));
        vid += 1;
        g.cs.push(Change::Valuation(Valuation {
            id: vid,
            account_id: CAR_LOAN,
            date: on,
            value: (1_420_000 - k * 33_500).max(0),
        }));
        vid += 1;
        k += 1;
        mm = mm.next();
    }

    // Budgets every month.
    let plan: &[(&str, i64)] = &[
        ("Rent & mortgage", 185_000),
        ("Utilities", 17_000),
        ("Internet & phone", 11_000),
        ("Groceries", 65_000),
        ("Restaurants", 25_000),
        ("Coffee", 7_000),
        ("Fuel", 15_000),
        ("Public transit", 9_000),
        ("Subscriptions", 3_000),
        ("Insurance", 11_200),
        ("Fitness", 3_900),
        ("Health & pharmacy", 5_000),
        ("Shopping", 15_000),
        ("Clothing", 8_000),
        ("Entertainment", 6_000),
        ("Personal care", 4_000),
        ("Pets", 6_000),
        ("Gifts & donations", 5_000),
        ("Loan payments", 38_500),
        ("Savings", 40_000),
    ];
    let mut bm = start_month;
    while bm <= Month::of(today) {
        for (name, amt) in plan {
            if let Some(c) = g.cat(name) {
                let amt = if *name == "Gifts & donations" && bm.month == 12 { 40_000 } else { *amt };
                g.cs.push(Change::Budget { month: bm, category_id: c, amount: Some(amt) });
            }
        }
        bm = bm.next();
    }

    let gifts = g.cat("Gifts & donations");
    let goals = [
        Goal {
            id: 1,
            name: "Emergency fund".into(),
            kind: GoalKind::Balance,
            target: 1_500_000,
            target_date: None,
            category_id: None,
            account_id: Some(SAVINGS),
            archived: false,
        },
        Goal {
            id: 2,
            name: "New laptop".into(),
            kind: GoalKind::SaveByDate,
            target: 180_000,
            target_date: Some(Month::of(today).add(4).first_day()),
            category_id: g.cat("Electronics"),
            account_id: None,
            archived: false,
        },
        Goal {
            id: 3,
            name: "Holiday gifts".into(),
            kind: GoalKind::SaveByDate,
            target: 60_000,
            target_date: Some(NaiveDate::from_ymd_opt(today.year(), 12, 15).expect("day")),
            category_id: gifts,
            account_id: None,
            archived: false,
        },
    ];
    for goal in goals {
        g.cs.push(Change::Goal(goal));
    }
    // The sample includes a couple of rules, as someone might have set up.
    let coffee = g.cat("Coffee");
    let groceries = g.cat("Groceries");
    g.cs.push(Change::Rule(Rule {
        id: 1,
        enabled: true,
        priority: 10,
        field: MatchField::Raw,
        op: MatchOp::Contains,
        value: "FARMERS MARKET".into(),
        amount_min: None,
        amount_max: None,
        account_id: None,
        set_category_id: groceries,
        set_payee: Some("Saturday Farmers Market".into()),
    }));
    g.cs.push(Change::Rule(Rule {
        id: 2,
        enabled: true,
        priority: 5,
        field: MatchField::Payee,
        op: MatchOp::Contains,
        value: "cafe".into(),
        amount_min: None,
        amount_max: Some(-1),
        account_id: None,
        set_category_id: coffee,
        set_payee: None,
    }));
    g.cs
}

/// Build the sample book in memory: base amounts filled in, the last three weeks categorised
/// by the on-device categoriser (as if just imported), and bills detected.
pub fn build(opts: SampleOptions) -> Book {
    let mut book = Book::default();
    book.apply_changes(&changes(opts));
    finish(&mut book, opts.today);
    book
}

/// Fill in base amounts, re-categorise recent transactions with the model and detect bills.
/// Returns the extra changes (for persisting a sample database).
pub fn finish(book: &mut Book, today: NaiveDate) -> ChangeSet {
    let mut extra = ChangeSet::default();
    for t in &book.txns {
        let mut nt = t.clone();
        nt.amount_base = book.base_amount(t.account_id, t.date, t.amount);
        let recent = t.date > today - Duration::days(21);
        if recent && t.category_source == CategorySource::User {
            nt.category_id = None;
            nt.category_source = CategorySource::None;
        }
        if nt != *t {
            extra.push(Change::Txn(Box::new(nt)));
        }
    }
    book.apply_changes(&extra);
    let categorizer = Categorizer::train(book);
    let ids: Vec<Id> = book.txns.iter().filter(|t| t.category_id.is_none()).map(|t| t.id).collect();
    let cats = categorizer.categorize(book, &ids, AUTO_THRESHOLD);
    book.apply_changes(&cats);
    extra.extend(cats);
    let bills = crate::recurring::refresh(book, today);
    book.apply_changes(&bills);
    extra.extend(bills);
    extra
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_is_deterministic_and_rich() {
        let a = build(SampleOptions::default());
        let b = build(SampleOptions::default());
        assert_eq!(a.txns.len(), b.txns.len());
        assert_eq!(a.txns.iter().map(|t| t.amount).sum::<i64>(), b.txns.iter().map(|t| t.amount).sum::<i64>());
        assert!(a.txns.len() > 800, "{}", a.txns.len());
        assert_eq!(a.accounts.len(), 6);
        assert!(a.is_sample());
        // Every euro transaction got a base amount.
        assert!(a.txns.iter().all(|t| t.amount_base.is_some()));
        // Some recent transactions remain for the person to review.
        let uncategorized = a.uncategorized_count();
        assert!((1..=12).contains(&uncategorized), "{uncategorized}");
        // Checking stays positive throughout.
        assert!(a.balance(CHECKING) > 0, "{}", a.balance(CHECKING));
        assert!(!a.recurring.is_empty());
    }
}
