//! Which way a single signed amount column points: standard (negative = money out) or inverted
//! (credit-card style: charges positive, payments negative).

use crate::SignConvention;
use crate::amounts::{Amount, Marker};
use crate::columns::running_balance;
use crate::text::contains_words;

/// Folded words that mark money arriving (card payments, refunds, salary, deposits, interest).
const INFLOW_WORDS: &[&str] = &[
    "payment thank you",
    "thank you",
    "autopay",
    "auto pay",
    "payment received",
    "payment recvd",
    "online payment",
    "mobile payment",
    "electronic payment",
    "payment",
    "pymt",
    "refund",
    "return",
    "cashback",
    "cash back",
    "paiement",
    "zahlung",
    "pago",
    "betaling",
    "pagamento",
    "gutschrift",
    "remboursement",
    "reembolso",
    "rimborso",
    "payroll",
    "salary",
    "direct deposit",
    "dir dep",
    "deposit",
    "interest paid",
    "gehalt",
    "lohn",
    "salaire",
    "nomina",
    "salario",
    "stipendio",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Strength {
    Weak,
    Medium,
    Strong,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SignGuess {
    pub sign: SignConvention,
    pub strength: Strength,
    pub note: Option<String>,
}

/// One sample row: the parsed amount, the folded description text, the parsed running balance.
pub(crate) struct SignRow {
    pub amount: Option<Amount>,
    pub text: String,
    pub balance: Option<i64>,
}

pub(crate) fn guess(rows: &[SignRow], card_hint: bool) -> SignGuess {
    let amounts: Vec<&Amount> = rows.iter().filter_map(|r| r.amount.as_ref()).collect();
    let credit_markers = amounts
        .iter()
        .filter(|a| a.marker == Some(Marker::Credit))
        .count();
    let debit_markers = amounts
        .iter()
        .filter(|a| a.marker == Some(Marker::Debit))
        .count();
    let negatives = amounts
        .iter()
        .filter(|a| a.marker.is_none() && a.minor < 0)
        .count();
    let positives = amounts
        .iter()
        .filter(|a| a.marker.is_none() && a.minor > 0)
        .count();

    // CR/DR markers say the direction outright; unmarked values are the other direction.
    if credit_markers > 0 && debit_markers == 0 && negatives == 0 {
        return SignGuess {
            sign: SignConvention::Inverted,
            strength: Strength::Strong,
            note: Some("Amounts marked CR are money in; unmarked amounts are money out.".into()),
        };
    }
    if debit_markers > 0 {
        return SignGuess {
            sign: SignConvention::Standard,
            strength: Strength::Strong,
            note: Some("Amounts marked DR are money out.".into()),
        };
    }

    let mut score = 0.0f32; // > 0 means inverted
    // Payments, refunds and deposits carry the minority sign when they're money in.
    let (mut kw_pos, mut kw_neg) = (0usize, 0usize);
    for r in rows {
        let Some(a) = r.amount.filter(|a| a.marker.is_none() && a.minor != 0) else {
            continue;
        };
        if INFLOW_WORDS.iter().any(|w| contains_words(&r.text, w)) {
            if a.minor > 0 {
                kw_pos += 1;
            } else {
                kw_neg += 1;
            }
        }
    }
    if kw_neg > kw_pos && negatives < positives {
        score += 3.0;
    } else if kw_pos > kw_neg && positives < negatives {
        score -= 3.0;
    }

    let signed_amounts: Vec<Option<i64>> = rows.iter().map(|r| r.amount.map(|a| a.minor)).collect();
    let balances: Vec<Option<i64>> = rows.iter().map(|r| r.balance).collect();
    if let Some((s, share)) = running_balance(&signed_amounts, &balances)
        && share >= 0.6
    {
        // For a bank account the balance moves with the amounts; a card's balance owed moves
        // against them.
        let standard = (s == 1) != card_hint;
        score += if standard { -2.0 } else { 2.0 };
    }

    let nonzero = negatives + positives;
    if nonzero >= 3 {
        let share_pos = positives as f32 / nonzero as f32;
        if negatives == 0 {
            score += if card_hint { 1.5 } else { 0.8 };
        } else if share_pos >= 0.75 {
            score += 1.0;
        } else if share_pos <= 0.5 {
            score -= 1.0;
        }
    } else if negatives == 0 && card_hint {
        score += 1.0;
    }

    let strength = match score.abs() {
        s if s >= 2.5 => Strength::Strong,
        s if s >= 1.0 => Strength::Medium,
        _ => Strength::Weak,
    };
    let inverted = score > 0.5;
    let mut note = inverted.then(|| {
        "Charges are positive in this file, so Copperwick flipped the signs (usual for credit-card exports).".to_string()
    });
    if strength == Strength::Weak {
        let check =
            "Couldn't tell for sure which way money moved. Check that purchases show as money out.";
        note = Some(match note {
            Some(n) => format!("{n} {check}"),
            None => check.to_string(),
        });
    }
    SignGuess {
        sign: if inverted {
            SignConvention::Inverted
        } else {
            SignConvention::Standard
        },
        strength,
        note,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DecimalStyle;
    use crate::amounts::parse_amount;

    fn rows(items: &[(&str, &str)]) -> Vec<SignRow> {
        items
            .iter()
            .map(|(amt, text)| SignRow {
                amount: parse_amount(amt, DecimalStyle::Dot, 2),
                text: crate::text::fold_key(text),
                balance: None,
            })
            .collect()
    }

    #[test]
    fn bank_account_is_standard() {
        let g = guess(
            &rows(&[
                ("-4.50", "Coffee"),
                ("-60.00", "Groceries"),
                ("2500.00", "PAYROLL ACME"),
                ("-12.00", "Pizza"),
            ]),
            false,
        );
        assert_eq!(g.sign, SignConvention::Standard);
        assert_eq!(g.strength, Strength::Strong);
    }

    #[test]
    fn card_with_positive_charges_is_inverted() {
        let g = guess(
            &rows(&[
                ("4.50", "Coffee"),
                ("60.00", "Groceries"),
                ("-500.00", "PAYMENT - THANK YOU"),
                ("12.00", "Pizza"),
            ]),
            false,
        );
        assert_eq!(g.sign, SignConvention::Inverted);
        assert_eq!(g.strength, Strength::Strong);
        assert!(g.note.unwrap().contains("flipped"));
    }

    #[test]
    fn markers_decide() {
        let g = guess(
            &rows(&[
                ("4.50", "Coffee"),
                ("500.00 CR", "Payment"),
                ("12.00", "Pizza"),
            ]),
            false,
        );
        assert_eq!(g.sign, SignConvention::Inverted);
        let g = guess(&rows(&[("4.50 DR", "Coffee"), ("500.00", "Salary")]), false);
        assert_eq!(g.sign, SignConvention::Standard);
    }

    #[test]
    fn all_positive_is_a_weak_guess() {
        let g = guess(
            &rows(&[
                ("4.50", "Coffee"),
                ("60.00", "Groceries"),
                ("12.00", "Pizza"),
            ]),
            false,
        );
        assert_eq!(g.sign, SignConvention::Inverted);
        assert_eq!(g.strength, Strength::Weak);
        let g = guess(
            &rows(&[
                ("4.50", "Coffee"),
                ("60.00", "Groceries"),
                ("12.00", "Pizza"),
            ]),
            true,
        );
        assert_eq!(g.strength, Strength::Medium);
    }

    #[test]
    fn running_balance_decides() {
        let mut r = rows(&[("100.00", "A"), ("-30.00", "B"), ("-20.00", "C")]);
        for (row, bal) in r.iter_mut().zip([100_000, 97_000, 95_000]) {
            row.balance = Some(bal);
        }
        assert_eq!(guess(&r, false).sign, SignConvention::Standard);
    }
}
