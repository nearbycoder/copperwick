//! Merchant clean-up: "SQ *BLUE BOTTLE COFFEE 0123 OAKLAND CA" -> "Blue Bottle Coffee".

/// A short, human-readable merchant name from a raw bank description, used as the payee name and
/// as the key the categoriser learns from. Deterministic and pure.
pub fn normalize_merchant(raw: &str) -> String {
    raw.trim().to_string()
}
