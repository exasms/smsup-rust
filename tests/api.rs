//! Endpoint tests against a mock server, using the request/response examples
//! from SMS UP API Document v2.00.

use serde_json::json;
use smsup::{
    Auth, Client, Error, GeneralStatus, Message, OtpStatusCode, PaymentType, RequestOtp, ResendOtp,
    SendAt, SendSmsRequest, ShortUrl, VerifyOtp,
};
use wiremock::matchers::{body_json, header, header_exists, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

// "Aladdin:opensesame" from the document's Authorization section.
const BASIC_ALADDIN: &str = "Basic QWxhZGRpbjpvcGVuc2VzYW1l";

async fn setup() -> (MockServer, Client) {
    let server = MockServer::start().await;
    let client = Client::new(server.uri(), Auth::basic("Aladdin", "opensesame")).unwrap();
    (server, client)
}

#[tokio::test]
async fn send_sms_matches_document_example() {
    let (server, client) = setup().await;

    let expected_body = json!({
        "bulkId": "75108ada-ffa3-4577-8ff1-db2a4690ccbd",
        "messages": [{
            "from": "SMS-UP",
            "destinations": [{ "to": "66123456789", "messageId": "25501288135972440649" }],
            "text": "สวัสดี Hello Word",
            "shorturl": "n",
            "notifyUrl": "https://testSend",
            "notifyContentType": "application/json",
            "sendAt": "01/01/2020 09:00",
            "callbackData": "SMS-UP Data"
        }]
    });

    Mock::given(method("POST"))
        .and(path("/sms/send"))
        .and(header("authorization", BASIC_ALADDIN))
        .and(header("content-type", "application/json"))
        .and(header("accept", "application/json"))
        .and(body_json(&expected_body))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "bulkid": "75108ada-ffa3-4577-8ff1-db2a4690ccbd",
            "detail": [{
                "messageId": "25501288135972440649",
                "to": "66123456789",
                "from": "SMS-UP",
                "credit": 1.00,
                "shorturl": "N",
                "status": {
                    "code": "101",
                    "name": "PENDING",
                    "description": "Pending -Message has been accepted by the system"
                }
            }]
        })))
        .expect(1)
        .mount(&server)
        .await;

    let req = SendSmsRequest::single(
        Message::new("SMS-UP", "สวัสดี Hello Word")
            .to_with_id("66123456789", "25501288135972440649")
            .shorturl(false)
            .notify_url("https://testSend")
            .notify_content_type("application/json")
            .send_at("01/01/2020 09:00".parse().unwrap())
            .callback_data("SMS-UP Data"),
    )
    .bulk_id("75108ada-ffa3-4577-8ff1-db2a4690ccbd");

    let resp = client.send_sms(&req).await.unwrap();
    assert_eq!(
        resp.bulk_id.as_deref(),
        Some("75108ada-ffa3-4577-8ff1-db2a4690ccbd")
    );
    let d = &resp.detail[0];
    assert_eq!(d.message_id.as_deref(), Some("25501288135972440649"));
    assert_eq!(d.credit, Some(1.0));
    assert_eq!(d.shorturl, Some(ShortUrl::No));
    let status = d.status.as_ref().unwrap();
    assert_eq!(status.general(), Some(GeneralStatus::Pending));
    assert_eq!(status.documented().unwrap().code, "101");
}

#[tokio::test]
async fn send_path_is_configurable_and_api_key_auth_works() {
    let server = MockServer::start().await;
    let client = Client::builder(format!("{}/", server.uri()), Auth::api_key("secret-key"))
        .send_path("v2/send")
        .build()
        .unwrap();

    Mock::given(method("POST"))
        .and(path("/v2/send"))
        .and(header("api-key", "secret-key"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"bulkId": "b", "detail": []})),
        )
        .expect(1)
        .mount(&server)
        .await;

    let resp = client
        .send_sms(&SendSmsRequest::single(
            Message::new("SMSUP", "hi").to("66812345678"),
        ))
        .await
        .unwrap();
    assert_eq!(resp.bulk_id.as_deref(), Some("b"));
}

