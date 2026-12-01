//! Header recognition: column names in English, German, French, Spanish, Dutch, Portuguese and
//! Italian mapped to column roles. Matching works on folded text (lowercase, no accents, no
//! punctuation), so `Auftraggeber/Empfänger`, `Libellé` and `Check #` all match.

use crate::text::{contains_words, currency_static, fold_key};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Role {
    PostDate,
    TxnDate,
    ValueDate,
    Date,
    Payee,
    Description,
    Memo,
    /// A text "type of booking" column (`Buchungstext`, `Mutatiesoort`), used as a fallback memo.
    TypeText,
    Amount,
    Debit,
    Credit,
    /// A debit/credit indicator (`DR`/`CR`, `S`/`H`, `Af`/`Bij`).
    Kind,
    Category,
    CheckNumber,
    Balance,
    Currency,
    Reference,
    /// Recognised but not imported (account number, card number, IBAN, status…).
    Ignore,
}

impl Role {
    pub fn is_date(self) -> bool {
        matches!(
            self,
            Role::PostDate | Role::TxnDate | Role::ValueDate | Role::Date
        )
    }
}

const EXACT: &[(Role, &[&str])] = &[
    (
        Role::PostDate,
        &[
            "posting date",
            "post date",
            "posted date",
            "date posted",
            "posted",
            "booking date",
            "book date",
            "buchungstag",
            "buchungsdatum",
            "buchung",
            "date comptable",
            "date de comptabilisation",
            "fecha contable",
            "boekdatum",
            "boekingsdatum",
            "data contabile",
            "data registrazione",
            "data de lancamento",
            "data lancamento",
            "data do lancamento",
            "settlement date",
            "cleared date",
            "date cleared",
            "completed date",
        ],
    ),
    (
        Role::TxnDate,
        &[
            "transaction date",
            "trans date",
            "trans dt",
            "txn date",
            "tran date",
            "date of transaction",
            "purchase date",
            "date operation",
            "date de l operation",
            "date d operation",
            "fecha operacion",
            "fecha de operacion",
            "fecha de la operacion",
            "data operazione",
            "data operacao",
            "data da operacao",
            "transactiedatum",
            "transaktionsdatum",
            "belegdatum",
            "umsatzdatum",
            "started date",
            "date de transaction",
        ],
    ),
    (
        Role::ValueDate,
        &[
            "value date",
            "valuta",
            "valutadatum",
            "wertstellung",
            "wertstellungsdatum",
            "date de valeur",
            "date valeur",
            "fecha valor",
            "fecha de valor",
            "data valuta",
            "data valor",
            "data de valor",
            "rentedatum",
            "effective date",
        ],
    ),
    (
        Role::Date,
        &[
            "date",
            "datum",
            "fecha",
            "data",
            "dato",
            "day",
            "date time",
            "datetime",
            "timestamp",
            "date and time",
            "transaction time",
            "data movimento",
            "fecha movimiento",
            "data movimiento",
        ],
    ),
    (
        Role::Payee,
        &[
            "payee",
            "merchant",
            "merchant name",
            "name",
            "beneficiary",
            "counterparty",
            "counter party",
            "counterparty name",
            "recipient",
            "payer payee",
            "payee name",
            "payer",
            "empfanger",
            "empfaenger",
            "auftraggeber",
            "auftraggeber empfanger",
            "empfanger auftraggeber",
            "zahlungsempfanger",
            "auftraggeber zahlungsempfanger",
            "begunstigter",
            "beguenstigter",
            "begunstigter zahlungspflichtiger",
            "beguenstigter zahlungspflichtiger",
            "name zahlungsbeteiligter",
            "zahlungspflichtiger",
            "beneficiaire",
            "tiers",
            "nom",
            "beneficiario",
            "ordenante",
            "beneficiario ordenante",
            "naam",
            "naam tegenpartij",
            "tegenpartij",
            "favorecido",
            "destinatario",
            "controparte",
            "beneficiario destinatario",
        ],
    ),
    (
        Role::Description,
        &[
            "description",
            "transaction description",
            "desc",
            "details",
            "transaction details",
            "narrative",
            "narration",
            "particulars",
            "transaction",
            "libelle",
            "libelle operation",
            "libelle de l operation",
            "libelles",
            "intitule",
            "intitule operation",
            "detail",
            "concepto",
            "descripcion",
            "concepto movimiento",
            "omschrijving",
            "naam omschrijving",
            "descricao",
            "historico",
            "descrizione",
            "descrizione operazione",
            "descrizione movimento",
            "causale",
            "text",
            "beschreibung",
            "description payee",
        ],
    ),
    (
        Role::Memo,
        &[
            "memo",
            "notes",
            "note",
            "remarks",
            "comments",
            "comment",
            "reference text",
            "payment reference",
            "additional information",
            "additional info",
            "extended description",
            "verwendungszweck",
            "info",
            "informationen",
            "mededelingen",
            "remarque",
            "commentaire",
            "observaciones",
            "observacion",
            "mais informacoes",
            "observacoes",
            "note aggiuntive",
            "dettagli",
            "informazioni",
            "purpose",
        ],
    ),
    (
        Role::TypeText,
        &[
            "buchungstext",
            "mutatiesoort",
            "vorgang",
            "operation type",
            "type operation",
            "type d operation",
            "tipo operacion",
            "tipo movimento",
            "tipo de movimiento",
            "code",
            "transaction code",
            "umsatzart",
        ],
    ),
    (
        Role::Amount,
        &[
            "amount",
            "amt",
            "transaction amount",
            "amount value",
            "value",
            "sum",
            "betrag",
            "umsatz",
            "montant",
            "montant operation",
            "importe",
            "importe operacion",
            "bedrag",
            "valor",
            "valor operacao",
            "importo",
            "importo operazione",
            "belopp",
            "belob",
            "belop",
            "net amount",
            "billing amount",
            "amount in account currency",
            "local amount",
            "valore",
        ],
    ),
    (
        Role::Debit,
        &[
            "debit",
            "debits",
            "debit amount",
            "withdrawal",
            "withdrawals",
            "withdrawal amount",
            "money out",
            "paid out",
            "out",
            "outflow",
            "charges",
            "charge",
            "spent",
            "spend",
            "soll",
            "ausgang",
            "ausgaben",
            "belastung",
            "cargo",
            "cargos",
            "debe",
            "importe cargo",
            "af",
            "uitgaven",
            "debito",
            "debitos",
            "saida",
            "saidas",
            "dare",
            "addebiti",
            "addebito",
            "uscite",
            "amount debit",
            "debit amt",
            "withdrawal amt",
            "payments out",
        ],
    ),
    (
        Role::Credit,
        &[
            "credit",
            "credits",
            "credit amount",
            "deposit",
            "deposits",
            "deposit amount",
            "money in",
            "paid in",
            "in",
            "inflow",
            "payments",
            "receipts",
            "received",
            "haben",
            "eingang",
            "einnahmen",
            "gutschrift",
            "abono",
            "abonos",
            "haber",
            "importe abono",
            "bij",
            "inkomsten",
            "credito",
            "creditos",
            "entrada",
            "entradas",
            "avere",
            "accrediti",
            "accredito",
            "entrate",
            "amount credit",
            "credit amt",
            "deposit amt",
            "payments in",
        ],
    ),
    (
        Role::Kind,
        &[
            "type",
            "transaction type",
            "trans type",
            "tran type",
            "debit credit",
            "dr cr",
            "cr dr",
            "d c",
            "c d",
            "dc",
            "credit debit",
            "soll haben",
            "s h",
            "af bij",
            "bij af",
            "dare avere",
            "sens",
            "tipo",
            "indicator",
            "credit debit indicator",
            "cd indicator",
            "debit credit indicator",
            "kennzeichen",
            "debit or credit",
        ],
    ),
    (
        Role::Category,
        &[
            "category",
            "categories",
            "categorie",
            "kategorie",
            "categoria",
            "rubrique",
            "bank category",
            "merchant category",
            "spending category",
            "transaction category",
            "category name",
            "categoria movimento",
            "rubriek",
        ],
    ),
    (
        Role::CheckNumber,
        &[
            "check number",
            "check no",
            "check",
            "check num",
            "cheque number",
            "cheque no",
            "cheque",
            "check or slip",
            "chk",
            "chk no",
            "chk ref",
            "scheck nr",
            "schecknummer",
            "numero cheque",
            "numero de cheque",
            "n cheque",
            "cheque n",
            "numero assegno",
            "assegno",
            "check slip",
            "num",
        ],
    ),
    (
        Role::Balance,
        &[
            "balance",
            "running balance",
            "running bal",
            "available balance",
            "ledger balance",
            "new balance",
            "balance after",
            "saldo",
            "kontostand",
            "saldo nach buchung",
            "solde",
            "saldo disponible",
            "saldo contable",
            "saldo contabile",
            "saldo disponibile",
            "saldo apos",
            "balance amount",
            "saldo na operacao",
        ],
    ),
    (
        Role::Currency,
        &[
            "currency",
            "ccy",
            "curr",
            "currency code",
            "iso currency",
            "wahrung",
            "devise",
            "divisa",
            "moneda",
            "munt",
            "moeda",
            "currency type",
        ],
    ),
    (
        Role::Reference,
        &[
            "reference",
            "ref",
            "reference number",
            "ref no",
            "ref number",
            "transaction id",
            "transaction reference",
            "transaction number",
            "id",
            "fitid",
            "bank reference",
            "referenz",
            "reference de l operation",
            "reference operation",
            "numero d operation",
            "referencia",
            "n referencia",
            "referentie",
            "transactiereferentie",
            "riferimento",
            "numero operazione",
            "codice operazione",
            "referencia operacao",
            "numero documento",
            "document number",
            "confirmation number",
            "trace number",
            "receipt number",
            "unique id",
            "txn id",
            "tx id",
        ],
    ),
    (
        Role::Ignore,
        &[
            "account",
            "account number",
            "account no",
            "card",
            "card no",
            "card number",
            "card member",
            "cardmember",
            "card holder",
            "cardholder",
            "iban",
            "bic",
            "account name",
            "konto",
            "kontonummer",
            "compte",
            "numero de compte",
            "cuenta",
            "rekening",
            "tegenrekening",
            "conto",
            "conta",
            "sort code",
            "original amount",
            "original currency",
            "foreign amount",
            "foreign currency amount",
            "exchange rate",
            "status",
            "state",
            "bank",
            "bank code",
            "blz",
            "glaubiger id",
            "glaeubiger id",
            "mandatsreferenz",
            "mandate reference",
            "creditor id",
            "address",
            "city",
            "country",
            "postcode",
            "zip",
            "kundenreferenz end to end",
            "end to end reference",
            "card last 4",
            "last 4",
        ],
    ),
];

