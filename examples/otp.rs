//! Request an OTP, read the code from stdin, verify it.
//!
//! cargo run --example otp -- <otcId> 66812345678

mod common;

use std::io::{self, BufRead, Write};

use smsup::{RequestOtp, ResendOtp, VerifyOtp};

#[tokio::main]
async fn main() -> smsup::Result<()> {
    let mut args = std::env::args().skip(1);
    let otc_id = args.next().expect("usage: otp <otcId> <mobile>");
    let mobile = args.next().expect("usage: otp <otcId> <mobile>");

    let client = common::client_from_env()?;
    let otp = client.request_otp(&RequestOtp::new(otc_id, mobile)).await?;
    println!("OTP sent. ref code: {}", otp.reference_code);

    let stdin = io::stdin();
    loop {
        print!("Enter code (or 'r' to resend): ");
        io::stdout().flush().ok();
        let mut line = String::new();
        if stdin.lock().read_line(&mut line).unwrap_or(0) == 0 {
            return Ok(());
        }
        let line = line.trim();
        if line == "r" {
            let again = client.resend_otp(&ResendOtp::new(&otp.otp_id)).await?;
            println!("Resent. ref code: {}", again.reference_code);
            continue;
        }

        let v = match client.verify_otp(&VerifyOtp::new(&otp.otp_id, line)).await {
            Ok(v) => v,
            // e.g. 0304 Over Limit Usage, 0305 OTP Code Expired
            Err(e) if e.otp_status_code().is_some() => {
                println!("{}", e.otp_status_code().unwrap());
                continue;
            }
            Err(e) => return Err(e),
        };
        if v.is_valid() {
            println!("Verified.");
            return Ok(());
        }
        if v.is_expr_code {
            println!("Code expired; type 'r' to resend.");
        } else {
            println!("Wrong code, try again.");
        }
    }
}
