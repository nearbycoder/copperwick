//! Small text helpers shared by the parsers.

/// Fold a character to its unaccented ASCII lowercase form where one exists (`É` → `e`).
/// Characters without a fold are lowercased and kept.
pub(crate) fn fold_char(c: char, out: &mut String) {
    let folded: &str = match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' => "a",
        'æ' | 'Æ' => "ae",
        'ç' | 'Ç' => "c",
        'è' | 'é' | 'ê' | 'ë' | 'È' | 'É' | 'Ê' | 'Ë' => "e",
        'ì' | 'í' | 'î' | 'ï' | 'Ì' | 'Í' | 'Î' | 'Ï' => "i",
        'ñ' | 'Ñ' => "n",
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'Ø' => "o",
        'œ' | 'Œ' => "oe",
        'ù' | 'ú' | 'û' | 'ü' | 'Ù' | 'Ú' | 'Û' | 'Ü' => "u",
        'ý' | 'ÿ' | 'Ý' => "y",
        'ß' => "ss",
        _ => {
            out.extend(c.to_lowercase());
            return;
        }
    };
    out.push_str(folded);
}

/// Lowercase, strip accents, turn every non-alphanumeric run into one space, trim.
/// `"Auftraggeber/Empfänger"` → `"auftraggeber empfanger"`, `"Check #"` → `"check"`.
pub(crate) fn fold_key(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut pending_space = false;
    if s.is_ascii() {
        for b in s.bytes() {
            if b.is_ascii_alphanumeric() {
                if pending_space && !out.is_empty() {
                    out.push(' ');
                }
                pending_space = false;
                out.push(char::from(b.to_ascii_lowercase()));
            } else {
                pending_space = true;
            }
        }
        return out;
    }
    let mut tmp = String::with_capacity(4);
    for c in s.chars() {
        if c.is_ascii() {
            if c.is_ascii_alphanumeric() {
                if pending_space && !out.is_empty() {
                    out.push(' ');
                }
                pending_space = false;
                out.push(c.to_ascii_lowercase());
            } else {
                pending_space = true;
            }
            continue;
        }
        tmp.clear();
        fold_char(c, &mut tmp);
        for fc in tmp.chars() {
            if fc.is_alphanumeric() {
                if pending_space && !out.is_empty() {
                    out.push(' ');
                }
                pending_space = false;
                out.push(fc);
            } else {
                pending_space = true;
            }
        }
    }
    out
}

/// Trim and collapse runs of whitespace (including no-break spaces) to one space.
pub(crate) fn collapse_ws(s: &str) -> String {
    if s.is_ascii() {
        let trimmed = s.trim_ascii();
        if trimmed.is_empty() {
            return String::new();
        }
        // Fast path: already normalized (no double spaces or non-space ASCII whitespace).
        let bytes = trimmed.as_bytes();
        let mut clean = true;
        let mut prev_space = false;
        for &b in bytes {
            if b == b' ' {
                if prev_space {
                    clean = false;
                    break;
                }
                prev_space = true;
            } else if b.is_ascii_whitespace() {
                clean = false;
                break;
            } else {
                prev_space = false;
            }
        }
        if clean {
            return trimmed.to_string();
        }
        let mut out = String::with_capacity(trimmed.len());
        let mut in_ws = false;
        for &b in bytes {
            if b.is_ascii_whitespace() {
                in_ws = true;
            } else {
                if in_ws && !out.is_empty() {
                    out.push(' ');
                }
                in_ws = false;
                out.push(char::from(b));
            }
        }
        return out;
    }
    let mut out = String::with_capacity(s.len());
    for part in s.split(|c: char| c.is_whitespace() || c == '\u{a0}' || c == '\u{202f}') {
        if part.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(part);
    }
    out
}

/// Whether `needle` appears in `hay` as whole space-separated words (both already folded).
pub(crate) fn contains_words(hay: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    let mut start = 0;
    while let Some(pos) = hay[start..].find(needle) {
        let at = start + pos;
        let end = at + needle.len();
        let before_ok = at == 0 || hay.as_bytes()[at - 1] == b' ';
        let after_ok = end == hay.len() || hay.as_bytes()[end] == b' ';
        if before_ok && after_ok {
            return true;
        }
        start = at + needle.len().max(1);
        if start >= hay.len() {
            break;
        }
        // Keep `start` on a char boundary (needles are ASCII in practice, but be safe).
        while start < hay.len() && !hay.is_char_boundary(start) {
            start += 1;
        }
    }
    false
}

