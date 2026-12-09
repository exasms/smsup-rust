//! Delivery-report parsing and status-code tables.

use smsup::status::{STATUS_CODES, lookup};
use smsup::{DeliveryReport, GeneralStatus, Message, OtpStatusCode, SendSmsRequest, sms::limits};

const DR_JSON: &str = r#"{
    "bulkId": "898319fa-34f0-49b7-a3b0-4235cc716a1f",
    "details": [
        {
            "messageId": "25501288135972440649",
            "to": "66123456789",
            "from": "ANTS",
            "text": "เชิญชวนร่วมกิจกรรม วิ่งการกุศล ANTS มาราธอน",
            "credit": 1.00,
            "sendDate": "2019-05-27T14:39:40.273",
            "doneDate": "2019-05-27T14:40:09.44",
            "status": { "code": "000", "name": "DELIVERED", "description": "Successfully sent to phone" },
            "callbackData":"ANTS Data"
        },
        {
            "messageId": "25501288135972440650",
            "to": "66112233445",
            "from": "Verify",
            "text": "เชิญชวนร่วมกิจกรรม วิ่งการกุศล ANTS มาราธอน",
            "credit": 1.00,
            "sendDate": "2019-05-27T14:39:49.383",
            "doneDate": "2019-05-27T14:40:09.66",
            "status": { "code": "000", "name": "DELIVERED", "description": "Successfully sent to phone" },
             "callbackData":"ANTS Data"
        }
    ]
}"#;

#[cfg_attr(not(feature = "xml"), allow(dead_code))]
const DR_XML: &str = r#"<?xml version="1.0" encoding="utf-16"?>
<CALLBACK xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:xsd="http://www.w3.org/2001/XMLSchema">
    <bulkId>9f4b72ca-0e28-4a7f-a6ff-d6483a17f3fa</bulkId>
    <details>
        <detail>
            <messageId>25501288135972440649</messageId>
            <to>66123456789</to>
            <from>Verify</from>
            <text>เชิญชวนร่วมกิจกรรม วิ่งการกุศล ANTS มาราธอน</text>
            <credit>1.00</credit>
            <sendDate>2019-05-27T14:39:40.273</sendDate>
            <doneDate>2019-05-27T14:40:09.44</doneDate>
            <status>
                <code>000</code>
                <name>DELIVERED</name>
                <description>Successfully sent to phone</description>
            </status>
            <callbackData>ANTS Data</callbackData>
        </detail>
        <detail>
            <messageId>25501288135972440650</messageId>
            <to>66112233445</to>
            <from>Verify</from>
            <text>เชิญชวนร่วมกิจกรรม วิ่งการกุศล ANTS มาราธอน</text>
            <credit>1.00</credit>
            <sendDate>2019-05-27T14:39:49.383</sendDate>
            <doneDate>2019-05-27T14:40:09.66</doneDate>
            <status>
                <code>000</code>
                <name>DELIVERED</name>
                <description>Successfully sent to phone</description>
            </status>
            <callbackData>ANTS Data</callbackData>
        </detail>
    </details>
</CALLBACK>"#;

fn check(report: &DeliveryReport, bulk_id: &str) {
    assert_eq!(report.bulk_id.as_deref(), Some(bulk_id));
    assert_eq!(report.details.len(), 2);
    let d = &report.details[0];
    assert_eq!(d.message_id.as_deref(), Some("25501288135972440649"));
    assert_eq!(d.to.as_deref(), Some("66123456789"));
    assert_eq!(
        d.text.as_deref(),
        Some("เชิญชวนร่วมกิจกรรม วิ่งการกุศล ANTS มาราธอน")
    );
    assert_eq!(d.credit, Some(1.0));
    assert_eq!(d.send_date.as_deref(), Some("2019-05-27T14:39:40.273"));
    assert_eq!(d.status.code, "000");
    assert!(d.is_delivered());
    assert!(d.general_status().unwrap().is_final());
    assert_eq!(d.callback_data.as_deref(), Some("ANTS Data"));
    assert_eq!(
        report.details[1].message_id.as_deref(),
        Some("25501288135972440650")
    );
}

#[test]
fn json_delivery_report() {
    let r =
        DeliveryReport::parse(Some("application/json; charset=utf-8"), DR_JSON.as_bytes()).unwrap();
    check(&r, "898319fa-34f0-49b7-a3b0-4235cc716a1f");
    // Sniffed when no content type is given.
    check(
        &DeliveryReport::parse(None, DR_JSON.as_bytes()).unwrap(),
        "898319fa-34f0-49b7-a3b0-4235cc716a1f",
    );
}

#[cfg(feature = "xml")]
#[test]
fn xml_delivery_report_utf8() {
    let r = DeliveryReport::parse(Some("application/xml"), DR_XML.as_bytes()).unwrap();
    check(&r, "9f4b72ca-0e28-4a7f-a6ff-d6483a17f3fa");
}

