//! Message status and the documented status/error code tables.

use std::fmt;

use serde::{Deserialize, Serialize};

/// Status object in send responses and delivery reports:
/// `{"code": "101", "name": "PENDING", "description": "..."}`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Status {
    /// Detailed code, e.g. `"000"`, `"101"`, `"207"`. See [`STATUS_CODES`].
    #[serde(default, deserialize_with = "crate::de::string_or_number")]
    pub code: String,
    /// General status name, e.g. `"DELIVERED"`. See [`GeneralStatus`].
    #[serde(default)]
    pub name: String,
    /// Human-readable description.
    #[serde(default)]
    pub description: String,
}

impl Status {
    /// The general status this `name` maps to, if recognised.
    pub fn general(&self) -> Option<GeneralStatus> {
        GeneralStatus::from_name(&self.name)
    }

    /// Documented description(s) of `code` under this status's general group.
    /// Falls back to any group when the name is unknown.
    pub fn documented(&self) -> Option<&'static StatusCode> {
        let general = self.general();
        lookup(&self.code).find(|c| general.is_none_or(|g| c.general == g))
    }
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.code, self.name)?;
        if !self.description.is_empty() {
            write!(f, " ({})", self.description)?;
        }
        Ok(())
    }
}

/// General status codes (document section "General Status Code").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum GeneralStatus {
    /// 0 — Message is accepted.
    Accepted = 0,
    /// 1 — Message is pending (sent on to the next instance, i.e. the operator).
    Pending = 1,
    /// 2 — Message is undeliverable.
    Undelivered = 2,
    /// 3 — Message is delivered.
    Delivered = 3,
    /// 4 — Message expired (default validity is 48 hours).
    Expired = 4,
    /// 5 — Message is rejected.
    Rejected = 5,
    /// 6 — Message has successfully been sent to the operator.
    /// The document spells the name `COMPLATED` in one table; both spellings are accepted.
    #[serde(alias = "COMPLATED")]
    Completed = 6,
}

impl GeneralStatus {
    /// All variants, in code order.
    pub const ALL: [GeneralStatus; 7] = [
        GeneralStatus::Accepted,
        GeneralStatus::Pending,
        GeneralStatus::Undelivered,
        GeneralStatus::Delivered,
        GeneralStatus::Expired,
        GeneralStatus::Rejected,
        GeneralStatus::Completed,
    ];

    /// Numeric general code (0–6).
    pub fn code(self) -> u8 {
        self as u8
    }

    /// From the numeric general code.
    pub fn from_code(code: u8) -> Option<Self> {
        Self::ALL.get(code as usize).copied()
    }

    /// From a status `name` (case-insensitive; accepts the `COMPLATED` typo).
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name.trim().to_ascii_uppercase().as_str() {
            "ACCEPTED" => Self::Accepted,
            "PENDING" => Self::Pending,
            "UNDELIVERED" => Self::Undelivered,
            "DELIVERED" => Self::Delivered,
            "EXPIRED" => Self::Expired,
            "REJECTED" => Self::Rejected,
            "COMPLETED" | "COMPLATED" => Self::Completed,
            _ => return None,
        })
    }

    /// Canonical upper-case name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Accepted => "ACCEPTED",
            Self::Pending => "PENDING",
            Self::Undelivered => "UNDELIVERED",
            Self::Delivered => "DELIVERED",
            Self::Expired => "EXPIRED",
            Self::Rejected => "REJECTED",
            Self::Completed => "COMPLETED",
        }
    }

    /// The document's remark for this status.
    pub fn remark(self) -> &'static str {
        match self {
            Self::Accepted => "Message is accepted.",
            Self::Pending => "Message is pending status.",
            Self::Undelivered => "Message is undeliverable.",
            Self::Delivered => "Message is delivered.",
            Self::Expired => "Message is expired.",
            Self::Rejected => "Message is rejected.",
            Self::Completed => "Message has successfully send to operator.",
        }
    }

    /// `true` when no further delivery report is expected
    /// (delivered, undelivered, expired or rejected).
    pub fn is_final(self) -> bool {
        matches!(
            self,
            Self::Undelivered | Self::Delivered | Self::Expired | Self::Rejected
        )
    }

    /// `true` for outcomes that mean the message failed.
    pub fn is_failure(self) -> bool {
        matches!(self, Self::Undelivered | Self::Expired | Self::Rejected)
    }
}

