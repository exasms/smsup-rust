//! HTTP client.

use std::time::Duration;

use reqwest::header::{ACCEPT, CONTENT_TYPE, HeaderValue};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::account::Balance;
use crate::auth::Auth;
use crate::error::{Error, Result, truncate_body};
use crate::otp::{OtpResponse, RequestOtp, ResendOtp, VerifyOtp, VerifyOtpResponse};
use crate::sms::{SendSmsRequest, SendSmsResponse};

/// Production base URL from the API document.
pub const DEFAULT_BASE_URL: &str = "https://api.sms-up.com";

/// Endpoint paths, relative to the base URL.
pub mod paths {
    /// Send Message: `POST /sms/send`.
    ///
    /// The API document v2.00 leaves this path out (the page with the URL
    /// table is cut off). It is confirmed by real sends against
    /// `https://api.sms-up.com`. Override it with
    /// [`ClientBuilder::send_path`](crate::ClientBuilder::send_path) if your
    /// account uses a different endpoint.
    pub const SEND_SMS: &str = "/sms/send";
    /// Account balance: `POST /account/balance`.
    pub const BALANCE: &str = "/account/balance";
    /// Request OTP: `POST /otp/requestOTP`.
    pub const REQUEST_OTP: &str = "/otp/requestOTP";
    /// Resend OTP: `POST /otp/resendOTP`.
    pub const RESEND_OTP: &str = "/otp/resendOTP";
    /// Verify OTP: `POST /otp/verifyOTP`.
    pub const VERIFY_OTP: &str = "/otp/verifyOTP";
}

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

/// Async client for the SMS UP HTTP API v2.00.
///
/// Cheap to clone: clones share one connection pool.
///
/// ```no_run
/// # async fn run() -> smsup::Result<()> {
/// use smsup::{Auth, Client, Message, SendSmsRequest};
///
/// let client = Client::new(
///     smsup::DEFAULT_BASE_URL,
///     Auth::basic(std::env::var("SMSUP_USER").unwrap(), std::env::var("SMSUP_PASS").unwrap()),
/// )?;
///
/// let req = SendSmsRequest::single(Message::new("SMS-UP", "Hello").to("66812345678"));
/// let resp = client.send_sms(&req).await?;
/// println!("{:?}", resp.detail);
/// # Ok(()) }
/// ```
#[derive(Debug, Clone)]
pub struct Client {
    http: reqwest::Client,
    base_url: String,
    auth: Auth,
    send_path: String,
}

/// Builder for [`Client`].
#[derive(Debug)]
pub struct ClientBuilder {
    base_url: String,
    auth: Auth,
    timeout: Duration,
    send_path: String,
    http: Option<reqwest::Client>,
}

impl ClientBuilder {
    /// Request timeout (default 30 s). Ignored when [`http_client`](Self::http_client) is set.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Override the Send Message path (default [`paths::SEND_SMS`]).
    pub fn send_path(mut self, path: impl Into<String>) -> Self {
        self.send_path = path.into();
        self
    }

    /// Use your own `reqwest::Client` (proxy, custom TLS, shared pool, ...).
    pub fn http_client(mut self, client: reqwest::Client) -> Self {
        self.http = Some(client);
        self
    }

    /// Build the client.
    pub fn build(self) -> Result<Client> {
        let base_url = self.base_url.trim_end_matches('/').to_owned();
        if !(base_url.starts_with("https://") || base_url.starts_with("http://")) {
            return Err(Error::Config(format!(
                "base URL must start with https:// or http://, got {base_url:?}"
            )));
        }
        let http = match self.http {
            Some(c) => c,
            None => reqwest::Client::builder().timeout(self.timeout).build()?,
        };
        Ok(Client {
            http,
            base_url,
            auth: self.auth,
            send_path: normalize_path(&self.send_path),
        })
    }
}

fn normalize_path(p: &str) -> String {
    if p.starts_with('/') {
        p.to_owned()
    } else {
        format!("/{p}")
    }
}

impl Client {
    /// Start building a client for `base_url` (e.g. [`DEFAULT_BASE_URL`]).
    pub fn builder(base_url: impl Into<String>, auth: Auth) -> ClientBuilder {
        ClientBuilder {
            base_url: base_url.into(),
            auth,
            timeout: DEFAULT_TIMEOUT,
            send_path: paths::SEND_SMS.to_owned(),
            http: None,
        }
    }

    /// Client with default settings.
    pub fn new(base_url: impl Into<String>, auth: Auth) -> Result<Self> {
        Self::builder(base_url, auth).build()
    }

    /// Base URL this client talks to (without trailing slash).
    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// **Send Message.** Sends one or more messages in a bulk request.
    ///
    /// The request is validated against the documented limits first; on a
    /// violation [`Error::Validation`] is returned and nothing is sent.
    pub async fn send_sms(&self, request: &SendSmsRequest) -> Result<SendSmsResponse> {
        request.validate()?;
        self.post(&self.send_path, Some(request)).await
    }

    /// **Account balance.** `POST /account/balance`.
    pub async fn balance(&self) -> Result<Balance> {
        self.post::<(), _>(paths::BALANCE, None).await
    }

    /// **RequestOTP.** Sends a new OTP to `mobile`. `POST /otp/requestOTP`.
    pub async fn request_otp(&self, request: &RequestOtp) -> Result<OtpResponse> {
        request.validate()?;
        self.post(paths::REQUEST_OTP, Some(request)).await
    }

    /// **ResendOTP.** Re-sends the OTP identified by `otp_id`. `POST /otp/resendOTP`.
    pub async fn resend_otp(&self, request: &ResendOtp) -> Result<OtpResponse> {
        request.validate()?;
        self.post(paths::RESEND_OTP, Some(request)).await
    }

    /// **VerifyOTP.** Checks a code the user typed. `POST /otp/verifyOTP`.
    ///
    /// A wrong or expired code is *not* an `Err`: check
    /// [`VerifyOtpResponse::result`], `is_error_count` and `is_expr_code`.
    pub async fn verify_otp(&self, request: &VerifyOtp) -> Result<VerifyOtpResponse> {
        request.validate()?;
        self.post(paths::VERIFY_OTP, Some(request)).await
    }

    async fn post<B, T>(&self, path: &str, body: Option<&B>) -> Result<T>
    where
        B: Serialize + ?Sized,
        T: DeserializeOwned,
    {
        let url = format!("{}{}", self.base_url, path);
        let json = HeaderValue::from_static("application/json");
        let mut req = self
            .http
            .post(url)
            .header(CONTENT_TYPE, json.clone())
            .header(ACCEPT, json);
        req = self.auth.apply(req);
        if let Some(b) = body {
            req = req.json(b);
        }

        let resp = req.send().await?;
        let status = resp.status();
        let text = resp.text().await?;

        if !status.is_success() {
            return Err(Error::Status {
                status: status.as_u16(),
                body: truncate_body(&text),
            });
        }
        decode(&text)
    }
}

/// Decode a 2xx body, turning an `{"error": {...}}` envelope into [`Error::Api`].
pub(crate) fn decode<T: DeserializeOwned>(text: &str) -> Result<T> {
    let value: serde_json::Value = serde_json::from_str(text).map_err(|source| Error::Decode {
        source,
        body: truncate_body(text),
    })?;

    if let Some(err) = value.get("error").filter(|e| e.is_object()) {
        let s = |k: &str| {
            err.get(k)
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_owned()
        };
        return Err(Error::Api {
            message: s("message"),
            description: s("description"),
        });
    }

    serde_json::from_value(value).map_err(|source| Error::Decode {
        source,
        body: truncate_body(text),
    })
}
