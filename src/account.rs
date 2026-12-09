//! Account API.

use serde::{Deserialize, Serialize};

/// Response from `POST /account/balance`: `{"type": "postpaid", "credit": 167.00}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Balance {
    /// Payment type as returned by the server, e.g. `"postpaid"` or `"prepaid"`.
    #[serde(rename = "type", default)]
    pub account_type: String,
    /// Credits remaining (prepaid) or used (postpaid).
    #[serde(default, deserialize_with = "crate::de::opt_f64")]
    pub credit: Option<f64>,
}

/// Payment type of an account.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PaymentType {
    /// Pay before sending.
    Prepaid,
    /// Billed after sending.
    Postpaid,
}

impl Balance {
    /// Parsed [`PaymentType`], or `None` for a value the document does not show.
    pub fn payment_type(&self) -> Option<PaymentType> {
        match self.account_type.trim().to_ascii_lowercase().as_str() {
            "prepaid" => Some(PaymentType::Prepaid),
            "postpaid" => Some(PaymentType::Postpaid),
            _ => None,
        }
    }
}
