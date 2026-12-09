//! Error types.

use std::fmt;

/// Maximum number of response-body bytes kept in an [`Error`] for diagnostics.
const MAX_BODY_IN_ERROR: usize = 2048;

/// Result alias used throughout the crate.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Everything that can go wrong when talking to SMS UP.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// A request field broke a limit from the API document. Nothing was sent.
    #[error("invalid request: {0}")]
    Validation(#[from] ValidationError),

    /// The client could not be configured (bad base URL, TLS setup, ...).
    #[error("client configuration error: {0}")]
    Config(String),

    /// Transport failure: DNS, TLS, timeout, connection reset, ...
    #[error("HTTP transport error: {0}")]
    Http(#[from] reqwest::Error),

    /// The server answered with a non-2xx HTTP status.
    #[error("SMS UP returned HTTP {status}: {body}")]
    Status {
        /// HTTP status code.
        status: u16,
        /// Response body (truncated).
        body: String,
    },

    /// The server answered 2xx but the body carried an `error` object
    /// (e.g. `{"error":{"message":"Invalid OTP Config","description":""}}`).
    #[error("SMS UP API error: {message}{}", fmt_desc(.description))]
    Api {
        /// Status message, e.g. `"Invalid OTP Config"`. See [`crate::OtpStatusCode`].
        message: String,
        /// Optional extra description from the server.
        description: String,
    },

    /// The response body was not the JSON shape the API document describes.
    #[error("could not decode SMS UP response: {source}; body: {body}")]
    Decode {
        /// Underlying parser error.
        #[source]
        source: serde_json::Error,
        /// Response body (truncated).
        body: String,
    },

    /// A delivery-report callback body could not be parsed.
    #[error("could not parse delivery report: {0}")]
    Callback(String),
}

fn fmt_desc(d: &str) -> String {
    if d.is_empty() {
        String::new()
    } else {
        format!(" ({d})")
    }
}

impl Error {
    /// For [`Error::Api`], the matching documented OTP status code, if known.
    pub fn otp_status_code(&self) -> Option<crate::OtpStatusCode> {
        match self {
            Error::Api { message, .. } => crate::OtpStatusCode::from_message(message),
            _ => None,
        }
    }
}

pub(crate) fn truncate_body(body: &str) -> String {
    if body.len() <= MAX_BODY_IN_ERROR {
        return body.to_owned();
    }
    let mut end = MAX_BODY_IN_ERROR;
    while !body.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &body[..end])
}

/// A request field that breaks a documented limit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationError {
    /// JSON path of the offending field, e.g. `messages[0].destinations[3].to`.
    pub field: String,
    /// Human-readable reason.
    pub reason: String,
}

impl ValidationError {
    pub(crate) fn new(field: impl Into<String>, reason: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            reason: reason.into(),
        }
    }
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.field, self.reason)
    }
}

impl std::error::Error for ValidationError {}