/// ISO 4217 codes the importer recognises, with their minor-unit digits.
const CURRENCIES: &[(&str, u32)] = &[
    ("AED", 2),
    ("ARS", 2),
    ("AUD", 2),
    ("BGN", 2),
    ("BHD", 3),
    ("BIF", 0),
    ("BRL", 2),
    ("CAD", 2),
    ("CHF", 2),
    ("CLP", 0),
    ("CNY", 2),
    ("COP", 2),
    ("CZK", 2),
    ("DJF", 0),
    ("DKK", 2),
    ("EGP", 2),
    ("EUR", 2),
    ("GBP", 2),
    ("GNF", 0),
    ("HKD", 2),
    ("HUF", 2),
    ("IDR", 2),
    ("ILS", 2),
    ("INR", 2),
    ("IQD", 3),
    ("ISK", 0),
    ("JOD", 3),
    ("JPY", 0),
    ("KES", 2),
    ("KMF", 0),
    ("KRW", 0),
    ("KWD", 3),
    ("LYD", 3),
    ("MAD", 2),
    ("MXN", 2),
    ("MYR", 2),
    ("NGN", 2),
    ("NOK", 2),
    ("NZD", 2),
    ("OMR", 3),
    ("PEN", 2),
    ("PHP", 2),
    ("PKR", 2),
    ("PLN", 2),
    ("PYG", 0),
    ("QAR", 2),
    ("RON", 2),
    ("RSD", 2),
    ("RWF", 0),
    ("SAR", 2),
    ("SEK", 2),
    ("SGD", 2),
    ("THB", 2),
    ("TND", 3),
    ("TRY", 2),
    ("TWD", 2),
    ("UAH", 2),
    ("UGX", 0),
    ("USD", 2),
    ("UYI", 0),
    ("UYU", 2),
    ("VND", 0),
    ("VUV", 0),
    ("XAF", 0),
    ("XOF", 0),
    ("XPF", 0),
    ("ZAR", 2),
];

fn currency_entry(code: &str) -> Option<&'static (&'static str, u32)> {
    let code = code.trim();
    let b = code.as_bytes();
    if b.len() != 3 || !b[0].is_ascii_alphabetic() || !b[1].is_ascii_alphabetic() || !b[2].is_ascii_alphabetic() {
        return None;
    }
    let up = [b[0].to_ascii_uppercase(), b[1].to_ascii_uppercase(), b[2].to_ascii_uppercase()];
    CURRENCIES.binary_search_by(|(c, _)| c.as_bytes().cmp(&up)).ok().map(|i| &CURRENCIES[i])
}

/// The minor-unit digits of an ISO 4217 code, if the code is known (case-insensitive).
pub(crate) fn currency_digits(code: &str) -> Option<u32> {
    currency_entry(code).map(|&(_, d)| d)
}

/// The canonical uppercase code if `s` is a known ISO 4217 code.
pub(crate) fn currency_static(s: &str) -> Option<&'static str> {
    currency_entry(s).map(|&(c, _)| c)
}

/// Minor-unit digits for an optional currency, defaulting to 2.
pub(crate) fn digits_for(currency: Option<&str>) -> u32 {
    currency.and_then(currency_digits).unwrap_or(2)
}

/// Mask an account number to its last few characters: `••••1234`. Never returns the full number.
pub(crate) fn mask_account(raw: &str) -> Option<String> {
    let alnum: Vec<char> = raw.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    if alnum.is_empty() {
        return None;
    }
    // Already masked by the bank (`••4471`, `XXXX-1234`, `****1234`): keep the digits it shows.
    let masked = raw.chars().any(|c| matches!(c, '•' | '*' | 'X' | 'x'));
    let shown = alnum.iter().rev().take_while(|c| c.is_ascii_digit()).count();
    let keep = if masked && shown > 0 {
        shown.min(4)
    } else if alnum.len() >= 8 {
        4
    } else {
        alnum.len() / 2
    };
    let tail: String = alnum[alnum.len() - keep..].iter().collect();
    Some(format!("••••{tail}"))
}

/// An account name as the file gives it, with any long digit run (an account
/// number) masked to its last digits.
pub(crate) fn mask_name(name: &str) -> String {
    // Account names sometimes include the account number; keep only its last digits.
    let mut out = String::new();
    for word in name.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        let digits = word.chars().filter(char::is_ascii_digit).count();
        if digits >= 6 {
            out.push_str(&crate::text::mask_account(word).unwrap_or_default());
        } else {
            out.push_str(word);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_account_numbers() {
        assert_eq!(mask_account("000123456789").as_deref(), Some("••••6789"));
        assert_eq!(mask_account("••4471").as_deref(), Some("••••4471"));
        assert_eq!(mask_account("XXXX-XXXX-XXXX-4821").as_deref(), Some("••••4821"));
        assert_eq!(mask_account("****12").as_deref(), Some("••••12"));
        assert_eq!(mask_account("123456").as_deref(), Some("••••456"));
    }

    #[test]
    fn folds_headers() {
        assert_eq!(fold_key("Auftraggeber/Empfänger"), "auftraggeber empfanger");
        assert_eq!(fold_key("  Check # "), "check");
        assert_eq!(fold_key("Descrição"), "descricao");
        assert_eq!(fold_key("Straße"), "strasse");
        assert_eq!(fold_key("Montant (EUR)"), "montant eur");
    }

    #[test]
    fn words() {
        assert!(contains_words("payment thank you", "thank you"));
        assert!(!contains_words("prepayment", "payment"));
        assert!(contains_words("autopay", "autopay"));
        assert!(!contains_words("", "x"));
    }

    #[test]
    fn masks() {
        assert_eq!(mask_account("000123456789").as_deref(), Some("••••6789"));
        assert_eq!(mask_account("12-34").as_deref(), Some("••••34"));
        assert_eq!(mask_account("DE00 0000 0000 0012 3456 78").as_deref(), Some("••••5678"));
        assert_eq!(mask_account("--"), None);
    }

    #[test]
    fn currencies() {
        assert_eq!(currency_digits("jpy"), Some(0));
        assert_eq!(currency_digits("KWD"), Some(3));
        assert_eq!(currency_digits("EUR"), Some(2));
        assert_eq!(currency_digits("XYZ"), None);
        assert_eq!(collapse_ws("  a \u{a0} b\t\nc "), "a b c");
    }
}