impl fmt::Display for GeneralStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// One row of the detailed status-code tables.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatusCode {
    /// Detailed code as it appears in `status.code`.
    pub code: &'static str,
    /// General group the document lists it under.
    pub general: GeneralStatus,
    /// Description from the document.
    pub description: &'static str,
}

/// All documented codes matching `code`. A few codes (`000`, `413`) appear
/// under more than one general status, so this can yield several rows.
pub fn lookup(code: &str) -> impl Iterator<Item = &'static StatusCode> + '_ {
    let code = code.trim();
    STATUS_CODES.iter().filter(move |c| c.code == code)
}

macro_rules! codes {
    ($($general:ident: [$(($code:literal, $desc:literal)),* $(,)?]),* $(,)?) => {
        /// Detailed status codes from the API document v2.00, grouped by general status.
        pub static STATUS_CODES: &[StatusCode] = &[
            $($(StatusCode { code: $code, general: GeneralStatus::$general, description: $desc },)*)*
        ];
    };
}

codes! {
    Pending: [
        ("000", "Success"),
        ("000", "Message acknowledged by SMSC"),
        ("101", "Pending - Message has been accepted by the system"),
        ("102", "Send to operator success / Process - Message has been processed, and is ready to be sent to the next instance i.e. operator"),
    ],
    Undelivered: [
        ("204", "Error - The request has been rejected due to an expected system error, please retry submission or contact our technical support team for more details"),
        ("206", "Malformed XML"),
        ("207", "Authentication failed"),
        ("208", "Service blocked"),
        ("209", "Non-Truemove recipient found Charged party is not Truemove/Realmove / Recipient is not Thailand mobile number"),
        ("210", "No service found"),
        ("211", "Congestion or Quota exceed"),
        ("213", "RTEC error meaning The reserve credit system has connection error"),
        ("214", "Message rejected by SMSC"),
        ("215", "Malform"),
        ("218", "No operator configured type"),
        ("219", "Internal Error. Please try later"),
        ("220", "Undefined Error"),
        ("221", "PSA Connection failed"),
        ("222", "PSA Connection failed"),
        ("223", "No response from LDAP/No connection to LDAP"),
        ("224", "First time calling"),
        ("226", "Diameter – Command unsupported"),
        ("227", "Diameter – Unable to deliver"),
        ("228", "Diameter – Realm not served"),
        ("229", "Diameter – Too busy"),
        ("230", "Diameter – Loop detected"),
        ("231", "Diameter – Redirect indication"),
        ("232", "Diameter – Application unsupported"),
        ("233", "Diameter – Unknown peer"),
        ("234", "Diameter – Authentication rejected"),
        ("235", "Diameter – Out of space"),
        ("236", "Election lost"),
        ("237", "Diameter – End user service denied"),
        ("238", "Diameter – Credit control not applicable"),
        ("242", "Diameter – INACT positive balance"),
        ("243", "User never open"),
        ("251", "Member account frozen"),
        ("252", "Member account reached monthly limit"),
        ("253", "Called member account frozen"),
        ("254", "Called member account frozen"),
        ("259", "Diameter invalid AVP bit combo"),
        ("260", "Diameter no common security"),
        ("261", "Diameter user unknown"),
        ("262", "Diameter rating failed"),
        ("263", "Diameter link down and let go"),
        ("265", "Connection time out (BS Access Failed)"),
        ("266", "Other error"),
        ("267", "Message has been blocked AntiSpam"),
        ("268", "Memory capacity exceeded"),
        ("269", "Memory capacity exceeded"),
        ("270", "Unknown subscriber"),
        ("271", "Subscriber barring"),
        ("272", "Undefined subscriber"),
        ("273", "Telecommunication Service Not Supported"),
        ("274", "Admin did not configure a gateway (Admin ไม่ได้กำหนด Gateway)"),
        ("275", "System error"),
        ("276", "Teleservice not provisioned"),
        ("277", "Message Waiting List is Full"),
        ("278", "MS error"),
        ("279", "MS not equipped"),
        ("280", "MS not equipped"),
        ("281", "Subscriber busy"),
        ("282", "Error in MS"),
        ("283", "Unspecified error cause"),
        ("284", "The number of SMs that are buffered in the SMC memory and to be delivered to the called subscriber exceeds the maximum delivery number."),
        ("285", "Submit SMS to SMSC Timeout"),
        ("412", "Message is empty"),
        ("413", "Sender not allowed"),
    ],
    Delivered: [
        ("000", "Successfully sent to phone"),
        ("000", "Complete – Message has been successfully processed and delivered to recipient"),
    ],
    Expired: [
        ("300", "Expire - The message was received and sent to the operator, however it has been pending until the validity period has expired, or the operator returned expired status in the meantime / Absent subscriber or Subscriber unreachable"),
        ("301", "The subscription period to the associated service is already expired"),
        ("302", "User will expire"),
        ("303", "Balance have little money and User will expired"),
        ("304", "User expired"),
        ("305", "Absent subscriber or Subscriber unreachable"),
        ("306", "Mobile Switched Off"),
        ("307", "Sending SM fails"),
    ],
    Rejected: [
        ("200", "Credit not enough - Your account is out of credits for further submission - please top up your account. For further assistance in topping up or applying for online account topup service you may contact your account manager"),
        ("201", "Blacklist - Number is blacklisted on ANTS account."),
        ("202", "Duplicate - Request rejected due to duplicate"),
        ("203", "Cancel - Cancel requests by user"),
        ("212", "No enough credit meaning Your number has not enough credit. Please topup."),
        ("216", "The recipient has no credit"),
        ("217", "Charged failed"),
        ("225", "Balance have little money"),
        ("239", "Diameter – Insufficient balance"),
        ("240", "Diameter – INACT negative balance"),
        ("241", "Diameter – Insufficient balance roaming"),
        ("248", "User invalid"),
        ("249", "Blacklist"),
        ("250", "Balance is zero"),
        ("256", "Diameter user blocked"),
        ("257", "Diameter user block activation"),
        ("258", "Diameter call destination blocked"),
        ("264", "Diameter link down and block"),
        ("400", "INVALID Acct meaning Your number has expire date and change to inactive stat."),
        ("402", "Invalid number - phone number formatted incorrectly"),
        ("403", "Invalid service id from the request"),
        ("404", "Invalid MSISDN number"),
        ("405", "Format Error"),
        ("406", "Invalid input format"),
        ("407", "Message rejected by SMSC. Note: 256 means PSA+ Let GO"),
        ("408", "Diameter invalid HDR bits"),
        ("409", "Diameter invalid AVP bits"),
        ("410", "Message rejected by SMSC"),
        ("411", "Invalid sender / Error - cannot read file"),
        ("413", "Sender not allowed"),
        ("414", "Invalid mobile phone (barred IMEI; เบอร์ห้ามใช้ IMEI กลุ่มนี้ห้ามส่ง sms)"),
    ],
    Completed: [
        ("COMPLETED", "Send to operator success"),
    ],
}