#[cfg(feature = "xml")]
#[test]
fn xml_delivery_report_utf16_with_bom() {
    for le in [true, false] {
        let mut bytes = if le {
            vec![0xFF, 0xFE]
        } else {
            vec![0xFE, 0xFF]
        };
        for u in DR_XML.encode_utf16() {
            bytes.extend(if le { u.to_le_bytes() } else { u.to_be_bytes() });
        }
        let r = DeliveryReport::parse(None, &bytes).unwrap();
        check(&r, "9f4b72ca-0e28-4a7f-a6ff-d6483a17f3fa");
    }
}

#[test]
fn malformed_callback_is_error() {
    assert!(DeliveryReport::parse(Some("application/json"), b"{not json").is_err());
    assert!(DeliveryReport::parse(Some("application/xml"), b"<CALLBACK><details>").is_err());
}

#[test]
fn general_status_codes() {
    for (i, g) in GeneralStatus::ALL.into_iter().enumerate() {
        assert_eq!(g.code() as usize, i);
        assert_eq!(GeneralStatus::from_code(i as u8), Some(g));
        assert_eq!(GeneralStatus::from_name(g.name()), Some(g));
    }
    assert_eq!(
        GeneralStatus::from_name("COMPLATED"),
        Some(GeneralStatus::Completed)
    );
    assert_eq!(
        GeneralStatus::from_name("delivered"),
        Some(GeneralStatus::Delivered)
    );
    assert!(GeneralStatus::Rejected.is_failure());
    assert!(!GeneralStatus::Pending.is_final());
}

#[test]
fn detailed_status_table() {
    assert!(STATUS_CODES.len() > 100);
    let rows: Vec<_> = lookup("207").collect();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].general, GeneralStatus::Undelivered);
    assert_eq!(rows[0].description, "Authentication failed");
    // 413 is listed under both UNDELIVERED and REJECTED.
    assert_eq!(lookup("413").count(), 2);
    assert_eq!(
        lookup("306").next().unwrap().general,
        GeneralStatus::Expired
    );
    assert_eq!(
        lookup("200").next().unwrap().general,
        GeneralStatus::Rejected
    );
    assert!(lookup("999").next().is_none());
}

#[test]
fn otp_status_codes() {
    for c in OtpStatusCode::ALL {
        assert_eq!(OtpStatusCode::from_code(c.code()), Some(c));
        assert_eq!(OtpStatusCode::from_message(c.message_en()), Some(c));
        assert_eq!(OtpStatusCode::from_message(c.message_th()), Some(c));
    }
    assert_eq!(
        OtpStatusCode::from_message("success"),
        Some(OtpStatusCode::Success)
    );
    assert_eq!(
        OtpStatusCode::from_code("0305"),
        Some(OtpStatusCode::OtpCodeExpired)
    );
}

#[test]
fn validation_limits() {
    let ok = |m: Message| SendSmsRequest::single(m).validate();
    let base = || Message::new("SMS-UP", "hi").to("66812345678");

    assert!(ok(base()).is_ok());
    // Thai text counts characters, not bytes.
    assert!(ok(Message::new("SMS-UP", "ก".repeat(limits::TEXT)).to("66812345678")).is_ok());
    assert!(ok(Message::new("SMS-UP", "ก".repeat(limits::TEXT + 1)).to("66812345678")).is_err());
    assert!(ok(Message::new("SMS UP", "hi").to("66812345678")).is_err());
    assert!(ok(Message::new("", "hi").to("66812345678")).is_err());
    assert!(ok(Message::new("SMS-UP", "").to("66812345678")).is_err());
    assert!(ok(Message::new("SMS-UP", "hi")).is_err());
    assert!(ok(Message::new("SMS-UP", "hi").to("+66812345678")).is_err());
    assert!(ok(base().notify_url(format!("https://{}", "a".repeat(150)))).is_err());
    assert!(ok(base().callback_data("x".repeat(limits::CALLBACK_DATA))).is_ok());
    assert!(ok(base().callback_data("x".repeat(limits::CALLBACK_DATA + 1))).is_err());
    assert!(ok(base().to_with_id("66812345679", "i".repeat(limits::MESSAGE_ID + 1))).is_err());

    let many = (0..=limits::DESTINATIONS).map(|i| format!("6681{i:07}"));
    assert!(ok(Message::new("SMS-UP", "hi").to_all(many)).is_err());
    let max = (0..limits::DESTINATIONS).map(|i| format!("6681{i:07}"));
    assert!(ok(Message::new("SMS-UP", "hi").to_all(max)).is_ok());

    assert!(SendSmsRequest::new(vec![]).validate().is_err());
    assert!(
        SendSmsRequest::single(base())
            .bulk_id("b".repeat(limits::BULK_ID + 1))
            .validate()
            .is_err()
    );
}
