//! Send Message request/response types.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::error::ValidationError;
use crate::status::Status;
use crate::validate::{max_len, msisdn, opt_max_len, required};

/// Field limits from the API document v2.00.
pub mod limits {
    /// `bulkId`: String (50).
    pub const BULK_ID: usize = 50;
    /// `from` (sender name): String (11).
    pub const FROM: usize = 11;
    /// `destinations`: Array (500) — recommended max per bulk request.
    pub const DESTINATIONS: usize = 500;
    /// `messageId`: String (200).
    pub const MESSAGE_ID: usize = 200;
    /// `text`: String (1600).
    pub const TEXT: usize = 1600;
    /// `notifyUrl`: String (150).
    pub const NOTIFY_URL: usize = 150;
    /// `notifyContentType`: String (50).
    pub const NOTIFY_CONTENT_TYPE: usize = 50;
    /// `callbackData`: String (1000).
    pub const CALLBACK_DATA: usize = 1000;
}

/// Request body for Send Message.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendSmsRequest {
    /// Unique id for this request (optional, ≤ 50 chars).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bulk_id: Option<String>,
    /// Messages to send.
    pub messages: Vec<Message>,
}

impl SendSmsRequest {
    /// Request with the given messages.
    pub fn new(messages: Vec<Message>) -> Self {
        Self {
            bulk_id: None,
            messages,
        }
    }

    /// Request with a single message.
    pub fn single(message: Message) -> Self {
        Self::new(vec![message])
    }

    /// Set `bulkId`.
    pub fn bulk_id(mut self, id: impl Into<String>) -> Self {
        self.bulk_id = Some(id.into());
        self
    }

    /// Append a message.
    pub fn message(mut self, message: Message) -> Self {
        self.messages.push(message);
        self
    }

    /// Check every documented limit. [`Client::send_sms`](crate::Client::send_sms)
    /// calls this for you.
    pub fn validate(&self) -> Result<(), ValidationError> {
        opt_max_len("bulkId", self.bulk_id.as_deref(), limits::BULK_ID)?;
        if self.messages.is_empty() {
            return Err(ValidationError::new(
                "messages",
                "must contain at least one message",
            ));
        }
        for (i, m) in self.messages.iter().enumerate() {
            m.validate(&format!("messages[{i}]"))?;
        }
        Ok(())
    }
}

/// One message (same text and sender) to one or more destinations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    /// Sender name, ≤ 11 chars, no spaces (e.g. `SMS-UP`).
    pub from: String,
    /// Recipients, 1–500.
    pub destinations: Vec<Destination>,
    /// Message text, ≤ 1600 chars.
    pub text: String,
    /// Shorten URLs in the text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shorturl: Option<ShortUrl>,
    /// Delivery-report callback URL, ≤ 150 chars.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notify_url: Option<String>,
    /// Delivery-report content type, ≤ 50 chars (`application/json` or `application/xml`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notify_content_type: Option<String>,
    /// Scheduled send time.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub send_at: Option<SendAt>,
    /// Echoed back in the delivery report, ≤ 1000 chars.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub callback_data: Option<String>,
}