/// Status codes returned by the OTP endpoints (document section "Status Code").
///
/// OTP errors arrive as `{"error": {"message": "Invalid OTP Config", ...}}`
/// without the numeric code, so [`OtpStatusCode::from_message`] maps the
/// message back to the code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum OtpStatusCode {
    /// 0000 — Success (สำเร็จ).
    Success,
    /// 9999 — Exception (ผิดพลาด).
    Exception,
    /// 9998 — Authentication failed (username or password ผิดพลาด).
    AuthenticationFailed,
    /// 9996 — Bad Request (คำสั่งไม่ถูกต้อง).
    BadRequest,
    /// 9995 — Credit not enough (เครดิตหมด).
    CreditNotEnough,
    /// 0301 — Invalid OTP Config (ตั้งค่า OTP ไม่ถูกต้อง).
    InvalidOtpConfig,
    /// 0302 — Number Prefix Missing (ไม่มีคำนำหน้า).
    NumberPrefixMissing,
    /// 0303 — No Data Available OTP (ไม่พบข้อมูล OTP).
    NoDataAvailableOtp,
    /// 0304 — Over Limit Usage (กรอกข้อมูลเกินจำนวนครั้งที่กำหนด).
    OverLimitUsage,
    /// 0305 — OTP Code Expired (OTP Code หมดอายุ).
    OtpCodeExpired,
    /// 0306 — OTP Code Confirmed (OTP Code ยืนยันตัวตนไปแล้ว).
    OtpCodeConfirmed,
    /// 0307 — Invalid Number (หมายเลขไม่ถูกต้อง).
    InvalidNumber,
}

