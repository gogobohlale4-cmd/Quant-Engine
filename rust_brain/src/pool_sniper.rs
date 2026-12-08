use crate::cex_dex::CexQuote;
use alloy::{primitives::{address, keccak256, Address, Bytes, U256}, providers::{Provider, ProviderBuilder, WsConnect}, rpc::types::Filter, sol, sol_types::SolCall};
use std::sync::{Arc, RwLock};
sol! {
    #[sol(rpc)]
    interface IMulticall3 {
        struct Call { address target; bytes callData; }
        struct Result { bool success; bytes returnData; }
        function tryBlockAndAggregate(bool requireSuccess, Call[] calldata calls) external payable returns (uint256 blockNumber, bytes32 blockHash, Result[] memory returnData);
    }
    interface IERC20 { function balanceOf(address a) external view returns (uint256); }
    #[sol(rpc)]
    interface IUniV2Fac { function getPair(address a, address b) external view returns (address); }
    #[sol(rpc)]
    interface IAeroV2Fac { function getPool(address a, address b, bool stable) external view returns (address); }
    #[sol(rpc)]
    interface IV2Pair { function token0() external view returns (address); function getReserves() external view returns (uint256 r0, uint256 r1, uint256 ts); }
}
fn to_f64(b: &[u8]) -> f64 { if b.len() < 32 { return 0.0; } let u = U256::from_be_slice(&b[..32]); let l = u.as_limbs(); l[0] as f64 + (l[1] as f64) * 18446744073709551616.0 }
fn u256_f64(u: U256) -> f64 { let l = u.as_limbs(); l[0] as f64 + (l[1] as f64) * 18446744073709551616.0 }
fn live_eth(shared_cex: &Arc<RwLock<CexQuote>>) -> f64 { if let Ok(g) = shared_cex.read() { if g.bid > 0.0 { return g.bid; } } 1450.0 }
pub async fn run_sniper_scan(shared_cex: Arc<RwLock<CexQuote>>) -> Result<(), Box<dyn std::error::Error>> {
    let provider = ProviderBuilder::new().connect_http("https://base-rpc.publicnode.com".parse()?);
    let latest = provider.get_block_number().await?;
    let eth_px = live_eth(&shared_cex);
    let u2_f = address!("0x8909Dc15e40173Ff4699343b6eB8132c65e18eC6");
    let u3_f = address!("0x33128a8fFc17869d156e0Ed3e53158124739E8e5");
    let a2_f = address!("0x420DD381b31aEf6683db6B902084cB0FFECe40Da");
    let ac_f = address!("0x5e7BB104d84c7CB9B682AaC2F3d509f5F406809A");
    let weth = address!("0x4200000000000000000000000000000000000006");
    let usdc = address!("0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913");
    let t_u2 = keccak256("PairCreated(address,address,address,uint256)");
    let t_u3 = keccak256("PoolCreated(address,address,uint24,int24,address)");
    let t_a2 = keccak256("PoolCreated(address,address,bool,address,uint256)");
    let t_ac = keccak256("PoolCreated(address,address,int24,address)");
    let mut cands: Vec<(&str, Address, Address, Address)> = Vec::new();
    for step in 0..4_u64 {
        let to_b = latest.saturating_sub(step * 9000);
        let from_b = latest.saturating_sub((step + 1) * 9000);
        for (dex, fac, top, off) in [("UniV2", u2_f, t_u2, 12_usize), ("UniV3", u3_f, t_u3, 44_usize), ("AeroV2", a2_f, t_a2, 12_usize), ("AeroCL", ac_f, t_ac, 12_usize)] {
            if let Ok(logs) = provider.get_logs(&Filter::new().address(fac).event_signature(top).from_block(from_b).to_block(to_b)).await {
                for lg in logs {
                    if lg.topics().len() >= 3 && lg.data().data.len() >= off + 20 {
                        let t0 = Address::from_word(lg.topics()[1]);
                        let t1 = Address::from_word(lg.topics()[2]);
                        let pool = Address::from_slice(&lg.data().data[off..off+20]);
                        if t0 == weth || t1 == weth || t0 == usdc || t1 == usdc { cands.push((dex, pool, t0, t1)); }
                    }
                }
            }
        }
    }
    println!("=== 4-FACTORY SNIPER (LIVE ETH: ${:.2}) ===", eth_px);
    if cands.is_empty() { return Ok(()); }
    let check_n = cands.len().min(150);
    let mut calls = Vec::new();
    for (_, pool, t0, t1) in &cands[..check_n] {
        let base_t = if *t0 == weth || *t0 == usdc { *t0 } else { *t1 };
        let cd: Bytes = IERC20::balanceOfCall { a: *pool }.abi_encode().into();
        calls.push(IMulticall3::Call { target: base_t, callData: cd });
    }
    let mc = IMulticall3::new(address!("0xcA11bde05977b3631167028862bE2a173976CA11"), &provider);
    let ret = mc.tryBlockAndAggregate(false, calls).call().await?;
    let mut funded: Vec<(&str, Address, &str, Address, f64)> = Vec::new();
    for (i, (dex, pool, t0, t1)) in cands[..check_n].iter().enumerate() {
        let r = &ret.returnData[i];
        if !r.success || r.returnData.len() < 32 { continue; }
        let base_t = if *t0 == weth || *t0 == usdc { *t0 } else { *t1 };
        let other = if base_t == *t0 { *t1 } else { *t0 };
        let usd = if base_t == usdc { to_f64(&r.returnData[..32]) / 1e6 } else { (to_f64(&r.returnData[..32]) / 1e18) * eth_px };
        if usd >= 100.0 { funded.push((dex, *pool, if base_t == usdc { "USDC" } else { "WETH" }, other, usd)); }
    }
    funded.sort_by(|a, b| b.4.partial_cmp(&a.4).unwrap_or(std::cmp::Ordering::Equal));
    println!("Funded New Pools (>$100): {} (Top 5):", funded.len());
    for (idx, (dex, pool, bsym, other, usd)) in funded.iter().take(5).enumerate() { println!("[#{:02}] {} | {} | {}/{} | ~${:.0}", idx+1, dex, pool, bsym, other, usd); }
    Ok(())
}
pub async fn run_live_sniper(shared_cex: Arc<RwLock<CexQuote>>) {
    let ws_url = std::env::var("WS_URL").unwrap_or_else(|_| "wss://base-rpc.publicnode.com".to_string());
    let http_rpc = std::env::var("RPC_URL").unwrap_or_else(|_| "https://mainnet.base.org".to_string());
    let u2_f = address!("0x8909Dc15e40173Ff4699343b6eB8132c65e18eC6");
    let u3_f = address!("0x33128a8fFc17869d156e0Ed3e53158124739E8e5");
    let a2_f = address!("0x420DD381b31aEf6683db6B902084cB0FFECe40Da");
    let ac_f = address!("0x5e7BB104d84c7CB9B682AaC2F3d509f5F406809A");
    let weth = address!("0x4200000000000000000000000000000000000006");
    let usdc = address!("0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913");
    let filter = Filter::new().address(vec![u2_f, u3_f, a2_f, ac_f]).event_signature(vec![keccak256("PairCreated(address,address,address,uint256)"), keccak256("PoolCreated(address,address,uint24,int24,address)"), keccak256("PoolCreated(address,address,bool,address,uint256)"), keccak256("PoolCreated(address,address,int24,address)")]);
    loop {
        if let Ok(provider) = ProviderBuilder::new().connect_ws(WsConnect::new(&ws_url)).await {
            if let Ok(mut sub) = provider.subscribe_logs(&filter).await {
                while let Ok(lg) = sub.recv().await {
                    let fac = lg.address();
                    let off = if fac == u3_f { 44_usize } else { 12_usize };
                    if lg.topics().len() >= 3 && lg.data().data.len() >= off + 20 {
                        let t0 = Address::from_word(lg.topics()[1]);
                        let t1 = Address::from_word(lg.topics()[2]);
                        if t0 == weth || t1 == weth || t0 == usdc || t1 == usdc {
                            let pool = Address::from_slice(&lg.data().data[off..off+20]);
                            let eth_px = live_eth(&shared_cex);
                            println!("[LIVE NEW POOL!] {} | ETH:${:.0} | Pair:{}/{}", pool, eth_px, t0, t1);
                            if (fac == u2_f || fac == a2_f) && (t0 == usdc || t1 == usdc) {
                                if let Ok(url) = http_rpc.parse() {
                                    let hp = ProviderBuilder::new().connect_http(url);
                                    let other_pool = if fac == u2_f { IAeroV2Fac::new(a2_f, &hp).getPool(t0, t1, false).call().await.unwrap_or(Address::ZERO) } else { IUniV2Fac::new(u2_f, &hp).getPair(t0, t1).call().await.unwrap_or(Address::ZERO) };
                                    if other_pool != Address::ZERO {
                                        let (p_u2, p_a2) = if fac == u2_f { (pool, other_pool) } else { (other_pool, pool) };
                                        let (c_u2, c_a2) = (IV2Pair::new(p_u2, &hp), IV2Pair::new(p_a2, &hp));
                                        if let (Ok(u_t0), Ok(u_r), Ok(a_t0), Ok(a_r)) = (c_u2.token0().call().await, c_u2.getReserves().call().await, c_a2.token0().call().await, c_a2.getReserves().call().await) {
                                            let (u_usdc, u_tok) = if u_t0 == usdc { (u256_f64(u_r.r0)/1e6, u256_f64(u_r.r1)) } else { (u256_f64(u_r.r1)/1e6, u256_f64(u_r.r0)) };
                                            let (a_usdc, a_tok) = if a_t0 == usdc { (u256_f64(a_r.r0)/1e6, u256_f64(a_r.r1)) } else { (u256_f64(a_r.r1)/1e6, u256_f64(a_r.r0)) };
                                            if u_usdc >= 1000.0 && a_usdc >= 1000.0 && u_tok > 0.0 && a_tok > 0.0 {
                                                let (px_u, px_a) = (u_usdc / u_tok, a_usdc / a_tok);
                                                let diff = ((px_u - px_a).abs() / px_u.min(px_a)) * 100.0;
                                                println!("[SNIPER ARB PAIR!] UniV2:${:.0} vs AeroV2:${:.0} | Spread:{:.2}%", u_usdc, a_usdc, diff);
                                                if diff > 1.5 && std::env::var("LIVE_EXEC").unwrap_or_default() == "1" {
                                                    if let (Ok(pk), Ok(ha)) = (std::env::var("PRIVATE_KEY"), std::env::var("HANDS_ADDR")) {
                                                        if let Ok(haddr) = ha.parse::<Address>() {
                                                            let other_t = if t0 == usdc { t1 } else { t0 };
                                                            let steps = if px_u < px_a { vec![(2_u8, p_u2, usdc, u_t0 == usdc), (1_u8, p_a2, other_t, a_t0 != usdc)] } else { vec![(1_u8, p_a2, usdc, a_t0 == usdc), (2_u8, p_u2, other_t, u_t0 != usdc)] };
                                                            let safe_loan = (u_usdc.min(a_usdc) * 0.02).clamp(200.0, 10000.0);
                                                            let _ = crate::executor::fire_live_arb(&http_rpc, &pk, haddr, safe_loan, steps).await;
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        tokio::time::sleep(tokio::time::Duration::from_secs(3)).await;
    }
}