impl Message {
    /// Message from `from` with `text` and no recipients yet.
    pub fn new(from: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            from: from.into(),
            destinations: Vec::new(),
            text: text.into(),
            shorturl: None,
            notify_url: None,
            notify_content_type: None,
            send_at: None,
            callback_data: None,
        }
    }

    /// Add a recipient (international format, e.g. `66812345678`).
    pub fn to(mut self, to: impl Into<String>) -> Self {
        self.destinations.push(Destination::new(to));
        self
    }

    /// Add a recipient with your own `messageId`.
    pub fn to_with_id(mut self, to: impl Into<String>, message_id: impl Into<String>) -> Self {
        self.destinations
            .push(Destination::new(to).message_id(message_id));
        self
    }

    /// Add many recipients.
    pub fn to_all<I, S>(mut self, numbers: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.destinations
            .extend(numbers.into_iter().map(Destination::new));
        self
    }

    /// Set `shorturl`.
    pub fn shorturl(mut self, on: bool) -> Self {
        self.shorturl = Some(if on { ShortUrl::Yes } else { ShortUrl::No });
        self
    }

    /// Set `notifyUrl`: where SMS UP POSTs the delivery report (see [`DeliveryReport`](crate::DeliveryReport)).
    pub fn notify_url(mut self, url: impl Into<String>) -> Self {
        self.notify_url = Some(url.into());
        self
    }

    /// Set `notifyContentType` (e.g. `application/json`, `application/xml`).
    pub fn notify_content_type(mut self, content_type: impl Into<String>) -> Self {
        self.notify_content_type = Some(content_type.into());
        self
    }

    /// Schedule the message.
    pub fn send_at(mut self, at: SendAt) -> Self {
        self.send_at = Some(at);
        self
    }

    /// Set `callbackData`.
    pub fn callback_data(mut self, data: impl Into<String>) -> Self {
        self.callback_data = Some(data.into());
        self
    }

    fn validate(&self, path: &str) -> Result<(), ValidationError> {
        let f = |name: &str| format!("{path}.{name}");

        required(&f("from"), &self.from)?;
        max_len(&f("from"), &self.from, limits::FROM)?;
        if self.from.chars().any(char::is_whitespace) {
            return Err(ValidationError::new(
                f("from"),
                "sender name must not contain spaces",
            ));
        }

        if self.destinations.is_empty() {
            return Err(ValidationError::new(
                f("destinations"),
                "must contain at least one recipient",
            ));
        }
        if self.destinations.len() > limits::DESTINATIONS {
            return Err(ValidationError::new(
                f("destinations"),
                format!(
                    "has {} recipients, maximum is {} per bulk request; split into several requests",
                    self.destinations.len(),
                    limits::DESTINATIONS
                ),
            ));
        }
        for (i, d) in self.destinations.iter().enumerate() {
            let dp = format!("{path}.destinations[{i}]");
            msisdn(&format!("{dp}.to"), &d.to)?;
            opt_max_len(
                &format!("{dp}.messageId"),
                d.message_id.as_deref(),
                limits::MESSAGE_ID,
            )?;
        }

        required(&f("text"), &self.text)?;
        max_len(&f("text"), &self.text, limits::TEXT)?;
        opt_max_len(
            &f("notifyUrl"),
            self.notify_url.as_deref(),
            limits::NOTIFY_URL,
        )?;
        opt_max_len(
            &f("notifyContentType"),
            self.notify_content_type.as_deref(),
            limits::NOTIFY_CONTENT_TYPE,
        )?;
        opt_max_len(
            &f("callbackData"),
            self.callback_data.as_deref(),
            limits::CALLBACK_DATA,
        )?;
        Ok(())
    }
}

/// One recipient.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Destination {
    /// Phone number, international format without `+` (e.g. `66639393544`).
    pub to: String,
    /// Your unique id for this message, ≤ 200 chars.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message_id: Option<String>,
}

impl Destination {
    /// Recipient without a `messageId`.
    pub fn new(to: impl Into<String>) -> Self {
        Self {
            to: to.into(),
            message_id: None,
        }
    }

    /// Set `messageId`.
    pub fn message_id(mut self, id: impl Into<String>) -> Self {
        self.message_id = Some(id.into());
        self
    }
}

/// `shorturl` flag: `"y"` / `"n"` on the wire (responses may use upper case).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShortUrl {
    /// `"y"`: shorten URLs in the text.
    Yes,
    /// `"n"`: leave URLs as they are.
    No,
}

impl Serialize for ShortUrl {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(match self {
            ShortUrl::Yes => "y",
            ShortUrl::No => "n",
        })
    }
}

impl<'de> Deserialize<'de> for ShortUrl {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        match s.trim().to_ascii_lowercase().as_str() {
            "y" | "yes" | "true" => Ok(ShortUrl::Yes),
            "n" | "no" | "false" | "" => Ok(ShortUrl::No),
            other => Err(serde::de::Error::custom(format!(
                "invalid shorturl value {other:?}"
            ))),
        }
    }
}

