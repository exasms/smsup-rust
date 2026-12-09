//! Field checks shared by the request types.

use crate::error::ValidationError;

type R = Result<(), ValidationError>;

/// Length in characters (Unicode scalar values), which is how the document
/// counts `String (n)` limits for Thai text.
pub(crate) fn char_len(s: &str) -> usize {
    s.chars().count()
}

pub(crate) fn required(field: &str, value: &str) -> R {
    if value.trim().is_empty() {
        return Err(ValidationError::new(field, "must not be empty"));
    }
    Ok(())
}

pub(crate) fn max_len(field: &str, value: &str, max: usize) -> R {
    let n = char_len(value);
    if n > max {
        return Err(ValidationError::new(
            field,
            format!("is {n} characters, maximum is {max}"),
        ));
    }
    Ok(())
}

pub(crate) fn opt_max_len(field: &str, value: Option<&str>, max: usize) -> R {
    match value {
        Some(v) => max_len(field, v, max),
        None => Ok(()),
    }
}

/// Phone numbers must be in international format without `+`, e.g. `66639393544`.
pub(crate) fn msisdn(field: &str, value: &str) -> R {
    required(field, value)?;
    if !value.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ValidationError::new(
            field,
            "must contain digits only, in international format without '+' (e.g. 66639393544)",
        ));
    }
    if value.starts_with('0') {
        return Err(ValidationError::new(
            field,
            "must be in international format (country code first, e.g. 66639393544), not a local 0-prefixed number",
        ));
    }
    if value.len() > 15 {
        return Err(ValidationError::new(
            field,
            "is longer than 15 digits (E.164 maximum)",
        ));
    }
    Ok(())
}