#[tokio::test]
async fn invalid_request_is_not_sent() {
    let (server, client) = setup().await;
    // Any request reaching the server fails the test.
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200))
        .expect(0)
        .mount(&server)
        .await;

    let too_long_sender =
        SendSmsRequest::single(Message::new("TWELVE-CHARS", "x").to("66812345678"));
    let err = client.send_sms(&too_long_sender).await.unwrap_err();
    assert!(
        matches!(&err, Error::Validation(v) if v.field == "messages[0].from"),
        "{err}"
    );

    let local_number = SendSmsRequest::single(Message::new("SMSUP", "x").to("0812345678"));
    let err = client.send_sms(&local_number).await.unwrap_err();
    assert!(
        matches!(&err, Error::Validation(v) if v.field == "messages[0].destinations[0].to"),
        "{err}"
    );

    let err = client
        .verify_otp(&VerifyOtp::new("id", ""))
        .await
        .unwrap_err();
    assert!(
        matches!(&err, Error::Validation(v) if v.field == "otpCode"),
        "{err}"
    );
}

#[tokio::test]
async fn balance() {
    let (server, client) = setup().await;
    Mock::given(method("POST"))
        .and(path("/account/balance"))
        .and(header("authorization", BASIC_ALADDIN))
        .respond_with(ResponseTemplate::new(200).set_body_raw(
            r#"{ "type": "postpaid", "credit": 167.00 }"#,
            "application/json",
        ))
        .expect(1)
        .mount(&server)
        .await;

    let b = client.balance().await.unwrap();
    assert_eq!(b.account_type, "postpaid");
    assert_eq!(b.payment_type(), Some(PaymentType::Postpaid));
    assert_eq!(b.credit, Some(167.0));
}

#[tokio::test]
async fn request_otp() {
    let (server, client) = setup().await;
    Mock::given(method("POST"))
        .and(path("/otp/requestOTP"))
        .and(header_exists("authorization"))
        .and(body_json(json!({
            "otcId": "0DC8E7AD-0168-440C-AF10-BF556B164D83",
            "mobile": "66123456789",
            "notifyUrl": "https://testSendOTP",
            "notifyContentType": "application/json",
            "callbackData": "OTP Data"
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "otcId": "0DC8E7AD-0168-440C-AF10-BF556B164D83",
            "otpId": "0c342e74-a9c7-4bbd-8da4-b36a49bbc0d6",
            "referenceCode": "IpA6k",
            "success": { "message": "success", "description": "" }
        })))
        .expect(1)
        .mount(&server)
        .await;

    let resp = client
        .request_otp(
            &RequestOtp::new("0DC8E7AD-0168-440C-AF10-BF556B164D83", "66123456789")
                .notify_url("https://testSendOTP")
                .notify_content_type("application/json")
                .callback_data("OTP Data"),
        )
        .await
        .unwrap();
    assert_eq!(resp.otp_id, "0c342e74-a9c7-4bbd-8da4-b36a49bbc0d6");
    assert_eq!(resp.reference_code, "IpA6k");
    assert_eq!(resp.status.unwrap().code(), Some(OtpStatusCode::Success));
}

#[tokio::test]
async fn resend_otp() {
    let (server, client) = setup().await;
    Mock::given(method("POST"))
        .and(path("/otp/resendOTP"))
        .and(body_json(
            json!({ "otpId": "0c342e74-a9c7-4bbd-8da4-b36a49bbc0d6" }),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "otcId": "0DC8E7AD-0168-440C-AF10-BF556B164D83",
            "otpId": "0c342e74-a9c7-4bbd-8da4-b36a49bbc0d6",
            "referenceCode": "IpA6k",
            "success": { "message": "success", "description": "" }
        })))
        .expect(1)
        .mount(&server)
        .await;

    let resp = client
        .resend_otp(&ResendOtp::new("0c342e74-a9c7-4bbd-8da4-b36a49bbc0d6"))
        .await
        .unwrap();
    assert_eq!(resp.otc_id, "0DC8E7AD-0168-440C-AF10-BF556B164D83");
}

