//! OTP (One Time Password) API: request, resend, verify.

use serde::{Deserialize, Serialize};

use crate::error::ValidationError;
use crate::status::OtpStatusCode;
use crate::validate::{msisdn, required};

/// Body for `POST /otp/requestOTP`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestOtp {
    /// OTP configuration id registered with SMS UP (`otcId`).
    pub otc_id: String,
    /// Mobile number, international format (e.g. `66123456789`).
    pub mobile: String,
    /// Delivery-report callback URL.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notify_url: Option<String>,
    /// Delivery-report content type, e.g. `application/json`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notify_content_type: Option<String>,
    /// Echoed back in the delivery report.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub callback_data: Option<String>,
}

impl RequestOtp {
    /// OTP request for `mobile` using configuration `otc_id`.
    pub fn new(otc_id: impl Into<String>, mobile: impl Into<String>) -> Self {
        Self {
            otc_id: otc_id.into(),
            mobile: mobile.into(),
            notify_url: None,
            notify_content_type: None,
            callback_data: None,
        }
    }

    /// Set `notifyUrl`.
    pub fn notify_url(mut self, url: impl Into<String>) -> Self {
        self.notify_url = Some(url.into());
        self
    }

    /// Set `notifyContentType`.
    pub fn notify_content_type(mut self, content_type: impl Into<String>) -> Self {
        self.notify_content_type = Some(content_type.into());
        self
    }

    /// Set `callbackData`.
    pub fn callback_data(mut self, data: impl Into<String>) -> Self {
        self.callback_data = Some(data.into());
        self
    }

    /// Check required fields.
    pub fn validate(&self) -> Result<(), ValidationError> {
        required("otcId", &self.otc_id)?;
        msisdn("mobile", &self.mobile)
    }
}

/// Body for `POST /otp/resendOTP`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResendOtp {
    /// `otpId` from [`OtpResponse`].
    pub otp_id: String,
}

impl ResendOtp {
    /// Resend the OTP `otp_id`.
    pub fn new(otp_id: impl Into<String>) -> Self {
        Self {
            otp_id: otp_id.into(),
        }
    }

    /// Check required fields.
    pub fn validate(&self) -> Result<(), ValidationError> {
        required("otpId", &self.otp_id)
    }
}

/// Body for `POST /otp/verifyOTP`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifyOtp {
    /// `otpId` from [`OtpResponse`].
    pub otp_id: String,
    /// Code the user typed.
    pub otp_code: String,
}

impl VerifyOtp {
    /// Verify `otp_code` for `otp_id`.
    pub fn new(otp_id: impl Into<String>, otp_code: impl Into<String>) -> Self {
        Self {
            otp_id: otp_id.into(),
            otp_code: otp_code.into(),
        }
    }

    /// Check required fields.
    pub fn validate(&self) -> Result<(), ValidationError> {
        required("otpId", &self.otp_id)?;
        required("otpCode", &self.otp_code)
    }
}

/// Response from RequestOTP and ResendOTP.
///
/// ```json
/// {"otcId": "0DC8E7AD-...", "otpId": "0c342e74-...", "referenceCode": "IpA6k",
///  "success": {"message": "success", "description": ""}}
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OtpResponse {
    /// OTP configuration id.
    #[serde(default)]
    pub otc_id: String,
    /// Id of the OTP that was sent. Pass it to resend/verify.
    #[serde(default)]
    pub otp_id: String,
    /// Reference code shown to the user next to the OTP prompt.
    #[serde(default)]
    pub reference_code: String,
    /// Send status. The document's table calls it `status`; its example uses `success`.
    #[serde(default, alias = "success")]
    pub status: Option<OtpStatus>,
}

/// `{"message": "...", "description": "..."}` status object of the OTP API.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct OtpStatus {
    /// Status name, e.g. `"success"` or `"Invalid OTP Config"`.
    #[serde(default)]
    pub message: String,
    /// Extra detail, often empty.
    #[serde(default)]
    pub description: String,
}

impl OtpStatus {
    /// Matching documented status code, if any.
    pub fn code(&self) -> Option<OtpStatusCode> {
        OtpStatusCode::from_message(&self.message)
    }
}

/// Response from VerifyOTP.
///
/// ```json
/// {"otpId": "0c342e74-...", "result": true, "isErrorCount": false, "isExprCode": false}
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifyOtpResponse {
    /// OTP id.
    #[serde(default)]
    pub otp_id: String,
    /// `true` if the code was correct.
    #[serde(default, deserialize_with = "crate::de::lenient_bool")]
    pub result: bool,
    /// `true` if the code was wrong. (The document's example has the typo `" isErrorCount"`.)
    #[serde(
        default,
        alias = " isErrorCount",
        deserialize_with = "crate::de::lenient_bool"
    )]
    pub is_error_count: bool,
    /// `true` if the code had expired.
    #[serde(default, deserialize_with = "crate::de::lenient_bool")]
    pub is_expr_code: bool,
}

impl VerifyOtpResponse {
    /// `true` only when the code was correct and still valid.
    pub fn is_valid(&self) -> bool {
        self.result && !self.is_expr_code && !self.is_error_count
    }
}