/// Keyword fallbacks for headers that aren't an exact synonym, tried in order.
const CONTAINS: &[(Role, &[&str])] = &[
    (
        Role::Ignore,
        &[
            "card number",
            "account number",
            "iban",
            "konto",
            "kontonummer",
            "card no",
            "original",
        ],
    ),
    (Role::Balance, &["balance", "saldo", "solde", "kontostand"]),
    (
        Role::Debit,
        &[
            "debit",
            "withdrawal",
            "money out",
            "paid out",
            "soll",
            "cargo",
            "debe",
            "dare",
            "uscite",
            "addebit",
            "saida",
            "uitgaven",
        ],
    ),
    (
        Role::Credit,
        &[
            "credit",
            "deposit",
            "money in",
            "paid in",
            "haben",
            "abono",
            "haber",
            "avere",
            "entrate",
            "accredit",
            "entrada",
            "inkomsten",
        ],
    ),
    (
        Role::Amount,
        &[
            "amount", "betrag", "montant", "importe", "bedrag", "importo", "valor", "umsatz",
        ],
    ),
    (
        Role::Currency,
        &["currency", "wahrung", "devise", "divisa", "moneda"],
    ),
    (
        Role::Category,
        &["category", "kategorie", "categorie", "categoria"],
    ),
    (Role::CheckNumber, &["check", "cheque", "scheck"]),
    (
        Role::Reference,
        &[
            "reference",
            "referenz",
            "referencia",
            "referentie",
            "riferimento",
        ],
    ),
    (
        Role::Memo,
        &[
            "memo",
            "note",
            "notes",
            "verwendungszweck",
            "purpose",
            "mededeling",
        ],
    ),
    (
        Role::Description,
        &[
            "description",
            "libelle",
            "concepto",
            "omschrijving",
            "descricao",
            "descrizione",
            "beschreibung",
            "details",
            "narrative",
        ],
    ),
    (
        Role::Payee,
        &[
            "payee",
            "merchant",
            "beneficiary",
            "empfanger",
            "auftraggeber",
            "beneficiaire",
            "beneficiario",
            "naam",
            "name",
        ],
    ),
];

