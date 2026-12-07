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
        function getReserves() external view returns (uint256, uint256, uint256);
    }
    interface IAeroFactory { function getFee(address pool, bool stable) external view returns (uint256); }
}
const USDC: Address = address!("0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913");
const WETH: Address = address!("0x4200000000000000000000000000000000000006");
const CBBTC: Address = address!("0xcbB7C0000aB88B473b1f5aFd9ef808440eed33Bf");
const AERO: Address = address!("0x940181a94A35A4569E4529A3CDfB74e38FD98631");
const SYMS: [&str; 4] = ["USDC", "WETH", "cbBTC", "AERO"];
fn info(a: Address) -> Option<(i32, usize)> {
    if a == USDC { Some((6, 0)) } else if a == WETH { Some((18, 1)) } else if a == CBBTC { Some((8, 2)) } else if a == AERO { Some((18, 3)) } else { None }
}
fn u256_to_f64(b: &[u8]) -> f64 {
    if b.len() < 32 { return 0.0; }
    let u = U256::from_be_slice(&b[..32]);
    let l = u.as_limbs();
    l[0] as f64 + (l[1] as f64) * 18446744073709551616.0
}
pub async fn run_base_grid(shared_cex: Arc<RwLock<CexQuote>>, shared_liq: Arc<RwLock<LiqState>>) -> Result<(), Box<dyn std::error::Error>> {
    let ws = WsConnect::new("wss://base-rpc.publicnode.com");
    let provider = ProviderBuilder::new().connect_ws(ws).await?;
    let mc = IMulticall3::new(address!("0xcA11bde05977b3631167028862bE2a173976CA11"), &provider);
    let af = address!("0x420DD381b31aEf6683db6B902084cB0FFECe40Da");
    let v3p = [("UniV3", address!("0xd0b53D9277642d899DF5C87A3966A349A798F224")), ("CakeV3", address!("0x72ab388e2e2f6facef59e3c3fa2c4e29011c2d38")), ("AeroCL", address!("0xb2cc224c1c9feE385f8ad6a55b4d94E92359DC59")), ("UniV3", address!("0xfBB6Eed8e7aa03B138556eeDaF5D271A5e1e43ef")), ("UniV3", address!("0x8c7080564b5a792a33ef2fd473fba6364d5495e5")), ("AeroCL", address!("0x3e66e55e97ce60096f74b7C475e8249f2D31a9fb")), ("AeroCL", address!("0x82321f3beb69f503380d6b233857d5c43562e2d0"))];
    let a2p = [("AeroV2", address!("0xcDAC0d6c6C59727a65F871236188350531885C43")), ("AeroV2", address!("0x6cDcb1C4A4D1C3C6d054B27Ac5B77e89eAFb971d")), ("AeroV2", address!("0x7f670f78B17dEC44d5Ef68a48740b6f8849cc2e6"))];
    let s_t0: Bytes = IPool::token0Call {}.abi_encode().into();
    let s_t1: Bytes = IPool::token1Call {}.abi_encode().into();
    let s_sl: Bytes = IPool::slot0Call {}.abi_encode().into();
    let s_fe: Bytes = IPool::feeCall {}.abi_encode().into();
    let s_rs: Bytes = IPool::getReservesCall {}.abi_encode().into();
    let mut calls = Vec::new();
    for (_, a) in &v3p {
        calls.push(IMulticall3::Call { target: *a, callData: s_t0.clone() });
        calls.push(IMulticall3::Call { target: *a, callData: s_t1.clone() });
        calls.push(IMulticall3::Call { target: *a, callData: s_sl.clone() });
        calls.push(IMulticall3::Call { target: *a, callData: s_fe.clone() });
    }
    for (_, a) in &a2p {
        let gf: Bytes = IAeroFactory::getFeeCall { pool: *a, stable: false }.abi_encode().into();
        calls.push(IMulticall3::Call { target: *a, callData: s_t0.clone() });
        calls.push(IMulticall3::Call { target: *a, callData: s_t1.clone() });
        calls.push(IMulticall3::Call { target: *a, callData: s_rs.clone() });
        calls.push(IMulticall3::Call { target: af, callData: gf });
    }
    let mut logf = OpenOptions::new().create(true).write(true).truncate(true).open("/workspaces/Quant-Engine/logs.csv")?;
    writeln!(logf, "block,dex_pct,cexdex_pct,liq_targets,min_hf,math_us,route")?;
    let mut sub = provider.subscribe_blocks().await?;
    println!("=== ALL 3 REAL ENGINES ACTIVE: DEX + COINBASE CEX-DEX + AAVE LIQ ===");
    let mut seen = 0;
    while let Ok(hdr) = sub.recv().await {
        seen += 1;
        if let Ok(ret) = mc.tryBlockAndAggregate(false, calls.clone()).call().await {
            let t_math = Instant::now();
            let mut edges: Vec<(Address, Address, f64, String, usize)> = Vec::new();
            let (mut dex_buy, mut dex_sell) = (999999.0_f64, 0.0_f64);
            for (i, (nm, _)) in v3p.iter().enumerate() {
                let k = i * 4;
                let (r0, r1, r2, r3) = (&ret.returnData[k], &ret.returnData[k+1], &ret.returnData[k+2], &ret.returnData[k+3]);
                if !r0.success || !r1.success || !r2.success || !r3.success || r0.returnData.len() < 32 || r1.returnData.len() < 32 || r2.returnData.len() < 32 || r3.returnData.len() < 32 { continue; }
                let t0 = Address::from_slice(&r0.returnData[12..32]);
                let t1 = Address::from_slice(&r1.returnData[12..32]);
                let (Some((d0, s0)), Some((d1, s1))) = (info(t0), info(t1)) else { continue; };
                let sq = u256_to_f64(&r2.returnData[..32]);
                if sq == 0.0 { continue; }
                let fee = u256_to_f64(&r3.returnData[..32]) / 1e6;
                let ratio = sq / 79228162514264337593543950336.0_f64;
                let p01 = ratio * ratio * 10.0_f64.powi(d0 - d1);
                if s0 == 1 && s1 == 0 { dex_buy = dex_buy.min(p01 / (1.0 - fee)); dex_sell = dex_sell.max(p01 * (1.0 - fee)); }
                edges.push((t0, t1, (1.0 - fee) * p01, format!("{}({:.2}%):{}->{}", nm, fee*100.0, SYMS[s0], SYMS[s1]), i));
                edges.push((t1, t0, (1.0 - fee) / p01, format!("{}({:.2}%):{}->{}", nm, fee*100.0, SYMS[s1], SYMS[s0]), i));
            }
            for (i, (nm, _)) in a2p.iter().enumerate() {
                let k = v3p.len() * 4 + i * 4;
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
                if s0 == 1 && s1 == 0 { dex_buy = dex_buy.min(p01 / (1.0 - fee)); dex_sell = dex_sell.max(p01 * (1.0 - fee)); }
                edges.push((t0, t1, (1.0 - fee) * p01, format!("{}({:.2}%):{}->{}", nm, fee*100.0, SYMS[s0], SYMS[s1]), pid));
                edges.push((t1, t0, (1.0 - fee) / p01, format!("{}({:.2}%):{}->{}", nm, fee*100.0, SYMS[s1], SYMS[s0]), pid));
            }
            let mut best = (-999.0_f64, String::new());
            for (u1, v1, r1, n1, p1) in &edges {
                if *u1 != USDC { continue; }
                for (u2, v2, r2, n2, p2) in &edges {
                    if u2 != v1 || p2 == p1 { continue; }
                    if *v2 == USDC {
                        let net = (r1 * r2 - 1.0) * 100.0;
                        if net > best.0 { best = (net, format!("{} -> {}", n1, n2)); }
                    }
                    for (u3, v3, r3, n3, p3) in &edges {
                        if u3 == v2 && *v3 == USDC && *v2 != USDC && p3 != p2 && p3 != p1 {
                            let net = (r1 * r2 * r3 - 1.0) * 100.0;
                            if net > best.0 { best = (net, format!("{} -> {} -> {}", n1, n2, n3)); }
                        }
                    }
                }
            }
            let q = if let Ok(g) = shared_cex.read() { *g } else { CexQuote::default() };
            let lq = if let Ok(g) = shared_liq.read() { *g } else { LiqState::default() };
            let cex_edge = if q.bid > 0.0 && dex_sell > 0.0 && dex_buy < 999999.0 { ((q.bid - dex_buy)/dex_buy * 100.0).max((dex_sell - q.ask)/q.ask * 100.0) } else { -999.0 };
            let us = t_math.elapsed().as_micros();
            let _ = writeln!(logf, "{},{:.4},{:.4},{},{:.3},{},{}", hdr.number, best.0, cex_edge, lq.targets, lq.min_hf, us, best.1);
            if seen % 3 == 0 || best.0 > 0.01 || cex_edge > 0.05 || lq.targets > 0 {
                println!("[{:02}/15] Blk #{} | {}us | DEX:{:+.4}% | CEX:{:+.4}% | LIQ({} accts): minHF={:.2} (${:.0})", seen, hdr.number, us, best.0, cex_edge, lq.tracked, lq.min_hf, lq.min_debt);
            }
        }
        if seen >= 15 { break; }
    }
    Ok(())
}
