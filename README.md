# smsup-rust

Async Rust client for the SMS UP HTTP API v2.00: send SMS, check account balance, OTP request/resend/verify, and parse delivery-report callbacks. Validates documented field limits before sending, never logs, and takes the base URL and credentials from the caller.

## API coverage

| Document section | Endpoint | Crate API |
|---|---|---|
| Send Message | `POST {base}/sms/send` ⚠️ see below | `Client::send_sms` |
| Account balance | `POST {base}/account/balance` | `Client::balance` |
| RequestOTP | `POST {base}/otp/requestOTP` | `Client::request_otp` |
| ResendOTP | `POST {base}/otp/resendOTP` | `Client::resend_otp` |
| VerifyOTP | `POST {base}/otp/verifyOTP` | `Client::verify_otp` |
| Callback Delivery Report (JSON + XML, UTF-8/UTF-16) | your `notifyUrl` | `DeliveryReport::parse` |
| Status & error codes (general, detailed, OTP) | – | `GeneralStatus`, `status::STATUS_CODES`, `status::lookup`, `OtpStatusCode` |
| Authorization (Basic, `api-key` header) | – | `Auth::basic`, `Auth::api_key` |

> ⚠️ **Send Message path.** The API document v2.00 cuts off the page with the Send
> Message URL. The client defaults to `/sms/send`, the path used by the ANTS platform
> the document's examples come from. If SMS UP gives you a different path, set it:
> `Client::builder(base, auth).send_path("/your/path")`.

## Install

```toml
[dependencies]
smsup = { git = "<this repository URL>" }  # or { path = "../smsup-rust" }
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

Feature `xml` (on by default) enables XML delivery reports. Turn it off with
`default-features = false` if you only receive JSON.

## Usage

```rust
use smsup::{Auth, Client, Message, RequestOtp, SendAt, SendSmsRequest, VerifyOtp};

#[tokio::main]
async fn main() -> smsup::Result<()> {
    let client = Client::new(
        smsup::DEFAULT_BASE_URL,                     // https://api.sms-up.com
        Auth::basic("username", "password"),         // or Auth::api_key("...")
    )?;

    // Send Message
    let req = SendSmsRequest::single(
        Message::new("SMS-UP", "สวัสดี Hello")
            .to("66812345678")                       // international format, no '+'
            .to_with_id("66898765432", "my-msg-001")
            .shorturl(true)
            .notify_url("https://example.com/sms/dr")
            .notify_content_type("application/json")
            .send_at(SendAt::new(2027, 1, 1, 9, 0)?) // "01/01/2027 09:00"
            .callback_data("order-42"),
    )
    .bulk_id("75108ada-ffa3-4577-8ff1-db2a4690ccbd");
    let resp = client.send_sms(&req).await?;
    for d in &resp.detail {
        println!("{:?} {:?}", d.message_id, d.status);
    }

    // Balance
    let b = client.balance().await?;
    println!("{} credit={:?}", b.account_type, b.credit);

    // OTP
    let otp = client.request_otp(&RequestOtp::new("<otcId>", "66812345678")).await?;
    println!("ref code {}", otp.reference_code);
    // client.resend_otp(&smsup::ResendOtp::new(&otp.otp_id)).await?;
    let check = client.verify_otp(&VerifyOtp::new(&otp.otp_id, "79895")).await?;
    println!("valid = {}", check.is_valid());
    Ok(())
}
```

### Delivery-report callbacks

SMS UP POSTs the report to your `notifyUrl`. Hand the body and `Content-Type`
to `DeliveryReport::parse` with any web framework, then answer `200 OK`:

```rust
let report = smsup::DeliveryReport::parse(content_type, &body_bytes)?;
for d in &report.details {
    if d.is_delivered() { /* ... */ }
    println!("{:?} {} {:?}", d.message_id, d.status, d.status.documented());
}
```

### Errors

| Variant | When |
|---|---|
| `Error::Validation` | A field breaks a documented limit; nothing was sent |
| `Error::Status` | Non-2xx HTTP status (body included, truncated) |
| `Error::Api` | 2xx with `{"error": {"message", "description"}}`; `err.otp_status_code()` maps it to `0301`… |
| `Error::Decode` | Body was not the documented JSON |
| `Error::Http` | Transport failure (DNS, TLS, timeout) |

### Validated limits

`bulkId` ≤ 50 · `from` 1–11 chars, no spaces · `destinations` 1–500 per message ·
`to` digits only, international format (no leading `0` or `+`), ≤ 15 digits ·
`messageId` ≤ 200 · `text` 1–1600 characters (Thai counts per character) ·
`notifyUrl` ≤ 150 · `notifyContentType` ≤ 50 · `callbackData` ≤ 1000 ·
`sendAt` `dd/MM/yyyy HH:mm` with a real calendar date.

## Examples

```bash
export SMSUP_USERNAME=... SMSUP_PASSWORD=...   # or SMSUP_API_KEY=...
cargo run --example balance
cargo run --example send_sms -- 66812345678 "สวัสดี Hello" SMS-UP
cargo run --example otp -- <otcId> 66812345678
```

`SMSUP_BASE_URL` and `SMSUP_SEND_PATH` override the base URL and the Send Message path.

## Notes on the document

The client tolerates a few inconsistencies in the v2.00 document's examples:
`bulkid` vs `bulkId`, `detail` vs `details`, `"success"` vs `"status"` in OTP
responses, the `" isErrorCount"` key with a leading space, `COMPLATED` for
`COMPLETED`, upper-case `"N"` for `shorturl`, and numbers sent as strings.

## License

MIT