const POST_WORDS: &[&str] = &[
    "post",
    "posting",
    "posted",
    "booking",
    "buchung",
    "buchungs",
    "comptable",
    "contable",
    "boek",
    "contabile",
    "lancamento",
    "settlement",
];
const VALUE_WORDS: &[&str] = &[
    "value",
    "valuta",
    "valeur",
    "valor",
    "wert",
    "wertstellung",
    "effective",
];
const TXN_WORDS: &[&str] = &[
    "transaction",
    "trans",
    "txn",
    "operation",
    "operacion",
    "operazione",
    "operacao",
    "purchase",
    "transaktion",
    "transactie",
    "beleg",
];
const DATE_WORDS: &[&str] = &["date", "datum", "fecha", "data", "dato"];

/// A header cell's meaning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct HeaderMatch {
    pub role: Role,
    /// A currency named in the header: `Amount (EUR)`, `Betrag EUR`.
    pub currency: Option<&'static str>,
    /// Matched a synonym exactly (rather than by a keyword inside a longer name).
    pub exact: bool,
}

/// Strip a currency code or `euro(s)` from the start or end of a folded header.
fn strip_currency(folded: &str) -> (String, Option<&'static str>) {
    let mut words: Vec<&str> = folded.split(' ').collect();
    let mut currency = None;
    for _ in 0..2 {
        let Some(&last) = words.last() else { break };
        if words.len() > 1 {
            if let Some(c) = currency_static(last) {
                currency = currency.or(Some(c));
                words.pop();
                continue;
            }
            if matches!(last, "euro" | "euros") {
                currency = currency.or(Some("EUR"));
                words.pop();
                continue;
            }
            if currency.is_some() && matches!(last, "en" | "in" | "em" | "im") {
                words.pop();
                continue;
            }
        }
        break;
    }
    if words.len() > 1
        && let Some(c) = currency_static(words[0])
    {
        currency = currency.or(Some(c));
        words.remove(0);
    }
    (words.join(" "), currency)
}

