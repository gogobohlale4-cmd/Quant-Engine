mod cex_dex;
mod dex_arb;
mod executor;
mod liquidator;
mod pool_sniper;
use std::sync::{Arc, RwLock};
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args().any(|a| a == "--exec-test") { return executor::run_anvil_exec_test().await; }
    if std::env::args().any(|a| a == "--sniper") { return pool_sniper::run_sniper_scan().await; }
    let shared_cex = Arc::new(RwLock::new(cex_dex::CexQuote::default()));
    let shared_liq = Arc::new(RwLock::new(liquidator::LiqState::default()));
    tokio::spawn(cex_dex::run_coinbase_feed(shared_cex.clone()));
    tokio::spawn(liquidator::run_liquidator(shared_liq.clone()));
    tokio::time::sleep(tokio::time::Duration::from_secs(3)).await;
    dex_arb::run_base_grid(shared_cex, shared_liq).await
}
