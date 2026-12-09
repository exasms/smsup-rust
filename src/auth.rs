//! Credentials.

use std::fmt;

/// How requests are authenticated.
///
/// The API document describes HTTP Basic auth (`username:password`,
/// Base64-encoded). Its cover page also lists an `api-key` header, so that
/// is supported too. Pick whichever SMS UP issued for your account.
///
/// `Debug` never prints the secret.
#[derive(Clone)]
pub enum Auth {
    /// `Authorization: Basic base64(username:password)`.
    Basic {
        /// Account username.
        username: String,
        /// Account password.
        password: String,
    },
    /// `api-key: <value>` header.
    ApiKey(String),
}

impl Auth {
    /// HTTP Basic credentials.
    pub fn basic(username: impl Into<String>, password: impl Into<String>) -> Self {
        Auth::Basic {
            username: username.into(),
            password: password.into(),
        }
    }

    /// `api-key` header credentials.
    pub fn api_key(key: impl Into<String>) -> Self {
        Auth::ApiKey(key.into())
    }

    pub(crate) fn apply(&self, req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        match self {
            Auth::Basic { username, password } => req.basic_auth(username, Some(password)),
            Auth::ApiKey(key) => req.header("api-key", key),
        }
    }
}

impl fmt::Debug for Auth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Auth::Basic { username, .. } => f
                .debug_struct("Basic")
                .field("username", username)
                .field("password", &"<redacted>")
                .finish(),
            Auth::ApiKey(_) => f.debug_tuple("ApiKey").field(&"<redacted>").finish(),
        }
    }
}