/// The role of a header cell, if it is recognised.
pub(crate) fn header_role(cell: &str) -> Option<HeaderMatch> {
    let folded = fold_key(cell);
    if folded.is_empty() || folded.len() > 60 {
        return None;
    }
    let (key, currency) = strip_currency(&folded);
    for (role, names) in EXACT {
        if names.contains(&key.as_str()) {
            return Some(HeaderMatch {
                role: *role,
                currency,
                exact: true,
            });
        }
    }
    let has_any = |words: &[&str]| words.iter().any(|w| contains_words(&key, w));
    if has_any(DATE_WORDS)
        || key.ends_with("datum")
        || key.ends_with("tag") && key.starts_with("buchung")
    {
        let role = if has_any(POST_WORDS) || key.starts_with("buchung") || key.starts_with("boek") {
            Role::PostDate
        } else if has_any(VALUE_WORDS) || key.starts_with("valuta") || key.starts_with("wert") {
            Role::ValueDate
        } else if has_any(TXN_WORDS) {
            Role::TxnDate
        } else {
            Role::Date
        };
        return Some(HeaderMatch {
            role,
            currency,
            exact: false,
        });
    }
    for (role, words) in CONTAINS {
        if has_any(words) {
            return Some(HeaderMatch {
                role: *role,
                currency,
                exact: false,
            });
        }
    }
    None
}

/// Values of a debit/credit indicator column that mean money out.
pub(crate) const DEBIT_VALUES: &[&str] = &[
    "dr",
    "d",
    "db",
    "debit",
    "debito",
    "soll",
    "s",
    "af",
    "dare",
    "withdrawal",
    "out",
    "-",
    "cargo",
    "sale",
    "purchase",
    "charge",
    "fee",
];
/// Values that mean money in, or are known neutral words that still prove the column is an indicator.
pub(crate) const CREDIT_VALUES: &[&str] = &[
    "cr", "c", "credit", "credito", "haben", "h", "bij", "avere", "deposit", "in", "+", "abono",
    "payment", "refund", "return", "reversal",
];

