//! Async Rust client for the **SMS UP HTTP API v2.00** (`https://api.sms-up.com`).
//!
//! | API | Method |
//! |-----|--------|
//! | Send Message | [`Client::send_sms`] |
//! | Account balance (`/account/balance`) | [`Client::balance`] |
//! | RequestOTP (`/otp/requestOTP`) | [`Client::request_otp`] |
//! | ResendOTP (`/otp/resendOTP`) | [`Client::resend_otp`] |
//! | VerifyOTP (`/otp/verifyOTP`) | [`Client::verify_otp`] |
//! | Callback Delivery Report (JSON / XML) | [`DeliveryReport::parse`] |
//! | Status & error codes | [`GeneralStatus`], [`status::STATUS_CODES`], [`OtpStatusCode`] |
//!
//! The crate never logs. Credentials are redacted from `Debug` output.
//! Requests are checked against the document's field limits before they are
//! sent; a violation returns [`Error::Validation`].
//!
//! ```no_run
//! # async fn run() -> smsup::Result<()> {
//! use smsup::{Auth, Client, Message, RequestOtp, SendSmsRequest, VerifyOtp};
//!
//! let client = Client::new(smsup::DEFAULT_BASE_URL, Auth::basic("user", "pass"))?;
//!
//! // SMS
//! let resp = client
//!     .send_sms(&SendSmsRequest::single(
//!         Message::new("SMS-UP", "สวัสดี Hello").to("66812345678"),
//!     ))
//!     .await?;
//!
//! // Balance
//! let balance = client.balance().await?;
//!
//! // OTP
//! let otp = client.request_otp(&RequestOtp::new("OTC-ID", "66812345678")).await?;
//! let check = client.verify_otp(&VerifyOtp::new(&otp.otp_id, "123456")).await?;
//! assert!(check.is_valid());
//! # Ok(()) }
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod account;
mod auth;
pub mod callback;
mod client;
mod de;
mod error;
mod otp;
pub mod sms;
pub mod status;
mod validate;

pub use account::{Balance, PaymentType};
pub use auth::Auth;
pub use callback::{DeliveryDetail, DeliveryReport};
pub use client::{Client, ClientBuilder, DEFAULT_BASE_URL, paths};
pub use error::{Error, Result, ValidationError};
pub use otp::{OtpResponse, OtpStatus, RequestOtp, ResendOtp, VerifyOtp, VerifyOtpResponse};
pub use sms::{
    Destination, Message, MessageResult, SendAt, SendSmsRequest, SendSmsResponse, ShortUrl,
};
pub use status::{GeneralStatus, OtpStatusCode, Status};
