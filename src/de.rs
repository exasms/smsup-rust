//! Lenient deserializers for fields whose JSON type varies between examples.

use serde::{Deserialize, Deserializer};

#[derive(Deserialize)]
#[serde(untagged)]
enum StrOrNum {
    S(String),
    N(serde_json::Number),
    B(bool),
}

/// Accept `"000"`, `0` or `null` as a string.
pub(crate) fn string_or_number<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(match Option::<StrOrNum>::deserialize(d)? {
        Some(StrOrNum::S(s)) => s,
        Some(StrOrNum::N(n)) => n.to_string(),
        Some(StrOrNum::B(b)) => b.to_string(),
        None => String::new(),
    })
}

/// Accept `1.00`, `"1.00"`, `""` or `null` as an optional number.
pub(crate) fn opt_f64<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
    match Option::<StrOrNum>::deserialize(d)? {
        None => Ok(None),
        Some(StrOrNum::N(n)) => Ok(n.as_f64()),
        Some(StrOrNum::S(s)) if s.trim().is_empty() => Ok(None),
        Some(StrOrNum::S(s)) => s
            .trim()
            .parse()
            .map(Some)
            .map_err(|_| serde::de::Error::custom(format!("expected a number, got {s:?}"))),
        Some(StrOrNum::B(b)) => Err(serde::de::Error::custom(format!(
            "expected a number, got {b}"
        ))),
    }
}

/// Accept `true`, `"true"`, `1`, `"1"` (and the false forms) as a bool; missing/null is `false`.
pub(crate) fn lenient_bool<'de, D: Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    match Option::<StrOrNum>::deserialize(d)? {
        None => Ok(false),
        Some(StrOrNum::B(b)) => Ok(b),
        Some(StrOrNum::N(n)) => Ok(n.as_f64().is_some_and(|v| v != 0.0)),
        Some(StrOrNum::S(s)) => match s.trim().to_ascii_lowercase().as_str() {
            "true" | "1" | "y" | "yes" => Ok(true),
            "false" | "0" | "n" | "no" | "" => Ok(false),
            other => Err(serde::de::Error::custom(format!(
                "expected a boolean, got {other:?}"
            ))),
        },
    }
}