/// Scheduled send time, sent as `dd/MM/yyyy HH:mm` (e.g. `01/01/2020 09:00`).
///
/// The document gives no time zone; SMS UP is a Thai service, so assume
/// Asia/Bangkok (UTC+7) local time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SendAt {
    year: u16,
    month: u8,
    day: u8,
    hour: u8,
    minute: u8,
}

impl SendAt {
    /// Build from parts; checks ranges and the day of month (leap years included).
    pub fn new(
        year: u16,
        month: u8,
        day: u8,
        hour: u8,
        minute: u8,
    ) -> Result<Self, ValidationError> {
        let bad = |r: &str| Err(ValidationError::new("sendAt", r.to_owned()));
        if !(1..=12).contains(&month) {
            return bad("month must be 1-12");
        }
        if day == 0 || day > days_in_month(year, month) {
            return bad("day is out of range for the month");
        }
        if hour > 23 {
            return bad("hour must be 0-23");
        }
        if minute > 59 {
            return bad("minute must be 0-59");
        }
        if !(1000..=9999).contains(&year) {
            return bad("year must have 4 digits");
        }
        Ok(Self {
            year,
            month,
            day,
            hour,
            minute,
        })
    }

    /// Year.
    pub fn year(&self) -> u16 {
        self.year
    }
    /// Month, 1–12.
    pub fn month(&self) -> u8 {
        self.month
    }
    /// Day of month.
    pub fn day(&self) -> u8 {
        self.day
    }
    /// Hour, 0–23.
    pub fn hour(&self) -> u8 {
        self.hour
    }
    /// Minute, 0–59.
    pub fn minute(&self) -> u8 {
        self.minute
    }
}

fn days_in_month(year: u16, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        _ => 28,
    }
}

impl fmt::Display for SendAt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:02}/{:02}/{:04} {:02}:{:02}",
            self.day, self.month, self.year, self.hour, self.minute
        )
    }
}

impl FromStr for SendAt {
    type Err = ValidationError;

    /// Parse `dd/MM/yyyy HH:mm`.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let err =
            || ValidationError::new("sendAt", format!("{s:?} is not in dd/MM/yyyy HH:mm format"));
        let (date, time) = s.trim().split_once(' ').ok_or_else(err)?;
        let mut d = date.split('/');
        let mut t = time.trim().split(':');
        let num =
            |it: &mut std::str::Split<'_, char>, len: usize| -> Result<u16, ValidationError> {
                let p = it.next().ok_or_else(err)?;
                if p.len() != len || !p.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(err());
                }
                p.parse().map_err(|_| err())
            };
        let day = num(&mut d, 2)?;
        let month = num(&mut d, 2)?;
        let year = num(&mut d, 4)?;
        let hour = num(&mut t, 2)?;
        let minute = num(&mut t, 2)?;
        if d.next().is_some() || t.next().is_some() {
            return Err(err());
        }
        SendAt::new(year, month as u8, day as u8, hour as u8, minute as u8)
    }
}

impl Serialize for SendAt {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for SendAt {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

/// Response from Send Message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendSmsResponse {
    /// Id of this send. (The document's example spells it `bulkid`.)
    #[serde(alias = "bulkid", alias = "BulkId", default)]
    pub bulk_id: Option<String>,
    /// One entry per recipient.
    #[serde(alias = "details", default)]
    pub detail: Vec<MessageResult>,
}

/// Per-recipient result of Send Message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageResult {
    /// Reference for this recipient.
    #[serde(default)]
    pub message_id: Option<String>,
    /// Recipient number.
    #[serde(default)]
    pub to: Option<String>,
    /// Sender name used.
    #[serde(default)]
    pub from: Option<String>,
    /// Credits used.
    #[serde(default, deserialize_with = "crate::de::opt_f64")]
    pub credit: Option<f64>,
    /// Whether URLs were shortened.
    #[serde(default)]
    pub shorturl: Option<ShortUrl>,
    /// Status, e.g. `101 PENDING`.
    #[serde(default)]
    pub status: Option<Status>,
}
