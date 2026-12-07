use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::sync::{Arc, RwLock};
use tokio_tungstenite::{connect_async, tungstenite::Message};
#[derive(Clone, Copy, Default)]
pub struct CexQuote { pub bid: f64, pub ask: f64 }
pub async fn run_coinbase_feed(shared: Arc<RwLock<CexQuote>>) {
    let url = "wss://ws-feed.exchange.coinbase.com";
    loop {
        if let Ok((mut ws, _)) = connect_async(url).await {
            let sub = json!({"type":"subscribe","product_ids":["ETH-USD"],"channels":["ticker"]}).to_string();
            let _ = ws.send(Message::Text(sub.into())).await;
            while let Some(Ok(msg)) = ws.next().await {
                if let Message::Text(txt) = msg {
                    if let Ok(v) = serde_json::from_str::<Value>(&txt) {
                        if v["type"] == "ticker" {
                            let bid = v["best_bid"].as_str().and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
                            let ask = v["best_ask"].as_str().and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
                            if bid > 0.0 && ask > 0.0 {
                                if let Ok(mut q) = shared.write() { q.bid = bid; q.ask = ask; }
                            }
                        }
                    }
                }
            }
        }
        tokio::time::sleep(tokio::time::Duration::from_secs(2)).await;
    }
}
