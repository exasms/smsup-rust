//! Delivery-report (DR) callbacks that SMS UP POSTs to your `notifyUrl`.
//!
//! Your endpoint should answer `200 OK` once the report is stored.
//!
//! ```
//! use smsup::DeliveryReport;
//!
//! let body = br#"{"bulkId":"b1","details":[{"messageId":"m1","to":"66123456789",
//!     "status":{"code":"000","name":"DELIVERED","description":"Successfully sent to phone"}}]}"#;
//! let report = DeliveryReport::parse(Some("application/json"), body)?;
//! assert!(report.details[0].is_delivered());
//! # Ok::<_, smsup::Error>(())
//! ```

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::status::{GeneralStatus, Status};

/// A delivery report: one bulk id, one entry per message.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeliveryReport {
    /// `bulkId` of the original send.
    #[serde(default, alias = "bulkid")]
    pub bulk_id: Option<String>,
    /// Per-message reports.
    #[serde(default, alias = "detail")]
    pub details: Vec<DeliveryDetail>,
}

/// Delivery report for one message.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeliveryDetail {
    /// Message reference.
    #[serde(default)]
    pub message_id: Option<String>,
    /// Recipient.
    #[serde(default)]
    pub to: Option<String>,
    /// Sender name.
    #[serde(default)]
    pub from: Option<String>,
    /// Message text.
    #[serde(default)]
    pub text: Option<String>,
    /// Credits used.
    #[serde(default, deserialize_with = "crate::de::opt_f64")]
    pub credit: Option<f64>,
    /// When the platform sent the SMS, e.g. `2019-05-27T14:39:40.273` (as sent; no time zone).
    #[serde(default)]
    pub send_date: Option<String>,
    /// When the SMS reached the handset, e.g. `2019-05-27T14:40:09.44`.
    #[serde(default)]
    pub done_date: Option<String>,
    /// Delivery status.
    #[serde(default)]
    pub status: Status,
    /// `callbackData` from the original request.
    #[serde(default)]
    pub callback_data: Option<String>,
}

impl DeliveryDetail {
    /// General status, if the name is recognised.
    pub fn general_status(&self) -> Option<GeneralStatus> {
        self.status.general()
    }

    /// `true` if the message reached the handset.
    pub fn is_delivered(&self) -> bool {
        self.general_status() == Some(GeneralStatus::Delivered)
    }
}

impl DeliveryReport {
    /// Parse a callback body, choosing JSON or XML from the `Content-Type`
    /// header value. Without a content type the body is sniffed.
    pub fn parse(content_type: Option<&str>, body: &[u8]) -> Result<Self> {
        let ct = content_type.unwrap_or_default().to_ascii_lowercase();
        if ct.contains("json") {
            return Self::from_json(body);
        }
        if ct.contains("xml") {
            return Self::from_xml(body);
        }
        // Sniff: XML starts with '<' (after BOM / whitespace), possibly UTF-16.
        let text = decode_text(body)?;
        if text.trim_start().starts_with('<') {
            Self::from_xml(body)
        } else {
            Self::from_json(body)
        }
    }

    /// Parse a JSON callback body.
    pub fn from_json(body: &[u8]) -> Result<Self> {
        let text = decode_text(body)?;
        serde_json::from_str(&text).map_err(|e| Error::Callback(format!("invalid JSON: {e}")))
    }

    /// Parse an XML callback body (`<CALLBACK><bulkId/><details><detail>...`).
    /// UTF-8 and UTF-16 (with BOM) bodies are accepted.
    #[cfg(feature = "xml")]
    pub fn from_xml(body: &[u8]) -> Result<Self> {
        let text = decode_text(body)?;
        let text = strip_xml_decl(&text);
        let raw: xml::Callback = quick_xml::de::from_str(text)
            .map_err(|e| Error::Callback(format!("invalid XML: {e}")))?;
        raw.into_report()
    }