#[tokio::test]
async fn verify_otp_including_document_typo_key() {
    let (server, client) = setup().await;
    Mock::given(method("POST"))
        .and(path("/otp/verifyOTP"))
        .and(body_json(
            json!({ "otpId": "0c342e74-a9c7-4bbd-8da4-b36a49bbc0d6", "otpCode": "79895" }),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_raw(
            r#"{ "otpId": "0c342e74-a9c7-4bbd-8da4-b36a49bbc0d6", "result": true,
                 " isErrorCount": false, "isExprCode": false }"#,
            "application/json",
        ))
        .expect(1)
        .mount(&server)
        .await;

    let resp = client
        .verify_otp(&VerifyOtp::new(
            "0c342e74-a9c7-4bbd-8da4-b36a49bbc0d6",
            "79895",
        ))
        .await
        .unwrap();
    assert!(resp.result);
    assert!(resp.is_valid());
}

#[tokio::test]
async fn otp_error_envelope_becomes_api_error() {
    let (server, client) = setup().await;
    Mock::given(method("POST"))
        .and(path("/otp/requestOTP"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "error": { "message": "Invalid OTP Config", "description": "" }
        })))
        .mount(&server)
        .await;

    let err = client
        .request_otp(&RequestOtp::new("bad", "66123456789"))
        .await
        .unwrap_err();
    assert!(matches!(&err, Error::Api { message, .. } if message == "Invalid OTP Config"));
    assert_eq!(err.otp_status_code(), Some(OtpStatusCode::InvalidOtpConfig));
    assert_eq!(err.otp_status_code().unwrap().code(), "0301");
}

#[tokio::test]
async fn http_error_status_is_reported() {
    let (server, client) = setup().await;
    Mock::given(method("POST"))
        .and(path("/account/balance"))
        .respond_with(ResponseTemplate::new(401).set_body_string("Unauthorized"))
        .mount(&server)
        .await;

    match client.balance().await.unwrap_err() {
        Error::Status { status, body } => {
            assert_eq!(status, 401);
            assert_eq!(body, "Unauthorized");
        }
        other => panic!("unexpected error {other:?}"),
    }
}

#[tokio::test]
async fn non_json_body_is_decode_error() {
    let (server, client) = setup().await;
    Mock::given(method("POST"))
        .and(path("/account/balance"))
        .respond_with(ResponseTemplate::new(200).set_body_string("<html>oops</html>"))
        .mount(&server)
        .await;
    assert!(matches!(
        client.balance().await.unwrap_err(),
        Error::Decode { .. }
    ));
}

#[test]
fn bad_base_url_is_rejected() {
    assert!(matches!(
        Client::new("api.sms-up.com", Auth::api_key("k")),
        Err(Error::Config(_))
    ));
}

#[test]
fn debug_output_hides_secrets() {
    let c = Client::new(smsup::DEFAULT_BASE_URL, Auth::basic("user", "hunter2")).unwrap();
    let s = format!("{c:?}");
    assert!(!s.contains("hunter2"), "{s}");
    let s = format!("{:?}", Auth::api_key("topsecret"));
    assert!(!s.contains("topsecret"), "{s}");
}

#[test]
fn send_at_round_trip() {
    let at = SendAt::new(2020, 1, 1, 9, 0).unwrap();
    assert_eq!(at.to_string(), "01/01/2020 09:00");
    assert_eq!("01/01/2020 09:00".parse::<SendAt>().unwrap(), at);
    assert!("29/02/2023 09:00".parse::<SendAt>().is_err());
    assert!("29/02/2024 09:00".parse::<SendAt>().is_ok());
    assert!("2020-01-01 09:00".parse::<SendAt>().is_err());
    assert!("01/01/2020 24:00".parse::<SendAt>().is_err());
}
