use crate::cex_dex::CexQuote;
use crate::liquidator::LiqState;
use alloy::{primitives::{address, Address, Bytes, U256}, providers::{Provider, ProviderBuilder, WsConnect}, sol, sol_types::SolCall};
use std::fs::OpenOptions;
use std::io::Write;
use std::sync::{Arc, RwLock};
use std::time::Instant;
sol! {
    #[sol(rpc)]
    interface IMulticall3 {
        struct Call { address target; bytes callData; }
        struct Result { bool success; bytes returnData; }
        function tryBlockAndAggregate(bool requireSuccess, Call[] calldata calls) external payable returns (uint256 blockNumber, bytes32 blockHash, Result[] memory returnData);
    }
    interface IPool {
        function token0() external view returns (address);
        function token1() external view returns (address);
        function slot0() external view returns (uint160, int24, uint16, uint16, uint16, uint32, bool);
        function fee() external view returns (uint24);
        function liquidity() external view returns (uint128);
        function getReserves() external view returns (uint256, uint256, uint256);
    }
    interface IAeroFactory { function getFee(address pool, bool stable) external view returns (uint256); }
}
struct Edge { u: Address, v: Address, r: f64, name: String, pid: usize, kind: u8, pool: Address, t_in: Address, zfo: bool, cap: f64 }
const USDC: Address = address!("0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913");
const WETH: Address = address!("0x4200000000000000000000000000000000000006");
const CBBTC: Address = address!("0xcbB7C0000aB88B473b1f5aFd9ef808440eed33Bf");
const AERO: Address = address!("0x940181a94A35A4569E4529A3CDfB74e38FD98631");
const VIRTUAL: Address = address!("0x0b3e328455c4059EEb9e3f84b5543F74E24e7E1b");
const DEGEN: Address = address!("0x4ed4E862860beD51a9570b96d89aF5E1B0Efefed");
const BRETT: Address = address!("0x532f27101965dd16442E59d40670FaF5eBB142E4");
const SYMS: [&str; 7] = ["USDC", "WETH", "cbBTC", "AERO", "VIRTUAL", "DEGEN", "BRETT"];
fn info(a: Address) -> Option<(i32, usize)> {
    if a == USDC { Some((6, 0)) } else if a == WETH { Some((18, 1)) } else if a == CBBTC { Some((8, 2)) } else if a == AERO { Some((18, 3)) } else if a == VIRTUAL { Some((18, 4)) } else if a == DEGEN { Some((18, 5)) } else if a == BRETT { Some((18, 6)) } else { None }
}
fn u256_to_f64(b: &[u8]) -> f64 {
    if b.len() < 32 { return 0.0; }
    let u = U256::from_be_slice(&b[..32]);
    let l = u.as_limbs();
    l[0] as f64 + (l[1] as f64) * 18446744073709551616.0
}
pub async fn run_base_grid(shared_cex: Arc<RwLock<CexQuote>>, shared_liq: Arc<RwLock<LiqState>>) -> Result<(), Box<dyn std::error::Error>> {
    let ws_url = std::env::var("WS_URL").unwrap_or_else(|_| "wss://base-rpc.publicnode.com".to_string());
    let http_rpc = std::env::var("RPC_URL").unwrap_or_else(|_| "https://mainnet.base.org".to_string());
    let forever = std::env::var("FOREVER").unwrap_or_default() == "1";
    let live_exec = std::env::var("LIVE_EXEC").unwrap_or_default() == "1";
    let block_skip: u64 = std::env::var("BLOCK_SKIP").ok().and_then(|s| s.parse().ok()).unwrap_or(1).max(1);
    let provider = ProviderBuilder::new().connect_ws(WsConnect::new(&ws_url)).await?;
    let mc = IMulticall3::new(address!("0xcA11bde05977b3631167028862bE2a173976CA11"), &provider);
    let af = address!("0x420DD381b31aEf6683db6B902084cB0FFECe40Da");
    let v3p = [("UniV3", address!("0xd0b53D9277642d899DF5C87A3966A349A798F224")), ("CakeV3", address!("0x72ab388e2e2f6facef59e3c3fa2c4e29011c2d38")), ("AeroCL", address!("0xb2cc224c1c9feE385f8ad6a55b4d94E92359DC59")), ("UniV3", address!("0xfBB6Eed8e7aa03B138556eeDaF5D271A5e1e43ef")), ("UniV3", address!("0x8c7080564b5a792a33ef2fd473fba6364d5495e5")), ("AeroCL", address!("0x3e66e55e97ce60096f74b7C475e8249f2D31a9fb")), ("AeroCL", address!("0x82321f3beb69f503380d6b233857d5c43562e2d0")), ("UniV3", address!("0xc9034c3E7F58003E6ae0C8438e7c8f4598d5ACAA")), ("UniV3", address!("0xBA3F945812a83471d709BCe8C3CA699A19fB46f7"))];
    let a2p = [("AeroV2", address!("0xcDAC0d6c6C59727a65F871236188350531885C43")), ("AeroV2", address!("0x6cDcb1C4A4D1C3C6d054B27Ac5B77e89eAFb971d")), ("AeroV2", address!("0x7f670f78B17dEC44d5Ef68a48740b6f8849cc2e6")), ("AeroV2", address!("0x9c087Eb773291e50CF6c6a90ef0F4500e349B903")), ("AeroV2", address!("0x4e829F8A5213c42535AB84AA40BD4aDCCE9cBa02"))];
    let u2p = [("UniV2", address!("0xE31c372a7Af875b3b5E0F3713B17ef51556da667"))];
    let s_t0: Bytes = IPool::token0Call {}.abi_encode().into();
    let s_t1: Bytes = IPool::token1Call {}.abi_encode().into();
    let s_sl: Bytes = IPool::slot0Call {}.abi_encode().into();
    let s_fe: Bytes = IPool::feeCall {}.abi_encode().into();
    let s_lq: Bytes = IPool::liquidityCall {}.abi_encode().into();
    let s_rs: Bytes = IPool::getReservesCall {}.abi_encode().into();
    let mut calls = Vec::new();
    for (_, a) in &v3p {
        calls.push(IMulticall3::Call { target: *a, callData: s_t0.clone() });
        calls.push(IMulticall3::Call { target: *a, callData: s_t1.clone() });
        calls.push(IMulticall3::Call { target: *a, callData: s_sl.clone() });
        calls.push(IMulticall3::Call { target: *a, callData: s_fe.clone() });
        calls.push(IMulticall3::Call { target: *a, callData: s_lq.clone() });
    }
    for (_, a) in &a2p {
        let gf: Bytes = IAeroFactory::getFeeCall { pool: *a, stable: false }.abi_encode().into();
        calls.push(IMulticall3::Call { target: *a, callData: s_t0.clone() });
        calls.push(IMulticall3::Call { target: *a, callData: s_t1.clone() });
        calls.push(IMulticall3::Call { target: *a, callData: s_rs.clone() });
        calls.push(IMulticall3::Call { target: af, callData: gf });
    }
    for (_, a) in &u2p {
        calls.push(IMulticall3::Call { target: *a, callData: s_t0.clone() });
        calls.push(IMulticall3::Call { target: *a, callData: s_t1.clone() });
        calls.push(IMulticall3::Call { target: *a, callData: s_rs.clone() });
    }
    let mut logf = OpenOptions::new().create(true).write(true).truncate(true).open("/workspaces/Quant-Engine/logs.csv")?;
    writeln!(logf, "block,dex_pct,safe_loan,net_usd,cexdex_pct,min_hf,math_us,route")?;
    let mut sub = provider.subscribe_blocks().await?;
    println!("=== 15-POOL VOLATILE ENGINE (BLOCK_SKIP={}, LIVE_EXEC={}, FOREVER={}) ===", block_skip, live_exec, forever);
    let mut seen: u64 = 0;
    while let Ok(hdr) = sub.recv().await {
        seen += 1;
        if seen % block_skip != 0 { if !forever && seen >= 15 { break; } continue; }
        if let Ok(ret) = mc.tryBlockAndAggregate(false, calls.clone()).call().await {
            let t_math = Instant::now();
            let q = if let Ok(g) = shared_cex.read() { *g } else { CexQuote::default() };
            let eth_px = if q.bid > 0.0 { q.bid } else { 1450.0 };
            let mut edges: Vec<Edge> = Vec::new();
            let (mut dex_buy, mut dex_sell) = (999999.0_f64, 0.0_f64);
            for (i, (nm, paddr)) in v3p.iter().enumerate() {
                let k = i * 5;
                let (r0, r1, r2, r3, r4) = (&ret.returnData[k], &ret.returnData[k+1], &ret.returnData[k+2], &ret.returnData[k+3], &ret.returnData[k+4]);
                if !r0.success || !r1.success || !r2.success || !r3.success || !r4.success || r0.returnData.len() < 32 || r1.returnData.len() < 32 || r2.returnData.len() < 32 || r3.returnData.len() < 32 || r4.returnData.len() < 32 { continue; }
                let t0 = Address::from_slice(&r0.returnData[12..32]);
                let t1 = Address::from_slice(&r1.returnData[12..32]);
                let (Some((d0, s0)), Some((d1, s1))) = (info(t0), info(t1)) else { continue; };
                let sq = u256_to_f64(&r2.returnData[..32]);
                let liq = u256_to_f64(&r4.returnData[..32]);
                if sq == 0.0 || liq == 0.0 { continue; }
                let fee = u256_to_f64(&r3.returnData[..32]) / 1e6;
                let ratio = sq / 79228162514264337593543950336.0_f64;
                let p01 = ratio * ratio * 10.0_f64.powi(d0 - d1);
                let v_usd = if t1 == USDC { (liq * ratio) / 1e6 } else if t1 == WETH { ((liq * ratio) / 1e18) * eth_px } else if t0 == USDC { (liq / ratio) / 1e6 } else if t0 == WETH { ((liq / ratio) / 1e18) * eth_px } else { 10000.0 };
                let cap = (v_usd * 0.002).clamp(100.0, 250_000.0);
                if s0 == 1 && s1 == 0 { dex_buy = dex_buy.min(p01 / (1.0 - fee)); dex_sell = dex_sell.max(p01 * (1.0 - fee)); }
                edges.push(Edge { u: t0, v: t1, r: (1.0 - fee) * p01, name: format!("{}({:.2}%):{}->{}", nm, fee*100.0, SYMS[s0], SYMS[s1]), pid: i, kind: 0, pool: *paddr, t_in: t0, zfo: true, cap });
                edges.push(Edge { u: t1, v: t0, r: (1.0 - fee) / p01, name: format!("{}({:.2}%):{}->{}", nm, fee*100.0, SYMS[s1], SYMS[s0]), pid: i, kind: 0, pool: *paddr, t_in: t1, zfo: false, cap });
            }
            for (i, (nm, paddr)) in a2p.iter().enumerate() {
                let k = v3p.len() * 5 + i * 4;
                let (r0, r1, r2, r3) = (&ret.returnData[k], &ret.returnData[k+1], &ret.returnData[k+2], &ret.returnData[k+3]);
                if !r0.success || !r1.success || !r2.success || r0.returnData.len() < 32 || r1.returnData.len() < 32 || r2.returnData.len() < 64 { continue; }
                let t0 = Address::from_slice(&r0.returnData[12..32]);
                let t1 = Address::from_slice(&r1.returnData[12..32]);
                let (Some((d0, s0)), Some((d1, s1))) = (info(t0), info(t1)) else { continue; };
                let hr0 = u256_to_f64(&r2.returnData[0..32]) / 10.0_f64.powi(d0);
                let hr1 = u256_to_f64(&r2.returnData[32..64]) / 10.0_f64.powi(d1);
                if hr0 == 0.0 || hr1 == 0.0 { continue; }
                let fee = if r3.success && r3.returnData.len() >= 32 { u256_to_f64(&r3.returnData[..32]) / 10000.0 } else { 0.0030 };
                let p01 = hr1 / hr0;
                let pid = v3p.len() + i;
                let pool_usd = if t0 == USDC { hr0 } else if t1 == USDC { hr1 } else if t0 == WETH { hr0 * eth_px } else if t1 == WETH { hr1 * eth_px } else { 10000.0 };
                let cap = (pool_usd * 0.01).clamp(100.0, 250_000.0);
                if s0 == 1 && s1 == 0 { dex_buy = dex_buy.min(p01 / (1.0 - fee)); dex_sell = dex_sell.max(p01 * (1.0 - fee)); }
                edges.push(Edge { u: t0, v: t1, r: (1.0 - fee) * p01, name: format!("{}({:.2}%):{}->{}", nm, fee*100.0, SYMS[s0], SYMS[s1]), pid, kind: 1, pool: *paddr, t_in: t0, zfo: true, cap });
                edges.push(Edge { u: t1, v: t0, r: (1.0 - fee) / p01, name: format!("{}({:.2}%):{}->{}", nm, fee*100.0, SYMS[s1], SYMS[s0]), pid, kind: 1, pool: *paddr, t_in: t1, zfo: false, cap });
            }
            for (i, (nm, paddr)) in u2p.iter().enumerate() {
                let k = v3p.len() * 5 + a2p.len() * 4 + i * 3;
                let (r0, r1, r2) = (&ret.returnData[k], &ret.returnData[k+1], &ret.returnData[k+2]);
                if !r0.success || !r1.success || !r2.success || r0.returnData.len() < 32 || r1.returnData.len() < 32 || r2.returnData.len() < 64 { continue; }
                let t0 = Address::from_slice(&r0.returnData[12..32]);
                let t1 = Address::from_slice(&r1.returnData[12..32]);
                let (Some((d0, s0)), Some((d1, s1))) = (info(t0), info(t1)) else { continue; };
                let hr0 = u256_to_f64(&r2.returnData[0..32]) / 10.0_f64.powi(d0);
                let hr1 = u256_to_f64(&r2.returnData[32..64]) / 10.0_f64.powi(d1);
                if hr0 == 0.0 || hr1 == 0.0 { continue; }
                let p01 = hr1 / hr0;
                let pid = v3p.len() + a2p.len() + i;
                let pool_usd = if t0 == WETH { hr0 * eth_px } else if t1 == WETH { hr1 * eth_px } else { 10000.0 };
                let cap = (pool_usd * 0.01).clamp(100.0, 250_000.0);
                edges.push(Edge { u: t0, v: t1, r: 0.997 * p01, name: format!("{}(0.30%):{}->{}", nm, SYMS[s0], SYMS[s1]), pid, kind: 2, pool: *paddr, t_in: t0, zfo: true, cap });
                edges.push(Edge { u: t1, v: t0, r: 0.997 / p01, name: format!("{}(0.30%):{}->{}", nm, SYMS[s1], SYMS[s0]), pid, kind: 2, pool: *paddr, t_in: t1, zfo: false, cap });
            }
            let (mut best_pct, mut best_loan, mut best_route, mut best_steps) = (-999.0_f64, 0.0_f64, String::new(), Vec::new());
            for e1 in &edges {
                if e1.u != USDC { continue; }
                for e2 in &edges {
                    if e2.u != e1.v || e2.pid == e1.pid { continue; }
                    if e2.v == USDC {
                        let net = (e1.r * e2.r - 1.0) * 100.0;
                        if net > best_pct { best_pct = net; best_loan = e1.cap.min(e2.cap); best_route = format!("{} -> {}", e1.name, e2.name); best_steps = vec![(e1.kind, e1.pool, e1.t_in, e1.zfo), (e2.kind, e2.pool, e2.t_in, e2.zfo)]; }
                    }
                    for e3 in &edges {
                        if e3.u == e2.v && e3.v == USDC && e2.v != USDC && e3.pid != e2.pid && e3.pid != e1.pid {
                            let net = (e1.r * e2.r * e3.r - 1.0) * 100.0;
                            if net > best_pct { best_pct = net; best_loan = e1.cap.min(e2.cap).min(e3.cap); best_route = format!("{} -> {} -> {}", e1.name, e2.name, e3.name); best_steps = vec![(e1.kind, e1.pool, e1.t_in, e1.zfo), (e2.kind, e2.pool, e2.t_in, e2.zfo), (e3.kind, e3.pool, e3.t_in, e3.zfo)]; }
                        }
                    }
                }
            }
            let lq = if let Ok(g) = shared_liq.read() { *g } else { LiqState::default() };
            let cex_edge = if q.bid > 0.0 && dex_sell > 0.0 && dex_buy < 999999.0 { ((q.bid - dex_buy)/dex_buy * 100.0).max((dex_sell - q.ask)/q.ask * 100.0) } else { -999.0 };
            let us = t_math.elapsed().as_micros();
            let net_usd = best_loan * (best_pct / 100.0) - 0.01;
            let _ = writeln!(logf, "{},{:.4},{:.0},{:.2},{:.4},{:.3},{},{}", hdr.number, best_pct, best_loan, net_usd, cex_edge, lq.min_hf, us, best_route);
            if live_exec && net_usd >= 1.00 && !best_steps.is_empty() {
                if let (Ok(pk), Ok(ha)) = (std::env::var("PRIVATE_KEY"), std::env::var("HANDS_ADDR")) {
                    if let Ok(addr) = ha.parse::<Address>() { let _ = crate::executor::fire_live_arb(&http_rpc, &pk, addr, best_loan, best_steps.clone()).await; }
                }
            }
            if seen % (block_skip * 2) == 0 || net_usd > 0.50 || cex_edge > 0.05 || lq.targets > 0 {
                println!("[{:02}] Blk #{} | {}us | DEX:{:+.4}% (Shelf:${:.0} Net:${:+.2}) | CEX:{:+.4}%", seen, hdr.number, us, best_pct, best_loan, net_usd, cex_edge);
            }
        }
        if !forever && seen >= 15 { break; }
    }
    Ok(())
}
