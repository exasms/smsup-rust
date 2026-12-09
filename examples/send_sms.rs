//! cargo run --example send_sms -- 66812345678 "สวัสดี Hello"

mod common;

use smsup::{Message, SendSmsRequest};

#[tokio::main]
async fn main() -> smsup::Result<()> {
    let mut args = std::env::args().skip(1);
    let to = args.next().expect("usage: send_sms <to> <text> [sender]");
    let text = args.next().expect("usage: send_sms <to> <text> [sender]");
    let sender = args.next().unwrap_or_else(|| "SMS-UP".into());

    let client = common::client_from_env()?;
    let resp = client
        .send_sms(&SendSmsRequest::single(Message::new(sender, text).to(to)))
        .await?;

    println!("bulkId: {}", resp.bulk_id.as_deref().unwrap_or("-"));
    for d in &resp.detail {
        let status = d
            .status
            .as_ref()
            .map(ToString::to_string)
            .unwrap_or_default();
        println!(
            "{} -> {}: {} (credit {:?})",
            d.message_id.as_deref().unwrap_or("-"),
            d.to.as_deref().unwrap_or("-"),
            status,
            d.credit
        );
    }
    Ok(())
}
