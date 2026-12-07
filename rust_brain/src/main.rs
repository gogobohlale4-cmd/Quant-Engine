pub mod orchestrator;
pub mod trigger;
use std::time::Duration;
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("=== QUANT PRODUCTION ENGINE BOOTING ===");
    tokio::spawn(orchestrator::run_grid());
    loop { tokio::time::sleep(Duration::from_secs(3600)).await; }
}