impl OtpStatusCode {
    /// All variants.
    pub const ALL: [OtpStatusCode; 12] = [
        Self::Success,
        Self::Exception,
        Self::AuthenticationFailed,
        Self::BadRequest,
        Self::CreditNotEnough,
        Self::InvalidOtpConfig,
        Self::NumberPrefixMissing,
        Self::NoDataAvailableOtp,
        Self::OverLimitUsage,
        Self::OtpCodeExpired,
        Self::OtpCodeConfirmed,
        Self::InvalidNumber,
    ];

    /// Four-digit code, e.g. `"0301"`.
    pub fn code(self) -> &'static str {
        self.row().0
    }

    /// English message, e.g. `"Invalid OTP Config"`.
    pub fn message_en(self) -> &'static str {
        self.row().1
    }

    /// Thai message, e.g. `"ตั้งค่า OTP ไม่ถูกต้อง"`.
    pub fn message_th(self) -> &'static str {
        self.row().2
    }

    fn row(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Success => ("0000", "Success", "สำเร็จ"),
            Self::Exception => ("9999", "Exception", "ผิดพลาด"),
            Self::AuthenticationFailed => (
                "9998",
                "Authentication failed",
                "username or password ผิดพลาด",
            ),
            Self::BadRequest => ("9996", "Bad Request", "คำสั่งไม่ถูกต้อง"),
            Self::CreditNotEnough => ("9995", "Credit not enough", "เครดิตหมด"),
            Self::InvalidOtpConfig => ("0301", "Invalid OTP Config", "ตั้งค่า OTP ไม่ถูกต้อง"),
            Self::NumberPrefixMissing => ("0302", "Number Prefix Missing", "ไม่มีคำนำหน้า"),
            Self::NoDataAvailableOtp => ("0303", "No Data Available OTP", "ไม่พบข้อมูล OTP"),
            Self::OverLimitUsage => ("0304", "Over Limit Usage", "กรอกข้อมูลเกินจำนวนครั้งที่กำหนด"),
            Self::OtpCodeExpired => ("0305", "OTP Code Expired", "OTP Code หมดอายุ"),
            Self::OtpCodeConfirmed => ("0306", "OTP Code Confirmed", "OTP Code ยืนยันตัวตนไปแล้ว"),
            Self::InvalidNumber => ("0307", "Invalid Number", "หมายเลขไม่ถูกต้อง"),
        }
    }

    /// From the four-digit code.
    pub fn from_code(code: &str) -> Option<Self> {
        let code = code.trim();
        Self::ALL.into_iter().find(|c| c.code() == code)
    }

    /// From the English or Thai message (case- and whitespace-insensitive).
    pub fn from_message(message: &str) -> Option<Self> {
        let norm = |s: &str| {
            s.split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase()
        };
        let m = norm(message);
        Self::ALL
            .into_iter()
            .find(|c| norm(c.message_en()) == m || norm(c.message_th()) == m)
    }
}

impl fmt::Display for OtpStatusCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.code(), self.message_en())
    }
}
