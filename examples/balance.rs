//! cargo run --example balance

mod common;

#[tokio::main]
async fn main() -> smsup::Result<()> {
    let b = common::client_from_env()?.balance().await?;
    println!("type: {}, credit: {:?}", b.account_type, b.credit);
    Ok(())
}