/// Folded indicator value, or `None` if the cell isn't a known debit/credit word.
pub(crate) fn kind_value(cell: &str) -> Option<bool> {
    let v = fold_key(cell);
    let v = if v.is_empty() {
        cell.trim().to_string()
    } else {
        v
    };
    if DEBIT_VALUES.contains(&v.as_str()) {
        Some(true)
    } else if CREDIT_VALUES.contains(&v.as_str()) {
        Some(false)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn role(s: &str) -> Option<Role> {
        header_role(s).map(|m| m.role)
    }

    #[test]
    fn english() {
        assert_eq!(role("Posting Date"), Some(Role::PostDate));
        assert_eq!(role("Trans. Date"), Some(Role::TxnDate));
        assert_eq!(role("Date"), Some(Role::Date));
        assert_eq!(role("Description"), Some(Role::Description));
        assert_eq!(role("Amount"), Some(Role::Amount));
        assert_eq!(role("Debit Amount"), Some(Role::Debit));
        assert_eq!(role("Money In"), Some(Role::Credit));
        assert_eq!(role("Paid out"), Some(Role::Debit));
        assert_eq!(role("Check or Slip #"), Some(Role::CheckNumber));
        assert_eq!(role("Running Bal."), Some(Role::Balance));
        assert_eq!(role("Card No."), Some(Role::Ignore));
        assert_eq!(role("Transaction Type"), Some(Role::Kind));
        assert_eq!(role("Some Unrelated Thing"), None);
    }

    #[test]
    fn european() {
        assert_eq!(role("Buchungstag"), Some(Role::PostDate));
        assert_eq!(role("Valuta"), Some(Role::ValueDate));
        assert_eq!(role("Auftraggeber/Empfänger"), Some(Role::Payee));
        assert_eq!(role("Verwendungszweck"), Some(Role::Memo));
        assert_eq!(role("Soll"), Some(Role::Debit));
        assert_eq!(role("Haben"), Some(Role::Credit));
        assert_eq!(role("Libellé"), Some(Role::Description));
        assert_eq!(role("Débit"), Some(Role::Debit));
        assert_eq!(role("Crédit"), Some(Role::Credit));
        assert_eq!(role("Concepto"), Some(Role::Description));
        assert_eq!(role("Importe"), Some(Role::Amount));
        assert_eq!(role("Omschrijving"), Some(Role::Description));
        assert_eq!(role("Af Bij"), Some(Role::Kind));
        assert_eq!(role("Descrição"), Some(Role::Description));
        assert_eq!(role("Dare"), Some(Role::Debit));
        assert_eq!(role("Avere"), Some(Role::Credit));
        assert_eq!(role("Data contabile"), Some(Role::PostDate));
        assert_eq!(role("Währung"), Some(Role::Currency));
        assert_eq!(role("Date de valeur"), Some(Role::ValueDate));
        assert_eq!(role("Fecha Operación"), Some(Role::TxnDate));
    }

    #[test]
    fn currency_in_header() {
        let m = header_role("Betrag (EUR)").unwrap();
        assert_eq!((m.role, m.currency), (Role::Amount, Some("EUR")));
        let m = header_role("Montant en euros").unwrap();
        assert_eq!((m.role, m.currency), (Role::Amount, Some("EUR")));
        let m = header_role("Amount (GBP)").unwrap();
        assert_eq!((m.role, m.currency), (Role::Amount, Some("GBP")));
        let m = header_role("Debit Amount USD").unwrap();
        assert_eq!((m.role, m.currency), (Role::Debit, Some("USD")));
    }

    #[test]
    fn indicator_values() {
        assert_eq!(kind_value("DR"), Some(true));
        assert_eq!(kind_value(" cr "), Some(false));
        assert_eq!(kind_value("S"), Some(true));
        assert_eq!(kind_value("Bij"), Some(false));
        assert_eq!(kind_value("-"), Some(true));
        assert_eq!(kind_value("POS"), None);
    }
}
