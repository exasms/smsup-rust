//! Shared setup for the examples: credentials come from the environment.
//!
//! SMSUP_BASE_URL   (optional, default https://api.sms-up.com)
//! SMSUP_API_KEY    or  SMSUP_USERNAME + SMSUP_PASSWORD
//! SMSUP_SEND_PATH  (optional, overrides the Send Message path)

use smsup::{Auth, Client};

pub fn client_from_env() -> smsup::Result<Client> {
    let base = std::env::var("SMSUP_BASE_URL").unwrap_or_else(|_| smsup::DEFAULT_BASE_URL.into());
    let auth = match std::env::var("SMSUP_API_KEY") {
        Ok(key) => Auth::api_key(key),
        Err(_) => Auth::basic(
            std::env::var("SMSUP_USERNAME").expect("set SMSUP_API_KEY or SMSUP_USERNAME"),
            std::env::var("SMSUP_PASSWORD").expect("set SMSUP_PASSWORD"),
        ),
    };
    let mut builder = Client::builder(base, auth);
    if let Ok(p) = std::env::var("SMSUP_SEND_PATH") {
        builder = builder.send_path(p);
    }
    builder.build()
}
