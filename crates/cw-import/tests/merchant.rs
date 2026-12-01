//! Merchant normalisation: raw bank descriptors → short human names.

use cw_import::normalize_merchant;

const CASES: &[(&str, &str)] = &[
    // Processor prefixes and store numbers.
    (
        "SQ *BLUE BOTTLE COFFEE 0123 OAKLAND CA",
        "Blue Bottle Coffee",
    ),
    ("TST* JOES PIZZA 44", "Joes Pizza"),
    ("AMZN Mktp US*2K4LM0PQ1", "Amazon"),
    ("PAYPAL *SPOTIFY 4029357733", "Spotify"),
    ("POS DEBIT 10/05 SAFEWAY #1234 SAN JOSE CA", "Safeway"),
    ("CHECKCARD 1005 SHELL OIL 57444", "Shell"),
    ("ACH DEBIT PG&E WEB ONLINE", "PG&E"),
    ("Amazon.com*2K4LM0PQ1", "Amazon"),
    ("AMZN Digital*RT5YH2", "Amazon"),
    ("UBER *TRIP HELP.UBER.COM", "Uber"),
    ("UBER EATS 8005928996 CA", "Uber Eats"),
    ("LYFT *RIDE TUE 5PM", "Lyft"),
    ("NETFLIX.COM LOS GATOS CA", "Netflix"),
    ("SPOTIFY P0F3A2B1C STOCKHOLM SE", "Spotify"),
    ("APPLE.COM/BILL 866-712-7753 CA", "Apple"),
    ("GOOGLE *YouTube Music g.co/helppay#", "YouTube"),
    ("DD *DOORDASH BURGERJOIN 855-973-1040 CA", "DoorDash"),
    ("STARBUCKS STORE 05521 SEATTLE WA", "Starbucks"),
    ("MCDONALD'S F12345 SAN FRANCISCO CA", "McDonald's"),
    ("WHOLEFDS MKT 10234 OAKLAND CA", "Whole Foods"),
    ("WM SUPERCENTER #1234 FREMONT CA", "Walmart"),
    ("TARGET 00012345 MOUNTAIN VIEW CA", "Target"),
    ("COSTCO WHSE #0123 SAN JOSE CA", "Costco"),
    ("TRADER JOE S #123 PALO ALTO CA", "Trader Joe's"),
    ("7-ELEVEN 12345 HOUSTON TX", "7-Eleven"),
    ("CVS/PHARMACY #01234 BOSTON MA", "CVS"),
    ("WALGREENS #1234 CHICAGO IL", "Walgreens"),
    ("THE HOME DEPOT #6543 AUSTIN TX", "Home Depot"),
    ("BEST BUY 00001234 DENVER CO", "Best Buy"),
    ("CHEVRON 0091234 SAN RAMON CA", "Chevron"),
    ("EXXONMOBIL 4567 DALLAS TX", "ExxonMobil"),
    ("IKEA AMSTERDAM NL", "IKEA"),
    ("PP*EBAY ITEM 1234", "eBay"),
    ("AIRBNB * HMQ2X3Y4Z", "Airbnb"),
    ("DROPBOX*7GHS2 DROPBOX.COM CA", "Dropbox"),
    (
        "PURCHASE AUTHORIZED ON 10/05 CHIPOTLE 1234 SEATTLE WA S586278657789512 CARD 1234",
        "Chipotle",
    ),
    (
        "DEBIT CARD PURCHASE - BLUE BOTTLE COFFEE OAKLAND CA",
        "Blue Bottle Coffee",
    ),
    ("VISA DEBIT 05/10 TESCO STORES 3456 LONDON GB", "Tesco"),
    (
        "CARD PAYMENT TO SAINSBURYS S/MKT ON 05-10-2026",
        "Sainsbury's",
    ),
    ("H&M 0123 NEW YORK NY", "H&M"),
    ("AT&T*BILL PAYMENT 800-331-0500 TX", "AT&T"),
    ("T-MOBILE*AUTO PAY", "T-Mobile"),
    ("SHELL SERVICE STATION", "Shell"),
    ("KFC 123 OAKLAND CA", "KFC"),
    ("BP#1234567 CONNECTBP", "BP"),
    ("SP * ALLBIRDS", "Allbirds"),
    ("SQ *SQ *DOUBLE PREFIX CAFE", "Double Prefix Cafe"),
    ("IN *ACME PLUMBING LLC 555-123-4567 OR", "Acme Plumbing"),
    ("WWW.ETSY.COM", "Etsy"),
    ("Netflix.com", "Netflix"),
    ("DISNEYPLUS 888-905-7888 CA", "Disney+"),
    ("PANERA BREAD #601234 SAN MATEO CA", "Panera Bread"),
    ("TACO BELL #031234 PHOENIX AZ", "Taco Bell"),
    ("DUNKIN #123456 Q35 BOSTON MA", "Dunkin'"),
    // Fixed-width layouts: name, city and state separated by runs of spaces.
    ("TRADER JOE'S #552      SAN FRANCISCO CA", "Trader Joe's"),
    ("CORNER BAKERY          SPRINGFIELD   IL", "Corner Bakery"),
    // Trailing city and state or country without a store number.
    ("WALGREENS OAKLAND CA", "Walgreens"),
    ("CAFE DE FLORE PARIS FR", "Cafe de Flore"),
    ("BLUE BOTTLE COFFEE OAKLAND CA", "Blue Bottle Coffee"),
    // ACH and bill-pay boilerplate.
    (
        "ORIG CO NAME:CITY OF LINDENAU ORIG ID:123456 DESC DATE:261005 CO ENTRY DESCR:UTILITY SEC:PPD",
        "City of Lindenau",
    ),
    ("CITI CARD ONLINE PAYMENT", "Citi Card"),
    ("PAYMENT - THANK YOU", "Payment Thank You"),
    ("AUTOPAY PAYMENT", "Autopay Payment"),
    ("INTEREST PAYMENT", "Interest"),
    ("CHECK 1234", "Check"),
    ("ATM WITHDRAWAL 10/05 MAIN ST BRANCH", "ATM Withdrawal"),
    // European formats.
    ("KARTENZAHLUNG REWE Markt GmbH Berlin", "REWE"),
    (
        "SEPA-LASTSCHRIFT Stadtwerke Lindenau GmbH",
        "Stadtwerke Lindenau",
    ),
    ("Lastschrift Spotify AB Stockholm", "Spotify"),
    (
        "PAIEMENT PAR CARTE 05/10 CARREFOUR MARKET PARIS 15",
        "Carrefour",
    ),
    ("PRLV SEPA FREE MOBILE", "Free Mobile"),
    ("COMPRA EN MERCADONA VALENCIA, TARJ. :*1234", "Mercadona"),
    ("BEA   ALBERT HEIJN 1234,PAS123", "Albert Heijn"),
    ("PAGAMENTO POS ESSELUNGA MILANO", "Esselunga"),
    ("COMPRA COM CARTAO PINGO DOCE LISBOA", "Pingo Doce"),
    ("ALDI 64012 MUNICH DE", "Aldi"),
    ("LIDL DIENSTLEISTUNG GMBH", "Lidl"),
    ("GIROCARD BÄCKEREI MÜLLER 0815 LINDENAU", "Bäckerei Müller"),
    // Already clean, odd spacing, no false brand matches, fallbacks.
    ("Blue Bottle Coffee", "Blue Bottle Coffee"),
    ("  joe's   diner  ", "Joe's Diner"),
    ("SHELLYS BAKERY 12 MAIN", "Shellys Bakery"),
    (
        "TARGETED MARKETING SOLUTIONS",
        "Targeted Marketing Solutions",
    ),
    ("12345", "12345"),
    ("SQ *", "SQ *"),
    ("", ""),
    ("   ", ""),
];

#[test]
fn descriptor_table() {
    assert!(
        CASES.len() >= 60,
        "need at least 60 cases, have {}",
        CASES.len()
    );
    let mut failures = Vec::new();
    for (raw, want) in CASES {
        let got = normalize_merchant(raw);
        if got != *want {
            failures.push(format!("{raw:?}: got {got:?}, want {want:?}"));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} cases failed:\n{}",
        failures.len(),
        CASES.len(),
        failures.join("\n")
    );
}

#[test]
fn never_empty_and_deterministic() {
    for (raw, _) in CASES {
        let a = normalize_merchant(raw);
        assert_eq!(a, normalize_merchant(raw));
        if !raw.trim().is_empty() {
            assert!(!a.trim().is_empty(), "{raw:?} became empty");
        }
    }
    for odd in [
        "*",
        "#",
        "---",
        "|||",
        "(())",
        "** **",
        "\u{a0}x\u{a0}",
        "€",
        "日本の店 東京",
    ] {
        assert!(!normalize_merchant(odd).is_empty(), "{odd:?}");
    }
}