    /// XML support is disabled; enable the `xml` feature.
    #[cfg(not(feature = "xml"))]
    pub fn from_xml(_body: &[u8]) -> Result<Self> {
        Err(Error::Callback(
            "XML callbacks need the `xml` feature of the smsup crate".into(),
        ))
    }
}

/// Decode UTF-8 or BOM-marked UTF-16 bytes.
fn decode_text(body: &[u8]) -> Result<String> {
    let utf16 = |bytes: &[u8], le: bool| -> Result<String> {
        if bytes.len() % 2 != 0 {
            return Err(Error::Callback(
                "UTF-16 body has an odd number of bytes".into(),
            ));
        }
        let units = bytes.chunks_exact(2).map(|c| {
            if le {
                u16::from_le_bytes([c[0], c[1]])
            } else {
                u16::from_be_bytes([c[0], c[1]])
            }
        });
        char::decode_utf16(units)
            .collect::<Result<String, _>>()
            .map_err(|e| Error::Callback(format!("invalid UTF-16: {e}")))
    };
    match body {
        [0xFF, 0xFE, rest @ ..] => utf16(rest, true),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, false),
        [0xEF, 0xBB, 0xBF, rest @ ..] => std::str::from_utf8(rest)
            .map(str::to_owned)
            .map_err(|e| Error::Callback(format!("invalid UTF-8: {e}"))),
        _ => std::str::from_utf8(body)
            .map(str::to_owned)
            .map_err(|e| Error::Callback(format!("invalid UTF-8: {e}"))),
    }
}

/// The text is already decoded, so drop the `<?xml ... encoding="utf-16"?>`
/// declaration to stop the parser from re-interpreting it.
#[cfg(feature = "xml")]
fn strip_xml_decl(text: &str) -> &str {
    let t = text.trim_start();
    if t.starts_with("<?xml") {
        if let Some(end) = t.find("?>") {
            return &t[end + 2..];
        }
    }
    t
}

#[cfg(feature = "xml")]
mod xml {
    use serde::Deserialize;

    use super::{DeliveryDetail, DeliveryReport};
    use crate::status::Status;

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub(super) struct Callback {
        #[serde(default)]
        bulk_id: Option<String>,
        #[serde(default)]
        details: Details,
    }

    #[derive(Deserialize, Default)]
    struct Details {
        #[serde(default)]
        detail: Vec<Detail>,
    }

    // XML carries every value as text, so these mirror the JSON types with
    // plain strings and convert afterwards.
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Detail {
        message_id: Option<String>,
        to: Option<String>,
        from: Option<String>,
        text: Option<String>,
        credit: Option<String>,
        send_date: Option<String>,
        done_date: Option<String>,
        #[serde(default)]
        status: XmlStatus,
        callback_data: Option<String>,
    }

    #[derive(Deserialize, Default)]
    struct XmlStatus {
        #[serde(default)]
        code: String,
        #[serde(default)]
        name: String,
        #[serde(default)]
        description: String,
    }

    impl Callback {
        pub(super) fn into_report(self) -> crate::Result<DeliveryReport> {
            let details = self
                .details
                .detail
                .into_iter()
                .map(|d| {
                    let credit = match d.credit.as_deref().map(str::trim) {
                        None | Some("") => None,
                        Some(c) => Some(c.parse::<f64>().map_err(|_| {
                            crate::Error::Callback(format!("invalid credit value {c:?}"))
                        })?),
                    };
                    Ok(DeliveryDetail {
                        message_id: d.message_id,
                        to: d.to,
                        from: d.from,
                        text: d.text,
                        credit,
                        send_date: d.send_date,
                        done_date: d.done_date,
                        status: Status {
                            code: d.status.code,
                            name: d.status.name,
                            description: d.status.description,
                        },
                        callback_data: d.callback_data,
                    })
                })
                .collect::<crate::Result<_>>()?;
            Ok(DeliveryReport {
                bulk_id: self.bulk_id,
                details,
            })
        }
    }
}
